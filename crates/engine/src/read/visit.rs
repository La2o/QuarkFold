//! Read the files of an archive without writing them anywhere.
use super::*;

/// Gets one file after another: `begin`, any number of `data`, then `end` or
/// `failed`. An error from any of them stops the visit.
///
/// `Send`, because it is called through the writer that RAR can hand to other
/// threads. The calls still come one after another.
pub trait Receiver: Send {
    /// Returns whether the content is wanted. Without it there is no `data`, and
    /// no `end` either.
    fn begin(&mut self, entry: &Entry) -> Result<bool>;

    fn data(&mut self, bytes: &[u8]) -> Result<()>;

    /// The size and the checksums of the format are right.
    fn end(&mut self) -> Result<()>;

    /// The file is damaged, or it cannot be read alone: then the error is
    /// `NoIndex`. Without an error from here, the visit goes on with the next
    /// file where the format allows it.
    fn failed(&mut self, error: anyhow::Error) -> Result<()> {
        Err(error)
    }
}

/// Visit the `chosen` files, or all. A folder includes its contents. A path that
/// is missing is an error, and links are left out and noted in the job.
///
/// Files come in the order in which they are read, which can differ from the
/// list. Folders are only counted. In TAR formats a checksum can come after all
/// files, so these are read twice: nothing is handed out if any of it is damaged.
/// A missing password is reported before the first file, but a wrong one can
/// show in any of them.
pub fn visit_files(
    path: &Path,
    chosen: Option<&[String]>,
    job: &Job,
    receiver: &mut dyn Receiver,
) -> Result<Summary> {
    job.check()?;
    let chosen = chosen.map(Chosen::new).transpose()?;
    let format = Format::detect(path)?;
    job.begin("Reading", format);
    job.reset_links();
    let mut scan = Scan::new(job, None, false);
    // As in an extraction, entries need not fit together.
    scan.index = Index::default();
    scan.chosen = chosen;
    scan.visitor = Some(Visitor::new(receiver));
    let summary = scan.pick(path, format)?;
    job.check()?;
    Ok(summary)
}

/// QFold v1 to v4 cannot restore a selection. A visit cannot read files that v3
/// and v4 take from others in the archive. Nothing is damaged.
#[derive(Debug)]
pub struct NoIndex;

impl std::fmt::Display for NoIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("This older .qfold file has no index. Extract the whole archive instead")
    }
}
impl std::error::Error for NoIndex {}

/// How often a visit begins again at the start of solid data, after a damaged
/// file in it. Without a limit, many files would take forever.
pub(super) const RESTARTS: usize = 16;

/// Paths to restore or to visit, and what was found of them.
pub(super) struct Chosen {
    /// Without a slash at the end, and whether the archive has it.
    paths: HashMap<String, bool>,
    count: usize,
    bytes: u64,
}

/// The path itself and all folders that it is in.
fn parents(name: &str) -> impl Iterator<Item = &str> {
    let folders = name.match_indices('/').map(|(n, _)| &name[..n]);
    folders.chain([name])
}

impl Chosen {
    pub(super) fn new(names: &[String]) -> Result<Self> {
        ensure!(!names.is_empty(), "Select at least one archive entry");
        let paths = names.iter().map(|name| name.trim_end_matches('/'));
        Ok(Self {
            paths: paths.map(|name| (name.to_owned(), false)).collect(),
            count: 0,
            bytes: 0,
        })
    }

    fn covers(&self, name: &str) -> bool {
        parents(name).any(|path| self.paths.contains_key(path))
    }

    /// Whether this entry is chosen. If so, count it.
    fn take(&mut self, name: &str, size: u64) -> bool {
        let mut chosen = false;
        for path in parents(name) {
            if let Some(found) = self.paths.get_mut(path) {
                *found = true;
                chosen = true;
            }
        }
        if chosen {
            self.count += 1;
            self.bytes += size; // The index has checked the sum of all entries.
        }
        chosen
    }

    /// Call this after the last entry.
    pub(super) fn check(&self) -> Result<()> {
        let missing = self.paths.iter().filter(|(_, found)| !**found);
        match missing.map(|(path, _)| path).min() {
            Some(path) => {
                Err(anyhow::anyhow!("{path}")).context("One or more selected paths are missing")
            }
            None => Ok(()),
        }
    }

    pub(super) fn reset(&mut self) {
        self.paths.values_mut().for_each(|found| *found = false);
        (self.count, self.bytes) = (0, 0);
    }

    pub(super) fn summary(&self, packed: u64) -> Summary {
        Summary {
            count: self.count,
            bytes: self.bytes,
            packed,
        }
    }
}

