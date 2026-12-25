use super::{BLOCK, DELTA16, END, MAGIC, RAW, ROWS, SHUFFLE, ZSTD, delta, rows, shuffle};
use crate::indexed::Frame;
use std::{
    collections::VecDeque,
    io::{self, Write},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
};

type Compressor = zstd::bulk::Compressor<'static>;

fn compressor(level: i32, serial: bool) -> io::Result<Compressor> {
    let mut encoder = Compressor::new(level)?;
    // The QFold block header already specifies the exact output length.
    encoder.set_parameter(zstd::zstd_safe::CParameter::ContentSizeFlag(false))?;
    if level == 4 && serial {
        // Use a longer minimum match on the compact double-fast path.
        encoder.set_parameter(zstd::zstd_safe::CParameter::MinMatch(6))?;
    }
    Ok(encoder)
}

fn ready(slot: &mut Option<Compressor>, level: i32) -> io::Result<&mut Compressor> {
    match slot {
        Some(encoder) => Ok(encoder),
        None => Ok(slot.insert(compressor(level, false)?)),
    }
}

// Delta and shuffle preserve input length. When plain Zstd expanded the
// frame, RAW is already backed by the original input, so its rejected
// output can hold the next trial instead of allocating a fourth buffer.
fn try_transform(
    encoder: &mut Compressor,
    transformed: &[u8],
    stride: Option<u8>,
    packed: &mut Vec<u8>,
) -> io::Result<bool> {
    let best = packed.len().min(transformed.len());
    let stored = best == transformed.len();
    let mut candidate = if stored {
        let mut buffer = std::mem::take(packed);
        buffer.clear();
        buffer.reserve_exact(zstd::zstd_safe::compress_bound(transformed.len()));
        encoder.compress_to_buffer(transformed, &mut buffer)?;
        buffer
    } else {
        encoder.compress(transformed)?
    };
    let wins = candidate.len() + usize::from(stride.is_some()) < best;
    if wins && let Some(stride) = stride {
        candidate.insert(0, stride);
    }
    if wins || stored {
        *packed = candidate;
    }
    Ok(wins)
}

/// A slot travels with a block until it is written. Its buffers remain in
/// order even when the worker has already started compressing another block.
struct Slot {
    serial: bool,
    restore_overhead: u8,
    hybrid: Option<super::hybrid::Task>,
    retain: bool,
    level: i32,
    constant: Option<(usize, u8)>,
    raw: Arc<Vec<u8>>,
    packed: Vec<u8>,
    encoder: Option<Compressor>,
    kind: u8,
    crc: crc32fast::Hasher,
}

impl Slot {
    fn new(plan: &Plan, position: usize, raw: Vec<u8>) -> io::Result<Self> {
        let level = plan.level_for(position);
        // Keep per-slot settings on short mixed-level plans. A dedicated
        // single-level pool can instead reuse a workspace on each worker.
        let encoder = (plan.workers == 1 || plan.first_level != plan.later_level)
            .then(|| compressor(level, plan.workers == 1))
            .transpose()?;
        Ok(Self {
            serial: plan.workers == 1,
            hybrid: None,
            restore_overhead: 0,
            retain: false,
            level,
            constant: None,
            raw: Arc::new(raw),
            packed: Vec::new(),
            encoder,
            kind: RAW,
            crc: crc32fast::Hasher::new(),
        })
    }

    // The rolling window may outlive the worker. Never clone a retained
    // frame just to overwrite it with unrelated input.
    fn writable(&mut self) -> &mut Vec<u8> {
        if Arc::strong_count(&self.raw) > 1 {
            self.raw = Arc::default();
        }
        Arc::make_mut(&mut self.raw)
    }

    fn on_worker(mut self, cache: Option<std::sync::Arc<super::Cache>>) -> io::Result<Self> {
        if self.encoder.is_some() {
            return self.with_checkpoint(cache);
        }
        // This archive owns its Rayon threads. Release their workspaces when
        // the pool exits, and never park them on queued or completed slots.
        thread_local! {
            static WORKSPACE: std::cell::Cell<Option<Compressor>> = const { std::cell::Cell::new(None) };
        }
        WORKSPACE.with(|workspace| {
            self.encoder = workspace.take();
            let mut done = self.with_checkpoint(cache)?;
            workspace.set(done.encoder.take());
            // A retained raw frame already occupies the input buffer. Free
            // its rejected trial before it waits behind slower ordered writes.
            if done.retain && done.kind == RAW && matches!(done.level, 3..=5) {
                done.packed = Vec::new();
            }
            Ok(done)
        })
    }

    fn with_checkpoint(mut self, cache: Option<std::sync::Arc<super::Cache>>) -> io::Result<Self> {
        // Frames using the rolling window are context dependent. Never let
        // an earlier job override the current search for a better patch.
        let Some(cache) = cache.filter(|_| !self.retain) else {
            return self.compress();
        };
        let path = cache.key(&self.raw, self.level, self.restore_overhead);
        if let Some((kind, payload)) = cache.lookup(&path, &self.raw)? {
            self.crc.reset();
            self.crc.update(&self.raw);
            self.kind = kind;
            self.hybrid = None;
            self.constant = None;
            self.packed = payload;
            return Ok(self);
        }
        let slot = self.compress()?;
        if slot.kind != RAW && slot.kind != super::hybrid::PATCH {
            cache.save(&path, slot.kind, &slot.packed)?;
        }
        Ok(slot)
    }

    fn compress(mut self) -> io::Result<Self> {
        let raw = self.raw.as_slice();
        if self.hybrid.is_some() {
            // Large sparse files can contain thousands of identical fill
            // frames. Only reuse this slot's own independent payload and CRC
            // after checking every byte, never just a sample or a hash.
            let fill = (raw.len() >= 256 << 10 && !self.retain && raw[1..] == raw[..raw.len() - 1])
                .then(|| (raw.len(), raw[0]));
            if fill.is_some() && self.constant == fill && self.kind != super::hybrid::PATCH {
                self.hybrid = None;
                return Ok(self);
            }
            self.constant = fill;
        }
        self.crc.reset();
        self.crc.update(raw);
        if self.level == 12
            && let Some(task) = self.hybrid.take()
        {
            // Dense replaces the output vector with its winning candidate.
            // Release the prior payload before allocating any model memory.
            self.packed = Vec::new();
            self.kind = super::dense::encode(raw, &mut self.packed, self.restore_overhead)?;
            let best = if self.kind == RAW {
                raw.len()
            } else {
                self.packed.len()
            };
            if let Some(patch) = task.smaller_patch(best)? {
                self.kind = super::hybrid::PATCH;
                self.packed = patch;
            }
            // Dense and Balanced share the same bytes, CRC and history. Compare
            // complete payloads, including patch commands, without advancing the
            // history or passing the level-12 workspace to a level-3 search.
            let dense_kind = self.kind;
            let dense = std::mem::take(&mut self.packed);
            // A compressed dense winner uses only its saved payload and CRC.
            // Let the branch trial transform unshared input in place, keeping
            // a separate reference only if dense could still emit raw bytes.
            let original = (dense_kind == RAW).then(|| Arc::clone(&self.raw));
            let dense_len = if dense_kind == RAW {
                raw.len()
            } else {
                dense.len()
            };
            // Another Zstd search can still overtake a Zstd payload.
            let goal = if dense_kind == ZSTD {
                usize::MAX
            } else {
                dense_len
            };
            self.level = 3;
            self.hybrid = Some(task.into_balanced());
            self.encoder = None;
            let mut slot = self.standard(Some(goal))?;
            slot.level = 12;
            if let Some(original) = original {
                slot.raw = original;
            }
            let trial_len = if slot.kind == RAW {
                slot.raw.len()
            } else {
                slot.packed.len()
            };
            if dense_len < trial_len {
                slot.kind = dense_kind;
                slot.packed = dense;
            }
            // Discard the trial workspace before the next dense model starts.
            slot.encoder = None;
            return Ok(slot);
        }
        self.standard(None)
    }

    // Small passes the size its denser models reached and goes by size alone.
    // Balanced also looks at the time to restore.
    fn standard(mut self, small: Option<usize>) -> io::Result<Self> {
        use super::hybrid::Search;
        if let Some(task) = &self.hybrid
            && task.direct_words(&self.raw, &mut self.packed, &mut self.encoder)?
        {
            self.hybrid = None;
            self.kind = ZSTD;
            return Ok(self);
        }
        let tune = self.hybrid.is_some() && matches!(self.level, 3..=5);
        let mut done = self.standard_inner()?;
        if !tune {
            return Ok(done);
        }
        // Starting more than an eighth behind a model, these searches have
        // hardly ever caught up. Groups can, and are quick to rule out.
        let behind = |slot: &Self| {
            small.is_some_and(|best| slot.payload().len() * 8 > best.saturating_mul(9))
        };
        // Level 3's ordinary context is idle while another search allocates
        // its own workspace. Keep it for cheap frames that skip them all.
        // Mixed-level plans keep their level-5 slots.
        let release = |idle: &mut Option<Compressor>| {
            if done.level == 3 {
                *idle = None;
            }
        };
        let choose =
            |slot: &Self| Search::choose(slot.kind, slot.level, &slot.raw, slot.packed.len());
        let mut search = choose(&done);
        if search == Some(Search::Packet) {
            // This one is short, so run it first. Groups have to beat it.
            if !behind(&done) {
                release(&mut done.encoder);
                super::hybrid::binary_trial(&done.raw, &mut done.packed, !done.serial)?;
            }
            search = None;
        }
        if matches!(done.kind, RAW | ZSTD | SHUFFLE)
            && super::hybrid::regroup(&done.raw, done.kind, &mut done.packed, || {
                // A used encoder still has the match settings of an earlier
                // frame, so start with a new one.
                release(&mut done.encoder);
                compressor(done.level, false)
            })?
        {
            done.kind = SHUFFLE;
            search = choose(&done);
        }
        // Small has denser models for tables.
        if done.kind == super::hybrid::PACKED_ROWS && small.is_none() && done.raw.len() >= 64 << 10
        {
            release(&mut done.encoder);
            if super::hybrid::plain_table(&done.raw, &mut done.packed)? {
                // A deeper search would save about a tenth more, but take
                // several times as long as the whole frame did so far.
                done.kind = ZSTD;
                return Ok(done);
            }
        }
        if let Some(search) = search
            && !behind(&done)
        {
            release(&mut done.encoder);
            search.run(
                &mut done.raw,
                &mut done.packed,
                done.kind == SHUFFLE,
                !done.serial,
            )?;
        }
        Ok(done)
    }

