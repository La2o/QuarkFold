//! Indexed archives have no TAR padding or repeated headers. Reuse the v4
//! section planner for large files and match small files during their only read.
use super::*;
use crate::indexed::{Builder, Kind};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[cfg(test)]
#[path = "split_lab.rs"]
mod split_lab;

const INLINE: u64 = 64 << 10;
const BATCH: usize = 64;

pub(super) fn write(
    out: &mut dyn Write,
    sources: &[Source],
    job: &Job,
    v6: bool,
) -> Result<Vec<(u64, u8)>> {
    let total = job.total.load(Relaxed);
    let dense = v6 && job.options.preset == Preset::Small;
    let (copies, recipes) = sections::indexed_plan(sources, job, v6)?;
    let mut dir = Builder::new(sources.len())?;
    job.done.store(0, Relaxed);
    job.total.store(total, Relaxed);
    job.phase("Archiving", sources.len());
    let threads = job.options.qfold_workers(false);
    let threads = if dense {
        // The model and the match finder run sequentially in each worker.
        let budget = if job.options.memory_mib == 0 {
            256
        } else {
            job.options.memory_mib
        };
        threads.min((budget.saturating_sub(16) / 72).max(1))
    } else if v6
        && total >= 96 << 20
        && job.options.memory_mib != 0
        && job.options.preset == Preset::Balanced
    {
        // Reserve room for the rolling history and two waves of larger frames.
        threads.min((job.options.memory_mib.saturating_sub(32) / 24).max(1))
    } else {
        threads
    };
    // Avoid a second, idle worker pool for archives of large files.
    let pool = sources
        .iter()
        .any(|s| !s.entry.dir && s.entry.size < INLINE)
        .then(|| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads.min(4))
                .build()
        })
        .transpose()?;
    let mut seen = HashMap::new();
    let level = Qf.compression_level(job.options.preset).unwrap() as i32;
    let version = if v6 { 6 } else { 5 };
    let mut tags = Vec::new();
    let track = (v6 && !job.has_password()).then_some(&mut tags);
    let frames = qf::encode_tracked(out, level, threads, total, version, track, |stream| {
        stream.checkpoint = job.checkpoint.clone();
        stream.restore_overhead = job.options.restore_overhead;
        // Align sizable files to independent frames in the Small preset.
        // A zero-capacity writer forwards every byte before a frame boundary.
        let mut buf = BufWriter::with_capacity(if dense { 0 } else { 256 << 10 }, stream);
        for (batch_id, batch) in sources.chunks(BATCH).enumerate() {
            job.check()?;
            let start = batch_id * BATCH;
            // Bounded to 4 MiB of small file data. Commit in archive order,
            // independent of the order that worker reads complete.
            let small = if let Some(pool) = &pool {
                pool.install(|| {
                    batch
                        .par_iter()
                        .enumerate()
                        .map(|(j, s)| -> Result<_> {
                            if s.entry.dir || s.entry.size >= INLINE {
                                return Ok(None);
                            }
                            job.check()?;
                            job.parallel_item(start + j, &s.entry.name);
                            let mut bytes = vec![0; s.entry.size as usize];
                            let mut f = File::open(&s.path)?;
                            f.read_exact(&mut bytes)?;
                            ensure!(f.read(&mut [0])? == 0, "Source length changed");
                            let hash: [u8; 32] = Sha256::digest(&bytes).into();
                            job.finished_item(start + j);
                            Ok(Some((hash, bytes)))
                        })
                        .collect::<Result<Vec<_>>>()
                })?
            } else {
                Vec::new()
            };
            let mut small = small.into_iter();
            for (j, s) in batch.iter().enumerate() {
                let data = small.next().flatten();
                let i = start + j;
                job.check()?;
                job.file_item(i, &s.entry.name, s.entry.size);
                let size = s.entry.size;
                if dense && size >= INLINE {
                    buf.get_mut().submit()?;
                }
                let kind = if s.entry.dir {
                    Kind::Directory
                } else if let Some((hash, bytes)) = data {
                    let source = if size > 0 {
                        *seen.entry((size, hash)).or_insert(i)
                    } else {
                        i
                    };
                    job.done.fetch_add(size, Relaxed);
                    if source == i {
                        buf.write_all(&bytes)?;
                        Kind::File
                    } else {
                        Kind::Copy(source)
                    }
                } else if let Some(&original) = copies.get(&i) {
                    job.done.fetch_add(size, Relaxed);
                    Kind::Copy(original)
                } else if let Some(recipe) = recipes.get(&i) {
                    ensure!(
                        io::copy(&mut recipe.reader(s, job)?, &mut buf)? == recipe.length,
                        "Invalid recipe length"
                    );
                    Kind::Recipe(recipe.length)
                } else {
                    let mut file = Tracked(File::open(&s.path)?, job);
                    #[cfg(test)]
                    let size = if dense && split_lab::enabled(size) {
                        let mut raw = vec![0; size as usize];
                        file.read_exact(&mut raw)?;
                        let mut start = 0;
                        for cut in split_lab::cuts(i, &raw) {
                            buf.write_all(&raw[start..cut])?;
                            buf.get_mut().submit()?;
                            start = cut;
                        }
                        buf.write_all(&raw[start..])?;
                        0 // The ordinary copy below must now see EOF.
                    } else {
                        size
                    };
                    if v6 && size >= 8 << 20 {
                        if !buf.buffer().is_empty() {
                            // Forward a preceding small file without flushing the
                            // encoder's current frame or draining its worker queue.
                            // Otherwise one short file forces the entire next file
                            // through the staging buffer.
                            let capacity = buf.capacity();
                            let stream = buf.into_inner().map_err(|e| e.into_error())?;
                            buf = BufWriter::with_capacity(capacity, stream);
                        }
                        buf.get_mut().ingest(&mut file, size)?;
                    } else {
                        ensure!(
                            io::copy(&mut file, &mut buf)? == size,
                            "Source length changed"
                        );
                    }
                    Kind::File
                };
                if dense && size >= INLINE {
                    buf.get_mut().submit()?;
                }
                let mtime = filetime::FileTime::from_system_time(s.metadata.modified()?)
                    .unix_seconds()
                    .clamp(-11_644_473_600, 253_402_300_799);
                dir.push(&s.entry, mtime, kind)?;
            }
        }
        job.phase("Finishing compression", sources.len());
        buf.flush()?;
        Ok(())
    })?;
    job.check()?;
    job.phase("Writing QFold index", sources.len());
    dir.finish(out, &frames)?;
    // Header locations come exclusively from frames we just wrote. No input
    // file data or user-supplied offset is ever used to seek the stage.
    let mut offset = crate::indexed::V6.len() as u64;
    let mut edits = Vec::new();
    for (tag, frame) in tags.into_iter().zip(frames) {
        if tag & qf::RETAIN != 0 {
            edits.push((offset, tag));
        }
        offset += 13 + u64::from(frame.packed);
    }
    Ok(edits)
}
