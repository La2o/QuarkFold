//! Bzip2 on several threads. Each block starts with a 48-bit mark at any bit
//! and decodes on its own, so it can go to the decoder as a stream of one block.
//!
//! Only checked blocks are handed out, and long ones just as the ordinary
//! reader would. Anything unexpected, such as a damaged file or a mark that
//! appears inside compressed data by chance, goes to the ordinary reader from
//! the start of the file. So a good file is never refused, and the bytes and
//! errors are those of one thread.
use super::*;
use io::{Cursor, Seek, SeekFrom};
use rayon::prelude::*;
use std::collections::VecDeque;

/// Marks of a block and of the end of a stream.
const BLOCK: u64 = 0x3141_5926_5359;
const END: u64 = 0x1772_4538_5090;
const PIECE: usize = 1 << 20;
/// No block of a real stream is this long when compressed.
const LONGEST: usize = 4 << 20;
/// A block of fewer compressed bytes holds little or repeats a lot. Another
/// thread would cost more than it saves.
const SMALL: usize = 4 << 10;
/// Unpacked bytes that may wait to be read, for each thread.
const ROOM: usize = 8 << 20;

/// The input stops at the end of the block until its first bytes are out.
type Long = bzip2::bufread::BzDecoder<io::Take<Cursor<Vec<u8>>>>;

pub(super) fn reader<'a, R: Read + Seek + 'a>(
    input: R,
    options: &Options,
) -> Result<Box<dyn Read + 'a>> {
    let threads = threads(options);
    Ok(if threads > 1 {
        Box::new(Parallel::new(input, threads)?)
    } else {
        Box::new(bzip2::read::MultiBzDecoder::new(input))
    })
}

/// A thread takes about 16 MiB: `ROOM`, a decoder and compressed bytes.
fn threads(options: &Options) -> usize {
    let most = match options.memory_mib {
        0 => 16,
        memory => (memory.saturating_sub(16) / 16).clamp(1, 16),
    };
    options.threads.min(most)
}

// The ordinary reader starts the file again. `seen` stays, so that the
// progress does not go back.
impl Seek for StreamInput<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.job.check()?;
        self.read = self.file.seek(to)?;
        Ok(self.read)
    }
}

/// The `n` bits (at most 56) from bit `at`. Bits past the end are zero.
fn bits(data: &[u8], at: usize, n: u32) -> u64 {
    let mut word = [0; 8];
    let tail = data.get(at / 8..).unwrap_or_default();
    let len = tail.len().min(8);
    word[..len].copy_from_slice(&tail[..len]);
    (u64::from_be_bytes(word) << (at % 8)) >> (64 - n)
}

/// For two bytes of the input, the bit positions in the byte before them at
/// which a mark could begin.
fn filter() -> Box<[u8]> {
    let mut table = vec![0; 1 << 16];
    for shift in 0..8 {
        for mark in [BLOCK, END] {
            table[(mark >> (24 + shift) & 0xffff) as usize] |= 1 << shift;
        }
    }
    table.into()
}

enum Out {
    Bytes(Vec<u8>),
    /// A block that is decoded while it is read.
    Long(Box<Long>),
}

/// A stream header and the whole bytes of the block in the bits `from..end`.
fn single(data: &[u8], from: usize, end: usize, level: u8) -> Option<Vec<u8>> {
    let (whole, first, shift) = ((end - from) / 8, from / 8, from % 8);
    let mut one = Vec::with_capacity(whole + 16);
    one.extend_from_slice(&[b'B', b'Z', b'h', level]);
    one.extend(
        data.get(first..first + whole + 1)?
            .windows(2)
            .map(|w| (u16::from_be_bytes([w[0], w[1]]) >> (8 - shift)) as u8),
    );
    Some(one)
}