    fn standard_inner(mut self) -> io::Result<Self> {
        let raw = self.raw.as_slice();
        self.packed.clear();
        let bound = zstd::zstd_safe::compress_bound(raw.len());
        if self.packed.capacity() < bound {
            // A bounded trial can return a smaller allocation. Release it
            // before reserving instead of reallocating stale frame bytes.
            self.packed = Vec::new();
            self.packed.reserve_exact(bound);
        }
        let encoder = ready(&mut self.encoder, self.level)?;
        let balanced = self.hybrid.is_some() && matches!(self.level, 3..=5);
        let mut patch = None;
        if let Some(task) = self.hybrid.take() {
            let result = task.encode(raw, encoder, &mut self.packed, &mut patch, self.serial)?;
            // Matching has finished. Do not pin prior frames during the
            // independent transforms or the new frame's ordered write.
            drop(task);
            if let Some(kind) = result {
                self.kind = kind;
                if balanced && kind == ZSTD && super::hybrid::refine_numeric(raw, &mut self.packed)?
                {
                    self.kind = SHUFFLE;
                }
                return Ok(self);
            }
            if balanced && super::branch::promising(raw) {
                // Transform unshared input in place. History needs the
                // original bytes, so keep any scratch copy local to this call.
                let mut scratch;
                let input = match Arc::get_mut(&mut self.raw) {
                    Some(input) => input,
                    None => {
                        scratch = self.raw.as_ref().clone();
                        &mut scratch
                    }
                };
                // Mixed-level plans keep their level-4 and level-5 encoders.
                let mut none = None;
                let idle = if self.level == 3 {
                    &mut self.encoder
                } else {
                    &mut none
                };
                if super::hybrid::pack_code(input, &mut self.packed, idle)? {
                    self.kind = super::hybrid::BRANCH;
                    return Ok(self.with_patch(patch));
                }
            }
        }
        let raw = self.raw.as_slice();
        let encoder = ready(&mut self.encoder, self.level)?;
        encoder.compress_to_buffer(raw, &mut self.packed)?;
        self.kind = if self.packed.len() < raw.len() {
            ZSTD
        } else {
            RAW
        };
        let best = self.packed.len().min(raw.len());
        let mut wrapped_rows = None;
        // When a block already compresses to <1%, another pass rarely pays.
        if best * 100 > raw.len() {
            // A short binary block can pass the row probe even when
            // numeric prediction fails. Still try the binary transforms.
            if rows::promising(raw, best)
                && let Some(candidate) = rows::encode(raw)
            {
                // Repeated prose between tables is literal in the row stream.
                // Its wrapped form can still beat the final text search.
                if balanced
                    && candidate.len() >= 1024
                    && candidate.len() <= raw.len()
                    && (candidate.len() < best || rows::worth_wrapping(raw, candidate.len()))
                {
                    wrapped_rows = rows::pack_smaller(&candidate, best.min(candidate.len()))?;
                }
                if candidate.len() < best {
                    if let Some(packed) = wrapped_rows {
                        self.kind = super::hybrid::PACKED_ROWS;
                        self.packed = packed;
                    } else {
                        self.kind = ROWS;
                        self.packed.clear();
                        self.packed.extend_from_slice(&candidate);
                    }
                    return Ok(self.with_patch(patch));
                }
            }
            if delta::promising(raw) {
                let transformed = delta::forward(raw);
                if try_transform(encoder, &transformed, None, &mut self.packed)? {
                    self.kind = DELTA16;
                }
            } else if let Some(stride) = shuffle::detect(raw) {
                let transformed = shuffle::forward(raw, stride);
                if try_transform(encoder, &transformed, Some(stride as u8), &mut self.packed)? {
                    self.kind = SHUFFLE;
                }
            }
        }
        if balanced && self.kind == ZSTD {
            if self.level == 3 {
                super::hybrid::refine_text(raw, &mut self.packed)?;
            }
            if super::hybrid::refine_numeric(raw, &mut self.packed)? {
                self.kind = SHUFFLE;
            }
        }
        // A wrapped candidate already beat raw bytes. A rejected transform
        // can leave scratch bytes in packed when the original still wins.
        if let Some(rows) = wrapped_rows
            && (self.kind == RAW || rows.len() < self.packed.len())
        {
            self.kind = super::hybrid::PACKED_ROWS;
            self.packed = rows;
        }
        Ok(self.with_patch(patch))
    }

    fn with_patch(mut self, patch: Option<Vec<u8>>) -> Self {
        let best = if self.kind == RAW {
            self.raw.len()
        } else {
            self.packed.len()
        };
        if let Some(candidate) = patch
            && candidate.len() < best
        {
            self.kind = super::hybrid::PATCH;
            self.packed = candidate;
        }
        self
    }

    /// Leave a finished frame with nothing but its payload while it waits
    /// for earlier ones. The full-size buffers can take the next frame.
    fn park(&mut self) -> Self {
        let mut raw = Arc::default();
        let mut packed = Vec::new();
        if self.kind == RAW {
            std::mem::swap(&mut raw, &mut self.raw);
            self.constant = None;
        } else if self.packed.len() * 2 > self.packed.capacity() {
            // A nearly full buffer is cheaper to replace than to copy.
            std::mem::swap(&mut packed, &mut self.packed);
            self.constant = None;
        } else {
            packed.reserve_exact(self.packed.len());
            packed.extend_from_slice(&self.packed);
        }
        Self {
            serial: self.serial,
            restore_overhead: 0,
            hybrid: None,
            retain: self.retain,
            level: self.level,
            constant: None,
            raw,
            packed,
            encoder: None,
            kind: self.kind,
            crc: self.crc.clone(),
        }
    }

    fn held(&self) -> usize {
        self.raw.capacity() + self.packed.capacity()
    }

    fn payload(&self) -> &[u8] {
        if self.kind == RAW {
            &self.raw
        } else {
            &self.packed
        }
    }

    // A parked frame has given its input away, so take the length from the
    // checksum, which has seen every byte.
    fn raw_len(&self) -> u32 {
        self.crc.total_len() as u32
    }

    fn emit(&mut self, out: &mut dyn Write, checksum: &mut crc32fast::Hasher) -> io::Result<()> {
        let payload = self.payload();
        let tag = self.kind;
        let tag = if self.retain {
            tag | super::hybrid::RETAIN
        } else {
            tag
        };
        out.write_all(&[tag])?;
        out.write_all(&self.raw_len().to_le_bytes())?;
        out.write_all(&(payload.len() as u32).to_le_bytes())?;
        out.write_all(&self.crc.clone().finalize().to_le_bytes())?;
        out.write_all(payload)?;
        checksum.combine(&self.crc);
        Ok(())
    }
}

pub(crate) const COMPACT_LIMIT: u64 = 768 << 10;

struct Plan {
    size: usize,
    workers: usize,
    first_level: i32,
    later_level: i32,
}

impl Plan {
    fn new(level: i32, threads: usize, bytes: u64) -> Self {
        // Keep a short file's history together. Allow room for TAR headers,
        // padding and the end marker. Extra metadata can still spill safely.
        let compact = bytes <= COMPACT_LIMIT;
        let target = if compact {
            bytes + 4096
        } else if level >= 10 {
            // Size-first mode keeps up to 2 MiB of related bytes together.
            // Account for TAR framing without exceeding the reader limit.
            bytes.saturating_add(4096).min(BLOCK as u64)
        } else {
            bytes.div_ceil(8).clamp(256 << 10, BLOCK as u64)
        };
        let size = (target as usize).next_multiple_of(64 << 10);
        let blocks = bytes.div_ceil(size as u64);
        let workers = threads.min(blocks.clamp(1, 16) as usize);
        // Spend spare CPU on a deeper search when balanced mode can finish
        // the selection in just a few waves of parallel blocks.
        let first_level = if level == 3 && compact {
            // The cost of a deeper search is bounded on very short inputs.
            if bytes <= 32 << 10 {
                11
            } else if bytes <= 192 << 10 {
                5
            } else {
                4
            }
        } else if level == 3 && workers >= 4 {
            match blocks.div_ceil(workers as u64) {
                1..=2 => 5,
                3..=4 => 4,
                _ => 3,
            }
        } else {
            level
        };
        // One extra wave overlaps compression with the producer. High levels
        // use larger contexts so cap their number more aggressively.
        let workers = if first_level >= 10 {
            workers.min(4)
        } else {
            workers
        };
        // Compress a second wave at the base level so the last few jobs
        // overlap with the first wave's deeper search. Other presets keep
        // their original level throughout the stream.
        let later_level = if first_level == 5 && blocks > workers as u64 {
            level
        } else {
            first_level
        };
        Self {
            size,
            workers,
            first_level,
            later_level,
        }
    }

    fn level_for(&self, position: usize) -> i32 {
        if position < self.workers {
            self.first_level
        } else {
            self.later_level
        }
    }
}

/// Compress an already framed short TAR in its source buffer. This uses the
/// same plan, filters, headers and CRCs as streaming, with no additional copy.
pub(crate) fn single(out: &mut dyn Write, level: i32, bytes: u64, raw: Vec<u8>) -> io::Result<()> {
    let plan = Plan::new(level, 1, bytes);
    debug_assert!(!raw.is_empty() && raw.len() <= plan.size);
    // Keep one idle compressor for repeated small jobs. Take it out before
    // doing any work so overlapping jobs never wait for each other.
    static CACHE: std::sync::Mutex<Option<(i32, Slot)>> = std::sync::Mutex::new(None);
    let reuse = level == 3 && bytes <= 192 << 10;
    let cached = if reuse {
        CACHE
            .try_lock()
            .ok()
            .and_then(|mut c| c.take())
            .filter(|(l, _)| *l == plan.first_level)
    } else {
        None
    };
    let mut slot = if let Some((_, mut slot)) = cached {
        slot.raw = Arc::new(raw);
        slot
    } else {
        Slot::new(&plan, 0, raw)?
    };
    slot = slot.compress()?;
    let mut checksum = crc32fast::Hasher::new();
    out.write_all(MAGIC)?;
    slot.emit(out, &mut checksum)?;
    if reuse && let Ok(mut c) = CACHE.try_lock() {
        slot.raw = Arc::default();
        slot.packed.clear();
        *c = Some((plan.first_level, slot));
    }
    finish(out, checksum)
}

fn finish(out: &mut dyn Write, checksum: crc32fast::Hasher) -> io::Result<()> {
    out.write_all(&[END])?;
    out.write_all(&checksum.total_len().to_le_bytes())?;
    out.write_all(&checksum.finalize().to_le_bytes())
}

