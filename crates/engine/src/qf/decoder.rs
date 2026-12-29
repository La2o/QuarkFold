use super::*;
use crate::indexed::Frame;
#[path = "decoder_selection.rs"]
mod selection;
pub(crate) use selection::{Selection, describe};
use std::{
    collections::VecDeque,
    sync::Arc,
    sync::mpsc::{self, Receiver, Sender},
};

/// The payload and its output buffer move together to a worker and back.
/// No output becomes visible to the TAR reader until its CRC passes.
struct Block {
    retain: bool,
    kind: u8,
    len: usize,
    packed: usize,
    literal_tail: Option<usize>,
    crc: u32,
    payload: Vec<u8>,
    bytes: Vec<u8>,
    zstd: zstd::bulk::Decompressor<'static>,
}

impl Block {
    fn new() -> io::Result<Self> {
        Ok(Self {
            retain: false,
            kind: RAW,
            len: 0,
            packed: 0,
            literal_tail: None,
            crc: 0,
            payload: vec![],
            bytes: vec![],
            zstd: zstd::bulk::Decompressor::new()?,
        })
    }

    fn load(&mut self, input: &mut impl Read, kind: u8, legacy: bool, v6: bool) -> io::Result<()> {
        self.load_for_slot(input, kind, legacy, v6, None)
    }

    fn load_for_slot(
        &mut self,
        input: &mut impl Read,
        kind: u8,
        legacy: bool,
        v6: bool,
        plan: Option<(&[Frame], usize)>,
    ) -> io::Result<()> {
        self.load_body(input, kind, legacy, v6, plan)?;
        self.read_literal_tail(input)
    }

    // Leave a near-raw patch's literals on the input until the ordered
    // reader has found an available output buffer from its copy table.
    fn load_body(
        &mut self,
        input: &mut impl Read,
        kind: u8,
        legacy: bool,
        v6: bool,
        plan: Option<(&[Frame], usize)>,
    ) -> io::Result<()> {
        // The same slot returns on every serial frame. A second full
        // shuffle can use the same pair of buffers as a worker slot.
        let serial_shuffle = self.kind == SHUFFLE
            && self.len == LARGE
            && !self.retain
            && plan.is_some_and(|(_, stride)| stride == 1);
        let limit = if legacy { ZSTD } else { SHUFFLE };
        let (kind, limit) = if v6 {
            self.retain = kind & super::hybrid::RETAIN != 0;
            (kind & !super::hybrid::RETAIN, super::dense::SHUFFLED)
        } else {
            (kind, limit)
        };
        if kind > limit {
            return Err(invalid());
        }
        self.kind = kind;
        let header = take::<12>(input)?;
        let (fields, _) = header.as_chunks::<4>();
        self.len = u32::from_le_bytes(fields[0]) as usize;
        let packed = u32::from_le_bytes(fields[1]) as usize;
        self.crc = u32::from_le_bytes(fields[2]);
        let limit = if legacy { 256 << 10 } else { BLOCK };
        let limit = if v6 { LARGE } else { limit };
        if !(1..=limit).contains(&self.len) || !(1..=self.len).contains(&packed) {
            return Err(invalid());
        }
        // A raw block is already its own output. Refill the larger vector
        // directly instead of keeping a second full-size allocation per slot.
        self.literal_tail = None;
        if kind == RAW {
            if packed != self.len {
                return Err(invalid());
            }
            if self.bytes.capacity() > self.payload.capacity() {
                std::mem::swap(&mut self.bytes, &mut self.payload);
            }
            self.bytes = Vec::new();
        } else if matches!(kind, ZSTD | super::hybrid::BRANCH | super::hybrid::PATCH)
            && self.len == LARGE
            && packed <= LARGE / 4
        {
            // A retained frame can leave only its input allocation behind.
            // Put a full-size allocation to work as output instead of using
            // it for a small payload and allocating a second 4 MiB buffer.
            // Shuffle and delta still need the input allocation for scratch.
            if self.payload.capacity() >= LARGE && self.bytes.capacity() < LARGE {
                std::mem::swap(&mut self.payload, &mut self.bytes);
            }
            if kind == super::hybrid::PATCH && self.payload.capacity() >= LARGE * 3 / 4 {
                self.payload = Vec::new();
            }
        }
        // Read raw literals straight into the output tail for queued and
        // selected patches. Serial restores can recycle expired history
        // after parsing the references. Prefilling there pins an extra
        // full-frame allocation across a run of retained frames.
        if kind == super::hybrid::PATCH
            && packed >= LARGE * 3 / 4
            && plan.is_none_or(|(_, stride)| stride > 1)
        {
            let count = take::<2>(input)?;
            let header = super::hybrid::patch_header_size(count)?;
            if header > packed {
                return Err(invalid());
            }
            if self.payload.capacity() > self.bytes.capacity() {
                std::mem::swap(&mut self.payload, &mut self.bytes);
            }
            // Decide whether to release the input only after reading the
            // literal tag. Compressed patches still need the full buffer.
            if self.payload.len() < header {
                self.payload.resize(header, 0);
            }
            self.payload[..2].copy_from_slice(&count);
            input.read_exact(&mut self.payload[2..header])?;
            self.packed = packed;
            if self.payload[header - 1] == 0 {
                self.payload.truncate(header);
                if self.payload.capacity() >= LARGE * 3 / 4 {
                    self.payload = self.payload.to_vec();
                }
                self.literal_tail = Some(packed - header);
            } else {
                if self.payload.capacity() < packed {
                    let mut fresh = vec![0; packed];
                    fresh[..header].copy_from_slice(&self.payload[..header]);
                    self.payload = fresh;
                } else if self.payload.len() < packed {
                    self.payload.resize(packed, 0);
                }
                input.read_exact(&mut self.payload[header..packed])?;
            }
            return Ok(());
        }
        let sliced = matches!(
            kind,
            ZSTD | DELTA16 | SHUFFLE | super::hybrid::BRANCH | super::hybrid::PATCH
        );
        // For full-size shuffled records the two buffers
        // trade places on each decode. Reserve both on the reader thread
        // so workers need not replace the short payload with a fresh 4 MiB
        // destination on every pass. Keep isolated serial frames lean,
        // and release the spare after a run before reading short payloads.
        if kind == SHUFFLE
            && self.len == LARGE
            && !self.retain
            && self.payload.capacity() < LARGE
            && (serial_shuffle || plan.is_some_and(|(_, stride)| stride > 1))
        {
            self.payload = vec![0; LARGE];
        } else if serial_shuffle
            && kind != SHUFFLE
            && kind != RAW
            && self.payload.capacity() >= LARGE
            && self.bytes.capacity() >= LARGE
            && packed <= LARGE / 2
        {
            self.payload = Vec::new();
        }
        // A slightly larger payload must not double every recycled allocation.
        if self.payload.capacity() < packed {
            // Slots normally return after one queue rotation. Nearby indexed
            // sizes can avoid repeated allocations for a run of similar frames.
            // Patches may change the rotation, so use this only as a capacity
            // hint. Never exceed the current frame's rounded buffer budget.
            let reserve = if packed >= 256 << 10
                && sliced
                && let Some((frames, stride)) = plan
            {
                let limit = self.len.min(packed * 2);
                frames
                    .iter()
                    .step_by(stride)
                    .skip(1)
                    .take(8)
                    .map(|f| f.packed as usize)
                    .filter(|&n| n <= limit)
                    .fold(packed, usize::max)
            } else {
                packed
            };
            // Request zeroed storage directly on fresh allocations. In
            // particular, retained raw blocks need not dirty every new
            // page just before the archive read fills it.
            self.payload = vec![0; reserve.next_multiple_of(64 << 10)];
            // When the index predicts a larger input for this slot, the
            // reserved tail is already initialized. Keep it available so
            // the next read need not zero it again before overwriting it.
            // Only sliced codecs use lookahead; packed bounds every read.
            if reserve == packed {
                self.payload.truncate(packed);
            }
        }
        // Keep the initialized tail of recycled Zstd and patch inputs. Shrinking the
        // vector would zero that tail on the next grow just before read_exact
        // overwrites it. Other codecs still use the full vector as input.
        if !sliced || self.payload.len() < packed {
            self.payload.resize(packed, 0);
        }
        self.packed = packed;
        input.read_exact(&mut self.payload[..packed])
    }

    fn read_literal_tail(&mut self, input: &mut impl Read) -> io::Result<()> {
        let Some(literals) = self.literal_tail else {
            return Ok(());
        };
        if self.bytes.capacity() < self.len {
            self.bytes = vec![0; self.len];
        } else {
            self.bytes.resize(self.len, 0);
        }
        input.read_exact(&mut self.bytes[self.len - literals..])
    }

    fn matches(&self, frame: &Frame) -> bool {
        self.len == frame.raw as usize
            && self.packed == frame.packed as usize
            && self.crc == frame.crc
    }

