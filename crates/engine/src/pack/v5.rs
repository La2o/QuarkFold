//! Indexed archives have no TAR padding or repeated headers. Reuse the v4
//! section planner for large files and match small files during their only read.
use super::*;
use crate::indexed::{Builder, Kind};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
#[path = "split_lab.rs"]
mod split_lab;

pub(super) const INLINE: u64 = 64 << 10;
const BATCH: usize = 64;
const READ_AHEAD: u64 = 1 << 20;

fn is_inline(s: &Source) -> bool {
    !s.entry.dir && s.entry.size < INLINE
}

// The inline deduplication key always includes length. Only repeated,
// nonempty lengths can ever need a digest or an entry in the copy map.
// Count across the whole job, including files beyond a read-ahead cut.
fn inline_lengths(sources: &[Source]) -> (usize, Vec<u64>) {
    let mut count = 0;
    let mut seen = [0u64; INLINE as usize / 64];
    let mut repeated = Vec::new();
    for source in sources.iter().filter(|s| is_inline(s)) {
        count += 1;
        let size = source.entry.size as usize;
        if size == 0 {
            continue;
        }
        let (word, bit) = (size / 64, 1u64 << (size % 64));
        if seen[word] & bit != 0 {
            if repeated.is_empty() {
                repeated.resize(seen.len(), 0);
            }
            repeated[word] |= bit;
        }
        seen[word] |= bit;
    }
    (count, repeated)
}

// Even a zero-length file must be opened and checked for growth.
fn read_inline(s: &Source, repeated: &[u64]) -> Result<(Option<[u8; 32]>, Vec<u8>)> {
    let size = s.entry.size as usize;
    let mut bytes = vec![0; size];
    let mut f = File::open(&s.path)?;
    f.read_exact(&mut bytes)?;
    ensure!(f.read(&mut [0])? == 0, "Source length changed");
    let hash = repeated
        .get(size / 64)
        .is_some_and(|word| word & (1u64 << (size % 64)) != 0)
        .then(|| Sha256::digest(&bytes).into());
    Ok((hash, bytes))
}

// Never stage files beyond a direct-read stream. Even a few small files
// would otherwise stay live while an entire large file is compressed.
// Count empty files as reads: opening them still detects source changes.
fn inline_batch(batch: &[Source]) -> (usize, bool) {
    let mut bytes = 0;
    let mut read = false;
    let mut direct = false;
    for (i, source) in batch.iter().enumerate() {
        if source.entry.dir {
            continue;
        }
        let size = source.entry.size;
        if size >= 8 << 20 {
            if read {
                return (i, true);
            }
            direct = true;
        } else if size < INLINE {
            if direct || bytes + size > READ_AHEAD {
                return (i, read);
            }
            read = true;
            bytes += size;
        }
    }
    (batch.len(), read)
}

// A run of large ZIP containers can have identical compressed members
// farther apart than the usual 16 or 24 MiB history. Probe local headers
// only when at least two files can benefit from the full 32 MiB reach.
fn large_containers(sources: &[Source], total: u64, limit: u64, job: &Job) -> Result<bool> {
    if !(32 << 20..limit).contains(&total) || (1..64).contains(&job.options.memory_mib) {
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

pub(super) fn workers(options: Options, v6: bool, wide: bool, total: u64) -> usize {
    let threads = options.qfold_workers(false);
    if v6 && options.preset == Preset::Small {
        // The model and the match finder run sequentially in each worker.
        let budget = if options.memory_mib == 0 {
            256
        } else {
            options.memory_mib
        };
        threads.min((budget.saturating_sub(16) / 72).max(1))
    } else if v6
        && (wide || total >= 96 << 20)
        && options.memory_mib != 0
        && options.preset == Preset::Balanced
    {
        // Reserve room for the rolling history and two waves of larger frames.
        threads.min((options.memory_mib.saturating_sub(32) / 32).max(1))
    } else {
        threads
    }
}

/// Where to mark the frames that a patch refers to, and the marked tags.
pub(super) fn retained(tags: Vec<u8>, frames: &[crate::indexed::Frame]) -> Vec<(u64, u8)> {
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
    edits
}

/// How files are divided into frames.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    v6: bool,
    preset: Preset,
    /// Large containers need the full eight-frame reach.
    pub wide: bool,
    long_history: bool,
    /// Similar files share a frame, and others start a new one.
    align: bool,
}

impl Layout {
    pub(super) fn new(
        sources: &[Source],
        total: u64,
        preset: Preset,
        v6: bool,
        job: &Job,
    ) -> Result<Self> {
        let dense = v6 && preset == Preset::Small;
        // Use the full eight-frame reach for larger backups. Per-file cuts
        // otherwise consume history slots even for short tails, preventing
        // matches that the Balanced writer can still see.
        let dense_window = dense && !(1..96).contains(&job.options.memory_mib);
        // Larger jobs use the full reach anyway, unless memory is tight.
        let limit = if dense { similar::LIMIT } else { 256 << 20 };
        let wide = v6
            && (dense_window || preset == Preset::Balanced)
            && large_containers(sources, total, limit, job)?;
        let continuous = dense_window && (wide || total >= limit);
        Ok(Self {
            v6,
            preset,
            wide,
            long_history: wide || (dense_window && total >= 256 << 20),
            align: dense && !continuous,
        })
    }
}

/// Files to store, and what the planner found about them.
pub(super) struct Files<'a> {
    sources: &'a [Source],
    /// The number of entries before them in the directory.
    base: usize,
    // Entry numbers in these already count the entries before them. They
    // can also refer to those.
    copies: HashMap<usize, usize>,
    recipes: HashMap<usize, sections::Recipe>,
}