pub(crate) fn encode(
    out: &mut dyn Write,
    level: i32,
    threads: usize,
    bytes: u64,
    version: u8,
    fill: impl FnOnce(&mut Encoder<'_>) -> anyhow::Result<()>,
) -> anyhow::Result<Vec<Frame>> {
    encode_tracked(out, level, threads, bytes, version, None, fill)
}

/// A seekable stage can postpone setting RETAIN until a patch really uses
/// the frame. Record just one tag per frame. Streaming and encrypted outputs
/// keep the original conservative tags and need no second pass.
pub(crate) fn encode_tracked<'a>(
    out: &'a mut dyn Write,
    level: i32,
    threads: usize,
    bytes: u64,
    version: u8,
    tags: Option<&'a mut Vec<u8>>,
    fill: impl FnOnce(&mut Encoder<'_>) -> anyhow::Result<()>,
) -> anyhow::Result<Vec<Frame>> {
    let plan = Plan::new(level, threads, bytes);
    // Long balanced jobs have enough parallel waves to amortize larger frames.
    let plan = if version == 6 && level == 12 {
        Plan {
            size: if threads == 1 {
                super::BLOCK
            } else {
                super::LARGE
            },
            ..plan
        }
    } else if version == 6 && bytes >= 96 << 20 && level == 3 {
        Plan {
            size: if bytes >= 256 << 20 {
                super::LARGE
            } else {
                3 << 20
            },
            ..plan
        }
    } else {
        plan
    };
    let workers = plan.workers;
    let pool = if workers > 1 {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()?,
        )
    } else {
        None
    };
    out.write_all(match version {
        6 => crate::indexed::V6,
        5 => super::V5,
        4 => super::V4,
        3 => super::V3,
        _ => MAGIC,
    })?;
    let mut writer = Encoder {
        tags,
        checkpoint: None,
        restore_overhead: 0,
        out,
        pool,
        // About eight frames let a small archive open on several cores.
        share: (bytes / 8).clamp(1 << 20, super::LARGE as u64) as usize,
        // Keep larger frames inside a smaller queue. Leave enough ready
        // work to tolerate uneven frame costs and output stalls.
        limit: if version == 6 && level == 12 {
            workers + 1
        } else if version == 6 && bytes >= 256 << 20 && level == 3 {
            // Large Balanced slots already carry up to 8 MiB of buffers.
            // Leave space for the rolling index and concurrent text searches.
            large_slot_limit(workers)
        } else if version == 6 && bytes >= 96 << 20 && level == 3 {
            workers + workers.div_ceil(2)
        } else if version == 6 && level == 3 && plan.first_level == plan.later_level {
            // Each short Balanced slot can touch both full buffers during a
            // shuffle. Keep two spare slots for uneven work, not a full wave.
            // Mixed-level plans need their original slot order on reuse.
            workers + workers.min(2)
        } else {
            workers * 2
        },
        plan,
        pending: VecDeque::new(),
        written: 0,
        running: 0,
        spare: VecDeque::new(),
        parked: 0,
        finished: mpsc::channel(),
        failed: None,
        retained_mask: 0,
        current: None,
        part: 0,
        quick: None,
        recycled: None,
        history: (version == 6).then(super::hybrid::History::default),
        frames: (version >= 5).then(Vec::new),
        checksum: crc32fast::Hasher::new(),
    };
    fill(&mut writer)?;
    writer.flush()?;
    finish(writer.out, writer.checksum)?;
    Ok(writer.frames.unwrap_or_default())
}

type Finished = (usize, io::Result<Slot>);

pub(crate) struct Encoder<'a> {
    tags: Option<&'a mut Vec<u8>>,
    pub(crate) restore_overhead: u8,
    pub(crate) checkpoint: Option<std::sync::Arc<super::Cache>>,
    out: &'a mut dyn Write,
    plan: Plan,
    pool: Option<rayon::ThreadPool>,
    limit: usize,
    // Frames in flight, oldest first. An entry stays empty while its worker
    // runs. The oldest entry is frame number written since the last flush.
    pending: VecDeque<Option<io::Result<Slot>>>,
    written: usize,
    running: usize,
    // Slots without a frame, and the bytes of finished frames that wait for
    // a slower one before them.
    spare: VecDeque<Slot>,
    parked: usize,
    finished: (Sender<Finished>, Receiver<Finished>),
    // The first error is final. Writers above this one can still send their
    // buffered bytes while it travels up, and must not start more work.
    failed: Option<String>,
    retained_mask: u8,
    current: Option<Slot>,
    // Where the last file or run of short files in the current frame starts,
    // or zero if nothing comes before it.
    part: usize,
    // A quick pass over the frame up to there, if one was needed.
    quick: Option<super::dense::Quick>,
    // The longest frame that files from 64 KiB on may share.
    share: usize,
    // Keep the last serial slot initialized for direct reads. Only current
    // contains input waiting to be submitted, including across flushes.
    recycled: Option<Slot>,
    history: Option<super::hybrid::History>,
    frames: Option<Vec<Frame>>,
    checksum: crc32fast::Hasher,
}

fn large_slot_limit(workers: usize) -> usize {
    if workers >= 6 { workers } else { workers + 1 }
}

