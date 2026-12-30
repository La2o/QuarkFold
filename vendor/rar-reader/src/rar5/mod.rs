// The format rules are those of libarchive's archive_read_support_format_rar5.c (libarchive
// 3.8.11), as ported in ported.rs, from where the filters come. The rest was written anew.
//
// Copyright (c) 2018 Grzegorz Antoniak (http://antoniak.org)
// Copyright (c) 2026 Josh Lambert
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions
// are met:
// 1. Redistributions of source code must retain the above copyright
//    notice, this list of conditions and the following disclaimer.
// 2. Redistributions in binary form must reproduce the above copyright
//    notice, this list of conditions and the following disclaimer in the
//    documentation and/or other materials provided with the distribution.
//
// THIS SOFTWARE IS PROVIDED BY THE AUTHOR(S) ``AS IS'' AND ANY EXPRESS OR
// IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
// OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
// IN NO EVENT SHALL THE AUTHOR(S) BE LIABLE FOR ANY DIRECT, INDIRECT,
// INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
// NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
// THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

//! The RAR 5 decoder: LZSS over a window of up to 2 GiB, Huffman tables per block, and the
//! delta, x86 and ARM filters.

pub(crate) mod fast;
pub(crate) mod header;
#[cfg(any(test, feature = "compare"))]
#[allow(dead_code)]
pub(crate) mod ported;

use std::collections::VecDeque;
use std::io::Read;

use crate::archive::Sink;
use crate::{Error, LimitKind, Limits, Result, Unsupported};
use fast::{RawFilter, Repeats, Ring, Stop, Tables, Tokens, IN_PAD, OUT_PAD};

pub(crate) const HUFF_BC: usize = 20;
pub(crate) const HUFF_NC: usize = 306;
pub(crate) const HUFF_DC: usize = 64;
pub(crate) const HUFF_LDC: usize = 16;
pub(crate) const HUFF_RC: usize = 44;
pub(crate) const HUFF_TABLE_SIZE: usize = HUFF_NC + HUFF_DC + HUFF_RC + HUFF_LDC;

/// Most filters waiting at once (libarchive's circular deque holds 8192).
const MAX_FILTERS: usize = 8192;
/// The largest filter block.
const MAX_FILTER_BLOCK: u32 = 0x40_0000;
/// The largest window that is allocated.
const MAX_WINDOW: u64 = 2 << 30;
/// Output is checked and written in pieces of this size, while it is still in the L2 cache.
const PIECE: usize = 128 << 10;

/// What a block header says.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Header {
    /// Bytes of the header itself.
    pub skip: usize,
    /// Bytes of data after it.
    pub size: usize,
    /// Bits used by symbols.
    pub end: usize,
    pub tables: bool,
    pub last: bool,
}

/// Parses the block header at the start of `d`. `None` when `d` is too short for one.
pub(crate) fn header(d: &[u8]) -> Result<Option<Header>> {
    let Some(&flags) = d.first() else {
        return Ok(None);
    };
    let n = usize::from(flags >> 3 & 7) + 1;
    if n > 3 {
        return Err(Error::Corrupt("unsupported block header size"));
    }
    let Some(d) = d.get(1..2 + n) else {
        return Ok(None);
    };
    if d.iter().fold(0x5a ^ flags, |a, b| a ^ b) != 0 {
        return Err(Error::Corrupt("block checksum error"));
    }
    let size = d[1..].iter().rev().fold(0, |a, &b| a << 8 | usize::from(b));
    Ok(Some(Header {
        skip: 2 + n,
        size,
        end: (size * 8 + usize::from(flags & 7) + 1).saturating_sub(8),
        tables: flags & 0x80 != 0,
        last: flags & 0x40 != 0,
    }))
}

/// How much of some [`Tokens`] was performed.
#[derive(Default)]
pub(crate) struct Done {
    seq: usize,
    lit: usize,
    filter: usize,
}

struct Filter {
    kind: u8,
    channels: usize,
    start: u64,
    length: usize,
}