/// Decode the block in the bits `from..end` of `data`. `None` if these are not
/// exactly one good block. One that unpacks to more than `share` is left for
/// `long`.
fn decode(data: &[u8], from: usize, end: usize, level: u8, share: usize) -> Option<Vec<Out>> {
    let mut one = single(data, from, end, level)?;
    // The last bits of the block, then an end mark and the checksum of a
    // stream that holds only this block.
    let rest = ((end - from) % 8) as u32;
    let last = if rest > 0 {
        bits(data, end - rest as usize, rest)
    } else {
        0
    };
    let tail =
        (u128::from(last) << 48 | u128::from(END)) << 32 | u128::from(bits(data, from + 48, 32));
    let len = rest + 80;
    let bytes = len.div_ceil(8);
    one.extend_from_slice(&(tail << (bytes * 8 - len)).to_be_bytes()[16 - bytes as usize..]);

    let mut decoder = bzip2::bufread::BzDecoder::new(&one[..]);
    // In pieces, so that no buffer has to grow. They are small for the small
    // blocks of a file with many short streams.
    let size = (one.len() * 8).min(PIECE / 2);
    let (mut out, mut total) = (Vec::new(), 0);
    loop {
        let mut piece = Vec::with_capacity(size);
        (&mut decoder)
            .take(size as u64)
            .read_to_end(&mut piece)
            .ok()?;
        let end_of_block = piece.len() < size;
        total += piece.len();
        if total > share {
            return Some(vec![long(data, from, end, level)?]);
        }
        out.push(Out::Bytes(piece));
        if end_of_block {
            return (decoder.total_in() == one.len() as u64).then_some(out);
        }
    }
}

/// The block for a decoder that sees only bits of the file, so that it gives
/// what the ordinary reader gives. It gives nothing if the block goes on after
/// `end`, as it needs the whole block first. The mark at `end` comes later and
/// shows that the block ended there.
fn long(data: &[u8], from: usize, end: usize, level: u8) -> Option<Out> {
    let mut one = single(data, from, end, level)?;
    let rest = (end - from) % 8;
    let limit = one.len() + rest.div_ceil(8);
    one.extend_from_slice(&bits(data, end - rest, 56).to_be_bytes()[1..]);
    let input = Cursor::new(one).take(limit as u64);
    Some(Out::Long(Box::new(Long::new(input))))
}

enum Item {
    Block { from: usize, end: usize, level: u8 },
    End { sum: u32 },
}

#[derive(Clone, Copy)]
enum Next {
    More,
    Done,
    /// Leave the rest to the ordinary reader.
    Ordinary,
}

struct Parallel<R: Read> {
    input: Option<R>,
    /// Compressed bytes that are not decoded yet.
    data: Vec<u8>,
    filter: Box<[u8]>,
    /// Bit positions of marks in `data`, and whether a block starts there.
    marks: VecDeque<(usize, bool)>,
    scanned: usize,
    eof: bool,
    /// The next bit of the stream, in `data`.
    at: usize,
    /// The level of the open stream.
    level: Option<u8>,
    streams: bool,
    sum: u32,
    next: Next,
    ready: VecDeque<Out>,
    used: usize,
    delivered: u64,
    ordinary: Option<bzip2::read::MultiBzDecoder<R>>,
    pool: rayon::ThreadPool,
    threads: usize,
    /// Blocks to decode at a time.
    batch: usize,
    /// The size of the largest block in the last batch.
    largest: usize,
}

impl<R: Read + Seek> Parallel<R> {
    fn new(input: R, threads: usize) -> Result<Self> {
        #[cfg(test)]
        tests::OPENED.set(tests::OPENED.get() + 1);
        Ok(Self {
            input: Some(input),
            data: Vec::new(),
            filter: filter(),
            marks: VecDeque::new(),
            scanned: 0,
            eof: false,
            at: 0,
            level: None,
            streams: false,
            sum: 0,
            next: Next::More,
            ready: VecDeque::new(),
            used: 0,
            delivered: 0,
            ordinary: None,
            pool: rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?,
            threads,
            batch: threads * 2,
            largest: 0,
        })
    }

