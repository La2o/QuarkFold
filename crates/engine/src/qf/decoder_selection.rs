//! Random access through the hybrid frame graph. All edges point back by
//! 1..=WINDOW frames, but a chain can span the archive. Never recurse.
use super::{Block, Frame, invalid, take};
use crate::qf::hybrid::{self, PATCH, RETAIN, WINDOW};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Seek, SeekFrom},
    rc::Rc,
};

#[derive(Default)]
pub(crate) struct Selection {
    pool: Option<rayon::ThreadPool>,
    verified: BTreeMap<usize, Rc<Vec<u8>>>,
}

fn load(input: &mut (impl Read + Seek), (offset, frame): (u64, Frame)) -> io::Result<Block> {
    input.seek(SeekFrom::Start(offset))?;
    let [tag] = take(input)?;
    let mut block = Block::new()?;
    block.load(input, tag, false, true)?;
    if !block.matches(&frame) {
        return Err(invalid());
    }
    block.decode()
}

// Only inspect a dependency's tag and copy table here. The forward pass
// checks its complete header, directory entry, output length and CRC.
fn inspect(input: &mut (impl Read + Seek), (offset, frame): (u64, Frame)) -> io::Result<u8> {
    input.seek(SeekFrom::Start(offset))?;
    let [tag] = take(input)?;
    if tag & RETAIN == 0 {
        return Err(invalid());
    }
    if tag & !RETAIN != PATCH {
        return Ok(0);
    }
    input.seek(SeekFrom::Start(offset + 13))?;
    hybrid::dependencies(input.take(u64::from(frame.packed)))
}

/// Check a frame's header against the directory. Return its kind, whether
/// patches may refer to it, and one bit per distance for the frames that a
/// patch refers to.
pub(crate) fn describe(
    input: &mut (impl Read + Seek),
    offset: u64,
    frame: &Frame,
) -> io::Result<(u8, bool, u8)> {
    input.seek(SeekFrom::Start(offset))?;
    let [tag] = take(input)?;
    let mut word = || Ok::<_, io::Error>(u32::from_le_bytes(take(input)?));
    if (word()?, word()?, word()?) != (frame.raw, frame.packed, frame.crc) {
        return Err(invalid());
    }
    let kind = tag & !RETAIN;
    let sources = if kind == PATCH {
        hybrid::dependencies(input.take(u64::from(frame.packed)))?
    } else {
        0
    };
    Ok((kind, tag & RETAIN != 0, sources))
}

fn enqueue(pending: &mut BTreeSet<usize>, i: usize, mask: u8) -> io::Result<()> {
    for n in 0..WINDOW {
        if mask & (1 << n) != 0 {
            pending.insert(i.checked_sub(1 + n).ok_or_else(invalid)?);
        }
    }
    Ok(())
}