/// The decoder: its window, tables and distance cache last across the files of a solid stream.
pub(crate) struct Decoder {
    buf: Vec<u8>,
    /// Positions of the window used in turn. Some more than the dictionary, see `fast`.
    size: usize,
    /// The stream fits into the window and never comes back to its start.
    short: bool,
    dictionary: u64,
    at: usize,
    wrapped: bool,
    tables: Box<Tables>,
    rep: Repeats,
    block: Vec<u8>,
    // The file being decoded: its size, bytes made, bytes handed out.
    total: u64,
    made: u64,
    out: u64,
    filters: VecDeque<Filter>,
    filter_end: u64,
    scratch: [Vec<u8>; 2],
}

impl Decoder {
    /// A decoder for a window of `window` bytes (a power of two from 128 KiB) and a stream that
    /// makes `stream` bytes in all.
    pub(crate) fn new(window: u64, stream: u64, limits: &Limits) -> Result<Self> {
        let mut d = Self {
            buf: Vec::new(),
            size: 0,
            short: false,
            dictionary: 0,
            at: 0,
            wrapped: false,
            tables: Tables::new(),
            rep: Repeats {
                dist: [0; 4],
                len: 0,
            },
            block: Vec::new(),
            total: 0,
            made: 0,
            out: 0,
            filters: VecDeque::new(),
            filter_end: 0,
            scratch: [Vec::new(), Vec::new()],
        };
        d.restart(window, stream, limits)?;
        Ok(d)
    }

    /// Forgets the stream decoded before, but keeps its memory.
    pub(crate) fn restart(&mut self, window: u64, stream: u64, limits: &Limits) -> Result<()> {
        // Small archives can state a big dictionary, too. Only what is used counts.
        if window > MAX_WINDOW && stream > MAX_WINDOW {
            return Err(Error::Unsupported(Unsupported::Dictionary));
        }
        if window < 0x2_0000 || !window.is_power_of_two() {
            return Err(Error::Corrupt(
                "invalid window size declaration in this file",
            ));
        }
        // Wide copies write over the oldest bytes, so the dictionary is not all of the window.
        let full = window + 2 * OUT_PAD as u64;
        let short = stream < full;
        let size = if short { stream + 64 } else { full } as usize;
        if size as u64 + u64::from(MAX_FILTER_BLOCK) > limits.max_memory {
            return Err(Error::Limit(LimitKind::Memory));
        }
        if self.buf.len() < size + OUT_PAD {
            // Zeroed memory from the system: pages are touched only as the window fills.
            self.buf = Vec::new();
            self.buf = vec![0; size + OUT_PAD];
        }
        self.tables.forget();
        self.size = size;
        self.short = short;
        self.dictionary = window;
        self.at = 0;
        self.wrapped = false;
        self.rep = Repeats {
            dist: [0; 4],
            len: 0,
        };
        Ok(())
    }

    /// Begins a file of `total` bytes in the current stream.
    pub(crate) fn begin(&mut self, total: u64, window: u64) -> Result<()> {
        if window > self.dictionary {
            return Err(Error::Corrupt(
                "window size for this solid file doesn't match the previous one",
            ));
        }
        self.filters.clear();
        (self.total, self.made, self.out, self.filter_end) = (total, 0, 0, 0);
        Ok(())
    }