impl<'a> Files<'a> {
    /// What is known already refers to the entries before these files.
    pub(super) fn new(
        sources: &'a [Source],
        base: usize,
        known: sections::Plan,
        (mut copies, mut recipes): sections::Plan,
    ) -> Self {
        for original in copies.values_mut() {
            *original += base;
        }
        for recipe in recipes.values_mut() {
            recipe.shift(base);
        }
        copies.extend(known.0);
        recipes.extend(known.1);
        Self {
            sources,
            base,
            copies,
            recipes,
        }
    }
}

pub(super) fn write(
    out: &mut dyn Write,
    sources: &[Source],
    job: &Job,
    v6: bool,
    pair: Option<zip_neighbors::Scans>,
) -> Result<Vec<(u64, u8)>> {
    let total = job.total.load(Relaxed);
    let preset = job.options.preset;
    let plan = sections::indexed_plan(sources, &HashSet::new(), job.options, job, v6, pair)?;
    let files = Files::new(sources, 0, Default::default(), plan);
    let mut dir = Builder::new(sources.len())?;
    job.done.store(0, Relaxed);
    job.total.store(total, Relaxed);
    job.phase("Archiving", sources.len());
    let layout = Layout::new(sources, total, preset, v6, job)?;
    let threads = workers(job.options, v6, layout.wide, total);
    let level = Qf.compression_level(preset).unwrap() as i32;
    let version = if v6 { 6 } else { 5 };
    let mut tags = Vec::new();
    let track = (v6 && !job.has_password()).then_some(&mut tags);
    let frames = qf::encode_tracked(out, level, threads, total, version, track, |stream| {
        if layout.long_history {
            stream.widen_history();
        }
        stream.checkpoint = job.checkpoint.clone();
        append(stream, &files, layout, threads, &mut dir, job)
    })?;
    job.check()?;
    job.phase("Writing QFold index", sources.len());
    dir.finish(out, &frames)?;
    Ok(retained(tags, &frames))
}

