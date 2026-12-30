//! Full verification streams the complete payload. Selected extraction
//! reads only the requested records and their direct dependencies.
use super::*;
use crate::indexed::{Directory, Frame, Kind, Record};
use crate::protection::ReadSeek;
use io::{Seek, SeekFrom};
use std::{cell::RefCell, collections::VecDeque, ops::Range, rc::Rc};

#[cfg(windows)]
const WIDE_TREE: usize = 1024;

#[cfg(windows)]
fn batch_writers(threads: usize, files: usize) -> usize {
    // One writer is the reader itself. Even on short runs it can start
    // immediately without waiting for a free decoder worker.
    threads.min(4).min(files / 2).max(1)
}

#[cfg(windows)]
fn batch_candidate(r: &Record) -> bool {
    matches!(r.kind, Kind::File | Kind::Directory) && r.entry.size <= 2 << 20
}

#[cfg(windows)]
fn stage_small(
    job: &Job,
    zone: zone::Origin,
    path: &Path,
    record: &Record,
    bytes: &[u8],
) -> Result<()> {
    let mut file = zone.create_indexed(path)?;
    file.write_all(bytes)?;
    set_date(date(record.mtime, 0), |times| file.set_times(times))?;
    job.done.fetch_add(record.entry.size, Relaxed);
    Ok(())
}

// Full indexed restores hold the checked records until every file is closed.
// Applying times then needs no second list of joined paths or depth sort.
// Indexed directories have no permission changes that depend on ordering.
fn finish_directories(base: &Path, records: &[Record], job: &Job) -> io::Result<()> {
    let apply = |r: &Record| -> io::Result<()> {
        if r.entry.dir {
            job.check()?;
            let path = base.join(&r.entry.name);
            set_date(date(r.mtime, 0), |times| fs::set_times(&path, times))?;
        }
        Ok(())
    };
    #[cfg(windows)]
    if job.options.threads > 1
        && records.iter().filter(|r| r.entry.dir).nth(31).is_some()
        && let Ok(pool) = rayon::ThreadPoolBuilder::new()
            .num_threads(job.options.threads.min(4))
            .build()
    {
        use rayon::prelude::*;
        return pool.install(|| records.par_iter().try_for_each(apply));
    }
    records.iter().try_for_each(apply)
}

// Only earlier ordinary files can supply recipe bytes, even when the
// archive already contains metadata for every later entry.
fn recipe_source(earlier: &[Record], id: u64) -> Option<&Record> {
    let source = earlier.get(usize::try_from(id).ok()?)?;
    (matches!(source.kind, Kind::File) && source.entry.size >= 64 << 10).then_some(source)
}

/// Sort records by where their content is, so that a frame that several of them
/// need is decoded only once. Folders come first.
fn by_content(chosen: &mut [(usize, &Record)], records: &[Record]) {
    chosen.sort_by_key(|(_, r)| match r.kind {
        Kind::Directory => None,
        Kind::Copy(source) => Some(records[source].offset),
        Kind::File | Kind::Recipe(_) => Some(r.offset),
    });
}