    /// Decodes one file of `total` bytes. `solid` continues the stream of the file this decoder
    /// decoded before; otherwise the decoder must be new or restarted.
    pub(crate) fn decode_file(
        &mut self,
        input: &mut crate::source::Packed<'_, impl Read + std::io::Seek>,
        total: u64,
        window: u64,
        solid: bool,
        sink: &mut Sink<'_>,
    ) -> Result<()> {
        debug_assert!(solid || self.at == 0);
        self.begin(total, window)?;
        let mut block = std::mem::take(&mut self.block);
        let r = loop {
            if input.remaining() == 0 {
                break Ok(());
            }
            match self.next_block(input, &mut block, sink) {
                Ok(false) => {}
                Ok(true) => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        self.block = block;
        r?;
        self.finish(sink)
    }

    fn next_block(
        &mut self,
        input: &mut crate::source::Packed<'_, impl Read + std::io::Seek>,
        block: &mut Vec<u8>,
        sink: &mut Sink<'_>,
    ) -> Result<bool> {
        let mut h = [0u8; 5];
        if input.remaining() < 3 {
            return Err(Error::Truncated);
        }
        input.read_exact(&mut h[..3])?;
        let n = (2 + usize::from(h[0] >> 3 & 3) + 1).min(5);
        if input.remaining() < (n - 3) as u64 {
            return Err(Error::Truncated);
        }
        input.read_exact(&mut h[3..n])?;
        let head = header(&h[..n])?.ok_or(Error::Truncated)?;
        if head.size as u64 > input.remaining() {
            return Err(Error::Truncated);
        }
        if block.len() < head.size + IN_PAD {
            block.resize(head.size + IN_PAD, 0);
        }
        input.read_exact(&mut block[..head.size])?;
        self.block(&head, &block[..head.size + IN_PAD], sink)?;
        Ok(head.last)
    }

    /// Decodes one block. `data` has [`IN_PAD`] bytes more than the block.
    pub(crate) fn block(&mut self, h: &Header, data: &[u8], sink: &mut Sink<'_>) -> Result<()> {
        let mut bit = 0;
        if h.tables {
            bit = self.tables.read(data, h.size).map_err(Error::Corrupt)?;
        } else if !self.tables.ready() {
            return Err(Error::Corrupt("no huffman tables before the first block"));
        }
        loop {
            let mut ring = Self::ring(
                &mut self.buf,
                (self.size, self.dictionary as usize, self.at, self.wrapped),
                (!self.short).then_some(self.made - self.out),
            )?;
            let from = ring.at;
            let stop = fast::run(
                &self.tables,
                data,
                &mut bit,
                h.end,
                &mut self.rep,
                &mut ring,
            )
            .map_err(Error::Corrupt)?;
            let filter = ring.filter;
            self.made += (ring.at - from) as u64;
            ring.wrap();
            (self.at, self.wrapped) = (ring.at, ring.wrapped);
            self.after(filter, sink)?;
            if stop == Stop::End {
                return Ok(());
            }
        }
    }

    /// Performs what was decoded ahead, up to entry `end` of `t` and before filter `filters`.
    pub(crate) fn replay(
        &mut self,
        t: &Tokens,
        done: &mut Done,
        (end, filters): (usize, usize),
        sink: &mut Sink<'_>,
    ) -> Result<()> {
        loop {
            let filter = t.filters[..filters].get(done.filter);
            let to = filter.map_or(end, |f| f.0);
            let mut ring = Self::ring(
                &mut self.buf,
                (self.size, self.dictionary as usize, self.at, self.wrapped),
                (!self.short).then_some(self.made - self.out),
            )?;
            let from = ring.at;
            let ok = fast::replay(t, to, &mut done.seq, &mut done.lit, &self.rep, &mut ring);
            self.made += (ring.at - from) as u64;
            ring.wrap();
            (self.at, self.wrapped) = (ring.at, ring.wrapped);
            if !ok {
                return Err(Error::Corrupt("distance larger than the data before it"));
            }
            let filter = filter.filter(|_| done.seq == to).map(|f| f.1);
            done.filter += usize::from(filter.is_some());
            self.after(filter, sink)?;
            if filter.is_none() && done.seq == end {
                return Ok(());
            }
        }
    }

    /// Takes over the repeat cache `end` after all of the decoded blocks were performed.
    pub(crate) fn settle(&mut self, end: &Repeats) {
        let base = self.rep;
        self.rep = Repeats {
            dist: end.dist.map(|d| match d.checked_sub(fast::UNKNOWN) {
                Some(i) => base.dist[i as usize & 3],
                None => d,
            }),
            len: if end.len == fast::UNKNOWN_LEN {
                base.len
            } else {
                end.len
            },
        };
    }

    /// Takes the tables from a block that another thread decoded.
    pub(crate) fn tables(&mut self, block: &[u8], size: usize) -> Result<()> {
        self.tables.read(block, size).map_err(Error::Corrupt)?;
        Ok(())
    }

    /// Decodes a whole file whose packed data is in memory, with [`IN_PAD`] more bytes.
    pub(crate) fn decode_slice(
        &mut self,
        data: &[u8],
        total: u64,
        window: u64,
        sink: &mut Sink<'_>,
    ) -> Result<()> {
        self.begin(total, window)?;
        let end = data.len() - IN_PAD;
        let mut at = 0;
        while at < end {
            let h = header(&data[at..end])?.ok_or(Error::Truncated)?;
            at += h.skip;
            if h.size > end - at {
                return Err(Error::Truncated);
            }
            self.block(&h, &data[at..at + h.size + IN_PAD], sink)?;
            at += h.size;
            if h.last {
                break;
            }
        }
        self.finish(sink)
    }

    /// The window as output for the next piece. `waiting` bytes are not written out yet. It is
    /// `None` for a short stream, which cannot reach them again.
    fn ring(
        buf: &mut [u8],
        (size, dictionary, at, wrapped): (usize, usize, usize, bool),
        waiting: Option<u64>,
    ) -> Result<Ring<'_>> {
        // Never write over bytes that wait for a filter.
        let room = match waiting {
            Some(n) => (size as u64).saturating_sub(n + OUT_PAD as u64),
            None => (size - at) as u64,
        };
        if room == 0 {
            return Err(Error::Corrupt("unpacked data larger than the window"));
        }
        let stop = size.min(at + PIECE.min(room as usize));
        let ring = Ring {
            buf,
            size,
            dictionary,
            at,
            stop,
            wrapped,
            filter: None,
        };
        ring.check();
        Ok(ring)
    }

    fn after(&mut self, filter: Option<RawFilter>, sink: &mut Sink<'_>) -> Result<()> {
        if self.made > self.total {
            return Err(Error::Corrupt("uncompressed data exceeds declared size"));
        }
        if let Some(f) = filter {
            if self.filters.len() >= MAX_FILTERS {
                self.flush(sink)?;
            }
            self.add_filter(f)?;
        }
        if self.made - self.out >= PIECE as u64 {
            self.flush(sink)?;
        }
        Ok(())
    }

    fn add_filter(&mut self, f: RawFilter) -> Result<()> {
        let start = u64::from(f.start) + self.made;
        let length = u64::from(f.length);
        if !(4..=MAX_FILTER_BLOCK).contains(&f.length)
            || start < self.filter_end
            || length > self.dictionary >> 1
        {
            return Err(Error::Corrupt("invalid filter encountered"));
        }
        if f.kind > 3 {
            return Err(Error::Unsupported(Unsupported::Filter(f.kind)));
        }
        if self.filters.len() >= MAX_FILTERS {
            return Err(Error::Corrupt("too many filters"));
        }
        self.filter_end = start + length;
        self.filters.push_back(Filter {
            kind: f.kind,
            channels: usize::from(f.channels),
            start,
            length: f.length as usize,
        });
        Ok(())
    }

    /// Checks that the file is complete and writes the rest of it.
    pub(crate) fn finish(&mut self, sink: &mut Sink<'_>) -> Result<()> {
        self.flush(sink)?;
        if self.out != self.made {
            return Err(Error::Corrupt("a filter goes past the end of the data"));
        }
        Ok(())
    }

    /// Writes out all that waits for no filter.
    fn flush(&mut self, sink: &mut Sink<'_>) -> Result<()> {
        while self.out < self.made {
            let Some(f) = self.filters.front() else {
                return self.emit(self.made, sink);
            };
            if f.start > self.out {
                self.emit(f.start.min(self.made), sink)?;
                continue;
            }
            if f.start + f.length as u64 > self.made {
                break;
            }
            let (a, b) = self.range(self.out, f.length);
            let [data, other] = &mut self.scratch;
            data.clear();
            data.extend_from_slice(&self.buf[a.clone()]);
            data.extend_from_slice(&self.buf[b.clone()]);
            let done = match f.kind {
                0 => {
                    delta(data, f.channels, other);
                    &*other
                }
                1 | 2 => {
                    x86(data, self.out, f.kind == 2);
                    &*data
                }
                _ => {
                    arm(data, self.out);
                    &*data
                }
            };
            sink.put(done)?;
            self.out += f.length as u64;
            self.filters.pop_front();
        }
        Ok(())
    }

    /// Where `len` bytes from file position `from` on are in the window.
    fn range(&self, from: u64, len: usize) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let back = (self.made - from) as usize;
        if back <= self.at {
            let a = self.at - back;
            return (a..a + len, 0..0);
        }
        let a = self.at + self.size - back;
        let first = len.min(self.size - a);
        (a..a + first, 0..len - first)
    }