impl Selection {
    // A selection can cover multiple independent Small frames. Read the next
    // few of them, then verify them in parallel. Retained sources and patches
    // still use the dependency walker below.
    pub(crate) fn dense_batch(
        &mut self,
        input: &mut (impl Read + Seek),
        frames: impl Iterator<Item = (u64, Frame)>,
        job: &crate::Job,
    ) -> io::Result<Vec<Vec<u8>>> {
        use crate::qf::dense;
        use rayon::prelude::*;

        let workers = job.options.qfold_workers(true).min(4);
        if workers < 2 {
            return Ok(Vec::new());
        }
        // Keep the checked sources. A chain of patches further on can lead
        // back to one of them, and would start from its root without it.
        let held = self.verified.values().map(|bytes| bytes.len()).sum();
        let mut jobs = Vec::new();
        let mut budget = match job.options.memory_mib {
            0 => super::AUTO,
            m => m,
        }
        .saturating_mul(1 << 20)
        .saturating_sub(held);
        for (offset, frame) in frames.take(workers) {
            job.check()?;
            input.seek(SeekFrom::Start(offset))?;
            let [tag] = take(input)?;
            if !(dense::LZMA..=dense::SHUFFLED).contains(&tag) {
                break;
            }
            // Reserve both buffers and the largest possible model. Block::load
            // validates the actual sizes against the index before scheduling.
            let slot = (frame.raw as usize)
                .min(super::LARGE)
                .next_multiple_of(64 << 10);
            let cost = 2 * slot + dense::MODEL as usize;
            if cost > budget {
                break;
            }
            budget -= cost;
            let mut block = Block::new()?;
            block.load(input, tag, false, true)?;
            if !block.matches(&frame) {
                return Err(invalid());
            }
            jobs.push(block);
        }
        // A tiny second PPMd block still needs an entire 16 MiB model.
        // Avoid overlapping model lifetimes for a short final tail.
        let short_tail = matches!(jobs.as_slice(), [head, tail]
            if head.kind == dense::PPMD && tail.kind == dense::PPMD
                && tail.len <= head.len / 32);
        if jobs.len() < 2 || short_tail {
            return jobs.into_iter().map(|b| Ok(b.decode()?.bytes)).collect();
        }
        if self.pool.is_none() {
            self.pool = Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(workers)
                    .build()
                    .map_err(io::Error::other)?,
            );
        }
        self.pool.as_ref().unwrap().install(|| {
            jobs.into_par_iter()
                .map(|block| Ok(block.decode()?.bytes))
                .collect()
        })
    }

    /// Whether a frame can be read again without decoding it.
    pub(crate) fn holds(&self, i: usize) -> bool {
        self.verified.contains_key(&i)
    }

    fn store(&mut self, i: usize, bytes: Rc<Vec<u8>>) {
        self.verified.insert(i, bytes);
        while self.verified.len() > WINDOW {
            self.verified.pop_first();
        }
    }

    fn resolve(&self, i: usize, block: &mut Block) -> io::Result<()> {
        if block.kind == PATCH {
            block.restore_patch(|back| {
                let source = i.checked_sub(1 + back)?;
                self.verified.get(&source).map(|bytes| bytes.as_slice())
            })?;
        }
        Ok(())
    }

    pub(crate) fn read(
        &mut self,
        input: &mut (impl Read + Seek),
        index: usize,
        mut locate: impl FnMut(usize) -> io::Result<(u64, Frame)>,
    ) -> io::Result<Rc<Vec<u8>>> {
        if let Some(data) = self.verified.get(&index) {
            return Ok(data.clone());
        }
        let mut target = load(input, locate(index)?)?;
        if target.kind == PATCH {
            let mut pending = BTreeSet::new();
            enqueue(&mut pending, index, target.references()?)?;
            let mut needed = Vec::new();
            while let Some(i) = pending.pop_last() {
                if !self.verified.contains_key(&i) {
                    enqueue(&mut pending, i, inspect(input, locate(i)?)?)?;
                }
                needed.push(i);
            }
            // Preserve verified sources needed later in the traversal. A new
            // branch may start far behind the current eight-frame window.
            let mut saved = std::mem::take(&mut self.verified);
            for i in needed.into_iter().rev() {
                let data = if let Some(bytes) = saved.remove(&i) {
                    bytes
                } else {
                    let mut source = load(input, locate(i)?)?;
                    if !source.retain {
                        return Err(invalid());
                    }
                    self.resolve(i, &mut source)?;
                    Rc::new(source.bytes)
                };
                self.store(i, data);
            }
            self.resolve(index, &mut target)?;
            for (i, bytes) in saved {
                if i < index && index - i < WINDOW {
                    self.store(i, bytes);
                }
            }
        }
        // Share verified data with the output cursor. A second full frame
        // copy is unnecessary even if the cursor outlives cache eviction.
        let bytes = Rc::new(target.bytes);
        if target.retain {
            self.store(index, Rc::clone(&bytes));
        }
        Ok(bytes)
    }
}

