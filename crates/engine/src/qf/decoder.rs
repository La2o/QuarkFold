use super::*;
use crate::indexed::Frame;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver},
};

/// The payload and its output buffer move together to a worker and back.
/// No output becomes visible to the TAR reader until its CRC passes.
struct Block {
    kind: u8,
    len: usize,
    crc: u32,
    payload: Vec<u8>,
    bytes: Vec<u8>,
    zstd: zstd::bulk::Decompressor<'static>,
}

impl Block {
    fn new() -> io::Result<Self> {
        Ok(Self {
            kind: RAW,
            len: 0,
            crc: 0,
            payload: vec![],
            bytes: vec![],
            zstd: zstd::bulk::Decompressor::new()?,
        })
    }

    fn load(&mut self, input: &mut impl Read, kind: u8, legacy: bool) -> io::Result<()> {
        if kind > if legacy { ZSTD } else { SHUFFLE } {
            return Err(invalid());
        }
        self.kind = kind;
        self.len = u32::from_le_bytes(take(input)?) as usize;
        let packed = u32::from_le_bytes(take(input)?) as usize;
        self.crc = u32::from_le_bytes(take(input)?);
        let limit = if legacy { 256 << 10 } else { BLOCK };
        if !(1..=limit).contains(&self.len) || !(1..=self.len).contains(&packed) {
            return Err(invalid());
        }
        self.payload.resize(packed, 0);
        input.read_exact(&mut self.payload)
    }

    fn matches(&self, frame: &Frame) -> bool {
        self.len == frame.raw as usize
            && self.payload.len() == frame.packed as usize
            && self.crc == frame.crc
    }

    fn decode(mut self) -> io::Result<Self> {
        match self.kind {
            RAW => std::mem::swap(&mut self.bytes, &mut self.payload),
            ROWS => self.bytes = rows::decode(&self.payload, self.len)?,
            ZSTD | DELTA16 | SHUFFLE => {
                let (stride, data) = if self.kind == SHUFFLE {
                    let stride = usize::from(self.payload[0]);
                    if !(2..=64).contains(&stride) || stride > self.len {
                        return Err(invalid());
                    }
                    (stride, &self.payload[1..])
                } else {
                    (0, self.payload.as_slice())
                };
                self.bytes.resize(self.len, 0);
                if self
                    .zstd
                    .decompress_to_buffer(data, self.bytes.as_mut_slice())?
                    != self.len
                {
                    return Err(invalid());
                }
                if self.kind == DELTA16 {
                    self.bytes = delta::inverse(&self.bytes);
                } else if self.kind == SHUFFLE {
                    self.bytes = shuffle::inverse(&self.bytes, stride);
                }
            }
            _ => return Err(invalid()),
        }
        if self.bytes.len() != self.len || crc32fast::hash(&self.bytes) != self.crc {
            return Err(invalid());
        }
        Ok(self)
    }
}

pub(crate) fn decode_frame(input: &mut impl Read, frame: &Frame) -> io::Result<Vec<u8>> {
    let [kind] = take(input)?;
    let mut block = Block::new()?;
    block.load(input, kind, false)?;
    if !block.matches(frame) {
        return Err(invalid());
    }
    Ok(block.decode()?.bytes)
}

pub(crate) struct Decoder<R> {
    expected: Option<std::vec::IntoIter<Frame>>,
    input: R,
    legacy: bool,
    version: u8,
    pool: Option<rayon::ThreadPool>,
    pending: VecDeque<Receiver<io::Result<Block>>>,
    current: Option<Block>,
    pos: usize,
    checksum: crc32fast::Hasher,
    bytes: u64,
    footer: Option<(u64, u32)>,
}

impl<R: Read> Decoder<R> {
    pub(crate) fn version(&self) -> u8 {
        self.version
    }
    #[cfg(test)]
    pub(crate) fn new(input: R) -> io::Result<Self> {
        Self::with_threads(input, 1)
    }

    pub(crate) fn with_threads(input: R, threads: usize) -> io::Result<Self> {
        Self::open(input, threads, None)
    }

    pub(crate) fn open(
        mut input: R,
        threads: usize,
        frames: Option<Vec<Frame>>,
    ) -> io::Result<Self> {
        let magic = take::<8>(&mut input)?;
        let recognized = if frames.is_some() {
            &magic == V5
        } else {
            [MAGIC, V1, V3, V4].contains(&&magic)
        };
        if !recognized {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized QuarkFold signature or unsupported version",
            ));
        }
        let pool = if threads > 1 {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads.min(8))
                    .build()
                    .map_err(io::Error::other)?,
            )
        } else {
            None
        };
        Ok(Self {
            input,
            expected: frames.map(Vec::into_iter),
            legacy: &magic == V1,
            version: magic[7],
            pool,
            pending: VecDeque::new(),
            current: None,
            pos: 0,
            checksum: crc32fast::Hasher::new(),
            bytes: 0,
            footer: None,
        })
    }

    fn next(&mut self) -> io::Result<()> {
        let mut reuse = self.current.take();
        let limit = self
            .pool
            .as_ref()
            .map_or(1, |p| p.current_num_threads() + 1);
        while self.pending.len() < limit && self.footer.is_none() {
            let [kind] = take(&mut self.input)?;
            if kind == END {
                if self
                    .expected
                    .as_ref()
                    .is_some_and(|frames| frames.len() != 0)
                {
                    return Err(invalid());
                }
                let size = u64::from_le_bytes(take(&mut self.input)?);
                let crc = u32::from_le_bytes(take(&mut self.input)?);
                if self.input.read(&mut [0])? != 0 {
                    return Err(invalid());
                }
                self.footer = Some((size, crc));
                break;
            }
            let mut block = match reuse.take() {
                Some(b) => b,
                None => Block::new()?,
            };
            block.load(&mut self.input, kind, self.legacy)?;
            if let Some(expected) = &mut self.expected
                && !block.matches(&expected.next().ok_or_else(invalid)?)
            {
                return Err(invalid());
            }
            if let Some(pool) = &self.pool {
                let (tx, rx) = mpsc::sync_channel(1);
                pool.spawn_fifo(move || {
                    let _ = tx.send(block.decode());
                });
                self.pending.push_back(rx);
            } else {
                self.current = Some(block.decode()?);
                break;
            }
        }
        if let Some(rx) = self.pending.pop_front() {
            self.current = Some(
                rx.recv()
                    .map_err(|_| io::Error::other("QF worker stopped"))??,
            );
        }
        if let Some(block) = &self.current {
            self.bytes = self
                .bytes
                .checked_add(block.len as u64)
                .ok_or_else(invalid)?;
            self.checksum
                .combine(&crc32fast::Hasher::new_with_initial_len(
                    block.crc,
                    block.len as u64,
                ));
            self.pos = 0;
        } else if self.footer != Some((self.bytes, self.checksum.clone().finalize())) {
            return Err(invalid());
        }
        Ok(())
    }
}

impl<R: Read> Read for Decoder<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self
            .current
            .as_ref()
            .is_none_or(|b| self.pos == b.bytes.len())
        {
            self.next()?;
        }
        let Some(block) = &self.current else {
            return Ok(0);
        };
        let n = (block.bytes.len() - self.pos).min(out.len());
        out[..n].copy_from_slice(&block.bytes[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
