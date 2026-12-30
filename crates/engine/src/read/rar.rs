//! RAR archives, also sets of several parts and RAR 5 archives with a password.
use super::*;
use io::{Seek, SeekFrom};
use rar_reader::{Archive, DateTime, EntryKind, Error, HostOs, NameEncoding};
use std::sync::{Mutex, atomic::AtomicUsize};
use visit::RESTARTS;

// Skipped files and keys can take long before any output. Keep cancellation
// responsive during that work too.
struct Input<'a>(File, &'a Job);

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check()?;
        self.0.read(buf)
    }
}

impl Seek for Input<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

fn typed(error: Error) -> anyhow::Error {
    match error {
        Error::PasswordRequired => PasswordRequired.into(),
        Error::WrongPassword => PasswordRejected.into(),
        Error::Io(e) | Error::Output(e) => e.into(),
        other => other.into(),
    }
}

/// RAR 4 has an empty date for none. It would read as the end of 1979.
fn modified(d: DateTime) -> Option<FileTime> {
    let empty = !d.utc && d.year < 1980;
    let seconds = d.moment().filter(|_| !empty)?;
    Some(date(seconds, d.nanosecond))
}

fn has_folder_mark(item: &rar_reader::Entry) -> bool {
    match item.host_os {
        HostOs::Unix | HostOs::MacOs | HostOs::BeOs => item.attributes & TYPE == FOLDER,
        _ => item.attributes & 0x10 != 0,
    }
}

/// A folder can lack the flag that RAR has for it.
fn is_folder(item: &rar_reader::Entry) -> bool {
    item.is_dir() || (item.is_file() && item.size == 0 && has_folder_mark(item))
}

/// A file to read.
struct Item {
    name: String,
    time: Option<FileTime>,
    size: u64,
    /// Position among the entries, for the progress.
    number: usize,
}

/// Takes the files. Several can be open at once.
struct Files<'a> {
    job: &'a Job,
    stage: Option<&'a Path>,
    #[cfg(windows)]
    zone: zone::Origin,
    items: HashMap<usize, Item>,
    /// Takes the only file in place of the stage.
    memory: Mutex<Option<Vec<u8>>>,
    /// Files follow each other, so the progress of one can be shown.
    alone: bool,
    /// The entry verified last.
    shown: AtomicUsize,
    /// Why a file could not be created.
    refused: Mutex<Option<anyhow::Error>>,
}

impl Files<'_> {
    fn create(&self, stage: &Path, name: &str) -> Result<File> {
        #[cfg(windows)]
        let file = self.zone.create(&stage.join(name));
        #[cfg(not(windows))]
        let file = File::create_new(stage.join(name));
        file.map_err(|e| restoring(stage, name, e))
    }

    fn show(&self, item: &Item) {
        if self.alone {
            self.job.file_item(item.number, &item.name, item.size);
        } else {
            self.job.parallel_item(item.number, &item.name);
        }
    }
}

impl<'a> rar_reader::Target for Files<'a> {
    type File = Target<'a>;

    fn open(&self, index: usize) -> io::Result<Target<'a>> {
        self.job.check()?;
        let item = &self.items[&index];
        self.show(item);
        let file = self.stage.map(|stage| self.create(stage, &item.name));
        let file = file.transpose().map_err(|e| {
            *self.refused.lock().unwrap() = Some(e);
            io::Error::other("Could not create a file")
        })?;
        let capacity = item.size.min(TARGET_BUFFER as u64) as usize;
        Ok(Target {
            file: file.map(|f| BufWriter::with_capacity(capacity, f)),
            memory: self.memory.lock().unwrap().take(),
            receiver: None,
            remaining: item.size,
            job: self.job,
        })
    }

    fn close(&self, index: usize, mut file: Target<'a>) -> io::Result<()> {
        let item = &self.items[&index];
        file.flush()?;
        if let Some(f) = &file.file
            && let Some(time) = item.time
        {
            set_date(time, |times| f.get_ref().set_times(times))?;
        }
        if let Some(bytes) = file.memory {
            *self.memory.lock().unwrap() = Some(bytes);
        }
        self.job.finished_item(item.number);
        Ok(())
    }

    fn verified(&self, index: usize, bytes: u64) -> io::Result<()> {
        self.job.check()?;
        if self.job.progress.is_some() && self.shown.swap(index, Relaxed) != index {
            let item = &self.items[&index];
            self.job.item(item.number, &item.name);
        }
        self.job.done.fetch_add(bytes, Relaxed);
        Ok(())
    }
}