    fn emit(&mut self, to: u64, sink: &mut Sink<'_>) -> Result<()> {
        let (a, b) = self.range(self.out, (to - self.out) as usize);
        sink.put(&self.buf[a])?;
        sink.put(&self.buf[b])?;
        self.out = to;
        Ok(())
    }
}

/// Undoes the split into channels and the differences in each.
fn delta(data: &[u8], channels: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(data.len(), 0);
    let mut rest = data;
    for c in 0..channels {
        let n = (data.len() + channels - 1 - c) / channels;
        let (part, more) = rest.split_at(n.min(rest.len()));
        rest = more;
        let mut last = 0u8;
        for (o, &d) in out[c.min(data.len())..]
            .iter_mut()
            .step_by(channels)
            .zip(part)
        {
            last = last.wrapping_sub(d);
            *o = last;
        }
    }
}

/// Turns absolute addresses after 0xE8 (and 0xE9 with `jumps`) back into relative ones.
fn x86(data: &mut [u8], position: u64, jumps: bool) {
    const FILE: u32 = 0x100_0000;
    let end = data.len().saturating_sub(4);
    let second = if jumps { 0xe9 } else { 0xe8 };
    let mut i = 0;
    while i < end {
        let Some(n) = find(&data[i..end], second) else {
            break;
        };
        i += n + 1;
        let offset = ((i as u64 + position) % u64::from(FILE)) as u32;
        let slot: &mut [u8; 4] = (&mut data[i..i + 4]).try_into().expect("four bytes");
        let address = u32::from_le_bytes(*slot);
        if address >> 31 != 0 {
            if address.wrapping_add(offset) >> 31 == 0 {
                *slot = address.wrapping_add(FILE).to_le_bytes();
            }
        } else if address < FILE {
            *slot = address.wrapping_sub(offset).to_le_bytes();
        }
        i += 4;
    }
}