impl Scan<'_> {
    /// Stage a run of independent entries from one verified v6 frame. Files that
    /// span frames and references stay on the streaming path. The pool joins
    /// before the next record, so references always read closed, complete files.
    #[cfg(windows)]
    fn write_batch(
        &mut self,
        stage: &Path,
        records: &[Record],
        at: usize,
        data: &mut qf::Decoder<impl Read>,
        directories_staged: bool,
    ) -> Result<usize> {
        use std::sync::{OnceLock, atomic::AtomicUsize};

        self.job.check()?;
        let (bytes, Some(pool)) = data.ready_bytes()? else {
            return Ok(0);
        };
        // Directory::load checked offsets and total size. Only ordinary files
        // and zero-length directories advance through this contiguous slice.
        let start = records[at].offset;
        const BATCH: usize = 128;
        let count = records[at..]
            .iter()
            .take(BATCH)
            .take_while(|r| {
                batch_candidate(r) && r.offset - start + r.entry.size <= bytes.len() as u64
            })
            .count();
        if count == 0 {
            return Ok(0);
        }
        let batch = &records[at..at + count];
        let (job, zone) = (self.job, self.zone);
        job.phase("Extracting", records.len());
        // Create directories in order. Group work by the number of files, so
        // a directory-heavy run cannot send empty jobs to the decoder pool.
        let mut files = [0usize; BATCH];
        let mut n = 0;
        for (i, r) in batch.iter().enumerate() {
            if !r.entry.dir {
                files[n] = i;
                n += 1;
                continue;
            }
            if directories_staged {
                continue;
            }
            job.check()?;
            let path = stage.join(&r.entry.name);
            fs::create_dir_all(&path).map_err(|e| restoring(stage, &r.entry.name, e))?;
        }
        let files = &files[..n];
        let write = |&i: &usize| -> Result<()> {
            job.check()?;
            let r = &batch[i];
            let name = &r.entry.name;
            job.parallel_item(at + i, name);
            let offset = (r.offset - start) as usize;
            let payload = &bytes[offset..offset + r.entry.size as usize];
            let result = stage_small(job, zone, &stage.join(name), r, payload);
            job.finished_item(at + i);
            result.map_err(|e| restoring(stage, name, e))
        };
        let writers = batch_writers(pool.current_num_threads(), n);
        if writers < 2 {
            files.iter().try_for_each(write)?;
        } else {
            // File sizes and close times vary. Let the reader start writing
            // immediately while the remaining writers finish any decode work.
            // A unique ticket grants one writer each file in this frame.
            let next = AtomicUsize::new(0);
            let failure = OnceLock::new();
            let drain = || {
                while failure.get().is_none() {
                    let Some(index) = files.get(next.fetch_add(1, Relaxed)) else {
                        break;
                    };
                    if let Err(err) = write(index) {
                        let _ = failure.set(err);
                        break;
                    }
                }
            };
            pool.in_place_scope(|scope| {
                for _ in 1..writers {
                    scope.spawn(|_| drain());
                }
                drain();
            });
            if let Some(err) = failure.into_inner() {
                return Err(err);
            }
        }
        let last = &batch[count - 1];
        data.consume_ready((last.offset - start + last.entry.size) as usize)?;
        Ok(count)
    }

    // Directory::load already registered every member with the same job.
    // Reuse those exact, immutable names without retaining a second normalized
    // path set while decoding. Keep cancellation and progress per selected item.
    fn visit_record(
        &mut self,
        position: usize,
        record: &Record,
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        let time = date(record.mtime, 0);
        self.visit_known(position, &record.entry, (Some(time), None), write)
    }

    pub(super) fn v5(&mut self, mut file: Box<dyn ReadSeek>, packed: u64) -> Result<Summary> {
        let index = std::mem::take(&mut self.index);
        let dir = Directory::load_with(&mut file, self.job, index)?;
        let total = dir.records.iter().map(|r| r.entry.size).sum();
        if self.listing {
            self.entries = dir.records.into_iter().map(|r| r.entry).collect();
            return Ok(Summary {
                count: self.entries.len(),
                bytes: total,
                packed,
            });
        }
        if let Some(kept) = &mut self.kept {
            for r in &dir.records {
                kept.add(&r.entry.name, r.entry.dir, Some(date(r.mtime, 0)));
            }
        }
        self.job.total.store(total, Relaxed);
        self.read_totals(dir.records.len(), || Some(total));
        // The underlying reader already buffers small reads. For large
        // payloads, a 256 KiB refill for each short frame header would copy
        // most of that refill into a second buffer. Keep read-ahead for
        // small packed frames where one refill covers multiple entries.
        let bulk = dir.hybrid && dir.end >= (dir.frames.len() as u64) * (512 << 10);
        let capacity = if dir.frames.len() <= 1 || bulk {
            8 << 10
        } else {
            256 << 10
        };
        let workers = self.job.options.qfold_workers(true);
        #[cfg(windows)]
        let parallel_dirs = self.stage.filter(|_| {
            if !dir.hybrid || workers < 3 || dir.frames.len() < 2 {
                return false;
            }
            let count = dir.records.iter().filter(|r| r.entry.dir).count();
            // A large output also gives the worker time to prepare folders
            // alongside long file writes, even with fewer directories.
            let sustained = count >= WIDE_TREE || (count >= 128 && total >= 1 << 30);
            sustained && count >= dir.records.len().div_ceil(4)
        });
        #[cfg(windows)]
        let workers = workers - usize::from(parallel_dirs.is_some());
        let data = qf::Decoder::open(
            BufReader::with_capacity(capacity, file.take(dir.end)),
            workers,
            Some(dir.frames),
            self.job.options.memory_mib,
        )?;
        let records = &dir.records;
        #[cfg(windows)]
        if let Some(base) = parallel_dirs {
            // Reserve one worker for directory I/O while the reader writes
            // files. The index was fully checked and contains no links.
            // If a file wins the race, create_indexed creates its parents.
            // Both paths use create_dir_all and never replace an entry.
            let job = self.job;
            let stop = std::sync::atomic::AtomicBool::new(false);
            std::thread::scope(|scope| -> Result<()> {
                let dirs = std::thread::Builder::new().spawn_scoped(scope, || -> Result<()> {
                    for r in records.iter().filter(|r| r.entry.dir) {
                        if stop.load(Relaxed) {
                            break;
                        }
                        job.check()?;
                        fs::create_dir_all(base.join(&r.entry.name))
                            .inspect_err(|_| stop.store(true, Relaxed))
                            .map_err(|e| restoring(base, &r.entry.name, e))?;
                    }
                    Ok(())
                })?;
                let result = self.restore_records(records, dir.hybrid, data, Some(&stop));
                if result.is_err() {
                    stop.store(true, Relaxed);
                }
                dirs.join()
                    .map_err(|_| io::Error::other("Directory worker stopped"))??;
                result
            })?;
        } else {
            self.restore_records(records, dir.hybrid, data, None)?;
        }
        #[cfg(not(windows))]
        self.restore_records(records, dir.hybrid, data)?;
        if let Some(base) = self.stage {
            finish_directories(base, records, self.job)?;
        }
        Ok(Summary {
            count: dir.records.len(),
            bytes: total,
            packed,
        })
    }

    fn restore_records(
        &mut self,
        records: &[Record],
        hybrid: bool,
        mut data: qf::Decoder<impl Read>,
        #[cfg(windows)] directory_worker: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<()> {
        let stage = self.stage;
        #[cfg(windows)]
        let mut staged_until = 0;
        #[cfg(windows)]
        let batch_stage = stage.and_then(|base| {
            if !hybrid || data.worker_pool().is_none() {
                return None;
            }
            // On trees dominated by directories, there is little work
            // to distribute. Keep the ordinary streaming path.
            let dirs = records.iter().filter(|r| r.entry.dir).count();
            (dirs <= records.len() / 2).then_some(base)
        });
        for (i, r) in records.iter().enumerate() {
            let entry = &r.entry;
            #[cfg(windows)]
            if let Some(stop) = directory_worker {
                ensure!(!stop.load(Relaxed), "Could not prepare output folders");
                if entry.dir {
                    continue;
                }
            }
            #[cfg(windows)]
            {
                if i >= staged_until
                    && let Some(base) = batch_stage
                    && batch_candidate(r)
                {
                    staged_until = i + self.write_batch(
                        base,
                        records,
                        i,
                        &mut data,
                        directory_worker.is_some(),
                    )?;
                }
                if i < staged_until {
                    continue;
                }
            }
            self.visit_record(i, r, |to| {
                match r.kind {
                    Kind::Directory => {}
                    Kind::File if hybrid => data.copy_entry(entry.size, to)?,
                    Kind::File => {
                        io::copy(&mut (&mut data).take(entry.size), to)?;
                    }
                    Kind::Copy(source) => {
                        if let Some(base) = stage {
                            let origin = base.join(&records[source].entry.name);
                            let mut source = crate::volumes::open_file(&origin)?;
                            recipe::copy_range(&mut source, entry.size, to)?;
                            ensure!(source.read(&mut [0])? == 0, "Unexpected staged QFold data");
                        } else {
                            to.job.done.fetch_add(entry.size, Relaxed);
                            to.remaining = 0;
                        }
                    }
                    Kind::Recipe(n) => {
                        let mut payload = (&mut data).take(n);
                        ensure!(
                            recipe::read_u64(&mut payload)? == entry.size,
                            "Invalid QFold recipe length"
                        );
                        recipe::restore_with(
                            payload,
                            stage,
                            to,
                            |decoder, len, to| {
                                if hybrid {
                                    decoder.copy_entry(len, to)?;
                                    Ok(())
                                } else {
                                    recipe::copy_literal(decoder, len, to)
                                }
                            },
                            |id| {
                                let entry = &recipe_source(&records[..i], id)?.entry;
                                Some((entry.size, Some(entry.name.as_str())))
                            },
                        )?;
                    }
                }
                Ok(())
            })?;
        }
        ensure!(data.read(&mut [0])? == 0, "Unexpected QFold payload");
        Ok(())
    }

    /// Visit all files of an archive without an index. Repeated files in it can
    /// only be read from the files that an extraction has written before.
    fn visit_stream(&mut self, file: Box<dyn ReadSeek>, packed: u64) -> Result<Summary> {
        let threads = self.job.options.qfold_workers(true);
        let decoder = qf::Decoder::with_threads(file, threads)?;
        let version = decoder.version();
        self.tar(decoder, version, None)?;
        Ok(self.index.summary(packed))
    }

    pub(super) fn selected(&mut self, path: &Path, selection: Selection<'_>) -> Result<Summary> {
        let file = self.open_archive(path)?;
        let packed = file.metadata()?.len();
        let file = BufReader::with_capacity(self.read_ahead(), file);
        let mut file = protection::reader(file, self.job)?;
        if matches!(selection, Selection::Chosen) && unindexed(&mut file)? {
            ensure!(self.chosen.is_none(), NoIndex);
            return self.visit_stream(file, packed);
        }
        let dir = Directory::load(&mut file, self.job)?;
        let mut chosen: Vec<_> = dir
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| match selection {
                Selection::Chosen => self.take(&r.entry.name, r.entry.size),
                Selection::Member { name, .. } => r.entry.name == name,
            })
            .collect();
        if let Some(paths) = &self.chosen {
            paths.check()?;
        }
        let count = chosen.len();
        if let Selection::Member { name, size } = selection {
            // Copies and recipes reconstruct regular files. Never allow a
            // directory, a future link kind or a different member to be staged.
            ensure!(
                matches!(chosen.as_slice(), [(_, r)]
                    if !r.entry.dir && r.entry.name == name && r.entry.size == size
                        && matches!(r.kind, Kind::File | Kind::Copy(_) | Kind::Recipe(_))),
                "Expected one regular file with the selected name and size"
            );
        }
        // Directory::load checked the sum over all records. This subset can
        // only be smaller because each record occurs at most once.
        let bytes = chosen.iter().map(|(_, r)| r.entry.size).sum();
        by_content(&mut chosen, &dir.records);
        self.job.total.store(bytes, Relaxed);
        let visits = self.visitor.is_some();
        let phase = if visits {
            "Reading"
        } else {
            "Extracting selection"
        };
        self.job.phase(phase, count);
        let (mut start, mut physical) = (0, 8);
        let map: Vec<_> = dir
            .frames
            .into_iter()
            .map(|frame| {
                let b = Block {
                    start,
                    physical,
                    frame,
                };
                start += u64::from(frame.raw);
                physical += 13 + u64::from(frame.packed);
                b
            })
            .collect();
        // Two frame caches share one unlocked stream. Each cache miss seeks
        // absolutely and releases the reader before following any references.
        let file = RefCell::new(file);
        let mut main = Ranges::new(&file, &map);
        let mut deps = Ranges::new(&file, &map);
        if dir.hybrid {
            main.hybrid = Some((qf::Selection::default(), self.job));
            deps.hybrid = Some((qf::Selection::default(), self.job));
        }
        for (_, r) in &chosen {
            match r.kind {
                Kind::Directory => {}
                Kind::File => main.expect(r.offset, r.entry.size),
                Kind::Copy(source) => main.expect(dir.records[source].offset, r.entry.size),
                Kind::Recipe(n) => main.expect(r.offset, n),
            }
        }
        for (position, (i, r)) in chosen.into_iter().enumerate() {
            let e = &r.entry;
            self.visit_record(position, r, |to| {
                match r.kind {
                    Kind::Directory => {}
                    Kind::File => main.copy(r.offset, e.size, to)?,
                    Kind::Copy(source) => main.copy(dir.records[source].offset, e.size, to)?,
                    Kind::Recipe(n) => {
                        main.pos = r.offset;
                        let mut payload = (&mut main).take(n);
                        ensure!(
                            recipe::read_u64(&mut payload)? == e.size,
                            "Invalid QFold recipe length"
                        );
                        recipe::process(
                            payload,
                            to,
                            recipe::copy_literal,
                            |id, offset, len, to| {
                                let source = recipe_source(&dir.records[..i], id)
                                    .context("Invalid QFold origin")?;
                                ensure!(
                                    offset
                                        .checked_add(len)
                                        .is_some_and(|n| n <= source.entry.size),
                                    "Invalid QFold copy range"
                                );
                                deps.expect(source.offset + offset, len);
                                deps.copy(source.offset + offset, len, to)
                            },
                        )?;
                    }
                }
                Ok(())
            })?;
        }
        Ok(Summary {
            count,
            bytes,
            packed,
        })
    }
}