/// Hands the files of a scan to the receiver.
pub(super) struct Visitor<'a> {
    receiver: &'a mut dyn Receiver,
    /// The receiver goes on after a damaged file.
    damaged: bool,
    failures: usize,
    /// The next file needs the password.
    locked: bool,
    /// The password fits, because such a file passed its checks.
    proven: bool,
}

impl<'a> Visitor<'a> {
    fn new(receiver: &'a mut dyn Receiver) -> Self {
        Self {
            receiver,
            damaged: false,
            failures: 0,
            locked: false,
            proven: false,
        }
    }

    /// `read` writes the content and checks it.
    pub(super) fn file(
        &mut self,
        job: &Job,
        name: &str,
        size: u64,
        read: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        let entry = Entry {
            name: name.to_owned(),
            size,
            dir: false,
        };
        if !self.receiver.begin(&entry)? {
            return Ok(());
        }
        let mut refused = None;
        let mut receive = |bytes: &[u8]| {
            self.receiver.data(bytes).map_err(|error| {
                refused = Some(error);
                io::Error::other("Stopped")
            })
        };
        let mut target = Target {
            file: None,
            memory: None,
            receiver: Some(&mut receive),
            remaining: size,
            job,
        };
        let mut result = read(&mut target);
        if result.is_ok() && target.remaining > 0 {
            result = Err(anyhow::anyhow!("Incomplete entry: {name}"));
        }
        // An error of the receiver says nothing about the file.
        if let Some(error) = refused {
            return Err(error);
        }
        let Err(error) = result else {
            self.proven |= self.locked;
            return self.receiver.end();
        };
        job.check()?;
        let error = error.context(format!("Reading {name}"));
        if self.asks(&error) {
            return Err(error);
        }
        self.damaged = true;
        self.receiver.failed(error)
    }

    /// Whether the error is about the password and not about the file.
    fn asks(&self, error: &anyhow::Error) -> bool {
        error.is::<PasswordRequired>() || error.is::<PasswordRejected>() && !self.proven
    }
}