/// The first 0xE8 or `second` in `d`.
fn find(d: &[u8], second: u8) -> Option<usize> {
    #[cfg(not(target_arch = "x86_64"))]
    let i = 0;
    #[cfg(target_arch = "x86_64")]
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        while i + 16 <= d.len() {
            // SAFETY: SSE2 is part of x86-64, and 16 bytes from `i` on are inside `d`.
            let hits = unsafe {
                let v = _mm_loadu_si128(d.as_ptr().add(i).cast());
                let a = _mm_cmpeq_epi8(v, _mm_set1_epi8(0xe8u8 as i8));
                let b = _mm_cmpeq_epi8(v, _mm_set1_epi8(second as i8));
                _mm_movemask_epi8(_mm_or_si128(a, b))
            };
            if hits != 0 {
                return Some(i + hits.trailing_zeros() as usize);
            }
            i += 16;
        }
    }
    let rest = d[i..].iter().position(|&b| b == 0xe8 || b == second);
    rest.map(|n| i + n)
}

fn arm(data: &mut [u8], position: u64) {
    for (i, w) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if w[3] == 0xeb {
            let n = u32::from_le_bytes([w[0], w[1], w[2], 0]);
            let n = n.wrapping_sub((i as u64 + position / 4) as u32);
            w[..3].copy_from_slice(&n.to_le_bytes()[..3]);
        }
    }
}