    /// Read more input and note the marks in it.
    fn more(&mut self) -> io::Result<()> {
        // Drop what was decoded. Only here, as short streams would otherwise
        // move the rest of the input again and again.
        let gone = (self.at / 8).min(self.data.len());
        self.data.drain(..gone);
        while self.marks.front().is_some_and(|m| m.0 < self.at) {
            self.marks.pop_front();
        }
        self.marks.iter_mut().for_each(|m| m.0 -= gone * 8);
        self.at -= gone * 8;
        self.scanned = self.scanned.saturating_sub(gone);
        let before = self.data.len();
        let input = self
            .input
            .as_mut()
            .expect("input before the ordinary reader");
        input.take(PIECE as u64).read_to_end(&mut self.data)?;
        self.eof = self.data.len() == before;
        // A mark that begins in the last six bytes is not complete yet.
        let end = self.data.len().saturating_sub(6);
        for i in self.scanned..end {
            let pair = u16::from_be_bytes([self.data[i + 1], self.data[i + 2]]);
            let mut hits = self.filter[usize::from(pair)];
            while hits != 0 {
                let at = i * 8 + hits.trailing_zeros() as usize;
                match bits(&self.data, at, 48) {
                    BLOCK => self.marks.push_back((at, true)),
                    END => self.marks.push_back((at, false)),
                    _ => {}
                }
                hits &= hits - 1;
            }
        }
        self.scanned = self.scanned.max(end);
        Ok(())
    }

    /// The next blocks and ends of streams, and what comes after them if it is
    /// already known.
    fn plan(&mut self) -> (Vec<Item>, Next) {
        let mut items = Vec::new();
        let mut blocks = 0;
        // What it means that something is missing.
        let missing = if self.eof { Next::Ordinary } else { Next::More };
        while blocks < self.batch {
            while self.marks.front().is_some_and(|m| m.0 < self.at) {
                self.marks.pop_front();
            }
            let Some(level) = self.level else {
                let from = self.at.div_ceil(8);
                if self.eof && self.streams && from == self.data.len() {
                    return (items, Next::Done);
                }
                let Some(head) = self.data.get(from..from + 4) else {
                    return (items, missing);
                };
                let &[b'B', b'Z', b'h', level @ b'1'..=b'9'] = head else {
                    return (items, Next::Ordinary);
                };
                self.level = Some(level);
                self.streams = true;
                self.at = (from + 4) * 8;
                continue;
            };
            let Some(&(mark, block)) = self.marks.front() else {
                return (items, missing);
            };
            if mark != self.at {
                return (items, Next::Ordinary);
            }
            if block {
                let Some(&(end, _)) = self.marks.get(1) else {
                    return (items, missing);
                };
                items.push(Item::Block {
                    from: mark,
                    end,
                    level,
                });
                blocks += 1;
                self.at = end;
            } else {
                if mark + 80 > self.data.len() * 8 {
                    return (items, missing);
                }
                items.push(Item::End {
                    sum: bits(&self.data, mark + 48, 32) as u32,
                });
                self.at = (mark + 80).div_ceil(8) * 8;
                self.level = None;
            }
            self.marks.pop_front();
        }
        (items, Next::More)
    }