/// Whether this is QFold v1 to v4. Goes back to the start of the file.
fn unindexed(file: &mut impl ReadSeek) -> Result<bool> {
    let mut signature = Vec::new();
    file.by_ref().take(8).read_to_end(&mut signature)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(matches!(
        signature[..],
        [b'Q', b'F', b'A', b'R', b'\r', b'\n', 0x1a, 1..=4]
    ))
}

struct Block {
    start: u64,
    physical: u64,
    frame: Frame,
}
struct Ranges<'a> {
    file: &'a RefCell<Box<dyn ReadSeek>>,
    map: &'a [Block],
    pos: u64,
    base: u64,
    cache: Rc<Vec<u8>>,
    hybrid: Option<(qf::Selection, &'a Job)>,
    // The frames that will be read next, and the first few of them decoded.
    wanted: VecDeque<Range<usize>>,
    ahead: VecDeque<(usize, Vec<u8>)>,
    /// A frame that could not be read, and why. A visit asks for it again for
    /// each file in it.
    bad: Option<(usize, String)>,
}
impl<'a> Ranges<'a> {
    fn new(file: &'a RefCell<Box<dyn ReadSeek>>, map: &'a [Block]) -> Self {
        Self {
            file,
            map,
            pos: 0,
            base: 0,
            cache: Rc::default(),
            hybrid: None,
            wanted: VecDeque::new(),
            ahead: VecDeque::new(),
            bad: None,
        }
    }
    /// Announce a range that will be read after everything announced so far.
    /// This only lets several workers decode, and never changes the result.
    fn expect(&mut self, pos: u64, n: u64) {
        let frame = |pos| self.map.partition_point(|b| b.start <= pos);
        let Some(last) = n.checked_sub(1) else {
            return;
        };
        let (start, end) = (
            frame(pos).saturating_sub(1),
            frame(pos.saturating_add(last)),
        );
        match self.wanted.back_mut() {
            // Neighbors often share a frame. It is decoded only once.
            Some(r) if start + 1 == r.end || start == r.end => r.end = end,
            _ => self.wanted.push_back(start..end),
        }
    }
    fn copy(&mut self, pos: u64, n: u64, to: &mut Target) -> Result<()> {
        self.pos = pos;
        let mut remaining = n;
        while remaining != 0 {
            let bytes = self.available()?;
            let count = remaining.min(bytes.len() as u64) as usize;
            to.write_all(&bytes[..count])?;
            self.pos += count as u64;
            remaining -= count as u64;
        }
        Ok(())
    }
    /// Frame `i`, if several workers can decode it together with the frames
    /// that follow in the plan.
    fn planned(&mut self, i: usize) -> io::Result<Option<Vec<u8>>> {
        while self.wanted.front().is_some_and(|r| !r.contains(&i)) {
            self.wanted.pop_front();
        }
        if let Some(r) = self.wanted.front_mut() {
            r.start = i;
        }
        if self.ahead.front().is_none_or(|(n, _)| *n != i) {
            self.ahead.clear();
            let next = self.wanted.iter().cloned().flatten();
            if next.clone().nth(1).is_some()
                && let Some((selection, job)) = &mut self.hybrid
            {
                let frames = next
                    .clone()
                    .map(|i| (self.map[i].physical, self.map[i].frame));
                let batch = selection.dense_batch(&mut *self.file.borrow_mut(), frames, job);
                match batch {
                    Ok(batch) => self.ahead = next.zip(batch).collect(),
                    // The damage can be in a later frame, which belongs to
                    // another file. Read one at a time to find out.
                    Err(_) => self.wanted.clear(),
                }
            }
        }
        Ok(self.ahead.pop_front().map(|(_, bytes)| bytes))
    }
    fn available(&mut self) -> io::Result<&[u8]> {
        self.load()?;
        let off = (self.pos - self.base) as usize;
        Ok(&self.cache[off..])
    }
    /// Make the frame at the present position the cached one.
    fn load(&mut self) -> io::Result<()> {
        if self.pos < self.base || self.pos >= self.base + self.cache.len() as u64 {
            let index = self.map.partition_point(|b| b.start <= self.pos);
            let block = self
                .map
                .get(index.wrapping_sub(1))
                .filter(|b| self.pos < b.start + u64::from(b.frame.raw))
                .ok_or_else(|| io::Error::other("Invalid QFold offset"))?;
            if let Some((_, cause)) = self.bad.as_ref().filter(|(i, _)| *i == index - 1) {
                return Err(io::Error::other(cause.clone()));
            }
            let start = block.start;
            self.cache = self
                .decode(index - 1)
                .inspect_err(|error| self.bad = Some((index - 1, error.to_string())))?;
            self.base = start;
        }
        Ok(())
    }
    fn decode(&mut self, index: usize) -> io::Result<Rc<Vec<u8>>> {
        if let Some(bytes) = self.planned(index)? {
            return Ok(Rc::new(bytes));
        }
        let mut file = self.file.borrow_mut();
        if let Some((selection, job)) = &mut self.hybrid {
            return selection.read(&mut *file, index, |i| {
                job.check()?;
                let frame = &self.map[i];
                Ok((frame.physical, frame.frame))
            });
        }
        let block = &self.map[index];
        file.seek(SeekFrom::Start(block.physical))?;
        Ok(Rc::new(qf::decode_frame(&mut *file, &block.frame)?))
    }
}
impl Read for Ranges<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let bytes = self.available()?;
        let n = out.len().min(bytes.len());
        out[..n].copy_from_slice(&bytes[..n]);
        self.pos += n as u64;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Used by benchmarks/v6-real/low_write.py with a locally generated
    // archive. Read the input once outside the timer. No files are staged.
    #[test]
    #[ignore = "requires an explicit benchmark archive"]
    fn verify_v6_from_memory() -> Result<()> {
        use std::{io::Cursor, sync::Arc, time::Instant};
        let path = std::env::var_os("QFOLD_BENCH_ARCHIVE").context("Missing archive")?;
        let bytes: Arc<[u8]> = fs::read(path)?.into();
        ensure!(bytes.starts_with(indexed::V6), "Expected plain v6");
        let mut input = Cursor::new(bytes.clone());
        let directory = Directory::load(&mut input, &Job::default())?;
        let raw: u64 = directory.frames.iter().map(|f| u64::from(f.raw)).sum();
        drop(directory);
        for round in 0..=8 {
            let mut job = Job::default();
            job.options.threads = 8;
            job.begin("Verifying", Qf);
            let mut scan = Scan::new(&job, None, false);
            scan.indexed = true;
            let reader = Box::new(Cursor::new(bytes.clone()));
            let start = Instant::now();
            let summary = scan.v5(reader, bytes.len() as u64)?;
            let ns = start.elapsed().as_nanos();
            println!("QF_MEMORY {round} {ns} {raw} {}", summary.bytes);
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn batch_writers_stay_bounded_on_uneven_file_counts() {
        for (files, expected) in [(0, 1), (1, 1), (3, 1), (4, 2), (7, 3), (8, 4), (127, 4)] {
            assert_eq!(batch_writers(8, files), expected);
        }
        assert_eq!(batch_writers(2, 12), 2);
        assert_eq!(batch_writers(1, 8), 1);
    }

    #[test]
    fn selections_follow_the_content_of_copies() {
        let record = |kind, offset| Record {
            entry: Entry {
                name: "sample".into(),
                size: 9,
                dir: matches!(kind, Kind::Directory),
            },
            mtime: 0,
            offset,
            kind,
        };
        let records = [
            record(Kind::File, 0),
            record(Kind::File, 9),
            record(Kind::Recipe(5), 18),
            record(Kind::File, 23),
            record(Kind::Copy(1), 32),
            record(Kind::Directory, 32),
            record(Kind::Copy(0), 32),
            record(Kind::File, 32),
        ];
        for (skip, expected) in [
            (1, vec![5, 6, 1, 4, 2, 3, 7]),
            (0, vec![5, 0, 6, 1, 4, 2, 3, 7]),
        ] {
            let mut chosen: Vec<_> = records.iter().enumerate().skip(skip).collect();
            by_content(&mut chosen, &records);
            let order: Vec<_> = chosen.iter().map(|(i, _)| *i).collect();
            assert_eq!(order, expected);
        }
    }

    #[test]
    fn plans_hold_one_range_per_jump() {
        let map: Vec<_> = (0..6)
            .map(|i| Block {
                start: i * 10,
                physical: 0,
                frame: Frame {
                    raw: 10,
                    packed: 0,
                    crc: 0,
                },
            })
            .collect();
        let file = RefCell::new(Box::new(io::empty()) as Box<dyn ReadSeek>);
        let mut ranges = Ranges::new(&file, &map);
        // Neighbors, an empty file, a gap and two copies of a long file.
        for (pos, n) in [
            (0, 5),
            (5, 10),
            (15, 0),
            (15, 5),
            (20, 1),
            (41, 9),
            (8, 14),
            (8, 14),
        ] {
            ranges.expect(pos, n);
        }
        assert_eq!(ranges.wanted, [0..3, 4..5, 0..3, 0..3]);
        // Without anything decoded ahead, reads only move the plan forward.
        let left = |ranges: &Ranges| ranges.wanted.iter().cloned().flatten().collect::<Vec<_>>();
        for (i, expected) in [
            (0, vec![0, 1, 2, 4, 0, 1, 2, 0, 1, 2]),
            (2, vec![2, 4, 0, 1, 2, 0, 1, 2]),
            (0, vec![0, 1, 2, 0, 1, 2]),
            (1, vec![1, 2, 0, 1, 2]),
            (1, vec![1, 2, 0, 1, 2]),
            (0, vec![0, 1, 2]),
        ] {
            assert!(ranges.planned(i).unwrap().is_none());
            assert_eq!(left(&ranges), expected);
        }
        // Only the frame that was asked for is ever handed out.
        ranges.ahead = [(1, vec![1]), (2, vec![2])].into();
        assert_eq!(ranges.planned(1).unwrap(), Some(vec![1]));
        assert_eq!(ranges.planned(0).unwrap(), None);
        assert!(ranges.ahead.is_empty() && ranges.wanted.is_empty());
        // Nothing announced: every frame is read alone.
        assert_eq!(ranges.planned(5).unwrap(), None);
    }

    #[test]
    fn frames_decoded_ahead_keep_their_place() -> Result<()> {
        // PPMd frames of different lengths. A mixed-up pair would leave the
        // reader waiting for the end of a frame that is too short.
        let (mut data, mut map, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        let mut start = 0;
        for i in 1..=4 {
            let text = format!("frame {i}\n").repeat(100 * i).into_bytes();
            let mut encoder = ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, 16 << 20)?;
            encoder.write_all(&text)?;
            let packed = encoder.finish(false)?;
            let frame = Frame {
                raw: text.len() as u32,
                packed: packed.len() as u32,
                crc: crc32fast::hash(&text),
            };
            map.push(Block {
                start,
                physical: data.len() as u64,
                frame,
            });
            data.push(10);
            for n in [frame.raw, frame.packed, frame.crc] {
                data.extend(n.to_le_bytes());
            }
            data.extend(packed);
            start += text.len() as u64;
            texts.push(text);
        }
        let mut job = Job::default();
        job.options.threads = 8;
        let file = RefCell::new(Box::new(io::Cursor::new(data)) as Box<dyn ReadSeek>);
        let mut ranges = Ranges::new(&file, &map);
        ranges.hybrid = Some((qf::Selection::default(), &job));
        ranges.expect(0, start);
        for (i, text) in texts.into_iter().enumerate() {
            assert_eq!(ranges.planned(i)?, Some(text));
            assert_eq!(ranges.ahead.len(), 3 - i);
        }
        Ok(())
    }

    #[test]
    fn recipe_lookup_requires_an_earlier_eligible_file() {
        let record = |kind, size| Record {
            entry: Entry {
                name: "sample".into(),
                size,
                dir: matches!(kind, Kind::Directory),
            },
            mtime: 0,
            offset: 0,
            kind,
        };
        let n = 64 << 10;
        let records = [
            record(Kind::File, n),
            record(Kind::File, n - 1),
            record(Kind::Directory, 0),
            record(Kind::Copy(0), n),
            record(Kind::Recipe(29), n),
            record(Kind::File, n),
        ];
        let earlier = &records[..5];
        assert_eq!(recipe_source(earlier, 0).unwrap().entry.size, n);
        for id in [1, 2, 3, 4, 5, u64::MAX] {
            assert!(recipe_source(earlier, id).is_none());
        }
    }

    #[cfg(windows)]
    #[test]
    fn v6_batches_stage_marked_files_before_references_and_roll_back_on_error() -> Result<()> {
        check_windows_batch(0)
    }

    #[cfg(windows)]
    #[test]
    fn v6_prepares_wide_trees_with_late_and_implicit_parents() -> Result<()> {
        check_windows_batch(1024)
    }

    #[cfg(windows)]
    fn check_windows_batch(width: usize) -> Result<()> {
        // First file has an implicit parent. The directory record follows its
        // empty child. One file crosses the frame boundary. A copy and a recipe
        // must both see their previously batched original. The first eight
        // files can share worker jobs, the trailing entries use the reader.
        let size = 65536u64;
        let original = vec![9u8; size as usize];
        let mut payload = original.clone();
        payload.extend(b"123456abc");
        payload.extend(size.to_le_bytes());
        payload.push(1);
        payload.extend((size as u32).to_le_bytes());
        payload.extend([0u8; 16]);
        let mut records = vec![
            ("implicit/base", Kind::File, size),
            ("later/empty", Kind::File, 0),
            ("later", Kind::Directory, 0),
            ("later/1", Kind::File, 1),
            ("later/2", Kind::File, 1),
            ("later/3", Kind::File, 1),
            ("later/4", Kind::File, 1),
            ("later/5", Kind::File, 1),
            ("later/6", Kind::File, 1),
        ];
        // Interleave files and directories across multiple batches. Most
        // parents are explicit, with a sibling group below an implicit one.
        let tree = (0..width)
            .map(|i| (format!("tree/{i}"), format!("tree/{i}/file")))
            .collect::<Vec<_>>();
        for (dir, child) in &tree {
            records.push((child.as_str(), Kind::File, 0));
            records.push((dir.as_str(), Kind::Directory, 0));
        }
        if width != 0 {
            records.push(("tree/implicit/empty", Kind::Directory, 0));
            records.push(("tree", Kind::Directory, 0));
        }
        records.extend([
            ("cross", Kind::File, 3),
            ("copy", Kind::Copy(0), size),
            ("recipe", Kind::Recipe(29), size),
            ("last", Kind::File, 0),
            ("another", Kind::File, 0),
        ]);
        let (mut bytes, checksum) = raw_v6(&records, &payload, size as usize + 7)?;
        let temp = tempfile::tempdir()?;
        let archive = temp.path().join("data.qfold");
        let dest = temp.path().join("out");
        let mut job = Job::default();
        job.options.threads = 4;
        job.track_items();
        bytes[checksum] ^= 1;
        fs::write(&archive, &bytes)?;
        assert!(extract(&archive, &dest, &job).is_err());
        assert_eq!(fs::read_dir(temp.path())?.count(), 1);
        bytes[checksum] ^= 1;
        fs::write(&archive, &bytes)?;
        let mark = b"[ZoneTransfer]\r\nZoneId=3\r\n";
        fs::write(temp.path().join("data.qfold:Zone.Identifier"), mark)?;
        let result = staged(&dest, &job, |scan| {
            let summary = scan.run(&archive)?;
            assert!(scan.directories.is_empty());
            Ok(summary)
        })?;
        assert_eq!(result.bytes, size * 3 + 9);
        assert!(job.progress().unwrap().active.is_empty());
        assert_eq!(job.done.load(Relaxed), result.bytes);
        for (name, kind, size) in records {
            if matches!(kind, Kind::Directory) {
                let dir = fs::metadata(dest.join(name))?;
                assert!(dir.is_dir());
                assert_eq!(
                    dir.modified()?
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_secs(),
                    1_700_000_000
                );
                continue;
            }
            let file = dest.join(name);
            let expected: &[u8] = match name {
                "cross" => b"abc",
                _ if size == 0 => b"",
                name if name.starts_with("later/") => &name.as_bytes()[6..],
                _ => &original,
            };
            assert_eq!(fs::read(&file)?, expected);
            assert_eq!(
                fs::read(dest.join(format!("{name}:Zone.Identifier")))?,
                mark
            );
        }
        Ok(())
    }

    fn raw_v6(
        records: &[(&str, Kind, u64)],
        payload: &[u8],
        chunk: usize,
    ) -> Result<(Vec<u8>, usize)> {
        let mut builder = indexed::Builder::new(records.len())?;
        for &(name, kind, size) in records {
            let entry = Entry {
                name: name.into(),
                dir: matches!(kind, Kind::Directory),
                size,
            };
            builder.push(&entry, 1_700_000_000, kind)?;
        }
        let mut bytes = indexed::V6.to_vec();
        let mut frames = Vec::new();
        for raw in payload.chunks(chunk) {
            let len = raw.len() as u32;
            let crc = crc32fast::hash(raw);
            bytes.push(0);
            for n in [len, len, crc] {
                bytes.extend(n.to_le_bytes());
            }
            bytes.extend(raw);
            frames.push(Frame {
                raw: len,
                packed: len,
                crc,
            });
        }
        bytes.push(qf::END);
        bytes.extend((payload.len() as u64).to_le_bytes());
        let checksum = bytes.len();
        bytes.extend(crc32fast::hash(payload).to_le_bytes());
        builder.finish(&mut bytes, &frames)?;
        Ok((bytes, checksum))
    }

    #[test]
    fn v6_recipe_literals_respect_frames_and_payload_limits() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("data.qfold");
        let dest = root.path().join("out");
        let base = vec![2u8; 64 << 10];
        let literal = b"abcdefg".repeat(20_000);
        let size = (base.len() + literal.len()) as u64;
        let mut payload = base.clone();
        payload.extend(size.to_le_bytes());
        payload.push(1);
        payload.extend((base.len() as u32).to_le_bytes());
        payload.extend([0u8; 16]); // source 0, offset 0
        payload.push(0);
        payload.extend((literal.len() as u32).to_le_bytes());
        payload.extend_from_slice(&literal);
        let n = (payload.len() - base.len()) as u64;
        payload.extend(b"next");
        let archive = |n, next| {
            raw_v6(
                &[
                    ("base", Kind::File, base.len() as u64),
                    ("edited", Kind::Recipe(n), size),
                    ("tail", Kind::File, next),
                ],
                &payload,
                64 << 10,
            )
        };
        // Keep the overall payload length and checksums valid. The literal
        // must not borrow a byte from the following entry.
        fs::write(&path, archive(n - 1, 5)?.0)?;
        let error = extract(&path, &dest, &Job::default()).unwrap_err();
        assert!(format!("{error:#}").contains("Truncated QFold literal"));
        assert_eq!(fs::read_dir(root.path())?.count(), 1);

        let (mut bytes, _) = archive(n, 4)?;
        let damaged = 2 * ((64 << 10) + 13) + 8 + 13; // third frame's first byte
        bytes[damaged] ^= 1;
        fs::write(&path, &bytes)?;
        assert!(extract(&path, &dest, &Job::default()).is_err());
        assert_eq!(fs::read_dir(root.path())?.count(), 1);
        bytes[damaged] ^= 1;
        fs::write(&path, &bytes)?;
        for threads in [1, 4] {
            let mut job = Job::default();
            job.options.threads = threads;
            let expected = test(&path, &job)?;
            let dest = root.path().join(threads.to_string());
            assert_eq!(extract(&path, &dest, &job)?, expected);
            assert_eq!(job.done.load(Relaxed), expected.bytes);
            assert_eq!(
                fs::read(dest.join("edited"))?,
                [&base[..], &literal[..]].concat()
            );
            assert_eq!(fs::read(dest.join("tail"))?, b"next");
        }
        Ok(())
    }

    // Construct an indexed archive with a real original and a copy. The
    // builder also lets us exercise invalid names with valid checksums.
    fn archive(signature: &[u8; 8], copy: &str) -> Result<Vec<u8>> {
        let mut bytes = signature.to_vec();
        let crc = crc32fast::hash(b"abc");
        bytes.push(0); // raw
        for value in [3, 3, crc] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(b"abc");
        bytes.push(qf::END);
        bytes.extend(3u64.to_le_bytes());
        bytes.extend(crc.to_le_bytes());
        let mut builder = indexed::Builder::new(3)?;
        for (name, kind, size) in [
            ("folder", Kind::Directory, 0),
            ("folder/item", Kind::File, 3),
            (copy, Kind::Copy(1), 3),
        ] {
            let entry = Entry {
                name: name.into(),
                dir: matches!(kind, Kind::Directory),
                size,
            };
            builder.push(&entry, 1_700_000_000, kind)?;
        }
        builder.finish(
            &mut bytes,
            &[Frame {
                raw: 3,
                packed: 3,
                crc,
            }],
        )?;
        Ok(bytes)
    }

    #[test]
    fn member_requires_exact_file_and_size_before_staging() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("test.qfold");
        let job = Job::default();
        for signature in [indexed::MAGIC, indexed::V6] {
            fs::write(&path, archive(signature, "nested/copy")?)?;
            let stage = tempfile::tempdir_in(root.path())?;
            for (name, size) in [
                ("folder", 0),
                ("folder/item/", 3),
                ("folder/ITEM", 3),
                ("missing", 3),
                ("folder/item", 2),
                ("folder/item", 4),
            ] {
                let mut scan = Scan::new(&job, Some(stage.path()), false);
                let result = scan.selected(&path, Selection::Member { name, size });
                assert!(result.is_err());
                assert_eq!(fs::read_dir(stage.path())?.count(), 0);
            }
            let dest = stage.path().join("selected");
            let summary = extract_member(&path, &dest, "nested/copy", 3, &job)?;
            assert_eq!((summary.count, summary.bytes), (1, 3));
            assert_eq!(fs::read(dest.join("nested/copy"))?, b"abc");
            assert!(!dest.join("folder").exists());
            assert!(extract_member(&path, &dest, "folder/item", 3, &job).is_err());
            assert!(!dest.join("folder").exists());
        }
        Ok(())
    }

    #[test]
    fn member_rolls_back_on_corrupt_payload() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("test.qfold");
        let mut bytes = archive(indexed::V6, "other")?;
        bytes[8 + 13] ^= 1;
        fs::write(&path, bytes)?;
        let dest = root.path().join("selected");
        assert!(extract_member(&path, &dest, "other", 3, &Job::default()).is_err());
        assert_eq!(fs::read_dir(root.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn indexed_visits_reuse_validated_records_and_count_selected_copies() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("test.qfold");
        for signature in [indexed::MAGIC, indexed::V6] {
            let data = archive(signature, "other")?;
            fs::write(&path, &data)?;
            for selected in [false, true] {
                let job = Job::default();
                let stage = tempfile::tempdir_in(root.path())?;
                let mut scan = Scan::new(&job, Some(stage.path()), false);
                let result = if selected {
                    scan.chosen = Some(Chosen::new(&["other".into()])?);
                    scan.selected(&path, Selection::Chosen)?
                } else {
                    scan.run(&path)?
                };
                assert!(scan.index.names.is_empty());
                assert_eq!(result.count, if selected { 1 } else { 3 });
                assert_eq!(result.bytes, if selected { 3 } else { 6 });
                assert_eq!(result.packed, data.len() as u64);
                assert_eq!(job.done.load(Relaxed), result.bytes);
                assert_eq!(fs::read(stage.path().join("other"))?, b"abc");
                assert_eq!(stage.path().join("folder/item").exists(), !selected);
            }
        }
        Ok(())
    }

    #[test]
    fn serial_indexed_restore_reuses_directory_metadata_and_handles_implicit_parents() -> Result<()>
    {
        let root = tempfile::tempdir()?;
        let path = root.path().join("test.qfold");
        let mut job = Job::default();
        job.options.threads = 1;
        for signature in [indexed::MAGIC, indexed::V6] {
            fs::write(&path, archive(signature, "implicit/nested/copy")?)?;
            let stage = tempfile::tempdir_in(root.path())?;
            let mut scan = Scan::new(&job, Some(stage.path()), false);
            scan.run(&path)?;
            assert!(scan.directories.is_empty());
            assert_eq!(fs::read(stage.path().join("implicit/nested/copy"))?, b"abc");
            let stamp = fs::metadata(stage.path().join("folder"))?.modified()?;
            assert_eq!(
                stamp.duration_since(std::time::UNIX_EPOCH)?.as_secs(),
                1_700_000_000
            );
        }
        Ok(())
    }

    #[test]
    fn indexed_visits_validate_even_unselected_names_and_limits() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("test.qfold");
        let dest = root.path().join("restored");
        for copy in ["folder/ITEM", "../escape", "./other", "other"] {
            fs::write(&path, archive(indexed::V6, copy)?)?;
            let mut job = Job::default();
            if copy == "other" {
                job.options.max_bytes = 5; // Count the copy as well as its source.
            }
            assert!(extract(&path, &dest, &job).is_err());
            assert!(extract_selected(&path, &dest, &["folder".into()], &job).is_err());
            assert!(extract_member(&path, &dest, "folder/item", 3, &job).is_err());
            assert_eq!(fs::read_dir(root.path())?.count(), 1);
        }
        let job = Job::default();
        let directory = Directory::load(&mut File::open(path)?, &job)?;
        let mut scan = Scan::new(&job, Some(root.path()), false);
        job.cancel();
        assert!(
            scan.visit_record(0, &directory.records[0], |_| Ok(()))
                .is_err()
        );
        assert!(!root.path().join("folder").exists());
        Ok(())
    }
}