#[test]
fn selected_large_patch_reads_literals_into_output_and_rejects_bad_crc() -> io::Result<()> {
    let mut expected = vec![0x51; super::LARGE];
    expected[..4096].fill(0x43);
    let mut patch = vec![1, 0, 1];
    patch.extend([0; 8]);
    patch.extend(4096u32.to_le_bytes());
    patch.push(0);
    let header = patch.len();
    patch.extend(&expected[4096..]);
    let mut wire = Vec::new();
    let mut index = Vec::new();
    let source = &expected[..4096];
    for (tag, raw, payload) in [
        (super::RAW | RETAIN, source, source),
        (PATCH, expected.as_slice(), patch.as_slice()),
    ] {
        let frame = Frame {
            raw: raw.len() as u32,
            packed: payload.len() as u32,
            crc: crc32fast::hash(raw),
        };
        index.push((wire.len() as u64, frame));
        wire.push(tag);
        wire.extend(frame.raw.to_le_bytes());
        wire.extend(frame.packed.to_le_bytes());
        wire.extend(frame.crc.to_le_bytes());
        wire.extend(payload);
    }
    let mut reader = io::Cursor::new(wire);
    let block = load(&mut reader, index[1])?;
    assert_eq!(block.payload.len(), header);
    assert_eq!(block.literal_tail, Some(expected.len() - source.len()));
    drop(block);
    let read =
        |reader: &mut io::Cursor<Vec<u8>>| Selection::default().read(reader, 1, |i| Ok(index[i]));
    assert!(*read(&mut reader)? == expected);
    *reader.get_mut().last_mut().unwrap() ^= 1;
    assert!(read(&mut reader).is_err());
    Ok(())
}

#[test]
fn selection_walks_long_chains_and_reuses_checked_sources() -> io::Result<()> {
    let mut stream = Vec::new();
    let mut index = Vec::new();
    let bytes = vec![42u8; 4096];
    let crc = crc32fast::hash(&bytes);
    for i in 0..1024 {
        let mut payload = Vec::new();
        if i == 0 {
            payload.extend_from_slice(&bytes);
        } else {
            payload.extend_from_slice(&1u16.to_le_bytes());
            payload.push(1);
            payload.extend_from_slice(&[0; 8]);
            payload.extend_from_slice(&4096u32.to_le_bytes());
            payload.push(0);
        }
        let packed = payload.len() as u32;
        index.push((
            stream.len() as u64,
            Frame {
                raw: 4096,
                packed,
                crc,
            },
        ));
        stream.push(RETAIN | if i == 0 { super::RAW } else { PATCH });
        stream.extend_from_slice(&4096u32.to_le_bytes());
        stream.extend_from_slice(&packed.to_le_bytes());
        stream.extend_from_slice(&crc.to_le_bytes());
        stream.extend(payload);
    }
    let mut reader = io::Cursor::new(stream);
    let mut selection = Selection::default();
    for (target, limit) in [(1022, 1023), (1023, 1), (1022, 0), (90, 91)] {
        let mut loaded = BTreeSet::new();
        let out = selection.read(&mut reader, target, |i| {
            loaded.insert(i);
            Ok(index[i])
        })?;
        assert_eq!(*out, bytes);
        assert!(Rc::ptr_eq(&out, &selection.verified[&target]));
        assert_eq!(loaded.len(), limit);
        assert!(selection.verified.len() <= WINDOW);
    }
    // Picking frames all along the chain must not go back to its root each
    // time. Every frame is looked up to find its sources and to decode it.
    let mut job = crate::Job::default();
    job.options.threads = 8;
    let mut selection = Selection::default();
    let mut lookups = 0;
    for target in (0..index.len()).step_by(2 * WINDOW) {
        let next = index[target..].iter().step_by(2 * WINDOW).copied();
        assert!(selection.dense_batch(&mut reader, next, &job)?.is_empty());
        selection.read(&mut reader, target, |i| {
            lookups += 1;
            Ok(index[i])
        })?;
    }
    assert!(lookups < 2 * index.len(), "{lookups}");
    Ok(())
}