impl Scan<'_> {
    /// Whether single files are wanted, which some formats can jump to.
    pub(super) fn picks(&self) -> bool {
        self.chosen.is_some() || self.visitor.is_some()
    }

    pub(super) fn pick(&mut self, path: &Path, format: Format) -> Result<Summary> {
        match format {
            Qf => self.selected(path, Selection::Chosen),
            _ => self.run_format(path, format),
        }
    }

    /// Whether an entry is chosen, by its name in the archive.
    pub(super) fn wants(&self, name: &str) -> bool {
        let clean = name.trim_start_matches("./").trim_end_matches('/');
        let chosen = self.chosen.as_ref();
        chosen.is_none_or(|chosen| chosen.covers(clean))
    }

    /// The same for the name in lists. Notes that it was found.
    pub(super) fn take(&mut self, clean: &str, size: u64) -> bool {
        let chosen = self.chosen.as_mut();
        chosen.is_none_or(|chosen| chosen.take(clean, size))
    }

    /// An entry that was not chosen. Its name still has to be safe.
    pub(super) fn pass(&mut self, name: &str, size: u64, dir: bool) -> Result<()> {
        if let Some(entry) = clean_entry(name, size, dir)? {
            self.register(&entry)?;
        }
        Ok(())
    }

    /// Check a chosen entry before anything is read. Nothing for the root folder.
    pub(super) fn plan(&mut self, name: &str, size: u64, dir: bool) -> Result<Option<Entry>> {
        let entry = clean_entry(name, size, dir)?;
        if let Some(entry) = &entry {
            self.register(entry)?;
            self.take(&entry.name, size);
        }
        Ok(entry)
    }

    /// Read an entry that the index already knows.
    pub(super) fn visit_known(
        &mut self,
        position: usize,
        entry: &Entry,
        metadata: (Option<FileTime>, Option<u32>),
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        self.job.check()?;
        self.job.file_item(position, &entry.name, entry.size);
        self.write_validated(&entry.name, entry.size, entry.dir, metadata, write)
    }

    /// Say whether the next files need the password. Returns whether an error in
    /// them can mean that it is wrong.
    pub(super) fn lock(&mut self, locked: bool) -> bool {
        if let Some(visitor) = &mut self.visitor {
            visitor.locked = locked;
        }
        locked && self.visitor.as_ref().is_none_or(|v| !v.proven)
    }

    /// Whether the receiver has just accepted a damaged file.
    pub(super) fn endured(&mut self) -> bool {
        let visitor = self.visitor.as_mut();
        visitor.is_some_and(|visitor| std::mem::take(&mut visitor.damaged))
    }

    /// Call this after each file if a damaged one also spoils those after it.
    pub(super) fn go_on(&mut self, name: &str, restarts: usize) -> Result<()> {
        if self.endured()
            && let Some(visitor) = &mut self.visitor
        {
            visitor.failures += 1;
            ensure!(
                visitor.failures <= restarts,
                "The files after {name} cannot be read, because it is damaged"
            );
        }
        Ok(())
    }

    /// Read only the chosen files of a 7Z archive. Blocks without any are left
    /// out, the others are read up to the last one.
    pub(super) fn seven_chosen(&mut self, file: File) -> Result<()> {
        use sevenz_rust2::{Archive, BlockDecoder, Error, Password};
        const MEMORY: usize = 512 * 1024;
        let job = self.job;
        let password = job.password().map(Password::new).unwrap_or_default();
        let mut file = BufReader::with_capacity(128 << 10, file);
        let archive =
            Archive::read_with_memory_limit(&mut file, &password, MEMORY).map_err(seven_error)?;
        let mut items = HashMap::new();
        for (i, e) in archive.files.iter().enumerate() {
            if !self.wants(&e.name) {
                self.pass(&e.name, e.size, e.is_directory)?;
                continue;
            }
            // This bit marks a Unix mode in the upper half.
            let attributes = e.windows_attributes;
            let unix = attributes & 0x8000 != 0;
            let mode = if unix { attributes >> 16 } else { 0 };
            let link = attributes & 0x400 != 0 || mode & TYPE == LINK;
            if link && !e.is_anti_item && self.omit_link(&e.name)? {
                continue;
            }
            ensure!(
                !e.is_anti_item && !link,
                "Unsupported 7Z link or anti-item {:?}",
                e.name
            );
            ensure!(
                !is_special(mode),
                "Unsupported 7Z special entry {:?}",
                e.name
            );
            let time = e
                .has_last_modified_date
                .then(|| windows_date(e.last_modified_date.into()));
            if let Some(entry) = self.plan(&e.name, e.size, e.is_directory)? {
                items.insert(i, (entry, (time, None)));
            }
        }
        if let Some(chosen) = &self.chosen {
            chosen.check()?;
        }
        ensure!(
            job.password().is_some() || !items.keys().any(|&i| archive.is_file_encrypted(i)),
            PasswordRequired
        );
        // The last chosen file with content in each block.
        let mut blocks = std::collections::BTreeMap::new();
        for (i, e) in archive.files.iter().enumerate() {
            if e.has_stream
                && items.contains_key(&i)
                && let Some(block) = archive.stream_map.file_block_index[i]
            {
                blocks.insert(block, i);
            }
        }
        let first = |block: usize| archive.stream_map.block_first_file_index[block];
        self.read_totals(items.len(), || {
            let read = blocks.iter().flat_map(|(&b, &last)| first(b)..=last);
            let mut sizes = read.map(|i| archive.files[i].size);
            sizes.try_fold(0u64, u64::checked_add)
        });
        for (i, e) in archive.files.iter().enumerate() {
            if !e.has_stream
                && let Some((entry, metadata)) = items.remove(&i)
            {
                self.visit_known(i, &entry, metadata, |_| Ok(()))?;
            }
        }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(256) as u32);
        for (block, last) in blocks {
            let mut doubt = self.lock(archive.is_file_encrypted(last));
            let failure = |error: io::Error, doubt: bool| match doubt {
                true => seven_error(Error::MaybeBadPassword(error)),
                false => error.into(),
            };
            let mut next = first(block);
            // An error of the receiver, or one that ends an extraction.
            let mut stopped = None;
            // Why the rest of the block cannot be read.
            let mut broken = None;
            let decoder = BlockDecoder::new_with_memory_limit(
                threads, MEMORY, block, &archive, &password, &mut file,
            );
            let ended = decoder.for_each_entries(&mut |e, reader| {
                let i = next;
                next += 1;
                if !e.has_stream {
                    return Ok(true);
                }
                let mut source = SevenInput {
                    reader,
                    read_failed: false,
                };
                if let Some((entry, metadata)) = items.remove(&i) {
                    let result = self.visit_known(i, &entry, metadata, |to| {
                        let copied = io::copy(&mut source, to);
                        copied.map(drop).map_err(|error| failure(error, doubt))
                    });
                    if let Err(error) = result {
                        stopped = Some(error);
                        return Ok(false);
                    }
                    if self.endured() {
                        broken = Some(anyhow::anyhow!("{} is damaged", entry.name));
                        return Ok(false);
                    }
                    doubt = self.lock(archive.is_file_encrypted(last));
                    if i == last {
                        return Ok(false);
                    }
                }
                // Read on in steps that can be cancelled.
                let mut unused = Target {
                    file: None,
                    memory: None,
                    receiver: None,
                    remaining: u64::MAX,
                    job,
                };
                if let Err(error) = io::copy(&mut source, &mut unused) {
                    let error = failure(error, doubt);
                    broken = Some(error.context(format!("Reading {}", e.name)));
                    return Ok(false);
                }
                Ok(true)
            });
            if let Some(error) = stopped {
                return Err(error);
            }
            let Some(broken) = broken.or(ended.map_err(seven_error).err()) else {
                continue;
            };
            job.check()?;
            let visitor = self.visitor.as_ref();
            if visitor.is_none_or(|visitor| visitor.asks(&broken)) {
                return Err(broken);
            }
            for i in first(block)..=last {
                if let Some((entry, metadata)) = items.remove(&i) {
                    self.visit_known(i, &entry, metadata, |_| {
                        anyhow::bail!("It comes after damaged data: {broken:#}")
                    })?;
                }
            }
            // The next block does not depend on this one.
            self.endured();
        }
        Ok(())
    }
}