impl Encoder<'_> {
    // Choose the existing 4 MiB v6 layout before accepting the first byte.
    // The reference distance stays at eight blocks and the usual large-job
    // queue cap still applies.
    pub(crate) fn widen_history(&mut self) {
        debug_assert!(self.history.is_some() && self.current.is_none() && self.pending.is_empty());
        self.plan.size = super::LARGE;
        self.limit = large_slot_limit(self.plan.workers);
    }

    fn check(&self) -> io::Result<()> {
        match &self.failed {
            Some(message) => Err(io::Error::other(message.as_str())),
            None => Ok(()),
        }
    }

    /// Small calls this before a file of at least 64 KiB, with the room it
    /// needs, and after it. Such a file starts a new frame unless it resembles
    /// what the current one holds.
    pub(crate) fn divide(&mut self, next: u64) -> io::Result<()> {
        self.place_part()?;
        let filled = self.filled();
        if filled as u64 + next > self.share.min(self.plan.size) as u64 {
            return self.submit();
        }
        self.part = filled;
        Ok(())
    }

    fn filled(&self) -> usize {
        self.current.as_ref().map_or(0, |slot| slot.raw.len())
    }

    /// Keep the last part in the frame if a quick pass needs at least 1% less
    /// for it there. Ask for 5% if the numbers in it have another layout, since
    /// a frame can only group its bytes in one way. Otherwise move the part to
    /// a frame of its own.
    fn place_part(&mut self) -> io::Result<()> {
        let start = self.part;
        let Some(slot) = self.current.as_ref().filter(|_| start > 0) else {
            return Ok(());
        };
        let (before, part) = slot.raw.split_at(start);
        if part.is_empty() {
            return Ok(());
        }
        let mut alone = None;
        if slot.raw.len() <= self.share {
            let mut stream = match self.quick.take() {
                Some(stream) => stream,
                None => {
                    let mut stream = super::dense::Quick::new()?;
                    stream.add(before)?;
                    stream
                }
            };
            let mut own = super::dense::Quick::new()?;
            let alike = super::dense::layout(before) == super::dense::layout(part);
            let most = if alike { 99 } else { 95 };
            if stream.add(part)? * 100 <= own.add(part)? * most {
                self.quick = Some(stream);
                return Ok(());
            }
            alone = Some(own);
        }
        let part = self.buffer()?.split_off(start);
        self.submit()?;
        self.buffer()?.extend_from_slice(&part);
        self.quick = alone;
        Ok(())
    }

    pub(crate) fn submit(&mut self) -> io::Result<()> {
        self.part = 0;
        self.quick = None;
        self.check()?;
        let Some(slot) = self.current.take() else {
            return Ok(());
        };
        if slot.raw.is_empty() {
            return Ok(());
        }
        let slot = if let Some(history) = &mut self.history {
            let mut slot = slot;
            let task = history.prepare_shared(&slot.raw, slot.level);
            slot.retain = task.retain();
            slot.restore_overhead = self.restore_overhead;
            slot.hybrid = Some(task);
            slot
        } else {
            slot
        };
        if let Some(pool) = &self.pool {
            // One bit per history entry, newest in the low bit.
            const _: () = assert!(super::hybrid::WINDOW == u8::BITS as usize);
            self.retained_mask = self.retained_mask << 1 | u8::from(slot.retain);
            let position = self.written + self.pending.len();
            let tx = self.finished.0.clone();
            let cache = self.checkpoint.clone();
            // Every job reports back. Rayon ends the process if one panics.
            pool.spawn_fifo(move || {
                let _ = tx.send((position, slot.on_worker(cache)));
            });
            self.pending.push_back(None);
            self.running += 1;
        } else {
            let mut done = slot.with_checkpoint(self.checkpoint.clone())?;
            self.emit(&mut done)?;
            self.recycled = Some(done);
        }
        Ok(())
    }

    /// Block until any worker finishes a frame, then file it.
    fn wait(&mut self) -> io::Result<()> {
        // This side keeps a sender, so an idle channel would never close.
        let done = (self.running > 0)
            .then(|| self.finished.1.recv().ok())
            .flatten()
            .ok_or_else(|| io::Error::other("QF worker stopped"))?;
        self.settle(done)
    }

    fn settle(&mut self, done: Finished) -> io::Result<()> {
        let result = self.file(done);
        if let Err(e) = &result {
            self.failed = Some(e.to_string());
        }
        result
    }

    /// Write a finished frame and any that waited for it. Park a frame that
    /// still has to wait, so a slow one cannot tie up everyone's buffers.
    fn file(&mut self, (position, result): Finished) -> io::Result<()> {
        self.running -= 1;
        let rotate = self.rotates();
        if position > self.written {
            let result = result.map(|mut slot| {
                if rotate {
                    return slot;
                }
                let waiting = slot.park();
                self.parked += waiting.held();
                self.spare.push_back(slot);
                waiting
            });
            self.pending[position - self.written] = Some(result);
            self.trim();
            return Ok(());
        }
        self.pending.pop_front();
        self.written += 1;
        let mut slot = result?;
        self.emit(&mut slot)?;
        self.spare.push_back(slot);
        while let Some(Some(_)) = self.pending.front() {
            let next = self.pending.pop_front().flatten().unwrap();
            self.written += 1;
            let mut slot = next?;
            self.emit(&mut slot)?;
            if rotate {
                self.spare.push_back(slot);
            } else {
                self.parked -= slot.held();
            }
        }
        Ok(())
    }

    // Mixed-level plans give each slot its own level and encoder.
    fn rotates(&self) -> bool {
        self.plan.first_level != self.plan.later_level
    }

    /// Count the slots that may take another frame, and free any beyond that.
    /// Waiting payloads share one allowance with the slots' own buffers. Round
    /// them to the nearest slot, so the first short one does not cost a slot.
    fn trim(&mut self) -> usize {
        if self.rotates() {
            return 0;
        }
        let parked = (self.parked + self.plan.size) / (2 * self.plan.size);
        let slots = self.queue_limit().saturating_sub(parked).max(1);
        let free = slots.saturating_sub(self.running);
        self.spare.truncate(free);
        free
    }

    fn emit(&mut self, slot: &mut Slot) -> io::Result<()> {
        if let Some(tags) = &mut self.tags {
            use super::hybrid::{PATCH, RETAIN, WINDOW, dependencies};
            if slot.kind == PATCH {
                let mask = dependencies(slot.payload())?;
                for (i, tag) in tags.iter_mut().rev().take(WINDOW).enumerate() {
                    if mask & (1 << i) != 0 {
                        *tag |= RETAIN;
                    }
                }
            }
            tags.push(slot.kind);
            slot.retain = false;
        }
        if let Some(frames) = &mut self.frames {
            frames.push(Frame {
                raw: slot.raw_len(),
                packed: slot.payload().len() as u32,
                crc: slot.crc.clone().finalize(),
            });
        }
        slot.emit(self.out, &mut self.checksum)
    }

    fn queue_limit(&self) -> usize {
        // A patch trial can overlap an independent encoding. Leave room
        // for residuals and retained inputs instead of adding more slots.
        if self.plan.size == super::LARGE
            && self.plan.first_level == 3
            && self.plan.workers >= 6
            && (self.retained_mask.count_ones() >= 4
                || self.history.as_ref().is_some_and(|h| h.searching_source()))
        {
            // Near-raw blocks can trial a second large stream while the
            // rolling history holds their source data. Cap concurrent trials
            // during a continuous binary run without reducing text workers.
            if self.retained_mask.count_ones() >= 6 {
                return self.limit.min(self.plan.workers.div_ceil(2).max(4));
            }
            return self.limit - if self.plan.workers >= 8 { 2 } else { 1 };
        }
        // Two retained 4 MiB frames already consume one full slot's buffer
        // budget. Ease into the stricter limits above as history fills, and
        // restore the full queue when only one reference remains.
        if self.plan.size == super::LARGE
            && self.plan.first_level == 3
            && self.plan.later_level == 3
            && self.plan.workers >= super::hybrid::WINDOW
            && self.retained_mask.count_ones() >= 2
        {
            return self.limit - 1;
        }
        // Pay for retained inputs by trimming spare slots when at least
        // half the history is populated. Never change mixed-level rotation.
        if (BLOCK..super::LARGE).contains(&self.plan.size)
            && matches!(self.plan.first_level, 3..=5)
            && self.plan.first_level == self.plan.later_level
            && self.retained_mask.count_ones() >= 4
        {
            return self.limit.min(self.plan.workers + 1);
        }
        // Large frames already keep an entire history window in flight
        // with eight workers. Avoid repeated slot allocation and draining as
        // the input alternates between binary data and independent text.
        if self.plan.size == super::LARGE
            && self.plan.first_level == 3
            && (6..super::hybrid::WINDOW).contains(&self.plan.workers)
            && self.retained_mask == 0
            && self
                .frames
                .as_ref()
                .is_some_and(|frames| frames.len() + self.pending.len() >= super::hybrid::WINDOW)
        {
            self.limit + 2
        } else {
            self.limit
        }
    }

    fn next_slot(&mut self) -> io::Result<Slot> {
        self.check()?;
        if let Some(slot) = self.recycled.take() {
            return Ok(slot);
        }
        // Write what is ready before asking for more memory.
        while let Ok(done) = self.finished.1.try_recv() {
            self.settle(done)?;
        }
        if self.rotates() {
            // Hand the slots out in the order of their first frames.
            let position = self.written + self.pending.len();
            if position < self.limit {
                return Slot::new(&self.plan, position, Vec::new());
            }
            while self.spare.is_empty() {
                self.wait()?;
            }
        } else {
            while self.trim() == 0 {
                self.wait()?;
            }
        }
        match self.spare.pop_front() {
            Some(slot) => Ok(slot),
            None => Slot::new(&self.plan, 0, Vec::new()),
        }
    }

    fn buffer(&mut self) -> io::Result<&mut Vec<u8>> {
        if self.current.is_none() {
            let mut slot = self.next_slot()?;
            let raw = slot.writable();
            raw.clear();
            raw.reserve_exact(self.plan.size);
            self.current = Some(slot);
        }
        Ok(self.current.as_mut().unwrap().writable())
    }

    // Large regular files can fill a worker slot directly. Keep the tail
    // in the current frame so file boundaries do not change compression.
    pub(crate) fn ingest(&mut self, mut file: impl io::Read, mut remaining: u64) -> io::Result<()> {
        let size = self.plan.size;
        while remaining != 0 {
            // Recycled full slots already have initialized storage. Overwrite
            // them in place instead of zeroing the entire frame before a read.
            if remaining >= size as u64 && self.current.is_none() {
                let mut slot = self.next_slot()?;
                let raw = slot.writable();
                if raw.capacity() < size {
                    // Fresh or history-retained inputs can use a zeroed
                    // allocation instead of clearing a large buffer by hand.
                    *raw = vec![0; size];
                } else {
                    raw.resize(size, 0);
                }
                file.read_exact(raw)?;
                self.current = Some(slot);
                self.submit()?;
                remaining -= size as u64;
                continue;
            }
            let raw = self.buffer()?;
            let start = raw.len();
            let n = remaining.min((size - start) as u64) as usize;
            raw.resize(start + n, 0);
            file.read_exact(&mut raw[start..])?;
            remaining -= n as u64;
            if raw.len() == size {
                self.submit()?;
            }
        }
        if file.read(&mut [0])? != 0 {
            return Err(io::Error::other("Source length changed"));
        }
        Ok(())
    }
}

