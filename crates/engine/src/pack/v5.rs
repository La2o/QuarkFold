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

// A run of large ZIP containers can have identical compressed members
// farther apart than the usual 16 or 24 MiB history. Probe local headers
// only when at least two files can benefit from the full 32 MiB reach.
fn large_containers(sources: &[Source], total: u64, job: &Job) -> Result<bool> {
    if !(32 << 20..256 << 20).contains(&total) || (1..64).contains(&job.options.memory_mib) {
        return Ok(false);
    }
    let minimum = if total < 96 << 20 { 16 << 20 } else { 24 << 20 };
    let candidates = sources.iter().filter(|s| {
        !s.entry.dir && s.link.is_none() && (minimum..=32 << 20).contains(&s.entry.size)
    });
    if candidates.clone().count() < 2 {
        return Ok(false);
    }
    let mut count = 0;
    let mut bytes = 0;
    for s in candidates {
        job.check()?;
        let mut magic = [0; 4];
        File::open(&s.path)?.read_exact(&mut magic)?;
        if &magic == b"PK\x03\x04" {
            count += 1;
            bytes += s.entry.size;
            if count >= 2 && bytes >= total / 2 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(super) fn write(
    out: &mut dyn Write,
    sources: &[Source],
    job: &Job,
    v6: bool,
    pair: Option<zip_neighbors::Scans>,
) -> Result<Vec<(u64, u8)>> {
    let total = job.total.load(Relaxed);
    let dense = v6 && job.options.preset == Preset::Small;
    let (copies, recipes) = sections::indexed_plan(sources, job, v6, pair)?;
    let mut dir = Builder::new(sources.len())?;
    job.done.store(0, Relaxed);
    job.total.store(total, Relaxed);
    job.phase("Archiving", sources.len());
    // Use the full eight-frame reach for larger backups. Per-file cuts
    // otherwise consume history slots even for short tails, preventing
    // matches that the Balanced writer can still see.
    let dense_window = dense && !(1..96).contains(&job.options.memory_mib);
    let wide = v6
        && (dense_window || job.options.preset == Preset::Balanced)
        && large_containers(sources, total, job)?;
    let continuous = dense_window && (wide || total >= 256 << 20);
    let align = dense && !continuous;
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
        && (wide || total >= 96 << 20)
        && job.options.memory_mib != 0
        && job.options.preset == Preset::Balanced
    {
        // Reserve room for the rolling history and two waves of larger frames.
        threads.min((job.options.memory_mib.saturating_sub(32) / 32).max(1))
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
        if wide || continuous {
            stream.widen_history();
        }
        stream.checkpoint = job.checkpoint.clone();
        stream.restore_overhead = job.options.restore_overhead;
        // Keep independent frames for smaller Small jobs.
        // A zero-capacity writer forwards every byte before a frame boundary.
        let mut buf = BufWriter::with_capacity(if align { 0 } else { 256 << 10 }, stream);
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
                if align && size >= INLINE {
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
                if align && size >= INLINE {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_history_requires_multiple_large_containers_and_enough_memory() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("data");
        fs::create_dir(&root)?;
        let first = root.join("first.dat");
        let second = root.join("second.dat");
        fs::write(&first, b"PK\x03\x04")?;
        fs::write(&second, b"data")?;
        let mut job = Job::default();
        let (mut sources, _) = collect(&[root], None, &job)?;
        // The layout probe only reads the four-byte signatures.
        for source in sources.iter_mut().filter(|s| !s.entry.dir) {
            source.entry.size = 24 << 20;
        }
        assert!(!large_containers(&sources, 48 << 20, &job)?);
        fs::write(&second, b"PK\x03\x04")?;
        assert!(large_containers(&sources, 48 << 20, &job)?);
        assert!(!large_containers(&sources, 128 << 20, &job)?);
        job.options.memory_mib = 32;
        assert!(!large_containers(&sources, 48 << 20, &job)?);
        job.options.memory_mib = 128;
        job.cancel();
        assert!(large_containers(&sources, 48 << 20, &job).is_err());
        Ok(())
    }
}