#[test]
fn a_receiver_gets_the_bytes_that_pass_the_checks() -> Result<()> {
    let job = Job::default();
    let mut got = Vec::new();
    let mut receive = |bytes: &[u8]| {
        got.extend_from_slice(bytes);
        Ok(())
    };
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut receive),
        remaining: 5,
        job: &job,
    };
    target.write_all(b"abc")?;
    target.write_all(b"de")?;
    assert!(target.write_all(b"f").is_err());
    assert_eq!(target.remaining, 0);
    assert_eq!(got, b"abcde");
    let mut full = |_: &[u8]| Err(io::Error::other("full"));
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut full),
        remaining: 1,
        job: &job,
    };
    assert_eq!(target.write_all(b"a").unwrap_err().to_string(), "full");

    // `write_all` repeats an interrupted write, but the bytes are already out.
    let mut got = Vec::new();
    let mut interrupted = |bytes: &[u8]| {
        got.extend_from_slice(bytes);
        match got.len() {
            3 => Err(io::ErrorKind::Interrupted.into()),
            _ => Ok(()),
        }
    };
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut interrupted),
        remaining: 3,
        job: &job,
    };
    assert!(target.write_all(b"abc").is_err());
    assert_eq!(got, b"abc");
    Ok(())
}

/// A stop is not taken for damage, wherever it comes, and leaves nothing.
#[test]
fn a_cancelled_selection_or_visit_says_so() -> Result<()> {
    struct Files;
    impl Receiver for Files {
        fn begin(&mut self, _: &Entry) -> Result<bool> {
            Ok(true)
        }
        fn data(&mut self, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn end(&mut self) -> Result<()> {
            Ok(())
        }
        fn failed(&mut self, error: anyhow::Error) -> Result<()> {
            Err(error.context("Taken for damage"))
        }
    }
    let root = tempfile::tempdir()?;
    let folder = root.path().join("in");
    fs::create_dir(&folder)?;
    for (name, len) in [("a", 300_000), ("b", 5), ("c", 200_000)] {
        fs::write(folder.join(name), vec![b'x'; len])?;
    }
    let mut archives = vec![];
    for format in Format::ALL.into_iter().filter(|f| f.writable()) {
        let archive = root.path().join(format!("a.{}", format.ext()));
        crate::create(&archive, std::slice::from_ref(&folder), &Job::default())?;
        archives.push((archive, "in/b", "in/c"));
    }
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rar-reader");
    let rar = vendor.join("tests/fixtures/quarkfold/solid.rar");
    archives.push((rar, "noise.bin", "folder/note.txt"));
    let out = root.path().join("out");
    let before = fs::read_dir(root.path())?.count();
    for (archive, first, second) in archives {
        let names = [first.to_owned(), second.to_owned()];
        for restore in [false, true] {
            let mut checks = 1;
            loop {
                let job = Job::default();
                job.checks.store(checks, Relaxed);
                let result = match restore {
                    true => extract_selected(&archive, &out, &names, &job),
                    false => visit_files(&archive, Some(&names), &job, &mut Files),
                };
                let Err(e) = result else { break };
                let (text, cause) = (format!("{e:#}"), e.root_cause().to_string());
                assert_eq!(cause, "Cancelled", "{archive:?} {checks}: {text}");
                assert!(!text.contains("Taken for damage"), "{archive:?}: {text}");
                assert_eq!(fs::read_dir(root.path())?.count(), before);
                checks += 1;
            }
            assert!(checks > 5, "{archive:?} {checks}");
            fs::remove_dir_all(&out).ok();
        }
    }
    Ok(())
}