impl Write for Encoder<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let size = self.plan.size;
        let buf = self.buffer()?;
        let n = data.len().min(size - buf.len());
        buf.extend_from_slice(&data[..n]);
        if buf.len() == size {
            self.place_part()?;
            // More of the last part may follow, which a quick pass would miss.
            self.quick = None;
            // Moving the last part made room again.
            if self.filled() == size {
                self.submit()?;
            }
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.place_part()?;
        self.submit()?;
        while !self.pending.is_empty() {
            self.wait()?;
            // Nothing else needs these buffers.
            if !self.rotates() {
                self.spare.clear();
            }
        }
        self.spare.clear();
        self.written = 0;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_trials_reuse_rejected_storage_and_keep_ties() -> io::Result<()> {
        let mut encoder = compressor(3, true)?;
        let mut seed = 71u32;
        let noise: Vec<u8> = (0..256 << 10)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        let repeated = vec![17; noise.len()];
        for stride in [None, Some(8)] {
            let mut packed = encoder.compress(&noise)?;
            assert!(packed.len() >= noise.len());
            let storage = packed.as_ptr();
            assert!(!try_transform(&mut encoder, &noise, stride, &mut packed)?);
            assert_eq!(packed.as_ptr(), storage);
            let mut expected = encoder.compress(&repeated)?;
            if let Some(n) = stride {
                expected.insert(0, n);
            }
            assert!(try_transform(&mut encoder, &repeated, stride, &mut packed)?);
            assert_eq!(packed.as_ptr(), storage);
            assert_eq!(packed, expected);

            // An existing Zstd payload must survive a tie or a larger trial.
            packed.fill(0xaa);
            let plain = packed.clone();
            assert!(!try_transform(
                &mut encoder,
                &repeated,
                stride,
                &mut packed
            )?);
            assert!(!try_transform(&mut encoder, &noise, stride, &mut packed)?);
            assert_eq!(packed, plain);
            packed.push(0);
            assert!(try_transform(&mut encoder, &repeated, stride, &mut packed)?);
            assert_eq!(packed, expected);
        }
        Ok(())
    }

    #[test]
    fn small_branch_trial_reuses_unshared_input_without_changing_output() -> io::Result<()> {
        let data = [0xe8, 0x11, 0, 0, 0, 0x90, 0x90, 0x90].repeat(32768);
        let plan = Plan::new(12, 1, data.len() as u64);
        let encode = |shared: bool| -> io::Result<Vec<u8>> {
            let mut slot = Slot::new(&plan, 0, data.clone())?;
            let mut history = super::super::hybrid::History::default();
            slot.hybrid = Some(history.prepare_shared(&slot.raw, slot.level));
            let pinned = shared.then(|| Arc::clone(&slot.raw));
            let mut done = slot.compress()?;
            if let Some(original) = pinned {
                assert!(*original == data);
                assert!(*done.raw == data);
            } else {
                assert!(*done.raw != data);
            }
            assert_eq!(done.crc.clone().finalize(), crc32fast::hash(&data));
            let mut frame = Vec::new();
            done.emit(&mut frame, &mut crc32fast::Hasher::new())?;
            Ok(frame)
        };
        assert!(encode(false)? == encode(true)?);
        Ok(())
    }

    #[test]
    fn second_search_keeps_every_byte() -> io::Result<()> {
        use super::super::hybrid::{BRANCH, History, PACKED_ROWS};
        const N: usize = 1 << 20;
        let mut seed = 977u32;
        let mut random = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 7) % n
        };
        let mut level = 9000i16;
        let samples: Vec<_> = (0..N / 2)
            .flat_map(|_| {
                level += random(9) as i16 - 4;
                level.to_le_bytes()
            })
            .collect();
        let records: Vec<_> = (0..N as u32 / 16)
            .flat_map(|i| {
                let value = 0x4170_0000 + random(90_000);
                [i * 3, value, 0x1b2c_3d4e, 0x5a00_0000 + random(1 << 24)]
            })
            .flat_map(u32::to_le_bytes)
            .collect();
        // Short known groups with new values between them, as in machine code
        // and packed records. Their lengths vary, so no stride fits.
        let groups: Vec<[u8; 3]> = (0..60)
            .map(|_| [0; 3].map(|_| random(40) as u8 * 6))
            .collect();
        let mut words = Vec::with_capacity(N + 16);
        while words.len() < N {
            words.extend_from_slice(&groups[random(60) as usize]);
            for _ in 0..1 + random(2) {
                words.push(random(16) as u8 * 15);
            }
        }
        let table: Vec<_> = (0..N / 24)
            .flat_map(|i| {
                format!(
                    "{},{},{}\n",
                    1_700_000_000 + 60 * i,
                    (i % 64).pow(2),
                    words[i]
                )
                .into_bytes()
            })
            .collect();
        // Calls to a few fixed targets between those groups.
        let mut code = Vec::with_capacity(N + 64);
        while code.len() < N {
            let target = (random(40) * 4096).wrapping_sub(code.len() as u32 + 5);
            code.push(0xe8);
            code.extend_from_slice(&target.to_le_bytes());
            for _ in 0..random(4) {
                code.extend_from_slice(&groups[random(60) as usize]);
                code.push(random(16) as u8 * 15);
            }
        }
        // Loud 16-bit sound. Some high bytes are more common than others, but
        // not enough to show before they stand apart from the low ones.
        let loud: Vec<_> = (0..N / 2)
            .flat_map(|_| [random(256), random(100) + random(100)])
            .map(|byte| byte as u8)
            .collect();
        // A leading zero ends a run of rows. Many short runs take more space
        // than plain bytes do after a better search.
        let unit = 1 << 24;
        let mut limit = 0.0;
        let mut log = String::with_capacity(3 * N + 100);
        for i in 0.. {
            if log.len() >= 3 * N {
                break;
            }
            if i % 37 == 0 {
                limit = 1.0 + f64::from(random(unit)) / f64::from(2 * unit);
            }
            let value = f64::from(unit / 30 + random(unit - unit / 30)) / f64::from(unit);
            let (run, step) = (i / 900, i % 900);
            log += &format!(
                "{run},{step},{}.{},{value},{limit},{limit}\n",
                step / 10,
                step % 10
            );
        }
        log.truncate(3 * N);
        let log = log.into_bytes();
        // Quieter sound with short echoes from far back. Groups would beat the
        // first result, but not the search that finds the echoes.
        let mut echoes: Vec<u8> = Vec::with_capacity(N + 22);
        while echoes.len() < N {
            for _ in 0..8 {
                echoes.extend([random(256) as u8, (random(60) + random(60)) as u8]);
            }
            let from = random(1 << 15) as usize * 2;
            if echoes.len() > (1 << 16) + 6 {
                echoes.extend_from_within(from..from + 6);
            }
        }
        echoes.truncate(N);
        let plan = Plan::new(3, 1, 64 << 20);
        let slot = |raw: &[u8]| -> io::Result<Slot> {
            let mut slot = Slot::new(&plan, 0, raw.to_vec())?;
            slot.hybrid = Some(History::default().prepare_shared(&slot.raw, slot.level));
            Ok(slot)
        };
        assert_eq!(slot(&log)?.standard(Some(log.len()))?.kind, PACKED_ROWS);
        for (raw, before, kind) in [
            (samples, DELTA16, DELTA16),
            (records, SHUFFLE, SHUFFLE),
            (table, PACKED_ROWS, PACKED_ROWS),
            (code, BRANCH, BRANCH),
            (words, ZSTD, ZSTD),
            (loud, RAW, SHUFFLE),
            (echoes, ZSTD, ZSTD),
            (log, PACKED_ROWS, ZSTD),
        ] {
            let first = slot(&raw)?.standard_inner()?;
            assert_eq!(first.kind, before);
            let alone = slot(&raw)?.compress()?;
            // Small skips these searches when a model is far ahead, but it
            // still looks for groups. The echoes have some as well.
            let skipped = slot(&raw)?.standard(Some(1))?;
            if skipped.kind == before {
                assert_ne!(before, RAW);
                assert!(skipped.payload() == first.payload());
            } else {
                assert_eq!(skipped.kind, SHUFFLE);
                assert!(skipped.packed.len() < first.payload().len());
            }
            let open = slot(&raw)?.standard(Some(usize::MAX))?;
            assert!(before == PACKED_ROWS || open.packed == alone.packed);
            // Another owner still needs the input, such as the rolling window.
            let slot = slot(&raw)?;
            let pinned = Arc::clone(&slot.raw);
            let shared = slot.compress()?;
            assert!(*pinned == raw);
            assert!(alone.packed == shared.packed);
            for done in [alone, shared] {
                assert_eq!(done.kind, kind);
                // A branch frame takes both searches before it leaves this step.
                assert!(done.packed.len() < first.payload().len() + usize::from(kind == BRANCH));
                assert_eq!(done.raw.len(), raw.len());
                let crc = done.crc.clone().finalize();
                let payload = done.packed.as_slice().into();
                let bytes =
                    super::super::decoder::decode_independent(kind, payload, raw.len(), crc)?;
                assert!(bytes == raw);
            }
        }
        Ok(())
    }

    #[test]
    fn small_compares_both_searches_and_restores_mixed_frames() -> anyhow::Result<()> {
        use std::io::Read;
        let mut seed = 111u32;
        let binary: Vec<u8> = (0..256 << 10)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        let mut edited = binary.clone();
        for i in (8192..edited.len()).step_by(8192) {
            edited[i] ^= 1;
        }
        let text: Vec<u8> = (0..4096)
            .flat_map(|i| {
                format!("A letter from street number {i}, received today.\n").into_bytes()
            })
            .collect();
        let parts = [&binary, &edited, &text, &binary];
        let expected: Vec<_> = parts.iter().flat_map(|p| p.iter().copied()).collect();
        let write = |level, threads| -> anyhow::Result<Vec<_>> {
            let mut encoded = vec![];
            let frames = encode(&mut encoded, level, threads, 16 << 20, 6, |stream| {
                for part in parts {
                    stream.write_all(part)?;
                    stream.submit()?;
                }
                Ok(())
            })?;
            let sizes = frames.iter().map(|f| f.packed).collect();
            let mut restored = vec![];
            super::super::Decoder::open(&encoded[..], threads, Some(frames), 0)?
                .read_to_end(&mut restored)?;
            assert!(restored == expected);
            Ok(sizes)
        };
        for workers in [1, 2] {
            let balanced = write(3, workers)?;
            let small = write(12, workers)?;
            assert_eq!(small.len(), parts.len());
            assert!(small.iter().zip(&balanced).all(|(s, b)| s <= b));
            assert!(small[1] < binary.len() as u32 / 8);
            assert!(small[2] < balanced[2]);
            // The more recent edit must not hide the exact original.
            assert_eq!(small[3], 16);
        }
        Ok(())
    }

    #[test]
    fn balanced_releases_only_the_idle_search_context_and_keeps_frame_bytes() -> io::Result<()> {
        let plan = Plan::new(3, 1, 256 << 20);
        let mut history = super::super::hybrid::History::default();
        let mut seed = 0x25e5_5f41u32;
        // Non-prose bytes with long repeats exercise the normal encoder,
        // then the deep search. The next frame needs only the ordinary pass.
        let block: Vec<_> = (0..65536)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed as u8 & 63) + 64
            })
            .collect();
        let mut before = Slot::new(&plan, 0, Vec::new())?;
        let mut after = Slot::new(&plan, 0, Vec::new())?;
        for (raw, release) in [(block.repeat(8), true), (vec![42; 512 << 10], false)] {
            for slot in [&mut before, &mut after] {
                slot.raw = Arc::new(raw.clone());
                slot.hybrid = Some(history.prepare_shared(&slot.raw, slot.level));
                assert!(!slot.hybrid.as_ref().unwrap().retain());
            }
            // Keep the ordinary context alive in the reference slot.
            before = before.standard_inner()?;
            assert_eq!(before.kind, ZSTD);
            super::super::hybrid::refine(&before.raw, &mut before.packed)?;
            after = after.standard(None)?;
            assert_eq!(after.encoder.is_none(), release);
            assert_eq!(after.kind, before.kind);
            assert!(after.packed == before.packed);
        }
        Ok(())
    }

    #[test]
    fn pooled_workspaces_preserve_v6_frames_across_parameter_changes() -> anyhow::Result<()> {
        // Both plans use the same level and frame size. Alternate content
        // that changes sticky Zstd parameters, then finish with a short tail.
        let text: Vec<_> = b"content from a file "
            .iter()
            .copied()
            .cycle()
            .take(BLOCK)
            .collect();
        let mut binary = text.clone();
        for word in binary.as_chunks_mut::<4>().0 {
            word[0] = 0;
        }
        let write = |threads| -> anyhow::Result<Vec<u8>> {
            let mut output = Vec::new();
            encode(
                &mut output,
                3,
                threads,
                (10 * BLOCK + 77) as u64,
                6,
                |writer| {
                    for _ in 0..5 {
                        writer.write_all(&text)?;
                        writer.write_all(&binary)?;
                    }
                    writer.write_all(&text[..77])?;
                    Ok(())
                },
            )?;
            Ok(output)
        };
        assert!(write(1)? == write(2)?);
        Ok(())
    }

    #[test]
    fn fill_reuse_checks_the_tail_value_and_length() -> io::Result<()> {
        let plan = Plan::new(3, 2, 16 << 20);
        let mut slot = Slot::new(&plan, 0, vec![])?;
        let mut history = super::super::hybrid::History::default();
        for (n, byte, tail) in [
            (BLOCK, 0, 0),
            (BLOCK, 0, 0),
            (BLOCK, 0, 1),
            (BLOCK, 0, 0),
            (BLOCK, 3, 3),
            (BLOCK - 1, 3, 3),
        ] {
            slot.raw = Arc::new(vec![byte; n]);
            slot.writable()[n - 1] = tail;
            let task = history.prepare_shared(&slot.raw, slot.level);
            slot.retain = task.retain();
            slot.hybrid = Some(task);
            slot = slot.compress()?;
            assert_eq!(slot.crc.clone().finalize(), crc32fast::hash(&slot.raw));
            assert_eq!(slot.kind, ZSTD);
            assert_eq!(zstd::bulk::decompress(&slot.packed, n)?, *slot.raw);
        }
        Ok(())
    }

    #[test]
    fn large_direct_reads_preserve_boundaries_and_reject_length_changes() -> anyhow::Result<()> {
        let sample = vec![41; (24 << 20) + 33];
        for total in [96 << 20, 256 << 20] {
            let mut compressed = Vec::new();
            let frames = encode(&mut compressed, 3, 2, total, 6, |writer| {
                writer.write_all(b"head")?;
                writer.ingest(sample.as_slice(), sample.len() as u64)?;
                writer.write_all(b"tail")?;
                Ok(())
            })?;
            assert_eq!(frames.len(), if total == 96 << 20 { 9 } else { 7 });
            assert_eq!(
                frames[0].raw,
                if total == 96 << 20 { 3 << 20 } else { 4 << 20 }
            );
            let mut normal = Vec::new();
            encode(&mut normal, 3, 2, total, 6, |writer| {
                writer.write_all(b"head")?;
                writer.write_all(&sample)?;
                writer.write_all(b"tail")?;
                Ok(())
            })?;
            assert_eq!(compressed, normal);
        }
        for declared in [1, 3] {
            assert!(
                encode(&mut Vec::new(), 3, 1, 2, 6, |writer| {
                    writer.ingest(&b"ab"[..], declared)?;
                    Ok(())
                })
                .is_err()
            );
        }
        Ok(())
    }

    // Every slot of a mixed-level plan keeps its frame until the write. Other
    // plans only count slots that still own both buffers.
    fn slots(writer: &Encoder<'_>) -> usize {
        writer.spare.len()
            + if writer.rotates() {
                writer.pending.len()
            } else {
                writer.running
            }
    }

    #[test]
    fn balanced_slots_preserve_mixed_level_plans() -> anyhow::Result<()> {
        for (mib, level, limit) in [(24, 5, 16), (48, 4, 10), (80, 3, 10), (256, 3, 8)] {
            let mut output = Vec::new();
            let frames = encode(&mut output, 3, 8, mib << 20, 6, |writer| {
                assert_eq!(writer.plan.first_level, level);
                for i in 0..18 {
                    writer.write_all(b"text")?;
                    // The frame after a full round returns to the first slot.
                    let slot = writer.current.as_ref().unwrap();
                    assert_eq!(slot.level, writer.plan.level_for(i % limit));
                    writer.submit()?;
                    if writer.rotates() {
                        assert_eq!(slots(writer), limit.min(i + 1));
                    } else {
                        assert!(slots(writer) <= limit);
                    }
                }
                assert_eq!(writer.queue_limit(), limit);
                Ok(())
            })?;
            assert_eq!(frames.len(), 18);
            assert!(frames.iter().all(|f| f.crc == crc32fast::hash(b"text")));
        }
        Ok(())
    }

    #[test]
    fn partial_binary_history_trims_one_large_slot_without_changing_frames() -> anyhow::Result<()> {
        let binary: Vec<u8> = (0..=255).cycle().take(8192).collect();
        let run = |adaptive: bool| -> anyhow::Result<Vec<u8>> {
            let mut out = Vec::new();
            encode(&mut out, 3, 8, 256 << 20, 6, |writer| {
                for i in 0..18 {
                    // Keep the reference queue full without changing actual
                    // history or any compression parameters.
                    if !adaptive {
                        writer.retained_mask = 0;
                    }
                    writer.write_all(if (8..10).contains(&i) {
                        &binary
                    } else {
                        b"text"
                    })?;
                    writer.submit()?;
                    if adaptive {
                        assert_eq!(
                            writer.queue_limit(),
                            if (9..16).contains(&i) { 7 } else { 8 }
                        );
                        if i == 10 || i == 17 {
                            assert!(slots(writer) <= writer.queue_limit());
                        }
                    }
                }
                Ok(())
            })?;
            Ok(out)
        };
        assert_eq!(run(true)?, run(false)?);
        Ok(())
    }

    #[test]
    fn large_binary_stream_limits_simultaneous_searches() -> anyhow::Result<()> {
        let block: Vec<u8> = (0..=255).cycle().take(8192).collect();
        let mut output = Vec::new();
        let frames = encode(&mut output, 3, 8, 256 << 20, 6, |writer| {
            for _ in 0..8 {
                writer.write_all(&block)?;
                writer.submit()?;
            }
            assert_eq!(writer.queue_limit(), 4);
            assert!(slots(writer) <= 4);
            for _ in 0..8 {
                writer.write_all(b"text")?;
                writer.submit()?;
            }
            assert_eq!(writer.queue_limit(), 8);
            Ok(())
        })?;
        assert_eq!(frames.len(), 16);
        Ok(())
    }

    #[test]
    fn balanced_spare_slots_track_retained_history() -> anyhow::Result<()> {
        let binary: Vec<u8> = (0..=255).cycle().take(8192).collect();
        let text = vec![b'a'; 8192];
        for (mib, limit, occupied) in [(24, 16, 16), (64, 10, 9), (96, 12, 9), (256, 8, 6)] {
            let mut output = Vec::new();
            let frames = encode(&mut output, 3, 8, mib << 20, 6, |writer| {
                for _ in 0..limit {
                    writer.write_all(&text)?;
                    writer.submit()?;
                }
                assert_eq!(writer.queue_limit(), limit);
                for _ in 0..5 {
                    writer.write_all(&binary)?;
                    writer.submit()?;
                }
                assert_eq!(writer.queue_limit(), occupied);
                assert!(slots(writer) <= occupied);
                for _ in 0..super::super::hybrid::WINDOW {
                    writer.write_all(&text)?;
                    writer.submit()?;
                }
                assert_eq!(writer.queue_limit(), limit);
                Ok(())
            })?;
            assert_eq!(frames.len(), limit + 5 + super::super::hybrid::WINDOW);
            assert!(
                frames[limit..limit + 5]
                    .iter()
                    .all(|f| f.crc == crc32fast::hash(&binary))
            );
        }
        Ok(())
    }

    #[test]
    fn balanced_queue_drains_extra_slots_when_binary_history_resumes() -> anyhow::Result<()> {
        let mut output = Vec::new();
        let text = vec![b'a'; 8192];
        let binary: Vec<u8> = (0..=255).cycle().take(8192).collect();
        let frames = encode(&mut output, 3, 6, 256 << 20, 6, |writer| {
            for _ in 0..super::super::hybrid::WINDOW + 1 {
                writer.write_all(&text)?;
                writer.submit()?;
            }
            assert_eq!(writer.queue_limit(), 8);
            writer.write_all(&binary)?;
            writer.submit()?;
            assert!(slots(writer) <= 8);
            assert_eq!(writer.queue_limit(), 6);
            writer.write_all(&text)?;
            writer.submit()?;
            assert!(slots(writer) <= 6);
            Ok(())
        })?;
        assert_eq!(frames.len(), super::super::hybrid::WINDOW + 3);
        assert_eq!(frames[frames.len() - 2].crc, crc32fast::hash(&binary));
        Ok(())
    }

    #[test]
    fn running_and_waiting_frames_share_one_slot_allowance() -> anyhow::Result<()> {
        encode(&mut Vec::new(), 3, 8, 256 << 20, 6, |writer| {
            let pair = 2 * writer.plan.size;
            assert_eq!(writer.limit, 8);
            // Set the state by hand, so the counts do not depend on timing.
            for (running, parked, retained, free) in [
                (0, 0, 0, 8),
                (5, 0, 0, 3),
                (8, 0, 0, 0),
                (5, pair / 2 - 1, 0, 3),
                (5, pair / 2, 0, 2),
                (5, pair, 0, 2),
                (5, pair + pair / 2, 0, 1),
                // One slot always remains, or nothing could finish.
                (0, 20 * pair, 0, 1),
                (1, 20 * pair, 0, 0),
                (2, 0, 0b11, 5),
                (2, 0, 0b1111, 4),
                (2, 0, 0xff, 2),
                (2, pair, 0xff, 1),
                (6, 0, 0xff, 0),
            ] {
                for _ in 0..10 {
                    let slot = Slot::new(&writer.plan, 0, Vec::new())?;
                    writer.spare.push_back(slot);
                }
                (writer.running, writer.parked) = (running, parked);
                writer.retained_mask = retained;
                assert_eq!(writer.trim(), free, "{running} {parked} {retained:b}");
                assert_eq!(writer.spare.len(), free);
                writer.spare.clear();
            }
            // With every slot busy, a new frame takes the buffers of the
            // first one to finish, even while older frames still run.
            let text = mixed_frames().swap_remove(0);
            (writer.running, writer.parked, writer.retained_mask) = (8, 0, 0);
            writer.pending.extend((0..8).map(|_| None));
            let mut inputs = Vec::new();
            for position in [3, 5] {
                let slot = Slot::new(&writer.plan, 0, text.clone())?.compress()?;
                inputs.push(slot.raw.as_ptr());
                writer.finished.0.send((position, Ok(slot))).unwrap();
            }
            assert_eq!(writer.next_slot()?.raw.as_ptr(), inputs[0]);
            assert_eq!((writer.written, writer.running), (0, 6));
            assert!(writer.spare.len() == 1 && writer.parked > 0);
            writer.spare.clear();
            (writer.running, writer.parked) = (0, 0);
            writer.pending.clear();
            Ok(())
        })?;
        Ok(())
    }

    fn mixed_frames() -> Vec<Vec<u8>> {
        let mut seed = 389u32;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let noise: Vec<u8> = (0..1 << 20).map(|_| random() as u8).collect();
        let words = ["river", "letter", "quiet", "under", "stone", "window"];
        let mut text = String::new();
        while text.len() < 1 << 20 {
            text.push_str(words[random() as usize % words.len()]);
            text.push(' ');
        }
        // Mostly noise, so the payload fills most of its output buffer.
        let dense = [&noise[..700 << 10], &text.as_bytes()[..300 << 10]].concat();
        vec![text.into_bytes(), noise, vec![0; 1 << 20], dense]
    }

    #[test]
    fn parked_frames_release_their_buffers_and_keep_their_bytes() -> io::Result<()> {
        let plan = Plan::new(3, 8, 256 << 20);
        for (raw, kind, copied) in mixed_frames()
            .into_iter()
            .zip([ZSTD, RAW, ZSTD, ZSTD])
            .zip([true, false, true, false])
            .map(|((raw, kind), copied)| (raw, kind, copied))
        {
            let mut slot = Slot::new(&plan, 0, raw.clone())?;
            let mut history = super::super::hybrid::History::default();
            slot.hybrid = Some(history.prepare_shared(&slot.raw, slot.level));
            drop(history);
            slot = slot.compress()?;
            assert_eq!(slot.kind, kind);
            let mut expected = Vec::new();
            slot.emit(&mut expected, &mut crc32fast::Hasher::new())?;
            let (input, output) = (slot.raw.as_ptr(), slot.packed.as_ptr());
            let mut waiting = slot.park();
            // A short payload is copied, so both buffers stay with the slot.
            // Anything else moves out and is replaced by the next frame.
            assert_eq!(slot.raw.as_ptr() == input, kind != RAW);
            assert_eq!(slot.packed.as_ptr() == output, copied || kind == RAW);
            assert_eq!(slot.constant.is_some(), raw[1..] == raw[..raw.len() - 1]);
            if copied {
                assert_eq!(waiting.held(), waiting.packed.len());
            }
            assert!(waiting.held() <= zstd::zstd_safe::compress_bound(raw.len()));
            let mut frame = Vec::new();
            waiting.emit(&mut frame, &mut crc32fast::Hasher::new())?;
            assert!(frame == expected);
        }
        Ok(())
    }

    #[test]
    fn frames_finishing_out_of_order_are_written_in_order() -> anyhow::Result<()> {
        use std::io::Read;
        let parts = mixed_frames();
        // Compress on this thread and report in a chosen order.
        let finish = |writer: &mut Encoder<'_>, i: usize| -> io::Result<()> {
            let slot = Slot::new(&writer.plan, 0, parts[i].clone())?.compress()?;
            writer.settle((i, Ok(slot)))
        };
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            let mut output = Vec::new();
            let frames = encode(&mut output, 3, 8, 256 << 20, 6, |writer| {
                for _ in &parts {
                    writer.pending.push_back(None);
                    writer.running += 1;
                }
                let mut seen = [false; 4];
                for i in order {
                    finish(writer, i)?;
                    seen[i] = true;
                    let ready = seen.iter().take_while(|&&s| s).count();
                    assert_eq!(writer.written, ready);
                    assert_eq!(writer.pending.len(), parts.len() - ready);
                    let waiting = writer.pending.iter().flatten().flatten();
                    assert_eq!(writer.parked, waiting.map(Slot::held).sum::<usize>());
                }
                assert_eq!((writer.running, writer.parked), (0, 0));
                Ok(())
            })?;
            assert_eq!(frames.len(), parts.len());
            let mut restored = Vec::new();
            super::super::Decoder::open(&output[..], 2, Some(frames), 0)?
                .read_to_end(&mut restored)?;
            assert!(restored == parts.concat());
        }
        // A later failure waits for its turn. An earlier one still wins.
        for (first, expected) in [(true, "second"), (false, "first")] {
            let mut head = None;
            let error = encode(&mut Vec::new(), 3, 8, 256 << 20, 6, |writer| {
                writer.pending.extend([None, None]);
                writer.running = 2;
                writer.settle((1, Err(io::Error::other("second"))))?;
                assert_eq!(writer.written, 0);
                head = Some(());
                if first {
                    finish(writer, 0)?;
                } else {
                    writer.settle((0, Err(io::Error::other("first"))))?;
                }
                Ok(())
            })
            .map(drop)
            .unwrap_err();
            assert!(head.is_some());
            assert_eq!(error.to_string(), expected);
        }
        Ok(())
    }

    #[test]
    fn a_failed_frame_ends_the_archive() -> anyhow::Result<()> {
        // Mixed levels at 24 MiB, one level at 256 MiB.
        for (total, limit) in [(24 << 20, 16), (256 << 20, 8)] {
            for failing in [0, 1, 5] {
                let mut output = Vec::new();
                let mut length = 0;
                let result = encode(&mut output, 3, 8, total, 6, |writer| {
                    assert_eq!(writer.limit, limit);
                    writer.pending.extend((0..limit).map(|_| None));
                    writer.running = limit;
                    // Later frames finish first, then the ones before them.
                    let mut failure = None;
                    for position in (0..limit).rev() {
                        let result = if position == failing {
                            Err(io::Error::other("no space"))
                        } else {
                            Slot::new(&writer.plan, position, b"text".to_vec())?.compress()
                        };
                        if let Err(e) = writer.settle((position, result)) {
                            assert_eq!(position, 0);
                            failure = Some(e);
                        }
                    }
                    assert_eq!(writer.written, failing + 1);
                    // A buffered writer flushes what it still holds.
                    for _ in 0..3 {
                        let late = writer.write_all(&[7; 9000]).unwrap_err();
                        assert_eq!(late.to_string(), "no space");
                        assert_eq!(writer.flush().unwrap_err().to_string(), "no space");
                        let late = writer.ingest(&[7; 9000][..], 9000).unwrap_err();
                        assert_eq!(late.to_string(), "no space");
                    }
                    assert!(writer.wait().is_err());
                    length = writer.frames.as_ref().unwrap().len();
                    Err(failure.unwrap().into())
                });
                assert_eq!(result.map(drop).unwrap_err().to_string(), "no space");
                assert_eq!(length, failing);
            }
        }
        Ok(())
    }

    #[test]
    fn queue_allowance_changes_speed_but_not_archive_bytes() -> anyhow::Result<()> {
        let parts = mixed_frames();
        let run = |total: u64, limit: Option<usize>| -> anyhow::Result<Vec<u8>> {
            let mut output = Vec::new();
            encode(&mut output, 3, 8, total, 6, |writer| {
                if let Some(limit) = limit {
                    writer.limit = limit;
                }
                for i in 0..24 {
                    writer.write_all(&parts[i * 5 % 4])?;
                    writer.submit()?;
                    assert!(writer.running <= writer.limit);
                }
                Ok(())
            })?;
            Ok(output)
        };
        for total in [80 << 20, 128 << 20, 256 << 20] {
            let expected = run(total, None)?;
            for limit in [4, 24] {
                assert!(run(total, Some(limit))? == expected);
            }
        }
        // Mixed levels follow the slot, so repeat the plan as it stands.
        assert!(run(24 << 20, None)? == run(24 << 20, None)?);
        Ok(())
    }

    #[test]
    fn serial_direct_reads_reuse_storage_without_replaying_a_flushed_frame() -> anyhow::Result<()> {
        let mut output = Vec::new();
        let total = 256 << 20;
        let mut block = vec![11; super::super::LARGE];
        let frames = encode(&mut output, 3, 1, total, 6, |writer| {
            writer.ingest(block.as_slice(), block.len() as u64)?;
            writer.flush()?;
            let first = writer.recycled.as_ref().unwrap().raw.as_ptr();
            block.fill(22);
            writer.ingest(block.as_slice(), block.len() as u64)?;
            assert_eq!(writer.recycled.as_ref().unwrap().raw.as_ptr(), first);
            writer.write_all(b"tail")?;
            Ok(())
        })?;
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[1].crc, crc32fast::hash(&block));
        assert_eq!(frames[2].crc, crc32fast::hash(b"tail"));
        assert_eq!(frames[2].raw, 4);
        Ok(())
    }

    #[test]
    fn compact_files_keep_history_and_reserve_tar_space() {
        for bytes in [0, 32 << 10, 192 << 10, 256 << 10, 512 << 10, 768 << 10] {
            let plan = Plan::new(3, 8, bytes);
            assert_eq!(plan.workers, 1);
            assert!(plan.size as u64 >= bytes + 4096);
            assert!(plan.size <= BLOCK);
        }
    }

    #[test]
    fn small_preset_retains_more_history_within_the_existing_limit() {
        let length = 1024 * 1024;
        let plan = Plan::new(12, 8, length);
        assert!(plan.size as u64 >= length + 4096);
        assert!(plan.size > Plan::new(3, 8, length).size);
        assert_eq!(Plan::new(12, 8, 3 << 20).size, BLOCK);
        assert_eq!(Plan::new(12, 8, u64::MAX).size, BLOCK);
    }

    #[test]
    fn balanced_tail_is_limited_to_two_waves() {
        let plan = Plan::new(3, 8, 24 << 20);
        assert_eq!((plan.level_for(7), plan.level_for(8)), (5, 3));
        for (bytes, level) in [(8 << 20, 5), (40 << 20, 4), (80 << 20, 3)] {
            let plan = Plan::new(3, 8, bytes);
            assert_eq!((plan.level_for(0), plan.level_for(8)), (level, level));
        }
        for level in [1, 12] {
            for bytes in [4096, 512 << 10, 24 << 20, u64::MAX] {
                let plan = Plan::new(level, 8, bytes);
                assert_eq!((plan.level_for(0), plan.level_for(8)), (level, level));
                assert!(plan.size <= BLOCK);
            }
        }
    }

    #[test]
    fn small_preset_reuses_shifted_binary_across_file_boundaries() -> anyhow::Result<()> {
        use super::super::{
            Decoder,
            hybrid::{PATCH, RETAIN},
        };
        use std::io::Read;

        let mut seed = 73u64;
        let mut source = vec![0; 256 << 10];
        for word in source.as_chunks_mut::<8>().0 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            word.copy_from_slice(&seed.to_le_bytes());
        }
        let mut shifted = vec![88; 47];
        shifted.extend_from_slice(&source);
        let expected = [source.as_slice(), shifted.as_slice()].concat();
        let mut wire = Vec::new();
        let frames = encode(&mut wire, 12, 1, expected.len() as u64, 6, |writer| {
            writer.write_all(&source)?;
            writer.submit()?;
            writer.write_all(&shifted)?;
            Ok(())
        })?;
        assert_eq!(frames.len(), 2);
        assert_ne!(wire[8] & RETAIN, 0);
        assert_eq!(wire[21 + frames[0].packed as usize] & !RETAIN, PATCH);
        assert!(frames[1].packed < 100);
        for threads in [1, 2] {
            let mut reader = Decoder::open(&wire[..], threads, Some(frames.clone()), 64)?;
            let mut out = Vec::new();
            reader.read_to_end(&mut out)?;
            assert_eq!(out, expected);
        }
        Ok(())
    }

    /// Files as the Small writer stores them. Returns the frame lengths.
    fn divided(files: &[&[u8]], threads: usize, bytes: u64) -> anyhow::Result<Vec<u32>> {
        use std::io::Read;
        let mut wire = Vec::new();
        let frames = encode(&mut wire, 12, threads, bytes, 6, |stream| {
            for file in files {
                let long = file.len() >= 64 << 10;
                if long {
                    stream.divide(file.len() as u64)?;
                }
                // The source reader delivers short pieces.
                for piece in file.chunks(50_000) {
                    stream.write_all(piece)?;
                }
                if long {
                    stream.divide(0)?;
                }
            }
            Ok(())
        })?;
        let lengths = frames.iter().map(|f| f.raw).collect();
        let mut restored = Vec::new();
        super::super::Decoder::open(&wire[..], threads, Some(frames), 0)?
            .read_to_end(&mut restored)?;
        assert!(restored == files.concat());
        Ok(lengths)
    }

    /// Records drawn from a table. Tables with the same seed share contents.
    fn records(table: u32, order: u32, bytes: usize) -> Vec<u8> {
        let next = |x: &mut u32| {
            *x ^= *x << 13;
            *x ^= *x >> 17;
            *x ^= *x << 5;
            *x
        };
        let (mut seed, mut pick) = (table, order);
        let words: Vec<[u8; 32]> = (0..2048)
            .map(|_| std::array::from_fn(|_| next(&mut seed) as u8))
            .collect();
        let mut out = Vec::with_capacity(bytes + 32);
        while out.len() < bytes {
            out.extend_from_slice(&words[next(&mut pick) as usize % words.len()]);
        }
        out.truncate(bytes);
        out
    }

    #[test]
    fn small_shares_frames_between_similar_files_only() -> anyhow::Result<()> {
        const K: usize = 1 << 10;
        let first = records(1, 11, 100 * K);
        let second = records(1, 12, 90 * K);
        let third = records(1, 13, 80 * K);
        let other = records(2, 14, 70 * K);
        let more = records(2, 15, 66 * K);
        let short: Vec<_> = (0..4).map(|i| records(1, 20 + i, 10 * K)).collect();
        for threads in [1, 3] {
            let divide = |files: &[&[u8]]| -> anyhow::Result<Vec<usize>> {
                let total = files.iter().map(|f| f.len() as u64).sum();
                let lengths = divided(files, threads, total)?;
                Ok(lengths.iter().map(|&n| n as usize / K).collect())
            };
            assert_eq!(divide(&[&first, &second, &third])?, [270]);
            assert_eq!(divide(&[&first, &other, &second])?, [100, 70, 90]);
            assert_eq!(divide(&[&first, &second, &other, &more])?, [190, 136]);
            // A run of short files is judged as a whole.
            let [a, b, c, d] = &short[..] else {
                unreachable!()
            };
            assert_eq!(divide(&[&first, a, b, &second, c, d])?, [230]);
            assert_eq!(divide(&[&other, a, b, &more, c, d])?, [70, 20, 66, 20]);
            assert_eq!(divide(&[a, b, c, d])?, [40]);
            assert_eq!(divide(&[&[], &first, &[], &other, &[]])?, [100, 70]);
        }
        Ok(())
    }

    #[test]
    fn small_moves_a_run_that_outgrows_a_shared_frame() -> anyhow::Result<()> {
        const K: usize = 1 << 10;
        let first = records(1, 11, 600 * K);
        let second = records(1, 12, 500 * K);
        let short = records(1, 13, 60 * K);
        // Jobs up to 8 MiB share at most 1 MiB.
        assert_eq!(
            divided(&[&first, &second], 2, 1100 << 10)?,
            [600 << 10, 500 << 10]
        );
        let run: Vec<&[u8]> = std::iter::once(&first[..])
            .chain(std::iter::repeat_n(&short[..], 80))
            .collect();
        for (threads, expected) in [(1, vec![600, 2048, 2048, 704]), (2, vec![600, 4096, 704])] {
            let lengths = divided(&run, threads, 5400 << 10)?;
            let lengths: Vec<_> = lengths.iter().map(|n| n >> 10).collect();
            assert_eq!(lengths, expected);
        }
        Ok(())
    }

    #[test]
    fn small_keeps_other_number_layouts_apart() -> anyhow::Result<()> {
        let header = records(1, 11, 2400);
        let file = |seed: u32, wide: bool| -> Vec<u8> {
            let mut state = seed;
            let mut value = 100.0f64;
            let mut data = header.clone();
            while data.len() < 100_000 {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                value += f64::from(state >> 16) / 6_553_600.0 - 0.005;
                if wide {
                    data.extend_from_slice(&value.to_le_bytes());
                } else {
                    data.extend_from_slice(&(value as f32).to_le_bytes());
                }
            }
            data.truncate(100_000);
            data
        };
        // The equal header alone saves more than 1% in each file.
        let files = [file(1, false), file(2, true), file(3, true)];
        let files = files.each_ref().map(|file| &file[..]);
        let lengths = divided(&files, 1, 8 << 20)?;
        assert_eq!(lengths, [100_000, 200_000]);
        Ok(())
    }

    #[test]
    fn small_judges_a_file_by_everything_in_its_frame() -> anyhow::Result<()> {
        const K: usize = 1 << 10;
        // The first short files fill the frame and move to the next one. The
        // last file only resembles the short files after that.
        let first = records(1, 11, 600 * K);
        let filler = records(2, 12, 50 * K);
        let short = records(3, 13, 50 * K);
        let last = records(3, 14, 100 * K);
        let mut files = vec![&first[..]];
        files.extend(std::iter::repeat_n(&filler[..], 30));
        files.extend(std::iter::repeat_n(&short[..], 4));
        files.push(&last);
        let lengths = divided(&files, 1, 32 << 20)?;
        assert_eq!(lengths, [600 << 10, 1800 << 10]);
        Ok(())
    }

    #[test]
    fn indexed_tags_keep_only_actual_sources_across_a_flush() -> anyhow::Result<()> {
        use super::super::{
            Decoder,
            hybrid::{PATCH, RETAIN, WINDOW},
        };
        use std::io::Read;
        let mut seed = 137u64;
        let mut random = || {
            let mut data = vec![0u8; 128 << 10];
            for word in data.as_chunks_mut::<8>().0 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                word.copy_from_slice(&seed.to_le_bytes());
            }
            data
        };
        let first = random();
        let mut blocks = vec![first.clone()];
        blocks.extend((1..WINDOW).map(|_| random()));
        blocks.push(first);
        let expected = blocks.concat();
        for workers in [1, 3] {
            let mut wire = Vec::new();
            let mut tags = Vec::new();
            let frames = encode_tracked(
                &mut wire,
                3,
                workers,
                expected.len() as u64,
                6,
                Some(&mut tags),
                |w| {
                    for (i, block) in blocks.iter().enumerate() {
                        w.write_all(block)?;
                        w.submit()?;
                        if i == 2 {
                            w.flush()?;
                        }
                    }
                    Ok(())
                },
            )?;
            assert_eq!(tags.len(), WINDOW + 1);
            assert_ne!(tags[0] & RETAIN, 0);
            assert!(tags[1..].iter().all(|tag| tag & RETAIN == 0));
            assert_eq!(tags[WINDOW], PATCH);
            let mut offset = crate::indexed::V6.len();
            for (tag, frame) in tags.into_iter().zip(&frames) {
                assert_eq!(wire[offset], tag & !RETAIN);
                wire[offset] = tag;
                offset += 13 + frame.packed as usize;
            }
            let mut reader = Decoder::open(&wire[..], workers, Some(frames), 64)?;
            let mut restored = Vec::new();
            reader.read_to_end(&mut restored)?;
            assert!(restored == expected);
        }
        Ok(())
    }

    #[test]
    fn retained_binary_frames_survive_slot_reuse() -> anyhow::Result<()> {
        // Force both direct reads and partial fills beyond the history window.
        let mut seed = 37u64;
        let mut binary = vec![0; BLOCK];
        for word in binary.as_chunks_mut::<8>().0 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            word.copy_from_slice(&seed.to_le_bytes());
        }
        let write = |threads| -> anyhow::Result<Vec<u8>> {
            let mut out = Vec::new();
            let bytes = (12 * BLOCK + 77) as u64;
            let frames = encode(&mut out, 3, threads, bytes, 6, |writer| {
                for i in 0..12 {
                    writer.ingest(&binary[i..], (BLOCK - i) as u64)?;
                    writer.write_all(&binary[..i])?;
                }
                writer.write_all(&binary[..77])?;
                Ok(())
            })?;
            assert_eq!(frames.len(), 13);
            assert!(out.len() < BLOCK * 2);
            Ok(out)
        };
        assert!(write(1)? == write(2)?);
        Ok(())
    }

    /// Profile v6 independently of filesystem writes. Keep the input and
    /// output resident, and hash the encoded stream outside the timed region.
    #[test]
    #[ignore = "requires QFOLD_PROFILE_INPUT and QFOLD_PROFILE_THREADS"]
    fn profile_v6_writer() -> anyhow::Result<()> {
        use sha2::{Digest, Sha256};
        let input = std::fs::read(std::env::var("QFOLD_PROFILE_INPUT")?)?;
        let threads: usize = std::env::var("QFOLD_PROFILE_THREADS")?.parse()?;
        let mut out = vec![0; input.len() + (1 << 20)];
        out.clear();
        let len = input.len() as u64;
        let start = std::time::Instant::now();
        encode(&mut out, 3, threads, len, 6, |writer| {
            writer.ingest(input.as_slice(), len)?;
            Ok(())
        })?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        print!("v6writer {elapsed:.4} {} ", out.len());
        for b in Sha256::digest(&out) {
            print!("{b:02x}");
        }
        println!();
        Ok(())
    }

    fn balanced_frame(raw: &[u8]) -> io::Result<Slot> {
        let plan = Plan::new(3, 1, raw.len() as u64);
        let mut slot = Slot::new(&plan, 0, raw.to_vec())?;
        let mut history = super::super::hybrid::History::default();
        slot.hybrid = Some(history.prepare_shared(&slot.raw, slot.level));
        slot.compress()
    }

    #[test]
    fn tables_with_repeated_prose_compare_the_wrapped_result() -> io::Result<()> {
        let mut text = String::new();
        for i in 0..16384 {
            if i % 512 == 0 {
                text.push_str(
                    &"This is the repeated prose section between two measurement tables.\n"
                        .repeat(80),
                );
            }
            text.push_str(&format!(
                "time={:010},sensor={:08}\n",
                i + 1000000,
                i * 37 + i % 7
            ));
        }
        let raw = text.as_bytes();
        let ordinary = zstd::bulk::compress(raw, 3)?;
        assert!(rows::encode(raw).unwrap().len() >= ordinary.len());
        let slot = balanced_frame(raw)?;
        assert_eq!(slot.kind, super::super::hybrid::PACKED_ROWS);
        assert!(slot.packed.len() < ordinary.len());
        assert_eq!(
            super::super::hybrid::decode_rows(&slot.packed, raw.len())?,
            raw
        );
        Ok(())
    }

    #[test]
    fn balanced_packs_rows_with_text_labels() -> io::Result<()> {
        let text: String = (0..12000)
            .map(|i| format!("time={:010},sensor={:08}\n", i + 1000000, i * 37 + i % 7))
            .collect();
        let raw = text.as_bytes();
        let slot = balanced_frame(raw)?;
        let plain = rows::encode(raw).unwrap();
        assert_eq!(slot.kind, super::super::hybrid::PACKED_ROWS);
        assert!(slot.packed.len() < plain.len());
        assert_eq!(
            super::super::hybrid::decode_rows(&slot.packed, raw.len())?,
            raw
        );
        Ok(())
    }
}