#[test]
fn dense_selection_respects_budget_threads_and_corruption() -> io::Result<()> {
    use crate::qf::dense::{MODEL, PPMD};
    use std::io::Write;
    let mut data = Vec::new();
    let mut entries = Vec::new();
    let mut originals = Vec::new();
    for i in 0..4 {
        let count = if i == 0 { 32 * 500 } else { 500 };
        let raw = format!("selected frame {i}\n").repeat(count).into_bytes();
        let mut encoder =
            ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, MODEL).map_err(io::Error::other)?;
        encoder.write_all(&raw)?;
        let packed = encoder.finish(false)?;
        let frame = Frame {
            raw: raw.len() as u32,
            packed: packed.len() as u32,
            crc: crc32fast::hash(&raw),
        };
        entries.push((data.len() as u64, frame));
        data.push(PPMD);
        data.extend(frame.raw.to_le_bytes());
        data.extend(frame.packed.to_le_bytes());
        data.extend(frame.crc.to_le_bytes());
        data.extend(packed);
        originals.push(raw);
    }
    let mut reader = io::Cursor::new(data);
    let mut job = crate::Job::default();
    let mut selection = Selection::default();
    job.options.threads = 1;
    assert!(
        selection
            .dense_batch(&mut reader, entries.iter().copied(), &job)?
            .is_empty()
    );
    assert_eq!(reader.position(), 0);

    job.options.threads = 8;
    // The tiny second PPMd frame can reuse the first model's budget.
    assert_eq!(
        selection.dense_batch(&mut reader, entries[..2].iter().copied(), &job)?,
        originals[..2]
    );
    assert!(selection.pool.is_none());

    // Matching index and header must not mask a damaged tail.
    entries[1].1.crc ^= 1;
    reader.get_mut()[entries[1].0 as usize + 9] ^= 1;
    assert!(
        selection
            .dense_batch(&mut reader, entries[..2].iter().copied(), &job)
            .is_err()
    );
    entries[1].1.crc ^= 1;
    reader.get_mut()[entries[1].0 as usize + 9] ^= 1;

    job.options.memory_mib = 64;
    assert_eq!(
        selection.dense_batch(&mut reader, entries.iter().copied(), &job)?,
        originals[..3]
    );
    job.options.memory_mib = 0;
    assert_eq!(
        selection.dense_batch(&mut reader, entries.iter().copied(), &job)?,
        originals
    );

    // Sources of patches stay. They only take their share of the budget.
    selection.store(3, Rc::new(vec![1; 20 << 20]));
    for (budget, count) in [(0, 4), (64, 2)] {
        job.options.memory_mib = budget;
        let batch = selection.dense_batch(&mut reader, entries.iter().copied(), &job)?;
        assert_eq!(batch, originals[..count]);
        assert!(selection.verified.contains_key(&3));
    }
    job.options.memory_mib = 0;
    selection.verified.clear();

    // A dependency or retained source needs the ordinary walker. Don't even
    // inspect the following frame when the first one needs a dependency.
    for tag in [PATCH, RETAIN | PPMD] {
        reader.get_mut()[0] = tag;
        assert!(
            selection
                .dense_batch(&mut reader, entries.iter().copied(), &job)?
                .is_empty()
        );
        assert_eq!(reader.position(), 1);
    }
    reader.get_mut()[0] = PPMD;
    // Corruption in a later member must fail the entire batch.
    let last = entries[3].0 as usize;
    entries[3].1.crc ^= 1;
    assert!(
        selection
            .dense_batch(&mut reader, entries.iter().copied(), &job)
            .is_err()
    );
    reader.get_mut()[last + 9] ^= 1;
    assert!(
        selection
            .dense_batch(&mut reader, entries.iter().copied(), &job)
            .is_err()
    );
    Ok(())
}
