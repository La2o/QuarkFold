//! Full verification streams the complete payload. Selected extraction
//! reads only the requested records and their direct dependencies.
use super::*;
use crate::indexed::{Directory, Frame, Kind, Record};
use crate::protection::ReadSeek;
use io::{Seek, SeekFrom};
use std::{cell::RefCell, rc::Rc};

impl Scan<'_> {
    // Directory::load already registered every member with the same job.
    // Reuse those exact, immutable names without retaining a second normalized
    // path set while decoding. Keep cancellation and progress per selected item.
    fn visit_record(
        &mut self,
        position: usize,
        record: &Record,
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        self.job.check()?;
        let entry = &record.entry;
        self.job.file_item(position, &entry.name, entry.size);
        let time = FileTime::from_unix_time(record.mtime, 0);
        self.write_validated(
            &entry.name,
            entry.size,
            entry.dir,
            (Some(time), None),
            write,
        )
    }

    pub(super) fn v5(&mut self, mut file: Box<dyn ReadSeek>, packed: u64) -> Result<Summary> {
        let dir = Directory::load(&mut file, self.job)?;
        let total = dir.records.iter().map(|r| r.entry.size).sum();
        if self.listing {
            self.entries = dir.records.into_iter().map(|r| r.entry).collect();
            return Ok(Summary {
                count: self.entries.len(),
                bytes: total,
                packed,
            });
        }
        self.job.total.store(total, Relaxed);
        self.read_totals(dir.records.len(), || Some(total));
        // A lone frame has no next payload to read ahead. Let its bulk
        // read go directly to the frame buffer after the short header.
        let capacity = if dir.frames.len() <= 1 {
            8 << 10
        } else {
            256 << 10
        };
        let mut data = qf::Decoder::open(
            BufReader::with_capacity(capacity, file.take(dir.end)),
            self.job.options.qfold_workers(true),
            Some(dir.frames),
            self.job.options.memory_mib,
        )?;
        let mut originals = recipe::Originals::new();
        let stage = self.stage;
        for (i, r) in dir.records.iter().enumerate() {
            let entry = &r.entry;
            self.visit_record(i, r, |to| {
                match r.kind {
                    Kind::Directory => {}
                    Kind::File if dir.hybrid => data.copy_entry(entry.size, to)?,
                    Kind::File => {
                        io::copy(&mut (&mut data).take(entry.size), to)?;
                    }
                    Kind::Copy(source) => {
                        if let Some(base) = stage {
                            let origin = base.join(&dir.records[source].entry.name);
                            io::copy(&mut crate::volumes::open_file(&origin)?, to)?;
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
                        recipe::restore(payload, &originals, stage, to)?;
                    }
                }
                Ok(())
            })?;
            if matches!(r.kind, Kind::File) && entry.size >= 64 << 10 {
                originals.insert(
                    i as u64,
                    recipe::Original {
                        size: entry.size,
                        clean: stage.map(|_| entry.name.clone().into_boxed_str()),
                    },
                );
            }
        }
        ensure!(data.read(&mut [0])? == 0, "Unexpected QFold payload");
        Ok(Summary {
            count: dir.records.len(),
            bytes: total,
            packed,
        })
    }

    pub(super) fn selected(&mut self, path: &Path, names: &[String]) -> Result<Summary> {
        let file = self.open_archive(path)?;
        let packed = file.metadata()?.len();
        let mut file = protection::reader(BufReader::with_capacity(128 << 10, file), self.job)?;
        let dir = Directory::load(&mut file, self.job)?;
        let wanted: HashSet<_> = names.iter().map(|s| s.trim_end_matches('/')).collect();
        let mut roots = HashSet::new();
        let mut found = 0;
        for r in &dir.records {
            if wanted.contains(r.entry.name.as_str()) {
                found += 1;
                if r.entry.dir {
                    roots.insert(r.entry.name.as_str());
                }
            }
        }
        ensure!(
            found == wanted.len(),
            "One or more selected paths are missing"
        );
        let chosen: Vec<_> = dir
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let name = r.entry.name.as_str();
                wanted.contains(name)
                    || name
                        .match_indices('/')
                        .any(|(n, _)| roots.contains(&name[..n]))
            })
            .collect();
        let count = chosen.len();
        // Directory::load checked the sum over all records. This subset can
        // only be smaller because each record occurs at most once.
        let bytes = chosen.iter().map(|(_, r)| r.entry.size).sum();
        self.job.total.store(bytes, Relaxed);
        self.job.phase("Extracting selection", count);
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
                        recipe::process(payload, to, |id, offset, len, to| {
                            ensure!(id < i as u64, "Invalid QFold origin");
                            let source = &dir.records[id as usize];
                            ensure!(
                                matches!(source.kind, Kind::File)
                                    && source.entry.size >= 64 << 10
                                    && offset
                                        .checked_add(len)
                                        .is_some_and(|n| n <= source.entry.size),
                                "Invalid QFold copy range"
                            );
                            deps.copy(source.offset + offset, len, to)
                        })?;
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
        }
    }
    fn copy(&mut self, pos: u64, n: u64, to: &mut Target) -> Result<()> {
        self.pos = pos;
        let mut remaining = n;
        while remaining != 0 {
            // Leave partial boundary frames to the ordinary range cache.
            if remaining > (256 << 10)
                && let Some((selection, job)) = &mut self.hybrid
                && job.options.qfold_workers(true) > 1
                && !(self.base..self.base + self.cache.len() as u64).contains(&self.pos)
            {
                let start = self.map.partition_point(|b| b.start < self.pos);
                let end = self
                    .pos
                    .checked_add(remaining)
                    .context("Invalid selected range")?;
                let run = &self.map[start..];
                if run.len() >= 2
                    && run[0].start == self.pos
                    && run[1].start + u64::from(run[1].frame.raw) <= end
                {
                    let frames = run
                        .iter()
                        .take_while(|b| b.start + u64::from(b.frame.raw) <= end)
                        .map(|b| (b.physical, b.frame));
                    let batch = selection.dense_batch(&mut *self.file.borrow_mut(), frames, job)?;
                    if !batch.is_empty() {
                        for bytes in batch {
                            to.write_all(&bytes)?;
                            self.pos += bytes.len() as u64;
                            remaining -= bytes.len() as u64;
                        }
                        continue;
                    }
                }
            }
            let bytes = self.available()?;
            let count = remaining.min(bytes.len() as u64) as usize;
            to.write_all(&bytes[..count])?;
            self.pos += count as u64;
            remaining -= count as u64;
        }
        Ok(())
    }
    fn available(&mut self) -> io::Result<&[u8]> {
        if self.pos < self.base || self.pos >= self.base + self.cache.len() as u64 {
            let index = self.map.partition_point(|b| b.start <= self.pos);
            let block = self
                .map
                .get(index.wrapping_sub(1))
                .filter(|b| self.pos < b.start + u64::from(b.frame.raw))
                .ok_or_else(|| io::Error::other("Invalid QFold offset"))?;
            let mut file = self.file.borrow_mut();
            let ordinary = |input: &mut Box<dyn ReadSeek>| {
                input.seek(SeekFrom::Start(block.physical))?;
                qf::decode_frame(input, &block.frame)
            };
            let bytes = if let Some((selection, job)) = &mut self.hybrid {
                selection.read(&mut *file, index - 1, |i| {
                    job.check()?;
                    let frame = &self.map[i];
                    Ok((frame.physical, frame.frame))
                })?
            } else {
                Rc::new(ordinary(&mut file)?)
            };
            self.cache = bytes;
            self.base = block.start;
        }
        let off = (self.pos - self.base) as usize;
        Ok(&self.cache[off..])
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
                    scan.selected(&path, &["other".into()])?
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