/// Compress the files and add their records to the directory.
pub(super) fn append(
    stream: &mut qf::Encoder<'_>,
    files: &Files<'_>,
    layout: Layout,
    threads: usize,
    dir: &mut Builder,
    job: &Job,
) -> Result<()> {
    let Layout {
        v6, preset, align, ..
    } = layout;
    #[cfg(test)]
    let dense = v6 && preset == Preset::Small;
    let sources = files.sources;
    let inline = |i: usize| is_inline(&sources[i]) && !files.copies.contains_key(&i);
    let (inline_count, repeated) = inline_lengths(sources);
    let pool = (threads > 1 && inline_count > 1)
        .then(|| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads.min(4))
                .build()
        })
        .transpose()?;
    let mut seen = HashMap::new();
    stream.restore_overhead = job.options.restore_overhead;
    // Smaller Small jobs choose which files share a frame. A zero-capacity
    // writer forwards every byte before such a choice.
    let mut buf = BufWriter::with_capacity(if align { 0 } else { 256 << 10 }, stream);
    let bounded = pool.is_some() && v6 && threads >= 8 && preset == Preset::Balanced;
    let mut start = 0;
    while start < sources.len() {
        job.check()?;
        let batch = &sources[start..(start + BATCH).min(sources.len())];
        let (len, read) = if bounded {
            inline_batch(batch)
        } else {
            (batch.len(), true)
        };
        let batch = &batch[..len];
        // Only the read barrier moves. The source indices, deduplication map,
        // frame boundaries, and order of writes are unchanged.
        // Do not dispatch directory-only or single-reader batches.
        let parallel = pool
            .as_ref()
            .filter(|_| read && (start..start + len).filter(|&i| inline(i)).nth(1).is_some());
        let small = if let Some(pool) = parallel {
            pool.install(|| {
                batch
                    .par_iter()
                    .enumerate()
                    .map(|(j, s)| -> Result<_> {
                        if !inline(start + j) {
                            return Ok(None);
                        }
                        job.check()?;
                        job.parallel_item(start + j, &s.entry.name);
                        let data = read_inline(s, &repeated)?;
                        job.finished_item(start + j);
                        Ok(Some(data))
                    })
                    .collect::<Result<Vec<_>>>()
            })?
        } else {
            Vec::new()
        };
        let mut small = small.into_iter();
        for (j, s) in batch.iter().enumerate() {
            let i = start + j;
            job.check()?;
            job.file_item(i, &s.entry.name, s.entry.size);
            let data = if parallel.is_none() && inline(i) {
                Some(read_inline(s, &repeated)?)
            } else {
                small.next().flatten()
            };
            let size = s.entry.size;
            // A copy stores nothing here, and a recipe often very little.
            let stored = if files.copies.contains_key(&i) {
                0
            } else {
                files.recipes.get(&i).map_or(size, |recipe| recipe.length)
            };
            let divide = align && stored >= INLINE;
            if divide {
                buf.get_mut().divide(stored)?;
            }
            let kind = if s.entry.dir {
                Kind::Directory
            } else if let Some(&original) = files.copies.get(&i) {
                job.done.fetch_add(size, Relaxed);
                Kind::Copy(original)
            } else if let Some((hash, bytes)) = data {
                let source = if let Some(hash) = hash {
                    *seen.entry((size, hash)).or_insert(i)
                } else {
                    i
                };
                job.done.fetch_add(size, Relaxed);
                if source == i {
                    buf.write_all(&bytes)?;
                    Kind::File
                } else {
                    Kind::Copy(files.base + source)
                }
            } else if let Some(recipe) = files.recipes.get(&i) {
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
            if divide {
                buf.get_mut().divide(0)?;
            }
            let mtime = filetime::FileTime::from_system_time(s.metadata.modified()?)
                .unix_seconds()
                .clamp(-11_644_473_600, 253_402_300_799);
            dir.push(&s.entry, mtime, kind)?;
        }
        start += len;
    }
    job.phase("Finishing compression", sources.len());
    buf.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_digests_only_for_repeated_positive_lengths() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut inputs = Vec::new();
        for i in 0..BATCH {
            let path = tmp.path().join(format!("folder-{i}"));
            fs::create_dir(&path)?;
            inputs.push(path);
        }
        for (name, size, byte) in [
            ("empty", 0, 0u8),
            ("unique", 63, 1),
            ("first", 64, 2),
            ("different", 64, 3),
            ("copy", 64, 2),
            ("last", 65_535, 4),
        ] {
            let path = tmp.path().join(name);
            fs::write(&path, vec![byte; size])?;
            inputs.push(path);
        }
        let mut job = Job::default();
        job.options.preset = Preset::Balanced;
        let (sources, _) = collect(&inputs, None, &job)?;
        let files = &sources[BATCH..];
        assert_eq!(inline_lengths(&sources[..BATCH]), (0, Vec::new()));
        assert_eq!(inline_lengths(&files[..2]), (2, Vec::new()));
        let (count, repeated) = inline_lengths(&sources);
        assert_eq!(count, 6);
        for (i, source) in files.iter().enumerate() {
            let (hash, _) = read_inline(source, &repeated)?;
            assert_eq!(hash.is_some(), (2..=4).contains(&i));
        }
        for threads in [1, 8] {
            job.options.threads = threads;
            let total = 63 + 64 * 3 + 65_535;
            job.total.store(total, Relaxed);
            let mut out = Vec::new();
            write(&mut out, &sources, &job, true, None)?;
            assert_eq!(job.done.load(Relaxed), total);
            let directory = crate::indexed::Directory::load(&mut Cursor::new(out), &job)?;
            let entries = &directory.records[BATCH..];
            assert!(matches!(entries[3].kind, Kind::File));
            assert!(matches!(entries[4].kind, Kind::Copy(id) if id == BATCH + 2));
        }
        fs::write(&files[0].path, [1u8])?;
        assert!(read_inline(&files[0], &repeated).is_err());
        fs::write(&files[1].path, [2u8; 62])?;
        assert!(read_inline(&files[1], &repeated).is_err());
        Ok(())
    }

    #[test]
    fn balanced_inline_staging_is_bounded_and_preserves_cross_batch_copies() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut inputs = Vec::new();
        for i in 0..36 {
            let path = temp.path().join(format!("{i:02}.txt"));
            fs::write(&path, [b'a' + i % 5; 60 << 10])?;
            inputs.push(path);
        }
        let mut job = Job::default();
        job.options.preset = Preset::Balanced;
        job.options.memory_mib = 0;
        let (mut sources, _) = collect(&inputs, None, &job)?;
        assert_eq!(inline_batch(&sources), (17, true));
        // At this length both worker counts select the same uniform level.
        // Seven workers use the original 64-file staging path.
        let mut baseline = Vec::<u8>::new();
        let mut bounded = Vec::<u8>::new();
        for (threads, out) in [(7, &mut baseline), (8, &mut bounded)] {
            job.options.threads = threads;
            job.total.store((60 << 10) * 36, Relaxed);
            write(out, &sources, &job, true, None)?;
            assert_eq!(job.done.load(Relaxed), (60 << 10) * 36);
        }
        assert_eq!(baseline, bounded);

        sources[1].entry.size = 8 << 20;
        sources[2].entry.size = 0;
        assert_eq!(inline_batch(&sources), (1, true));
        assert_eq!(inline_batch(&sources[1..]), (1, false));
        assert_eq!(inline_batch(&sources[2..3]), (1, true));
        Ok(())
    }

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
        assert!(!large_containers(&sources, 48 << 20, 256 << 20, &job)?);
        fs::write(&second, b"PK\x03\x04")?;
        assert!(large_containers(&sources, 48 << 20, 256 << 20, &job)?);
        assert!(!large_containers(&sources, 128 << 20, 256 << 20, &job)?);
        job.options.memory_mib = 32;
        assert!(!large_containers(&sources, 48 << 20, 256 << 20, &job)?);

        // Whether a job is wide, has a long history, and starts new frames
        // for files that do not resemble each other.
        let mut check = |size: u64, total, preset, memory, expected| -> Result<()> {
            for source in sources.iter_mut().filter(|s| !s.entry.dir) {
                source.entry.size = size;
            }
            job.options.memory_mib = memory;
            let layout = Layout::new(&sources, total, preset, true, &job)?;
            let found = (layout.wide, layout.long_history, layout.align);
            assert_eq!(found, expected, "{size} {total} {preset:?} {memory}");
            Ok(())
        };
        let (small, balanced) = (Preset::Small, Preset::Balanced);
        const MIB: u64 = 1 << 20;
        for memory in [0, 96] {
            check(MIB, 2 * MIB, small, memory, (false, false, true))?;
            check(24 * MIB, 48 * MIB, small, memory, (true, true, false))?;
            check(MIB, 256 * MIB - 1, small, memory, (false, false, true))?;
            check(MIB, 256 * MIB, small, memory, (false, true, true))?;
            check(MIB, 1024 * MIB - 1, small, memory, (false, true, true))?;
            check(MIB, 1024 * MIB, small, memory, (false, true, false))?;
        }
        // Too little memory for the long reach.
        for memory in [64, 95] {
            check(24 * MIB, 48 * MIB, small, memory, (false, false, true))?;
            check(MIB, 1024 * MIB, small, memory, (false, false, true))?;
        }
        check(24 * MIB, 48 * MIB, balanced, 64, (true, true, false))?;
        check(MIB, 1024 * MIB, balanced, 0, (false, false, false))?;
        check(24 * MIB, 48 * MIB, Preset::Fast, 0, (false, false, false))?;
        for source in sources.iter_mut().filter(|s| !s.entry.dir) {
            source.entry.size = 24 << 20;
        }
        job.options.memory_mib = 128;
        job.cancel();
        assert!(large_containers(&sources, 48 << 20, 256 << 20, &job).is_err());
        Ok(())
    }

    #[test]
    fn a_long_history_uses_the_largest_frames() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let first = dir.path().join("first.zip");
        let second = dir.path().join("second.zip");
        let mut job = Job::default();
        job.options.preset = Preset::Balanced;
        for (signature, expected) in [(b"PK\x03\x04", true), (b"data", false)] {
            let mut total = 0;
            for (path, size) in [(&first, 16 << 20), (&second, (16 << 20) + 1)] {
                let mut bytes = vec![0; size];
                bytes[..4].copy_from_slice(signature);
                fs::write(path, bytes)?;
                total += size as u64;
            }
            let (sources, _) = collect(&[first.clone(), second.clone()], None, &job)?;
            job.total.store(total, Relaxed);
            let mut out = Vec::new();
            write(&mut out, &sources, &job, true, None)?;
            let archive = crate::indexed::Directory::load(&mut Cursor::new(out), &job)?;
            let largest = archive.frames.iter().map(|frame| frame.raw as usize).max();
            assert_eq!(largest == Some(qf::LARGE), expected, "{largest:?}");
        }
        Ok(())
    }
}