impl Scan<'_> {
    /// Returns the size of all parts.
    pub(super) fn rar(&mut self, path: &Path, file: File) -> Result<u64> {
        let job = self.job;
        let mut packed = file.metadata()?.len();
        let mut limits = rar_reader::Limits::default();
        // Dictionaries up to 512 MiB, as for 7Z.
        limits.max_memory = 528 << 20;
        // The index checks all sizes, so a high ratio does no harm.
        limits.max_entry_size = job.options.max_bytes;
        limits.max_total_size = job.options.max_bytes;
        limits.max_ratio = u64::MAX;
        limits.max_entries = u32::try_from(job.options.max_entries)?.saturating_add(1000);
        let part = |i| {
            let name = rar_reader::volume_path(path, i);
            name.context("The parts of this RAR archive have unusual names")
        };
        // The archive cannot choose names. They follow from its own.
        let next = |i| -> io::Result<Option<Input>> {
            let Ok(path) = part(i) else { return Ok(None) };
            #[cfg(windows)]
            let first = self.zone;
            let file = match self.open_archive(&path) {
                Ok(file) => file,
                Err(e) if e.downcast_ref().is_some_and(missing) => return Ok(None),
                Err(e) => return Err(io::Error::other(e)),
            };
            // One downloaded part is enough for the warning.
            #[cfg(windows)]
            {
                self.zone = self.zone.max(first);
            }
            packed = packed.saturating_add(file.metadata()?.len());
            Ok(Some(Input(file, job)))
        };
        let mut rar = match Archive::with_password(Input(file, job), next, limits, job.password()) {
            Err(Error::MissingVolume(i)) => {
                anyhow::bail!("A part of this archive is missing: {}", part(i)?.display())
            }
            Err(Error::NotFirstVolume) => {
                anyhow::bail!("Open the first part of this RAR archive instead")
            }
            result => result.map_err(typed)?,
        };
        let entries = rar.entries();
        if !self.picks() {
            self.read_totals(entries.len(), || {
                let mut sizes = entries.iter().map(|e| e.size);
                sizes.try_fold(0u64, u64::checked_add)
            });
        }
        let old = rar.format() == rar_reader::Format::Rar4;
        // Files after the cut would be missing without a word.
        if !old && !self.listing && self.member.is_none() && !rar.is_complete() {
            return Err(Error::Truncated.into());
        }
        // Encrypted files of RAR 4 are not read at all.
        if !old
            && !self.listing
            && self.member.is_none()
            && !self.picks()
            && job.password().is_none()
            && entries.iter().any(|e| e.encrypted)
        {
            return Err(PasswordRequired.into());
        }
        // A clash of files and folders shows late when files are written in
        // any order. The index of a test can name it.
        let extracts = self.stage.is_some() && self.member.is_none();
        if extracts {
            self.index = Index::checked();
        }
        // RAR 5 and most names in RAR 4 are Unicode.
        let stored = |item: &rar_reader::Entry| {
            let unmarked = matches!(
                item.name_encoding,
                NameEncoding::CodePage | NameEncoding::Lossy
            );
            let name = item.raw_name.split(|&b| b == 0).next()?;
            (old && unmarked && names::is_old(name, false)).then(|| name.to_owned())
        };
        let mut unread = Vec::new();
        for item in entries {
            if let Some(mut name) = stored(item) {
                if is_folder(item) {
                    name.push(b'/');
                }
                unread.push(name);
            }
        }
        let unread: Vec<&[u8]> = unread.iter().map(Vec::as_slice).collect();
        self.names = names::settle(&unread, true, job)?;
        let mut items = HashMap::new();
        let mut folder = PathBuf::new();
        for (i, item) in entries.iter().enumerate() {
            let name = match stored(item) {
                Some(name) => self.names.name(&name, false)?.into_owned(),
                None => item.name.clone(),
            };
            let attributes = item.attributes;
            let unix = matches!(item.host_os, HostOs::Unix | HostOs::MacOs | HostOs::BeOs);
            let mode = if unix { attributes } else { 0 };
            let marked = has_folder_mark(item);
            let dir = is_folder(item);
            if !self.wants(&name) {
                self.pass(&name, item.size, dir)?;
                continue;
            }
            if self.member.is_some() {
                let regular = if unix {
                    let kind = mode & TYPE;
                    kind == 0 || kind == if dir { FOLDER } else { 0o100000 }
                } else {
                    attributes & 0x400 == 0 && (dir || !marked)
                };
                ensure!(regular, "Unsupported RAR entry {name:?}");
            }
            let locked = item.encrypted && old;
            let link = item.is_link() || mode & TYPE == LINK;
            // A copy stands for a real file. Skipping it would lose data.
            let copy = matches!(item.kind, EntryKind::FileCopy { .. });
            if link && !copy && !locked {
                if self.omit_link(&name)? {
                    continue;
                }
                anyhow::bail!("Unsupported RAR link {name:?}");
            }
            ensure!(
                !link && !locked,
                "Unsupported RAR link or encryption {name:?}"
            );
            ensure!(!is_special(mode), "Unsupported RAR special entry {name:?}");
            if item.created.is_some() || item.accessed.is_some() {
                self.lose(Lost::OtherDates);
            }
            if mode != 0 {
                self.keep_mode(&name, mode);
            } else {
                self.note_attributes(attributes);
            }
            let time = item.modified.and_then(modified);
            if dir || self.listing {
                self.visit(&name, item.size, dir, time, |_| Ok(()))?;
                continue;
            }
            let name = self.announce(&name, item.size, time)?;
            self.take(&name, item.size);
            if let Some(member) = &mut self.member {
                if member.name != name {
                    continue;
                }
                ensure!(
                    !member.found && member.size == item.size,
                    "Expected one regular file with the selected name and size"
                );
                member.found = true;
            }
            if let Some(stage) = self.stage {
                let path = stage.join(&name);
                if let Some(parent) = path.parent().filter(|p| *p != folder) {
                    fs::create_dir_all(parent).map_err(|e| restoring(stage, &name, e))?;
                    folder = parent.to_owned();
                }
            }
            let item = Item {
                name,
                time,
                size: item.size,
                number: self.index.names.len() - 1,
            };
            items.insert(i, item);
        }
        if self.picks() {
            if let Some(chosen) = &self.chosen {
                chosen.check()?;
            }
            ensure!(
                job.password().is_some() || !items.keys().any(|&i| rar.entries()[i].encrypted),
                PasswordRequired
            );
            self.read_totals(items.len(), || Some(items.values().map(|i| i.size).sum()));
        }
        if self.visitor.is_some() {
            self.rar_visit(&mut rar, items)?;
        } else {
            self.rar_files(&mut rar, items)?;
        }
        if extracts {
            self.index.folders = None;
        }
        Ok(packed)
    }

    /// What visit does before it writes a file.
    fn announce(&mut self, name: &str, size: u64, time: Option<FileTime>) -> Result<String> {
        ensure!(!name.starts_with('/'), "Absolute path in archive");
        let name = name.trim_start_matches("./").to_owned();
        let entry = Entry {
            name,
            size,
            dir: false,
        };
        self.index.register(&entry, self.job)?;
        if let Some(kept) = &mut self.kept {
            kept.add(&entry.name, false, time);
        }
        if let Some(names) = &mut self.exact {
            names.insert(fold(&entry.name), entry.name.clone());
        }
        Ok(entry.name)
    }

    /// One file after another, unlike an extraction.
    fn rar_visit(
        &mut self,
        rar: &mut Archive<Input<'_>>,
        items: HashMap<usize, Item>,
    ) -> Result<()> {
        let mut items: Vec<_> = items.into_iter().collect();
        items.sort_unstable_by_key(|(i, _)| *i);
        for (i, item) in items {
            self.lock(rar.entries()[i].encrypted);
            let entry = Entry {
                name: item.name,
                size: item.size,
                dir: false,
            };
            self.visit_known(item.number, &entry, (item.time, None), |to| {
                rar.extract(i, to).map(drop).map_err(typed)
            })?;
            if rar.is_solid() {
                self.go_on(&entry.name, RESTARTS)?;
            }
        }
        Ok(())
    }

    fn rar_files(
        &mut self,
        rar: &mut Archive<Input<'_>>,
        items: HashMap<usize, Item>,
    ) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let mut list: Vec<_> = items.keys().copied().collect();
        list.sort_unstable();
        let restores = self.restores();
        let mut memory = self.memory.take();
        if let Some(bytes) = &mut memory {
            // The caller limited the size. Refuse what does not fit into memory.
            let item = &items[&list[0]];
            bytes
                .try_reserve_exact(usize::try_from(item.size)?)
                .with_context(|| format!("Reading {}", item.name))?;
        }
        // Waking many threads costs more than a small archive. Writing keeps more of them busy.
        let bytes = items.values().fold(0u64, |n, i| n.saturating_add(i.size));
        let share = if restores { 4 << 20 } else { 32 << 20 };
        let mut useful = usize::try_from(bytes / share).unwrap_or(usize::MAX - 1) + 1;
        // One thread joins what the others decode of a large file or a solid stream. Without
        // files to write, more than three others only wait for it.
        let large = bytes / items.len() as u64 > 4 << 20;
        if !restores && (large || rar.is_solid()) {
            useful = useful.min(4);
        }
        let threads = self.job.options.qfold_workers(true).min(useful);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()?;
        let files = Files {
            job: self.job,
            stage: self.stage,
            #[cfg(windows)]
            zone: self.zone,
            items,
            memory: Mutex::new(memory),
            alone: threads == 1,
            shown: AtomicUsize::new(usize::MAX),
            refused: Mutex::new(None),
        };
        let done = pool.install(|| rar.extract_all(&list, &files, restores));
        if let Err((i, error)) = done {
            if let Some(refused) = files.refused.into_inner().unwrap() {
                self.index.check_folders(self.job)?;
                return Err(refused);
            }
            // It can be one that nobody asked for, but that a solid stream needs.
            let name = match files.items.get(&i) {
                Some(item) => &item.name,
                None => &rar.entries()[i].name,
            };
            return Err(typed(error)).with_context(|| format!("Reading {name}"));
        }
        self.memory = files.memory.into_inner().unwrap();
        Ok(())
    }
}

fn missing(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// A stop is no damage and no wrong password, also while a key is made.
#[test]
fn a_cancelled_job_says_so() -> Result<()> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/rar-reader/tests/fixtures/quarkfold");
    let root = tempfile::tempdir()?;
    let out = root.path().join("out");
    for name in [
        "split.part1.rar",
        "solid.rar",
        "locked.rar",
        "locked-names.rar",
    ] {
        for restore in [false, true] {
            let mut checks = 1;
            loop {
                let mut job = Job::default();
                job.checks.store(checks, Relaxed);
                job.set_password("abc".into())?;
                let result = match restore {
                    true => extract(&fixtures.join(name), &out, &job),
                    false => test(&fixtures.join(name), &job),
                };
                let Err(e) = result else { break };
                assert_eq!(
                    e.root_cause().to_string(),
                    "Cancelled",
                    "{name} {checks}: {e:#}"
                );
                assert_eq!(fs::read_dir(root.path())?.count(), 0);
                checks += 1;
            }
            assert!(checks > 20, "{name} {checks}");
            fs::remove_dir_all(&out).ok();
        }
    }
    Ok(())
}