    fn restore_patch<'a>(&mut self, source: impl Fn(usize) -> Option<&'a [u8]>) -> io::Result<()> {
        super::hybrid::restore_with_tail(
            &self.payload[..self.packed - self.literal_tail.unwrap_or(0)],
            self.len,
            &mut self.bytes,
            self.literal_tail,
            |back| {
                if !(1..=super::hybrid::WINDOW as u8).contains(&back) {
                    return Err(invalid());
                }
                source(usize::from(back - 1)).ok_or_else(invalid)
            },
        )?;
        if crc32fast::hash(&self.bytes) != self.crc {
            return Err(invalid());
        }
        // The ordered reader can consume this validated block as ordinary bytes.
        self.kind = RAW;
        Ok(())
    }

    fn references(&self) -> io::Result<u8> {
        if self.kind == super::hybrid::PATCH {
            super::hybrid::dependencies(
                &self.payload[..self.packed - self.literal_tail.unwrap_or(0)],
            )
        } else {
            Ok(0)
        }
    }

    fn decode(self) -> io::Result<Self> {
        self.decode_with_models(&mut None, &mut None)
    }

    fn decode_with_models(
        mut self,
        ppm: &mut Option<ppmd_turbo::SevenZDecoder>,
        lzma: &mut Option<lzma_turbo::LzmaDecoder>,
    ) -> io::Result<Self> {
        match self.kind {
            RAW => std::mem::swap(&mut self.bytes, &mut self.payload),
            ROWS => rows::decode_into(&self.payload, self.len, &mut self.bytes)?,
            ZSTD | DELTA16 | SHUFFLE | super::hybrid::BRANCH => {
                let payload = &self.payload[..self.packed];
                let (stride, data) = if self.kind == SHUFFLE {
                    let stride = usize::from(payload[0]);
                    if !(2..=64).contains(&stride) || stride > self.len {
                        return Err(invalid());
                    }
                    (stride, &payload[1..])
                } else {
                    (0, payload)
                };
                // Zstd initializes Vec capacity directly. Still cap the
                // output at the declared length for a larger recycled slot.
                if self.bytes.capacity() == 0 {
                    self.bytes = Vec::with_capacity(self.len);
                } else if self.bytes.capacity() < self.len {
                    // A slightly larger frame should not double the slot.
                    self.bytes = Vec::with_capacity(self.len.next_multiple_of(64 << 10));
                }
                let decoded = if self.bytes.capacity() == self.len {
                    self.bytes.clear();
                    self.zstd.decompress_to_buffer(data, &mut self.bytes)?
                } else {
                    self.bytes.resize(self.len, 0);
                    self.zstd
                        .decompress_to_buffer(data, self.bytes.as_mut_slice())?
                };
                if decoded != self.len {
                    return Err(invalid());
                }
                if self.kind == DELTA16 {
                    // The compressed payload is spent. Reuse its storage for
                    // the low byte plane instead of holding a third buffer.
                    delta::inverse_with_scratch(&mut self.bytes, &mut self.payload);
                } else if self.kind == SHUFFLE {
                    // Use a full-size recycled payload as the destination.
                    // Otherwise free it before allocating the restored records.
                    if self.payload.capacity() >= self.len {
                        self.payload.resize(self.len, 0);
                        shuffle::inverse_into(&self.bytes, stride, &mut self.payload);
                        std::mem::swap(&mut self.bytes, &mut self.payload);
                    } else {
                        self.payload = Vec::new();
                        self.bytes = shuffle::inverse(&self.bytes, stride);
                    }
                } else if self.kind == super::hybrid::BRANCH {
                    super::branch::transform(&mut self.bytes, true);
                }
            }
            super::dense::LZMA..=super::dense::SHUFFLED => {
                super::dense::decode(
                    self.kind,
                    &self.payload,
                    self.len,
                    &mut self.bytes,
                    ppm,
                    lzma,
                )?;
                // Dense frames take much longer than buffer allocation. Do not
                // pin compressed data while waiting for earlier frames to finish.
                if self.len >= (1 << 20) {
                    self.payload = Vec::new();
                }
            }
            super::hybrid::PATCH => {
                return Ok(self);
            }
            super::hybrid::FOUR => self.bytes = super::four::decode(&self.payload, self.len)?,
            super::hybrid::PACKED_ROWS => {
                super::hybrid::decode_rows_into(&self.payload, self.len, &mut self.bytes)?;
            }
            _ => return Err(invalid()),
        }
        if self.bytes.len() != self.len || crc32fast::hash(&self.bytes) != self.crc {
            return Err(invalid());
        }
        Ok(self)
    }
}

/// Validate an independent compressed frame before restart-cache reuse.
pub(super) fn decode_cached(kind: u8, payload: &[u8], len: usize, crc: u32) -> io::Result<Vec<u8>> {
    decode_independent(kind, payload.into(), len, crc)
}

