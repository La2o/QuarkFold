use super::*;
use crate::indexed::Frame;
#[cfg(feature = "hybrid-lab")]
#[path = "decoder_selection.rs"]
mod selection;
#[cfg(feature = "hybrid-lab")]
pub(crate) use selection::Selection;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver},
};

/// The payload and its output buffer move together to a worker and back.
/// No output becomes visible to the TAR reader until its CRC passes.
struct Block {
    #[cfg(feature = "hybrid-lab")]
    retain: bool,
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
            #[cfg(feature = "hybrid-lab")]
            retain: false,
            kind: RAW,
            len: 0,
            crc: 0,
            payload: vec![],
            bytes: vec![],
            zstd: zstd::bulk::Decompressor::new()?,
        })
    }

    fn load(&mut self, input: &mut impl Read, kind: u8, legacy: bool, lab: bool) -> io::Result<()> {
        let limit = if legacy { ZSTD } else { SHUFFLE };
        #[cfg(feature = "hybrid-lab")]
        let (kind, limit) = if lab {
            self.retain = kind & super::hybrid::RETAIN != 0;
            (kind & !super::hybrid::RETAIN, super::dense::SHUFFLED)
        } else {
            (kind, limit)
        };
        #[cfg(not(feature = "hybrid-lab"))]
        debug_assert!(!lab);
        if kind > limit {
            return Err(invalid());
        }
        self.kind = kind;
        self.len = u32::from_le_bytes(take(input)?) as usize;
        let packed = u32::from_le_bytes(take(input)?) as usize;
        self.crc = u32::from_le_bytes(take(input)?);
        let limit = if legacy { 256 << 10 } else { BLOCK };
        #[cfg(feature = "hybrid-lab")]
        let limit = if lab { LARGE } else { limit };
        if !(1..=limit).contains(&self.len) || !(1..=self.len).contains(&packed) {
            return Err(invalid());
        }
        // A slightly larger payload must not double every recycled allocation.
        if self.payload.capacity() < packed {
            self.payload = Vec::with_capacity(packed.next_multiple_of(64 << 10));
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
        // Reusing an almost-large-enough slot must not double its allocation.
        if matches!(self.kind, ZSTD | SHUFFLE | DELTA16) && self.bytes.capacity() < self.len {
            self.bytes = Vec::with_capacity(self.len.next_multiple_of(64 << 10));
        }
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
            #[cfg(feature = "hybrid-lab")]
            super::dense::LZMA..=super::dense::SHUFFLED => {
                super::dense::decode(self.kind, &self.payload, self.len, &mut self.bytes)?;
            }
            #[cfg(feature = "hybrid-lab")]
            super::hybrid::PATCH => {
                return Ok(self);
            }
            #[cfg(feature = "hybrid-lab")]
            super::hybrid::BRANCH => {
                self.bytes.resize(self.len, 0);
                if self
                    .zstd
                    .decompress_to_buffer(&self.payload, self.bytes.as_mut_slice())?
                    != self.len
                {
                    return Err(invalid());
                }
                super::branch::transform(&mut self.bytes, true);
            }
            #[cfg(feature = "hybrid-lab")]
            super::hybrid::FOUR => self.bytes = super::four::decode(&self.payload, self.len)?,
            #[cfg(feature = "hybrid-lab")]
            super::hybrid::PACKED_ROWS => {
                self.bytes = super::hybrid::decode_rows(&self.payload, self.len)?;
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
    block.load(input, kind, false, false)?;
    if !block.matches(frame) {
        return Err(invalid());
    }
    Ok(block.decode()?.bytes)
}

#[cfg(feature = "hybrid-lab")]
struct Limits {
    workers: usize,
    queue: usize,
    dense: usize,
}

#[cfg(feature = "hybrid-lab")]
impl Limits {
    fn ordinary(threads: usize) -> Self {
        let workers = threads.clamp(1, 8);
        Self {
            workers,
            queue: workers + 1,
            dense: workers + 1,
        }
    }

    fn new(threads: usize, memory_mib: usize, largest: usize) -> Self {
        // Reserve the rolling window, then charge each slot for both buffers.
        // Only active workers need a model, not completed, queued results.
        let budget = if memory_mib == 0 { 128 } else { memory_mib };
        let frame = largest.clamp(1, LARGE).next_multiple_of(64 << 10);
        let space = budget
            .saturating_mul(1 << 20)
            .saturating_sub(frame * super::hybrid::WINDOW);
        let slot = 2 * frame;
        let workers = threads.clamp(1, 8).min((space / slot).max(1));
        let queue = (workers + 1)
            .min((24 << 20) / frame)
            .min((space / slot).max(1));
        let model = super::dense::MODEL as usize;
        let active = workers.min((space / (model + slot)).max(1));
        let dense = if active < workers {
            active
        } else {
            (active * 2)
                .min(space.saturating_sub(model * active) / slot)
                .max(1)
        };
        Self {
            workers,
            queue,
            dense,
        }
    }
}

pub(crate) struct Decoder<R> {
    expected: Option<std::vec::IntoIter<Frame>>,
    input: R,
    legacy: bool,
    #[cfg(feature = "hybrid-lab")]
    history: VecDeque<Vec<u8>>,
    #[cfg(feature = "hybrid-lab")]
    limits: Limits,
    #[cfg(feature = "hybrid-lab")]
    deferred_tag: Option<u8>,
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
        Self::open(input, threads, None, 0)
    }

    pub(crate) fn open(
        mut input: R,
        threads: usize,
        frames: Option<Vec<Frame>>,
        _memory_mib: usize,
    ) -> io::Result<Self> {
        let magic = take::<8>(&mut input)?;
        let version = if frames.is_some() && &magic != V5 {
            6
        } else {
            magic[7]
        };
        let recognized = if frames.is_some() {
            crate::indexed::signature(&magic)
        } else {
            [MAGIC, V1, V3, V4].contains(&&magic)
        };
        if !recognized {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized QuarkFold signature or unsupported version",
            ));
        }
        #[cfg(feature = "hybrid-lab")]
        let limits = if version == 6 {
            let frames = frames.as_deref().unwrap_or_default();
            let largest = frames.iter().map(|f| f.raw).max().unwrap_or(1);
            Limits::new(
                threads.min(frames.len().max(1)),
                _memory_mib,
                largest as usize,
            )
        } else {
            Limits::ordinary(threads)
        };
        #[cfg(feature = "hybrid-lab")]
        let threads = limits.workers;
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
            #[cfg(feature = "hybrid-lab")]
            history: VecDeque::new(),
            #[cfg(feature = "hybrid-lab")]
            limits,
            #[cfg(feature = "hybrid-lab")]
            deferred_tag: None,
            version,
            pool,
            pending: VecDeque::new(),
            current: None,
            pos: 0,
            checksum: crc32fast::Hasher::new(),
            bytes: 0,
            footer: None,
        })
    }

    /// Write validated slices without bouncing through io::copy's small buffer.
    /// A frame can contain several entries or end in the middle of a file.
    #[cfg(feature = "hybrid-lab")]
    pub(crate) fn copy_entry(&mut self, mut n: u64, output: &mut impl io::Write) -> io::Result<()> {
        while n > 0 {
            if self
                .current
                .as_ref()
                .is_none_or(|b| self.pos == b.bytes.len())
            {
                self.next()?;
            }
            let block = self.current.as_ref().ok_or_else(invalid)?;
            let len = n.min((block.bytes.len() - self.pos) as u64) as usize;
            output.write_all(&block.bytes[self.pos..self.pos + len])?;
            self.pos += len;
            n -= len as u64;
        }
        Ok(())
    }

    fn next(&mut self) -> io::Result<()> {
        let mut reuse = self.current.take();
        #[cfg(feature = "hybrid-lab")]
        if self.version == 6
            && let Some(b) = reuse.as_mut()
        {
            // Only frames explicitly marked as possible dictionary sources
            // need to keep their bytes. Empty slots still count for distance.
            self.history.push_back(if b.retain {
                std::mem::take(&mut b.bytes)
            } else {
                Vec::new()
            });
            if self.history.len() > super::hybrid::WINDOW {
                let old = self.history.pop_front().unwrap();
                if old.capacity() > b.bytes.capacity() {
                    b.bytes = old;
                }
            }
        }
        #[cfg(not(feature = "hybrid-lab"))]
        let limit = self
            .pool
            .as_ref()
            .map_or(1, |p| p.current_num_threads() + 1);
        #[cfg(feature = "hybrid-lab")]
        let mut limit = self.limits.queue;
        while self.pending.len() < limit && self.footer.is_none() {
            #[cfg(not(feature = "hybrid-lab"))]
            let [kind] = take(&mut self.input)?;
            #[cfg(feature = "hybrid-lab")]
            let kind = match self.deferred_tag.take() {
                Some(tag) => tag,
                None => take::<1>(&mut self.input)?[0],
            };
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
            #[cfg(feature = "hybrid-lab")]
            if self.version == 6 && (kind & !super::hybrid::RETAIN) >= super::dense::LZMA {
                // A mixed stream can switch to model-heavy frames after
                // filling the cheap queue. Drain excess work before allocating.
                self.limits.queue = self.limits.dense;
                limit = self.limits.queue;
                if self.pending.len() >= limit {
                    self.deferred_tag = Some(kind);
                    break;
                }
            }
            let mut block = match reuse.take() {
                Some(b) => b,
                None => Block::new()?,
            };
            block.load(&mut self.input, kind, self.legacy, self.version == 6)?;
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
        #[cfg(feature = "hybrid-lab")]
        if let Some(block) = &mut self.current
            && block.kind == super::hybrid::PATCH
        {
            super::hybrid::restore(&block.payload, block.len, &self.history, &mut block.bytes)?;
            if crc32fast::hash(&block.bytes) != block.crc {
                return Err(invalid());
            }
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

#[cfg(all(test, feature = "hybrid-lab"))]
#[test]
fn queue_accounts_for_both_buffers_history_and_active_models() {
    for threads in [1, 2, 5, 8, 16] {
        for budget in [64, 80, 96, 128, 192, 256, 512] {
            for size in [1, 65537, BLOCK, 3 << 20, LARGE] {
                let plan = Limits::new(threads, budget, size);
                let frame = size.next_multiple_of(64 << 10);
                assert!((1..=threads.min(8)).contains(&plan.workers));
                assert!(plan.queue > 0 && plan.dense > 0);
                let reserved = frame * super::hybrid::WINDOW;
                let models = plan.dense.min(plan.workers) * super::dense::MODEL as usize;
                assert!(reserved + 2 * frame * plan.queue <= budget << 20);
                assert!(reserved + 2 * frame * plan.dense + models <= budget << 20);
            }
        }
    }
}

#[cfg(all(test, feature = "hybrid-lab"))]
#[test]
fn a_deferred_model_tag_survives_draining_raw_frames() -> io::Result<()> {
    let raw = b"A long repeated phrase for a model. ".repeat(512);
    let mut wire = crate::indexed::LAB.to_vec();
    let mut index = Vec::new();
    let mut packed = vec![];
    let model = super::dense::encode(&raw, &mut packed)?;
    assert!(model >= super::dense::LZMA);
    for i in 0..8 {
        let (tag, data) = if i == 5 {
            (model, &packed)
        } else {
            (RAW, &raw)
        };
        let frame = Frame {
            raw: raw.len() as u32,
            packed: data.len() as u32,
            crc: crc32fast::hash(&raw),
        };
        wire.push(tag);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(data);
        index.push(frame);
    }
    let original = raw.repeat(8);
    wire.push(END);
    wire.extend((original.len() as u64).to_le_bytes());
    wire.extend(crc32fast::hash(&original).to_le_bytes());
    let mut reader = Decoder::open(wire.as_slice(), 8, Some(index), 64)?;
    let mut restored = vec![0; raw.len()];
    reader.read_exact(&mut restored)?;
    assert_eq!(reader.deferred_tag, Some(model));
    reader.read_to_end(&mut restored)?;
    assert_eq!(restored, original);
    Ok(())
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