    /// Decode the next blocks.
    fn fill(&mut self) -> io::Result<()> {
        // Longer blocks get more room each by being fewer. Those that would be
        // alone are decoded while they are read, like small ones.
        let room = self.threads * ROOM;
        self.batch = (room / (self.largest + self.largest / 4).max(1)).clamp(1, self.threads * 2);
        let window = LONGEST + self.batch * (PIECE / 2);
        while !self.eof && self.marks.len() <= self.batch && self.data.len() - self.at / 8 < window
        {
            self.more()?;
        }
        let (items, next) = loop {
            let (items, next) = self.plan();
            if !items.is_empty() || !matches!(next, Next::More) {
                break (items, next);
            }
            if self.data.len() - self.at / 8 >= LONGEST {
                break (items, Next::Ordinary);
            }
            self.more()?;
        };
        let (alone, share) = (self.batch == 1, room / self.batch);
        let small = |from, end| alone || end - from < SMALL * 8;
        let data = &self.data;
        let make = |item: &Item| match *item {
            Item::Block { from, end, level } if small(from, end) => {
                Some(vec![long(data, from, end, level)?])
            }
            Item::Block { from, end, level } => decode(data, from, end, level, share),
            Item::End { .. } => None,
        };
        let serial = items.iter().all(|item| match *item {
            Item::Block { from, end, .. } => small(from, end),
            Item::End { .. } => true,
        });
        let made: Vec<_> = if serial {
            items.iter().map(make).collect()
        } else {
            self.pool
                .install(|| items.par_iter().with_max_len(1).map(make).collect())
        };
        if !items.is_empty() {
            self.largest = 0;
        }
        for (item, out) in items.iter().zip(made) {
            match *item {
                Item::Block { from, .. } => {
                    let Some(out) = out else {
                        self.next = Next::Ordinary;
                        return Ok(());
                    };
                    self.sum = self.sum.rotate_left(1) ^ bits(data, from + 48, 32) as u32;
                    let size = out.iter().map(|o| match o {
                        Out::Bytes(bytes) => bytes.len(),
                        Out::Long(_) => 0,
                    });
                    self.largest = self.largest.max(size.sum());
                    self.ready.extend(out);
                }
                Item::End { sum } => {
                    if sum != self.sum {
                        self.next = Next::Ordinary;
                        return Ok(());
                    }
                    self.sum = 0;
                }
            }
        }
        self.next = next;
        Ok(())
    }

    /// Read the file again with one thread, past what was already handed out.
    /// A damaged file reports its error here.
    fn give_up(&mut self) -> io::Result<()> {
        let mut input = self
            .input
            .take()
            .ok_or_else(|| io::Error::other("Bzip2 reading failed before"))?;
        self.ready.clear();
        self.data = Vec::new();
        self.marks.clear();
        input.seek(SeekFrom::Start(0))?;
        let mut ordinary = bzip2::read::MultiBzDecoder::new(input);
        let skipped = io::copy(&mut (&mut ordinary).take(self.delivered), &mut io::sink())?;
        if skipped != self.delivered {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.ordinary = Some(ordinary);
        Ok(())
    }
}

impl<R: Read + Seek> Read for Parallel<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if let Some(ordinary) = &mut self.ordinary {
                return ordinary.read(buf);
            }
            let n = match self.ready.front_mut() {
                Some(Out::Bytes(bytes)) => {
                    let n = buf.len().min(bytes.len() - self.used);
                    buf[..n].copy_from_slice(&bytes[self.used..self.used + n]);
                    self.used += n;
                    n
                }
                Some(Out::Long(block)) => {
                    let first = block.total_out() == 0;
                    match block.read(buf) {
                        Ok(n) if n > 0 => {
                            if first {
                                block.get_mut().set_limit(7);
                            }
                            n
                        }
                        // It wants more after a good checksum and the mark.
                        Err(e) if !first && e.kind() == io::ErrorKind::UnexpectedEof => {
                            self.largest = self.largest.max(block.total_out() as usize);
                            0
                        }
                        _ => {
                            self.give_up()?;
                            continue;
                        }
                    }
                }
                None => {
                    match self.next {
                        Next::More => self.fill()?,
                        Next::Done => return Ok(0),
                        Next::Ordinary => self.give_up()?,
                    }
                    continue;
                }
            };
            if n == 0 {
                self.ready.pop_front();
                self.used = 0;
                continue;
            }
            self.delivered += n as u64;
            return Ok(n);
        }
    }
}

#[cfg(test)]
mod tests;
