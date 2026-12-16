//! Full verification streams the complete payload. Selected extraction
//! reads only the requested records and their direct dependencies.
use super::*;
use crate::indexed::{Directory, Frame, Kind};
use crate::protection::ReadSeek;
use io::{Seek, SeekFrom};
use std::{cell::RefCell, rc::Rc};

impl Scan<'_> {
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
            let time = FileTime::from_unix_time(r.mtime, 0);
            self.visit(&entry.name, entry.size, entry.dir, Some(time), |to| {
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
        Ok(self.index.summary(packed))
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
        self.job
            .total
            .store(chosen.iter().map(|(_, r)| r.entry.size).sum(), Relaxed);
        self.job.phase("Extracting selection", chosen.len());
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
        for (i, r) in chosen {
            let e = &r.entry;
            self.visit(
                &e.name,
                e.size,
                e.dir,
                Some(FileTime::from_unix_time(r.mtime, 0)),
                |to| {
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
                },
            )?;
        }
        Ok(self.index.summary(packed))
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