/// A standalone reader can hand over the compressed frame directly, while
/// a checkpoint borrows its bytes until the header and lengths are valid.
pub(super) fn decode_independent(
    kind: u8,
    payload: std::borrow::Cow<'_, [u8]>,
    len: usize,
    crc: u32,
) -> io::Result<Vec<u8>> {
    if matches!(kind, RAW | super::hybrid::PATCH)
        || kind > super::dense::SHUFFLED
        || !(1..=LARGE).contains(&len)
        || payload.is_empty()
        || payload.len() >= len
    {
        return Err(invalid());
    }
    let mut block = Block::new()?;
    block.kind = kind;
    block.payload = payload.into_owned();
    block.packed = block.payload.len();
    block.len = len;
    block.crc = crc;
    Ok(block.decode()?.bytes)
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

/// Working-memory target in MiB for opening archives on automatic settings.
pub(super) const AUTO: usize = 256;

struct Limits {
    workers: usize,
    queue: usize,
    frame: usize,
    space: usize,
}

impl Limits {
    // Compact archives fit in one bounded batch. Count each stored payload
    // and output once, including those that remain in history for patches.
    // Budget a dictionary for every worker, then charge the extra memory
    // needed for each simultaneous PPMd model. On automatic settings keep
    // at most four 16 MiB models resident. LZMA jobs can use spare cores.
    fn compact_models(&self, frames: &[Frame]) -> usize {
        if !(4..=32).contains(&frames.len()) || self.frame > 1 << 20 {
            return 0;
        }
        // Bound the sum to 64 MiB even on 32-bit targets.
        if frames.iter().any(|f| f.raw > 1 << 20 || f.packed > f.raw) {
            return 0;
        }
        let buffers: usize = frames
            .iter()
            .map(|f| {
                (f.raw as usize).next_multiple_of(64 << 10)
                    + (f.packed as usize).next_multiple_of(64 << 10)
            })
            .sum();
        if buffers > 8 << 20 {
            return 0;
        }
        let budget = self.space + self.frame * super::hybrid::WINDOW;
        let dictionary = self.frame + (64 << 10);
        let available = budget.saturating_sub(buffers + self.workers * dictionary);
        let models = available / (super::dense::MODEL as usize - dictionary);
        self.workers
            .min(models)
            .min(if budget <= 128 << 20 { 4 } else { 8 })
    }

    fn ordinary(threads: usize) -> Self {
        let workers = threads.clamp(1, 8);
        Self {
            workers,
            queue: workers + 1,
            frame: 0,
            space: 0,
        }
    }

    fn new(threads: usize, memory_mib: usize, largest: usize) -> Self {
        // Reserve the rolling window, then charge each slot for both buffers.
        // Only active workers need a model, not completed, queued results.
        let budget = if memory_mib == 0 { AUTO } else { memory_mib };
        let frame = largest.clamp(1, LARGE).next_multiple_of(64 << 10);
        let space = budget
            .saturating_mul(1 << 20)
            .saturating_sub(frame * super::hybrid::WINDOW);
        let slot = 2 * frame;
        // At 4 MiB per frame, four ordinary slots can already hold 32 MiB
        // alongside the 32 MiB rolling window. Larger queues keep input and
        // output live while the reader writes earlier frames. Dense codecs
        // still expand their own queue under the model limits in admits().
        let slots = if frame == LARGE {
            4
        } else {
            (24 << 20) / frame
        };
        let workers = threads.clamp(1, 8).min((space / slot).max(1));
        let queue = (workers + 1).min(slots).min((space / slot).max(1));
        Self {
            workers,
            queue,
            frame,
            space,
        }
    }

    // Charge both frame buffers for every pending slot. The most expensive
    // possible set of active models is PPMd first, followed by LZMA dictionaries.
    // Ordinary frames have no dense model. Retained history is already reserved.
    fn fits(&self, count: usize, ppmd: usize, lzma: usize, extra: usize) -> bool {
        let ppm = ppmd.min(self.workers);
        let lz = lzma.min(self.workers - ppm);
        let models = ppm * super::dense::MODEL as usize + lz * (self.frame + (64 << 10));
        count * 2 * self.frame + models <= self.space + extra
    }

    fn admits(&self, pending: &VecDeque<Pending>, kind: u8, retained: usize) -> bool {
        let (mut ppmd, mut lzma) = (0, 0);
        for tag in pending
            .iter()
            .filter(|p| p.ready.is_none())
            .map(|p| p.kind)
            .chain([kind])
        {
            if tag >= super::dense::LZMA {
                // For small frames, keep the conservative model reservation.
                // A short LZMA task can otherwise bring another 16 MiB PPMd
                // model into the queue with little improvement in throughput.
                if tag == super::dense::PPMD || self.frame < (1 << 20) {
                    ppmd += 1;
                } else {
                    lzma += 1;
                }
            }
        }
        // Large independent model frames do not use the rolling dictionary.
        // Budget the bytes already in history, plus both buffers for every
        // outstanding block. When a retained frame leaves the queue it trades
        // its two buffer reservations for a single history reservation.
        // Once the budget already fits every worker's largest model, leave
        // the window reserved rather than queueing additional output buffers.
        let extra = if self.frame >= (1 << 20)
            && (ppmd + lzma) > 0
            && !self.fits(self.workers, self.workers, 0, 0)
        {
            (super::hybrid::WINDOW - retained) * self.frame
        } else {
            0
        };
        // Completed large dense blocks have already dropped their packed
        // payload. Keep charging the entire output buffer until it leaves
        // the queue. When worker memory is tight, reclaim only the unused
        // second buffer to keep independent, faster decoders busy.
        // When PPMd already consumes more than half the working space,
        // keep the original cap instead of queueing more model-heavy work.
        let released = if extra != 0 && ppmd * super::dense::MODEL as usize <= self.space / 2 {
            pending
                .iter()
                .filter(|p| {
                    let Some(Ok(block)) = &p.ready else {
                        return false;
                    };
                    block.kind >= super::dense::LZMA && block.payload.capacity() == 0
                })
                .count()
                * self.frame
        } else {
            0
        };
        self.fits(pending.len() + 1, ppmd, lzma, extra + released)
    }
}

// Simulate the longest-payload-first queue on three workers. If the
// first task still determines the finish time, keep the remaining cores
// available for other codecs instead of allocating extra 16 MiB models.
// This is a scheduling estimate only. Limits::compact_models sets the
// hard concurrency bound regardless of the estimate.
fn compact_workers(limit: usize, jobs: &[(u64, Block)]) -> usize {
    let workers = limit.min(jobs.len());
    if workers <= 3 {
        return workers;
    }
    // Packed bytes approximate range-decoding work. Charge a smaller
    // amount per output byte and a fixed setup cost (roughly the work
    // of decoding 6 KiB) so a long tail of tiny models is not free.
    let cost = |b: &Block| b.payload.len() + b.len / 16 + (6 << 10);
    let longest = cost(&jobs[jobs.len() - 1].1);
    let mut loads = [0usize; 3];
    for (_, block) in jobs.iter().rev() {
        let lane = loads.iter_mut().min().unwrap();
        *lane += cost(block);
        if *lane > longest {
            return workers;
        }
    }
    3
}

struct Pending {
    kind: u8,
    references: u8,
    ready: Option<io::Result<Block>>,
}

type Completion = (u64, io::Result<Block>);

pub(crate) struct Decoder<R> {
    next_id: u64,
    finished: (Sender<Completion>, Receiver<Completion>),
    expected: Option<std::vec::IntoIter<Frame>>,
    input: R,
    legacy: bool,
    history: VecDeque<Option<Arc<Vec<u8>>>>,
    limits: Limits,
    deferred_tag: Option<u8>,
    version: u8,
    pool: Option<rayon::ThreadPool>,
    pending: VecDeque<Pending>,
    current: Option<Block>,
    // Only the synchronous path keeps a workspace across adjacent frames.
    serial_lzma: Option<lzma_turbo::LzmaDecoder>,
    serial_ppm: Option<ppmd_turbo::SevenZDecoder>,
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
        memory_mib: usize,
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
        let limits = if version == 6 {
            let frames = frames.as_deref().unwrap_or_default();
            let largest = frames.iter().map(|f| f.raw).max().unwrap_or(1);
            Limits::new(
                threads.min(frames.len().max(1)),
                memory_mib,
                largest as usize,
            )
        } else {
            Limits::ordinary(threads)
        };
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
            next_id: 0,
            finished: mpsc::channel(),
            input,
            expected: frames.map(Vec::into_iter),
            legacy: &magic == V1,
            history: VecDeque::new(),
            limits,
            deferred_tag: None,
            version,
            pool,
            pending: VecDeque::new(),
            current: None,
            serial_ppm: None,
            serial_lzma: None,
            pos: 0,
            checksum: crc32fast::Hasher::new(),
            bytes: 0,
            footer: None,
        })
    }

    fn ensure_current(&mut self) -> io::Result<()> {
        if self
            .current
            .as_ref()
            .is_none_or(|b| self.pos == b.bytes.len())
        {
            self.next()?;
        }
        Ok(())
    }

    // Borrow only the remaining bytes of a checksum-verified frame. The
    // indexed reader can write several small files without a second buffer
    // or a second worker pool. The borrow expires before we recycle the block.
    #[cfg(windows)]
    pub(crate) fn worker_pool(&self) -> Option<&rayon::ThreadPool> {
        self.pool.as_ref()
    }

    #[cfg(windows)]
    pub(crate) fn ready_bytes(&mut self) -> io::Result<(&[u8], Option<&rayon::ThreadPool>)> {
        self.ensure_current()?;
        let bytes = self
            .current
            .as_ref()
            .map_or(&[][..], |b| &b.bytes[self.pos..]);
        Ok((bytes, self.worker_pool()))
    }

    #[cfg(windows)]
    pub(crate) fn consume_ready(&mut self, n: usize) -> io::Result<()> {
        let available = self
            .current
            .as_ref()
            .map_or(0, |b| b.bytes.len() - self.pos);
        if n > available {
            return Err(invalid());
        }
        self.pos += n;
        Ok(())
    }

    /// Write validated slices without bouncing through io::copy's small buffer.
    /// A frame can contain several entries or end in the middle of a file.
    pub(crate) fn copy_entry(&mut self, mut n: u64, output: &mut impl io::Write) -> io::Result<()> {
        while n > 0 {
            self.ensure_current()?;
            let block = self.current.as_ref().ok_or_else(invalid)?;
            let len = n.min((block.bytes.len() - self.pos) as u64) as usize;
            output.write_all(&block.bytes[self.pos..self.pos + len])?;
            self.pos += len;
            n -= len as u64;
        }
        Ok(())
    }

    // Workers can finish out of order. A completed frame releases its model
    // while the output stays queued until all earlier CRCs have passed.
    fn collect_one(&mut self) -> io::Result<()> {
        let (id, result) = self
            .finished
            .1
            .recv()
            .map_err(|_| io::Error::other("QF worker stopped"))?;
        let first = self.next_id - self.pending.len() as u64;
        let index = (id - first) as usize;
        self.pending[index].ready = Some(result);
        Ok(())
    }

    // Compact Small archives may contain a mix of slow PPMd frames and
    // short LZMA ones. Queue the most expensive payloads first and let
    // idle workers pick up smaller frames while the head is still blocked.
    fn compact_batch(&mut self, mut kind: u8) -> io::Result<bool> {
        use std::sync::{Arc, Mutex};
        let Some(pool) = &self.pool else {
            return Ok(false);
        };
        let Some(frames) = &mut self.expected else {
            return Ok(false);
        };
        let workers = self.limits.compact_models(frames.as_slice());
        if workers < 2 {
            return Ok(false);
        }
        // Publish pending slots only after the entire batch has loaded. A
        // rejected header must never leave a slot with no worker behind it.
        let mut pending = VecDeque::with_capacity(frames.len());
        let mut jobs = Vec::with_capacity(frames.len());
        let mut light = Vec::new();
        for (id, frame) in frames.enumerate() {
            if id != 0 {
                kind = take::<1>(&mut self.input)?[0];
            }
            let mut block = Block::new()?;
            block.load(&mut self.input, kind, false, true)?;
            if !block.matches(&frame) {
                return Err(invalid());
            }
            pending.push_back(Pending {
                kind: block.kind,
                references: block.references()?,
                ready: None,
            });
            if block.kind == super::dense::PPMD {
                jobs.push((id as u64, block));
            } else {
                light.push((id as u64, block));
            }
        }
        self.pending = pending;
        self.next_id = self.pending.len() as u64;
        // Larger PPMd payloads generally take longer to range-decode.
        // The original frame ID always determines output order.
        jobs.sort_unstable_by_key(|(_, b)| b.payload.len());
        let workers = compact_workers(workers, &jobs);
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..workers {
            let jobs = jobs.clone();
            let tx = self.finished.0.clone();
            pool.spawn_fifo(move || {
                // This batch is exclusively PPMd. Each lane owns one model,
                // released as soon as the lane exhausts its queue.
                let mut ppm = None;
                let mut largest = 0;
                loop {
                    let Some((id, block)) = jobs.lock().unwrap().pop() else {
                        break;
                    };
                    // Retaining a large model for a tail of small jobs can
                    // keep many more pages resident than the tail touches.
                    if block.payload.len() * 2 < largest {
                        ppm = None;
                        largest = 0;
                    }
                    largest = largest.max(block.payload.len());
                    if tx
                        .send((id, block.decode_with_models(&mut ppm, &mut None)))
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        for (id, block) in light {
            let tx = self.finished.0.clone();
            pool.spawn_fifo(move || {
                let _ = tx.send((id, block.decode()));
            });
        }
        Ok(true)
    }

    // Revisit queued patches as their dependencies reach the window. The
    // reader handles the head itself. Workers never wait on other workers.
    fn schedule_patches(&mut self) -> io::Result<()> {
        use super::hybrid::{PATCH, WINDOW};
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let first = self.next_id - self.pending.len() as u64;
        for (ahead, slot) in self.pending.iter_mut().take(WINDOW).enumerate().skip(1) {
            if slot.kind != PATCH {
                continue;
            }
            let Some(Ok(block)) = &slot.ready else {
                continue;
            };
            if block.kind != PATCH {
                continue;
            }
            let mask = slot.references;
            // Bit i means a distance of i + 1 from this patch. The first
            // 'ahead' distances refer to queued frames, not validated history.
            if (mask.trailing_zeros() as usize) < ahead {
                continue;
            }
            let mut sources: [Option<Arc<Vec<u8>>>; WINDOW] = Default::default();
            for (i, source) in sources.iter_mut().enumerate().skip(ahead) {
                if mask & (1 << i) != 0 {
                    *source = self.history.iter().rev().nth(i - ahead).cloned().flatten();
                }
            }
            let mut block = slot.ready.take().unwrap()?;
            // The worker now owns its sources. The reader no longer needs
            // to retain these references while waiting for the ordered head.
            slot.references = 0;
            let tx = self.finished.0.clone();
            let id = first + ahead as u64;
            pool.spawn_fifo(move || {
                let result = block.restore_patch(|i| sources[i].as_deref().map(Vec::as_slice));
                drop(sources);
                let _ = tx.send((id, result.map(|()| block)));
            });
        }
        Ok(())
    }

    fn patch_queue_full(&self) -> bool {
        if self.pending.len() >= super::hybrid::WINDOW / 2 {
            return true;
        }
        // Long chains of large patches cannot decode concurrently. Leave
        // the next payload on the input once two adjacent dependent patches
        // are queued. Independent patches can still run ahead on workers.
        self.pending.len() >= 2
            && self.pending.iter().rev().take(2).all(|p| {
                p.references & 1 != 0 && matches!(&p.ready, Some(Ok(b)) if b.packed >= 1 << 20)
            })
    }

    // The patch being loaded is the last frame that can reach its oldest
    // possible source. Earlier queued patches can still need that source at
    // shorter distances. A running worker already owns its own Arc.
    fn expired_patch_source(&mut self, references: u8) -> Option<Vec<u8>> {
        use super::hybrid::WINDOW;
        let bit = (WINDOW - 1).checked_sub(self.pending.len())?;
        let index = self.history.len().checked_sub(bit + 1)?;
        if references & (1 << (WINDOW - 1)) != 0
            || self
                .pending
                .iter()
                .enumerate()
                .any(|(offset, slot)| slot.references & (1 << (bit + offset)) != 0)
        {
            return None;
        }
        // Keep an empty slot to preserve distances to any older sources.
        // A running worker may still own these bytes. Keep them in the
        // history budget until they are actually available for reuse.
        let slot = &mut self.history[index];
        if Arc::strong_count(slot.as_ref()?) != 1 {
            return None;
        }
        slot.take().and_then(Arc::into_inner)
    }

    fn next(&mut self) -> io::Result<()> {
        let mut reuse = self.current.take();
        if self.version == 6
            && let Some(b) = reuse.as_mut()
            && (b.retain || !self.history.is_empty())
        {
            use super::hybrid::{PATCH, RETAIN, WINDOW};
            // Read the next tag before reserving its buffers. An independent
            // frame puts the oldest possible source out of reach, so even a
            // single worker can reuse that allocation one frame earlier.
            let mut unread = self.expected.as_ref().map_or(0, ExactSizeIterator::len);
            let mut ahead = self.pending.len();
            if unread > 0 && ahead < self.limits.queue {
                let tag = match self.deferred_tag {
                    Some(tag) => tag,
                    None => *self.deferred_tag.insert(take::<1>(&mut self.input)?[0]),
                };
                if tag & !RETAIN != PATCH {
                    unread -= 1;
                    ahead += 1;
                }
            }
            // Bit i represents distance i + 1. Unread patches can use any
            // reachable source. At the indexed tail only known copies and
            // dictionaries still need bytes. Empty slots preserve distances.
            let mut needed = if unread == 0 || ahead >= WINDOW {
                0
            } else {
                u8::MAX >> ahead
            };
            for (offset, slot) in self.pending.iter().take(WINDOW).enumerate() {
                needed |= slot.references >> offset;
            }
            self.history.push_back(if b.retain && needed & 1 != 0 {
                Some(Arc::new(std::mem::take(&mut b.bytes)))
            } else {
                None
            });
            for (i, slot) in self.history.iter_mut().rev().enumerate() {
                if (i >= WINDOW || needed & (1 << i) == 0)
                    && let Some(old) = slot.take().and_then(Arc::into_inner)
                    && old.capacity() > b.bytes.capacity()
                {
                    b.bytes = old;
                }
            }
            while self.history.front().is_some_and(Option::is_none) {
                self.history.pop_front();
            }
        }
        while self.pending.len() < self.limits.queue && self.footer.is_none() {
            let kind = match self.deferred_tag.take() {
                Some(tag) => tag,
                None => take::<1>(&mut self.input)?[0],
            };
            if kind & !super::hybrid::RETAIN != super::dense::LZMA {
                self.serial_lzma = None;
            }
            if kind & !super::hybrid::RETAIN != super::dense::PPMD {
                self.serial_ppm = None;
            }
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
            if self.version == 6 {
                let tag = kind & !super::hybrid::RETAIN;
                // Two near-raw inputs already cover a read/write overlap.
                // Keep the full queue for smaller, compute-heavy payloads.
                if self.pending.len() >= 2
                    && tag < super::dense::LZMA
                    && self
                        .expected
                        .as_ref()
                        .and_then(|frames| frames.as_slice().first())
                        .is_some_and(|frame| frame.packed as usize >= LARGE * 3 / 4)
                {
                    self.deferred_tag = Some(kind);
                    break;
                }
                // Keep patch read-ahead to half the history window. Long
                // runs otherwise queue payloads which still depend on earlier
                // queued frames, pinning extra buffers without useful work.
                if tag == super::hybrid::PATCH && self.patch_queue_full() {
                    self.deferred_tag = Some(kind);
                    break;
                }
                if tag >= super::dense::LZMA {
                    if self.next_id == 0 && tag == super::dense::PPMD && self.compact_batch(kind)? {
                        break;
                    }
                    self.limits.queue = self.limits.workers * 2;
                }
                if !self.pending.is_empty()
                    && !self.limits.admits(
                        &self.pending,
                        tag,
                        self.history.iter().flatten().count(),
                    )
                {
                    if self.limits.frame >= (256 << 10) && self.pending[0].ready.is_none() {
                        // Medium frames can also block the queue for tens of
                        // milliseconds. Refill as soon as any model is released. The head
                        // might be a slow PPMd frame with quick LZMA frames
                        // queued behind it.
                        self.deferred_tag = Some(kind);
                        self.collect_one()?;
                        continue;
                    }
                    // Leave the body unread. Retry this tag after a result
                    // is consumed, even if the previous frame was lightweight.
                    self.deferred_tag = Some(kind);
                    break;
                }
            }
            let mut block = match reuse.take() {
                Some(b) => b,
                None => Block::new()?,
            };
            let plan = if self.version == 6 {
                let stride = if self.pool.is_some() {
                    self.limits.queue
                } else {
                    1
                };
                self.expected
                    .as_ref()
                    .map(|frames| (frames.as_slice(), stride))
            } else {
                None
            };
            block.load_body(&mut self.input, kind, self.legacy, self.version == 6, plan)?;
            if let Some(expected) = &mut self.expected
                && !block.matches(&expected.next().ok_or_else(invalid)?)
            {
                return Err(invalid());
            }
            let references = block.references()?;
            if block.kind == super::hybrid::PATCH
                && (self.pool.is_none() || block.len == LARGE)
                && let Some(old) = self.expired_patch_source(references)
                && old.capacity() > block.bytes.capacity()
            {
                block.bytes = old;
            }
            block.read_literal_tail(&mut self.input)?;
            if let Some(pool) = &self.pool {
                // The reader also releases expired history. Reserve new large
                // outputs on that same thread so allocator arenas can reuse
                // those pages instead of growing a separate pool per worker.
                // Workers still initialize the output and check its CRC.
                if block.len == LARGE
                    && block.bytes.capacity() < block.len
                    && matches!(
                        block.kind,
                        ZSTD | DELTA16
                            | SHUFFLE
                            | ROWS
                            | super::hybrid::PACKED_ROWS
                            | super::hybrid::BRANCH
                            | super::hybrid::PATCH
                    )
                {
                    block.bytes = Vec::with_capacity(block.len);
                }
                let tx = self.finished.0.clone();
                let id = self.next_id;
                self.next_id += 1;
                let kind = block.kind;
                let ready = if kind == super::hybrid::PATCH {
                    // Resolve references only after their sources have passed CRC.
                    Some(Ok(block))
                } else {
                    pool.spawn_fifo(move || {
                        let _ = tx.send((id, block.decode()));
                    });
                    None
                };
                self.pending.push_back(Pending {
                    kind,
                    references,
                    ready,
                });
            } else {
                // Do not start caching for a single remaining frame or a
                // two-frame tail. A short final frame pays little setup cost.
                let remaining = self.expected.as_ref().map_or(0, ExactSizeIterator::len);
                let keep = remaining >= 2 || (remaining == 1 && self.serial_ppm.is_some());
                self.current =
                    Some(block.decode_with_models(&mut self.serial_ppm, &mut self.serial_lzma)?);
                if remaining == 0 {
                    self.serial_lzma = None;
                }
                if !keep {
                    self.serial_ppm = None;
                }
                break;
            }
        }
        self.schedule_patches()?;
        while self.pending.front().is_some_and(|p| p.ready.is_none()) {
            self.collect_one()?;
        }
        if let Some(front) = self.pending.pop_front() {
            self.current = front.ready.transpose()?;
        }
        if let Some(block) = &mut self.current
            && block.kind == super::hybrid::PATCH
        {
            block.restore_patch(|i| {
                self.history
                    .iter()
                    .rev()
                    .nth(i)?
                    .as_deref()
                    .map(Vec::as_slice)
            })?;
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

#[cfg(test)]
mod parser_fuzz {
    use super::{delta, shuffle};

    #[test]
    fn inverse_filters_preserve_every_mutated_byte() {
        // Both transforms are bijections even for incomplete records. Start
        // from the decoded Zstd payload so mutations reach the filters.
        let seed: Vec<_> = (0..151).map(|i| (i * 137) as u8).collect();
        for stride in [1, 2, 64, 65] {
            let raw = seed.repeat(9);
            let packed = zstd::bulk::compress(&shuffle::forward(&raw, stride), 1).unwrap();
            let payload = [&[stride as u8], packed.as_slice()].concat();
            let crc = crc32fast::hash(&raw);
            let read = super::decode_cached(super::SHUFFLE, &payload, raw.len(), crc);
            assert_eq!(read.is_ok(), (2..=64).contains(&stride));
        }
        crate::parser_fuzz::mutate_bytes(&seed, |bytes| {
            let mut samples = bytes.to_vec();
            let mut scratch = vec![0x55; bytes.len() / 3];
            delta::inverse_with_scratch(&mut samples, &mut scratch);
            assert_eq!(delta::forward(&samples), bytes);
            if bytes.len() >= 2 {
                let stride = 2 + crc32fast::hash(bytes) as usize % (bytes.len().min(64) - 1);
                let rows = shuffle::inverse(bytes, stride);
                assert_eq!(shuffle::forward(&rows, stride), bytes);
            }
        });
    }
}

#[cfg(test)]
#[test]
fn shuffled_frames_use_spent_storage_and_check_the_restored_bytes() -> io::Result<()> {
    for stride in [2, 3, 4, 8, 17] {
        let data: Vec<u8> = (0..131071).map(|i| (i * 137 + i / 13) as u8).collect();
        let lanes = shuffle::forward(&data, stride);
        let payload = zstd::bulk::compress(&lanes, 1)?;
        let mut block = Block::new()?;
        block.kind = SHUFFLE;
        block.len = data.len();
        block.packed = payload.len() + 1;
        block.crc = crc32fast::hash(&data);
        for recycle in [false, true] {
            block.payload = Vec::with_capacity(if recycle {
                data.len()
            } else {
                payload.len() + 1
            });
            block.payload.push(stride as u8);
            block.payload.extend_from_slice(&payload);
            let storage = block.payload.as_ptr();
            block = block.decode()?;
            assert_eq!(block.bytes, data);
            if recycle {
                assert_eq!(block.bytes.as_ptr(), storage);
            } else {
                assert_eq!(block.payload.capacity(), 0);
            }
        }
        block.payload.clear();
        block.payload.push(stride as u8);
        block.payload.extend_from_slice(&payload);
        block.crc ^= 1;
        assert!(block.decode().is_err());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn parallel_shuffle_alternates_existing_buffers() -> io::Result<()> {
    let raw = [1u8, 2, 3, 4, 5, 6, 7, 8].repeat(LARGE / 8);
    let data = zstd::bulk::compress(&shuffle::forward(&raw, 8), 1)?;
    let mut wire = Vec::new();
    for n in [LARGE as u32, data.len() as u32 + 1, crc32fast::hash(&raw)] {
        wire.extend(n.to_le_bytes());
    }
    wire.push(8);
    wire.extend(data);
    let mut slot = Block::new()?;
    slot.load_for_slot(&mut wire.as_slice(), SHUFFLE, false, true, Some((&[], 1)))?;
    assert!(slot.payload.capacity() < LARGE);
    slot.bytes = Vec::with_capacity(LARGE);
    let first = slot.bytes.as_ptr();
    slot.load_for_slot(&mut wire.as_slice(), SHUFFLE, false, true, Some((&[], 4)))?;
    let second = slot.payload.as_ptr();
    slot = slot.decode()?;
    assert_eq!(slot.bytes.as_ptr(), second);
    assert_eq!(slot.payload.as_ptr(), first);
    assert!(slot.bytes == raw);
    slot.load_for_slot(&mut wire.as_slice(), SHUFFLE, false, true, Some((&[], 4)))?;
    slot = slot.decode()?;
    assert_eq!(slot.bytes.as_ptr(), first);
    assert_eq!(slot.payload.as_ptr(), second);
    assert!(slot.bytes == raw);
    Ok(())
}

#[cfg(test)]
#[test]
fn serial_shuffle_reuses_two_buffers_only_after_the_first_frame() -> io::Result<()> {
    let raw = [1u8, 2, 3, 4, 5, 6].repeat(LARGE / 6 + 1);
    let raw = &raw[..LARGE];
    let lanes = shuffle::forward(raw, 6);
    let plan = Some((&[][..], 1));
    let mut slot = Block::new()?;
    let mut storage = None;
    for (i, kind) in [SHUFFLE, SHUFFLE, SHUFFLE, ZSTD].into_iter().enumerate() {
        let mut data = if kind == SHUFFLE { vec![6] } else { Vec::new() };
        let source = if kind == SHUFFLE {
            lanes.as_slice()
        } else {
            raw
        };
        data.extend(zstd::bulk::compress(source, 1)?);
        let mut wire = Vec::new();
        for n in [LARGE as u32, data.len() as u32, crc32fast::hash(raw)] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(data);
        slot.load_for_slot(&mut wire.as_slice(), kind, false, true, plan)?;
        assert_eq!(slot.payload.capacity() >= LARGE, matches!(i, 1 | 2));
        slot = slot.decode()?;
        assert!(slot.bytes == raw);
        if i == 1 {
            storage = Some((slot.payload.as_ptr(), slot.bytes.as_ptr()));
        }
        if i == 2 {
            assert_eq!(storage, Some((slot.bytes.as_ptr(), slot.payload.as_ptr())));
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn indexed_slot_lookahead_is_bounded_and_never_reads_future_bytes() -> io::Result<()> {
    let frame = |packed| Frame {
        raw: 1 << 20,
        packed,
        crc: 0,
    };
    let now = frame(300 << 10);
    let mut future = [now; 20];
    future[1] = frame(560 << 10); // A different slot.
    future[2] = frame(430 << 10); // First reuse.
    future[4] = frame(800 << 10); // More than twice the current payload.
    future[16] = frame(510 << 10); // Eighth reuse.
    future[18] = frame(590 << 10); // Outside lookahead.
    let mut wire = Vec::new();
    for n in [now.raw, now.packed, now.crc] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(vec![77; now.packed as usize]);
    wire.push(42);
    let mut block = Block::new()?;
    let mut input = wire.as_slice();
    block.load_for_slot(&mut input, ZSTD, false, true, Some((&future, 2)))?;
    assert!(block.matches(&now));
    assert_eq!(input, &[42]);
    assert_eq!(block.payload.capacity(), 512 << 10);
    assert_eq!(block.payload.len(), 512 << 10);
    assert_eq!(block.packed, now.packed as usize);
    assert!(block.payload[block.packed..].iter().all(|&b| b == 0));
    // Refill the next slot from the stream, even though its storage
    // already contains enough initialized bytes to satisfy the request.
    let ptr = block.payload.as_ptr();
    block.payload[block.packed..].fill(0xaa);
    let bigger = future[2];
    let mut next = Vec::new();
    for n in [bigger.raw, bigger.packed, bigger.crc] {
        next.extend(n.to_le_bytes());
    }
    next.extend(vec![39; bigger.packed as usize]);
    next.push(99);
    let mut rest = next.as_slice();
    block.load_for_slot(&mut rest, ZSTD, false, true, Some((&future[2..], 2)))?;
    assert_eq!(rest, &[99]);
    assert!(block.matches(&bigger));
    assert_eq!(block.payload.as_ptr(), ptr);
    assert!(block.payload[..block.packed].iter().all(|&b| b == 39));
    assert_eq!(block.payload[block.packed], 0xaa);

    let mut short = &wire[..wire.len() - 2];
    assert!(
        block
            .load_for_slot(&mut short, ZSTD, false, true, Some((&future, 2)))
            .is_err()
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn short_zstd_payload_recycles_full_input_as_output() -> io::Result<()> {
    let raw = vec![42; LARGE];
    let packed = zstd::bulk::compress(&raw, 1)?;
    let mut wire = Vec::new();
    for n in [LARGE as u32, packed.len() as u32, crc32fast::hash(&raw)] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(packed);
    for kind in [ZSTD, super::hybrid::BRANCH] {
        let mut block = Block::new()?;
        block.payload = vec![0xaa; LARGE];
        let previous = block.payload.as_ptr();
        block.load(&mut wire.as_slice(), kind, false, true)?;
        let block = block.decode()?;
        assert_eq!(block.bytes.as_ptr(), previous);
        assert!(block.payload.capacity() < LARGE);
        assert!(block.bytes == raw);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn zstd_input_reuses_initialized_space_but_only_decodes_current_bytes() -> io::Result<()> {
    let raw = vec![42; 8192];
    let packed = zstd::bulk::compress(&raw, 1)?;
    let mut frame = Frame {
        raw: raw.len() as u32,
        packed: packed.len() as u32,
        crc: crc32fast::hash(&raw),
    };
    let mut wire = Vec::new();
    for n in [frame.raw, frame.packed, frame.crc] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(&packed);
    let mut block = Block::new()?;
    block.payload = vec![0xaa; raw.len()];
    let ptr = block.payload.as_ptr();
    block.load(&mut wire.as_slice(), ZSTD, false, true)?;
    assert!(block.matches(&frame));
    assert_eq!(block.payload.as_ptr(), ptr);
    assert_eq!(block.payload.len(), raw.len());
    assert_eq!(block.payload[packed.len()], 0xaa);
    block = block.decode()?;
    assert_eq!(block.bytes, raw);

    // Even when the missing byte is still in the slot, it must come from
    // the stream. A short body and a short declared length must both fail.
    wire.pop();
    assert!(block.load(&mut wire.as_slice(), ZSTD, false, true).is_err());
    frame.packed -= 1;
    wire[4..8].copy_from_slice(&frame.packed.to_le_bytes());
    block.load(&mut wire.as_slice(), ZSTD, false, true)?;
    assert!(block.matches(&frame));
    frame.packed += 1;
    assert!(!block.matches(&frame));
    assert!(block.decode().is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn recycled_patch_buffers_reject_stale_command_and_literal_bytes() -> io::Result<()> {
    let source = vec![0x47; 4096];
    let mut restored = source.clone();
    restored.push(0xcc);
    let mut patch = vec![1, 0, 1];
    patch.extend([0; 8]);
    patch.extend(4096u32.to_le_bytes());
    patch.extend([0, 0xcc]);
    let mut block = Block::new()?;
    block.payload = vec![0xee; 8192];
    let original = block.payload.as_ptr();
    for trim in 0..=2 {
        let mut wire = Vec::new();
        for n in [
            restored.len() as u32,
            (patch.len() - trim) as u32,
            crc32fast::hash(&restored),
        ] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(&patch[..patch.len() - trim]);
        block.load(&mut wire.as_slice(), super::hybrid::PATCH, false, true)?;
        assert_eq!(block.payload.as_ptr(), original);
        assert_eq!(block.payload.len(), 8192);
        assert_eq!(block.references().ok(), (trim < 2).then_some(1));
        let result = block.restore_patch(|i| (i == 0).then_some(source.as_slice()));
        if trim == 0 {
            result?;
            assert_eq!(block.bytes, restored);
        } else {
            assert!(result.is_err());
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn queued_compressed_patch_reuses_both_buffers_and_requires_the_full_body() -> io::Result<()> {
    let source = vec![0x7b; LARGE / 8];
    let mut expected = vec![0x7b; LARGE];
    let mut state = 42u64;
    for word in expected[source.len()..].as_chunks_mut::<8>().0 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *word = state.to_le_bytes();
    }
    let mut body = vec![1, 0, 1];
    body.extend([0; 8]);
    body.extend((source.len() as u32).to_le_bytes());
    body.push(1);
    body.extend(zstd::bulk::compress(&expected[source.len()..], 1)?);
    assert!((LARGE * 3 / 4..LARGE).contains(&body.len()));
    let mut wire = Vec::new();
    for n in [LARGE as u32, body.len() as u32, crc32fast::hash(&expected)] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(body);
    let mut block = Block::new()?;
    block.payload = vec![0x55; LARGE];
    block.bytes = vec![0; LARGE];
    let previous = (block.payload.as_ptr(), block.bytes.as_ptr());
    let load = |block: &mut Block, mut input: &[u8]| {
        block.load_for_slot(
            &mut input,
            super::hybrid::PATCH,
            false,
            true,
            Some((&[], 4)),
        )
    };
    load(&mut block, &wire)?;
    assert_eq!(block.literal_tail, None);
    assert_eq!(block.references()?, 1);
    assert_eq!(block.payload[block.packed], 0x55);
    block.restore_patch(|i| (i == 0).then_some(source.as_slice()))?;
    assert!(block.bytes == expected);
    assert_eq!((block.payload.as_ptr(), block.bytes.as_ptr()), previous);
    // The previous frame's last byte is still available in memory.
    assert!(load(&mut block, &wire[..wire.len() - 1]).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn indexed_large_patch_prefills_only_validated_literals() -> io::Result<()> {
    let source = vec![0x43; 4096];
    let mut expected = vec![0x51; LARGE];
    let mut data = vec![2, 0];
    for start in [8192, LARGE - 16384] {
        data.push(1);
        data.extend((start as u32).to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend(4096u32.to_le_bytes());
        expected[start..start + 4096].copy_from_slice(&source);
    }
    data.push(0);
    let header = data.len();
    data.resize(header + LARGE - 8192, 0x51);
    let mut block = Block::new()?;
    block.payload = vec![0; LARGE];
    let previous = block.payload.as_ptr();
    let mut wire = Vec::new();
    for n in [LARGE as u32, data.len() as u32, crc32fast::hash(&expected)] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(data);
    let load = |b: &mut Block, mut input: &[u8]| {
        b.load_for_slot(
            &mut input,
            super::hybrid::PATCH,
            false,
            true,
            Some((&[], 4)),
        )
    };
    load(&mut block, &wire)?;
    assert_eq!(block.payload.len(), header);
    assert_eq!(block.bytes.as_ptr(), previous);
    assert_eq!(block.references()?, 1);
    block.restore_patch(|_| Some(&source))?;
    assert!(block.bytes == expected);
    // A serial restore keeps the history recycling path even with spare capacity.
    block.load_for_slot(
        &mut wire.as_slice(),
        super::hybrid::PATCH,
        false,
        true,
        Some((&[], 1)),
    )?;
    assert_eq!(block.literal_tail, None);
    assert_eq!(block.payload.len(), header + LARGE - 8192);
    block.restore_patch(|_| Some(&source))?;
    assert!(block.bytes == expected);
    assert!(load(&mut block, &wire[..wire.len() - 1]).is_err());
    // A complete but inconsistent payload cannot borrow stale tail data.
    let short = (wire.len() - 13) as u32;
    wire[4..8].copy_from_slice(&short.to_le_bytes());
    load(&mut block, &wire[..wire.len() - 1])?;
    assert!(block.restore_patch(|_| Some(&source)).is_err());
    // A compressed payload takes the standard decoder path and must
    // reject this invalid stream instead of reusing the previous output.
    wire[12 + header - 1] = 1;
    load(&mut block, &wire[..wire.len() - 1])?;
    assert!(block.literal_tail.is_none());
    assert!(block.restore_patch(|_| Some(&source)).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn large_patch_moves_recycled_input_to_output() -> io::Result<()> {
    let source = vec![0x47; LARGE];
    let mut patch = vec![1, 0, 1];
    patch.extend([0; 8]);
    patch.extend((LARGE as u32).to_le_bytes());
    patch.push(0);
    let mut wire = Vec::new();
    for n in [LARGE as u32, patch.len() as u32, crc32fast::hash(&source)] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(patch);
    let mut block = Block::new()?;
    block.payload = vec![0xee; LARGE];
    let allocation = block.payload.as_ptr();
    block.load(&mut wire.as_slice(), super::hybrid::PATCH, false, true)?;
    assert!(block.payload.capacity() < LARGE / 4);
    block.restore_patch(|i| (i == 0).then_some(source.as_slice()))?;
    assert_eq!(block.bytes.as_ptr(), allocation);
    assert_eq!(block.bytes, source);
    Ok(())
}

#[cfg(test)]
#[test]
fn queued_patch_reuses_only_an_expired_unshared_source() -> io::Result<()> {
    use super::hybrid::{PATCH, WINDOW};
    let mut reader = Decoder::open(&crate::indexed::V6[..], 1, Some(vec![]), 64)?;
    for i in 0..WINDOW {
        reader.history.push_back(Some(Arc::new(vec![i as u8])));
    }
    for _ in 0..2 {
        reader.pending.push_back(Pending {
            kind: PATCH,
            references: 0,
            ready: None,
        });
    }
    // Source 2 is at distance 6, 7 and 8 for the three patches respectively.
    assert!(reader.expired_patch_source(1 << 7).is_none());
    for offset in 0..2 {
        reader.pending[offset].references = 1 << (5 + offset);
        assert!(reader.expired_patch_source(1).is_none());
        reader.pending[offset].references = 0;
    }
    reader.pending[0].references = 1 << 7;
    assert_eq!(reader.expired_patch_source(1), Some(vec![2]));
    assert_eq!(reader.history.len(), WINDOW);
    assert!(reader.history[2].is_none());
    assert_eq!(reader.history[0].as_ref().unwrap().as_slice(), &[0]);
    let worker = reader.history[1].clone().unwrap();
    reader.pending.pop_back();
    assert!(reader.expired_patch_source(1).is_none());
    assert!(reader.history[1].is_some());
    assert_eq!(worker.as_slice(), &[1]);
    drop(worker);
    assert_eq!(reader.expired_patch_source(1), Some(vec![1]));
    Ok(())
}

#[cfg(test)]
#[test]
fn parallel_literal_tail_reuses_only_unreferenced_history() -> io::Result<()> {
    use super::hybrid::{PATCH, RETAIN, WINDOW};

    // The oldest frame may supply the output storage, unless the new
    // patch reaches all the way back to that frame for its prefix.
    let old = vec![0xaa; LARGE];
    let packed = zstd::bulk::compress(&old, 1)?;
    let recent = [0x43; 4096];
    for back in [1, WINDOW as u8] {
        let mut wire = crate::indexed::V6.to_vec();
        let mut index = Vec::new();
        let mut checksum = crc32fast::Hasher::new();
        let mut push = |kind: u8, raw: &[u8], body: &[u8]| {
            let frame = Frame {
                raw: raw.len() as u32,
                packed: body.len() as u32,
                crc: crc32fast::hash(raw),
            };
            wire.push(kind);
            for n in [frame.raw, frame.packed, frame.crc] {
                wire.extend(n.to_le_bytes());
            }
            wire.extend_from_slice(body);
            index.push(frame);
            checksum.update(raw);
        };
        push(ZSTD | RETAIN, &old, &packed);
        for _ in 1..WINDOW {
            push(RAW | RETAIN, &recent, &recent);
        }
        let mut expected = vec![0x51; LARGE];
        expected[..4096].copy_from_slice(if back == 1 { &recent } else { &old[..4096] });
        let mut patch = vec![1, 0, back];
        patch.extend([0; 8]);
        patch.extend(4096u32.to_le_bytes());
        patch.push(0);
        patch.extend_from_slice(&expected[4096..]);
        push(PATCH, &expected, &patch);
        wire.push(END);
        wire.extend(checksum.total_len().to_le_bytes());
        wire.extend(checksum.finalize().to_le_bytes());

        let mut reader = Decoder::open(wire.as_slice(), 4, Some(index), 128)?;
        let mut out = vec![0; LARGE];
        reader.read_exact(&mut out)?;
        assert!(out == old);
        let first = reader.current.as_ref().unwrap().bytes.as_ptr();
        for _ in 1..WINDOW {
            reader.read_exact(&mut out[..4096])?;
            assert!(out[..4096] == recent);
        }
        reader.read_exact(&mut out)?;
        assert!(out == expected);
        let current = reader.current.as_ref().unwrap();
        assert_eq!(current.literal_tail, Some(LARGE - 4096));
        assert_eq!(current.bytes.as_ptr() == first, back == 1);
        assert_eq!(reader.read(&mut out)?, 0);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn large_patch_chains_limit_queued_inputs_and_keep_the_deferred_tag() -> io::Result<()> {
    use super::hybrid::{PATCH, RETAIN};

    let raw = vec![0x73; (1 << 20) + 4096];
    let mut patch = vec![1, 0, 1];
    patch.extend([0; 8]);
    patch.extend(4096u32.to_le_bytes());
    patch.push(0);
    patch.extend(&raw[4096..]);
    let mut wire = crate::indexed::V6.to_vec();
    let mut index = Vec::new();
    let mut checksum = crc32fast::Hasher::new();
    for i in 0..7 {
        let (kind, payload) = if i == 0 { (RAW, &raw) } else { (PATCH, &patch) };
        let frame = Frame {
            raw: raw.len() as u32,
            packed: payload.len() as u32,
            crc: crc32fast::hash(&raw),
        };
        wire.push(kind | RETAIN);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(payload);
        checksum.update(&raw);
        index.push(frame);
    }
    wire.push(END);
    wire.extend(checksum.total_len().to_le_bytes());
    wire.extend(checksum.finalize().to_le_bytes());

    let mut reader = Decoder::open(wire.as_slice(), 8, Some(index), 128)?;
    let mut out = vec![0; raw.len()];
    reader.read_exact(&mut out)?;
    assert_eq!(out, raw);
    assert_eq!(reader.pending.len(), 2);
    assert_eq!(reader.deferred_tag, Some(PATCH | RETAIN));
    for _ in 1..7 {
        reader.read_exact(&mut out)?;
        assert_eq!(out, raw);
    }
    assert_eq!(reader.read(&mut out)?, 0);
    Ok(())
}

#[cfg(test)]
#[test]
fn zstd_slot_reuse_checks_exact_output_and_crc() -> io::Result<()> {
    let mut block = Block::new()?;
    for n in [65537, 65537, 1024, 65538] {
        let bytes = vec![n as u8; n];
        block.kind = ZSTD;
        block.len = n;
        block.crc = crc32fast::hash(&bytes);
        block.payload = zstd::bulk::compress(&bytes, 1)?;
        block.packed = block.payload.len();
        block = block.decode()?;
        assert_eq!(block.bytes, bytes);
    }
    // Oversize output must fail even when the recycled slot has room.
    block.len -= 1;
    block.crc = crc32fast::hash(&block.bytes[..block.len]);
    assert!(block.decode().is_err());
    let bytes = vec![42; 65536];
    let payload = zstd::bulk::compress(&bytes, 1)?;
    let crc = crc32fast::hash(&bytes);
    assert!(decode_cached(ZSTD, &payload, bytes.len(), crc ^ 1).is_err());
    assert!(decode_cached(ZSTD, &payload, bytes.len() + 1, crc).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn queue_accounts_for_both_buffers_history_and_active_models() {
    for threads in [1, 2, 5, 8, 16] {
        for budget in [64, 80, 96, 128, 192, 256, 512] {
            for size in [1, 65537, BLOCK, 3 << 20, LARGE] {
                let plan = Limits::new(threads, budget, size);
                let frame = size.next_multiple_of(64 << 10);
                assert!((1..=threads.min(8)).contains(&plan.workers));
                assert!(plan.queue > 0);
                let reserved = frame * super::hybrid::WINDOW;
                assert!(reserved + 2 * frame * plan.queue <= budget << 20);
                assert!(plan.fits(1, 1, 0, 0));
                for n in 1..=2 * plan.workers {
                    for ppmd in 0..=n {
                        let active = ppmd.min(plan.workers);
                        let models = active * super::dense::MODEL as usize
                            + (n.min(plan.workers) - active) * (frame + (64 << 10));
                        assert_eq!(
                            plan.fits(n, ppmd, n - ppmd, 0),
                            reserved + 2 * frame * n + models <= budget << 20
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn largest_ordinary_frames_limit_live_buffers_without_limiting_smaller_frames() {
    let large = Limits::new(8, 0, LARGE);
    assert_eq!(large.workers, 8);
    assert_eq!(large.queue, 4);
    assert_eq!(Limits::new(2, 0, LARGE).queue, 3);
    assert_eq!(Limits::new(8, 48, LARGE).queue, 2);
    assert_eq!(Limits::new(8, 0, 3 << 20).queue, 8);
    assert_eq!(Limits::new(8, 0, BLOCK).queue, 9);
}

#[cfg(test)]
#[test]
fn dense_queue_balances_dictionary_size_and_peak_memory() {
    let pending = (0..6)
        .map(|_| Pending {
            kind: super::dense::LZMA,
            references: 0,
            ready: None,
        })
        .collect();
    let large = Limits::new(8, 128, LARGE);
    assert!(large.admits(&pending, super::dense::LZMA, super::hybrid::WINDOW));
    assert!(!large.admits(&pending, super::dense::PPMD, super::hybrid::WINDOW));
    assert!(large.admits(&pending, super::dense::PPMD, 0));
    let small = Limits::new(8, 128, 768 << 10);
    assert!(!small.admits(&pending, super::dense::LZMA, super::hybrid::WINDOW));
}

#[cfg(test)]
#[test]
fn completed_dense_slots_only_refund_discarded_payloads() -> io::Result<()> {
    use super::dense::{LZMA, PPMD};
    let limits = Limits::new(8, 128, LARGE);
    let mut pending = (0..3)
        .map(|_| Pending {
            kind: PPMD,
            references: 0,
            ready: None,
        })
        .collect::<VecDeque<_>>();
    for _ in 0..7 {
        let mut block = Block::new()?;
        block.kind = LZMA;
        block.payload = vec![0; 8];
        pending.push_back(Pending {
            kind: LZMA,
            references: 0,
            ready: Some(Ok(block)),
        });
    }
    assert!(!limits.admits(&pending, LZMA, 0));
    for slot in pending.iter_mut().skip(3) {
        slot.ready.as_mut().unwrap().as_mut().unwrap().payload = Vec::new();
    }
    assert!(limits.admits(&pending, LZMA, 0));
    assert!(!limits.admits(&pending, PPMD, 0));
    assert!(!limits.admits(&pending, LZMA, super::hybrid::WINDOW));
    Ok(())
}

#[cfg(test)]
#[test]
fn finished_models_release_memory_before_ordered_output() -> io::Result<()> {
    let mut reader = Decoder::new(&MAGIC[..])?;
    reader.limits = Limits::new(8, 64, LARGE);
    let kind = super::dense::PPMD;
    reader.pending = (0..2)
        .map(|_| Pending {
            kind,
            references: 0,
            ready: None,
        })
        .collect();
    reader.next_id = 11;
    assert!(!reader.limits.admits(&reader.pending, kind, 0));
    reader.finished.0.send((10, Ok(Block::new()?))).unwrap();
    reader.collect_one()?;
    // Two active models now fit with three pairs of buffers and one
    // retained frame. Three retained frames exceed the same budget.
    assert!(reader.limits.admits(&reader.pending, kind, 1));
    assert!(!reader.limits.admits(&reader.pending, kind, 3));
    assert!(reader.pending[0].ready.is_none());
    reader.finished.0.send((9, Err(invalid()))).unwrap();
    reader.collect_one()?;
    assert!(matches!(reader.pending[0].ready, Some(Err(_))));
    assert!(matches!(reader.pending[1].ready, Some(Ok(_))));
    Ok(())
}

#[cfg(test)]
#[test]
fn compact_batches_respect_worker_and_buffer_limits() {
    let frame = Frame {
        raw: 256 << 10,
        packed: 128 << 10,
        crc: 0,
    };
    let set = [frame; 12];
    for (budget, expected) in [(64, 3), (128, 4), (256, 8), (0, 8)] {
        let plan = Limits::new(8, budget, frame.raw as usize);
        assert_eq!(plan.compact_models(&set), expected);
        assert_eq!(plan.compact_models(&[frame; 32]), 0);
        assert_eq!(plan.compact_models(&set[..3]), 0);
        assert_eq!(plan.compact_models(&[frame; 33]), 0);
        let huge = Frame {
            raw: u32::MAX,
            packed: u32::MAX,
            ..frame
        };
        assert_eq!(plan.compact_models(&[huge; 4]), 0);
    }
    assert_eq!(
        Limits::new(2, 256, frame.raw as usize).compact_models(&set),
        2
    );
    assert_eq!(Limits::new(8, 256, LARGE).compact_models(&set), 0);
}

#[cfg(test)]
#[test]
fn compact_workers_only_reduce_when_the_tail_fits() -> io::Result<()> {
    let mut jobs = Vec::new();
    for (id, kib) in [8, 16, 32, 48, 128].into_iter().enumerate() {
        let mut block = Block::new()?;
        block.payload.resize(kib << 10, 0);
        block.len = 2 * block.payload.len();
        jobs.push((id as u64, block));
    }
    assert_eq!(compact_workers(8, &jobs), 3);
    assert_eq!(compact_workers(2, &jobs), 2);
    assert_eq!(compact_workers(8, &[]), 0);
    // Equal-cost jobs would need a second round on three workers.
    for (_, block) in &mut jobs {
        block.payload.truncate(8192);
        block.len = 16384;
    }
    assert_eq!(compact_workers(8, &jobs), 5);
    assert_eq!(compact_workers(4, &jobs), 4);
    Ok(())
}

#[cfg(test)]
#[test]
fn queued_patches_wait_for_checked_sources_and_validate_their_own_crc() -> io::Result<()> {
    use super::hybrid::{PATCH, RETAIN};
    // Two interleaved chains. Every patch can run one block ahead, but
    // never before the preceding link in its own chain has been checked.
    let mut wire = crate::indexed::V6.to_vec();
    let mut frames = Vec::new();
    let mut original = Vec::new();
    let mut last_distance = 0;
    for i in 0..18 {
        let raw = vec![i % 2; 8192];
        let (kind, data) = if i < 2 {
            (RAW, raw.clone())
        } else {
            let mut patch = vec![1, 0, 2];
            last_distance = wire.len() + 13 + 2;
            patch.extend([0; 8]);
            patch.extend(8192u32.to_le_bytes());
            patch.push(0);
            (PATCH, patch)
        };
        let frame = Frame {
            raw: raw.len() as u32,
            packed: data.len() as u32,
            crc: crc32fast::hash(&raw),
        };
        wire.push(kind | RETAIN);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(data);
        frames.push(frame);
        original.extend(raw);
    }
    wire.push(END);
    wire.extend((original.len() as u64).to_le_bytes());
    wire.extend(crc32fast::hash(&original).to_le_bytes());
    for workers in [1, 2, 3, 8] {
        let mut reader = Decoder::open(&wire[..], workers, Some(frames.clone()), 64)?;
        let mut out = Vec::new();
        reader.read_to_end(&mut out)?;
        assert_eq!(out, original);
    }
    // A valid distance into the wrong chain must fail the worker's CRC.
    // Zero and out-of-window distances must be rejected too.
    for distance in [3, 0, 9] {
        wire[last_distance] = distance;
        let mut reader = Decoder::open(&wire[..], 4, Some(frames.clone()), 64)?;
        let mut out = Vec::new();
        assert!(reader.read_to_end(&mut out).is_err());
        assert!(original.starts_with(&out));
        assert!(out.len() < original.len());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn queued_tags_release_only_unreachable_history() -> io::Result<()> {
    use super::hybrid::{PATCH, RETAIN, WINDOW};

    // Frame 10 is needed by the patch at 18, exactly at the window boundary.
    // Frame 17 is deliberately not retained, but must count toward distance.
    let mut wire = crate::indexed::V6.to_vec();
    let mut index = Vec::new();
    let mut expected = Vec::new();
    let mut distance = 0;
    for i in 0..21 {
        let back = match i {
            9 => 1,
            18 => WINDOW as u8,
            _ => 0,
        };
        let raw = vec![i - back; 4096];
        let (tag, packed) = if back != 0 {
            let mut patch = vec![1, 0, back];
            patch.extend([0; 8]);
            patch.extend((raw.len() as u32).to_le_bytes());
            patch.push(0);
            distance = wire.len() + 13 + 2;
            (if i == 9 { PATCH | RETAIN } else { PATCH }, patch)
        } else {
            (if i == 17 { RAW } else { RAW | RETAIN }, raw.clone())
        };
        let frame = Frame {
            raw: raw.len() as u32,
            packed: packed.len() as u32,
            crc: crc32fast::hash(&raw),
        };
        wire.push(tag);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(packed);
        index.push(frame);
        expected.extend(raw);
    }
    wire.push(END);
    wire.extend((expected.len() as u64).to_le_bytes());
    wire.extend(crc32fast::hash(&expected).to_le_bytes());
    for workers in [1, 2, 4, 8] {
        let mut reader = Decoder::open(&wire[..], workers, Some(index.clone()), 64)?;
        let mut out = vec![0; 4096 * (WINDOW + 1)];
        reader.read_exact(&mut out[..4096])?;
        let first = reader.current.as_ref().unwrap().bytes.as_ptr();
        reader.read_exact(&mut out[4096..8192])?;
        let second = reader.current.as_ref().unwrap().bytes.as_ptr();
        reader.read_exact(&mut out[8192..])?;
        if workers == 1 {
            // Frame 8 is independent. Its source buffer can come directly
            // from frame 0 before we read any of frame 8's payload.
            assert_eq!(reader.history.len(), WINDOW - 1);
            assert_eq!(reader.current.as_ref().unwrap().bytes.as_ptr(), first);
        }
        if workers == WINDOW {
            // Eight already queued independent frames exclude all history.
            assert!(reader.history.is_empty());
        }
        let tail = out.len();
        out.resize(expected.len(), 0);
        reader.read_exact(&mut out[tail..tail + 4096])?;
        if workers == 1 {
            // Patch 9 copies frame 8, so it can reuse frame 1.
            assert_eq!(reader.current.as_ref().unwrap().bytes.as_ptr(), second);
        }
        reader.read_exact(&mut out[tail + 4096..])?;
        // No further patch is possible, even before consuming the footer.
        assert!(reader.history.is_empty());
        reader.read_to_end(&mut out)?;
        assert_eq!(out, expected);
    }
    wire[distance] += 1;
    let mut invalid = Decoder::open(&wire[..], 8, Some(index), 64)?;
    assert!(invalid.read_to_end(&mut Vec::new()).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn compact_ppm_workers_restore_smaller_frames_and_reject_damage() -> io::Result<()> {
    use std::io::Write;

    let mut wire = crate::indexed::V6.to_vec();
    let mut index = Vec::new();
    let mut expected = Vec::new();
    let mut small = 0;
    // Three lanes at most. Giving each large and small frame the same
    // source within its size class makes the payloads exactly comparable.
    for i in 0..9 {
        let chunk = if i < 3 {
            (0..32768u32)
                .map(|n| ((n.wrapping_mul(1163759) >> 13) & 63) as u8)
                .collect::<Vec<_>>()
        } else {
            b"Small independent frame".repeat(128)
        };
        let mut encoder = ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, super::dense::MODEL)
            .map_err(io::Error::other)?;
        encoder.write_all(&chunk)?;
        let payload = encoder.finish(false)?;
        let frame = Frame {
            raw: chunk.len() as u32,
            packed: payload.len() as u32,
            crc: crc32fast::hash(&chunk),
        };
        wire.push(super::dense::PPMD);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        small = wire.len();
        wire.extend(payload);
        expected.extend(chunk);
        index.push(frame);
    }
    assert!(index[0].packed > 2 * index[3].packed);
    wire.push(END);
    wire.extend((expected.len() as u64).to_le_bytes());
    wire.extend(crc32fast::hash(&expected).to_le_bytes());
    let mut reader = Decoder::open(wire.as_slice(), 3, Some(index.clone()), 64)?;
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    assert_eq!(output, expected);

    wire[small] ^= 1;
    let mut bad = Decoder::open(wire.as_slice(), 3, Some(index), 64)?;
    assert!(bad.read_to_end(&mut Vec::new()).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn compact_batch_preserves_order_patch_history_and_checksums() -> io::Result<()> {
    use super::hybrid::{PATCH, RETAIN};
    use std::io::Write;
    let a = vec![0x47; 8192];
    let b = (0..8192).map(|n| (n * 17) as u8).collect::<Vec<_>>();
    let mut patch = vec![1, 0, 2];
    patch.extend([0; 8]);
    patch.extend((a.len() as u32).to_le_bytes());
    patch.push(0);
    let mut wire = crate::indexed::V6.to_vec();
    let mut index = Vec::new();
    let mut original = Vec::new();
    for (tag, raw) in [
        (super::dense::PPMD | RETAIN, &a),
        (RAW, &b),
        (PATCH, &a),
        (super::dense::PPMD, &b),
    ] {
        let data = match tag {
            RAW => raw.clone(),
            PATCH => patch.clone(),
            _ => {
                let mut writer = ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, super::dense::MODEL)
                    .map_err(io::Error::other)?;
                writer.write_all(raw)?;
                writer.finish(false)?
            }
        };
        let frame = Frame {
            raw: raw.len() as u32,
            packed: data.len() as u32,
            crc: crc32fast::hash(raw),
        };
        wire.push(tag);
        for n in [frame.raw, frame.packed, frame.crc] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend(data);
        original.extend_from_slice(raw);
        index.push(frame);
    }
    wire.push(END);
    wire.extend((original.len() as u64).to_le_bytes());
    wire.extend(crc32fast::hash(&original).to_le_bytes());
    let mut restored = Vec::new();
    let mut reader = Decoder::open(&wire[..], 2, Some(index.clone()), 64)?;
    reader.read_to_end(&mut restored)?;
    assert_eq!(restored, original);
    index[2].crc ^= 1;
    let mut bad = Decoder::open(&wire[..], 2, Some(index.clone()), 64)?;
    assert!(bad.next().is_err());
    assert!(bad.pending.is_empty());
    index[2].crc ^= 1;
    let second = 8 + 13 + index[0].packed as usize + 13;
    wire[second] ^= 1;
    let mut damaged = Decoder::open(&wire[..], 2, Some(index), 64)?;
    assert!(damaged.read_to_end(&mut Vec::new()).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn medium_frames_refill_before_a_slow_head_is_consumed() -> io::Result<()> {
    // The first three jobs fit, but dispatching a fourth requires a model
    // completion. Supply completions in a fixed order without sleep or races.
    let kind = super::dense::PPMD;
    let raw = vec![42; 256 << 10];
    let mut data = Vec::new();
    {
        use std::io::Write;
        let mut writer = ppmd_rust::Ppmd7Encoder::new(&mut data, 8, super::dense::MODEL)
            .map_err(io::Error::other)?;
        writer.write_all(&raw)?;
        writer.finish(false)?;
    }
    let crc = crc32fast::hash(&raw);
    let frame = Frame {
        raw: raw.len() as u32,
        packed: data.len() as u32,
        crc,
    };
    let mut wire = crate::indexed::LAB.to_vec();
    wire.push(kind);
    for n in [frame.raw, frame.packed, crc] {
        wire.extend(n.to_le_bytes());
    }
    wire.extend(data);
    wire.push(END);
    wire.extend((raw.len() as u64 * 4).to_le_bytes());
    wire.extend(crc32fast::hash(&raw.repeat(4)).to_le_bytes());
    let mut reader = Decoder::open(&wire[..], 4, Some(vec![frame; 4]), 64)?;
    for _ in 0..3 {
        reader.expected.as_mut().unwrap().next();
        reader.pending.push_back(Pending {
            kind,
            references: 0,
            ready: None,
        });
        reader.next_id += 1;
    }
    assert!(!reader.limits.admits(&reader.pending, kind, 0));
    for id in [1, 0, 2] {
        let mut block = Block::new()?;
        block.kind = kind;
        block.len = raw.len();
        block.bytes = raw.clone();
        block.crc = crc;
        reader.finished.0.send((id, Ok(block))).unwrap();
    }
    reader.next()?;
    assert_eq!(reader.next_id, 4);
    let mut restored = Vec::new();
    reader.read_to_end(&mut restored)?;
    assert_eq!(restored, raw.repeat(4));
    Ok(())
}

#[cfg(test)]
#[test]
fn cached_frames_require_independent_validated_payloads() -> io::Result<()> {
    let data = b"repeat".repeat(1024);
    let len = data.len();
    let crc = crc32fast::hash(&data);
    let payload = zstd::bulk::compress(&data, 1)?;
    assert_eq!(decode_cached(ZSTD, &payload, len, crc)?, data);
    for kind in [
        RAW,
        super::hybrid::PATCH,
        super::dense::SHUFFLED + 1,
        ZSTD | super::hybrid::RETAIN,
        END,
    ] {
        assert!(decode_cached(kind, &payload, len, crc).is_err());
    }
    for n in [0, 1, payload.len(), len + 1, LARGE + 1] {
        assert!(decode_cached(ZSTD, &payload, n, crc).is_err());
    }
    assert!(decode_cached(ZSTD, &[], len, crc).is_err());
    assert!(decode_cached(ZSTD, &payload, len, crc ^ 1).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn raw_blocks_reuse_one_allocation() -> io::Result<()> {
    let bytes = vec![5; 65536];
    let mut record = (bytes.len() as u32).to_le_bytes().repeat(2);
    record.extend(crc32fast::hash(&bytes).to_le_bytes());
    record.extend_from_slice(&bytes);
    let mut block = Block::new()?;
    for _ in 0..3 {
        block.load(&mut record.as_slice(), RAW, false, true)?;
        block = block.decode()?;
        assert_eq!(block.bytes, bytes);
        assert_eq!(block.payload.capacity(), 0);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn a_deferred_model_tag_survives_draining_mixed_frames() -> io::Result<()> {
    let raw = b"A long repeated phrase for a model. ".repeat(512);
    let mut wire = crate::indexed::LAB.to_vec();
    let mut index = Vec::new();
    let mut packed = vec![];
    let model = super::dense::PPMD;
    {
        use std::io::Write;
        let mut encoder = ppmd_rust::Ppmd7Encoder::new(&mut packed, 8, super::dense::MODEL)
            .map_err(io::Error::other)?;
        encoder.write_all(&raw)?;
        encoder.finish(false)?;
    }
    for i in 0..8 {
        let (tag, data) = if (2..=5).contains(&i) {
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

#[cfg(test)]
#[test]
fn serial_ppm_cache_starts_only_for_longer_streams_and_drops_at_boundaries() -> io::Result<()> {
    use std::io::Write;

    let raw = b"Separate streams in a compact archive. ".repeat(512);
    let mut encoder = ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, super::dense::MODEL)
        .map_err(io::Error::other)?;
    encoder.write_all(&raw)?;
    let packed = encoder.finish(false)?;
    for (count, tail) in [(1, false), (2, false), (3, false), (5, true)] {
        let mut wire = crate::indexed::V6.to_vec();
        let mut index = Vec::new();
        for i in 0..count {
            let (tag, data) = if tail && i == 2 {
                (RAW, &raw)
            } else {
                (super::dense::PPMD, &packed)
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
        let original = raw.repeat(count);
        wire.push(END);
        wire.extend((original.len() as u64).to_le_bytes());
        wire.extend(crc32fast::hash(&original).to_le_bytes());
        let mut serial = Decoder::open(wire.as_slice(), 1, Some(index), 64)?;
        for i in 0..count {
            serial.next()?;
            // The middle RAW frame breaks the run. The two remaining
            // independent streams must not start another cached model.
            assert_eq!(serial.serial_ppm.is_some(), count >= 3 && i < 2);
            assert_eq!(serial.current.as_ref().unwrap().bytes, raw);
        }
        serial.next()?;
        assert!(serial.serial_ppm.is_none());
    }
    Ok(())
}

impl<R: Read> Read for Decoder<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        self.ensure_current()?;
        let Some(block) = &self.current else {
            return Ok(0);
        };
        let n = (block.bytes.len() - self.pos).min(out.len());
        out[..n].copy_from_slice(&block.bytes[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
