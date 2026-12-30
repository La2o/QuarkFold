use super::*;
use filetime::FileTime;
use io::{BufReader, BufWriter};

mod bz2;
mod cabinet;
mod here;
mod kept;
mod lz4;
mod rar;
mod recipe;
#[path = "read/links.rs"]
mod tar_links;
mod tar_records;
mod v5;
mod visit;
mod zip_member;
#[cfg(windows)]
mod zone;
pub use here::extract_here;
pub(crate) use kept::{Kept, Lost, Mark};
use visit::{Chosen, Visitor};
pub use visit::{NoIndex, Receiver, visit_files};
#[cfg(windows)]
pub(crate) use zone::copy_mark;

#[cfg(all(windows, feature = "v7-lab"))]
pub(crate) fn lab_marked_archive(path: &Path) -> Result<(File, impl Fn(&Path) -> Result<File>)> {
    let mut origin = zone::Origin::Local;
    let file = origin.open_archive(path)?;
    Ok((file, move |p: &Path| origin.create(p)))
}

/// The nearest date that Windows can set. Archives can hold dates for which the
/// conversion to a system time would panic. Windows also refuses its first one.
fn date(seconds: i64, nanos: u32) -> FileTime {
    const FIRST: (i64, u32) = (-11_644_473_600, 100);
    const LAST: (i64, u32) = (910_692_730_084, 0);
    let (seconds, nanos) = (seconds, nanos).clamp(FIRST, LAST);
    FileTime::from_unix_time(seconds, nanos)
}

/// Windows, 7Z and some ZIP files count in steps of 100 ns from 1601.
fn windows_date(ticks: u64) -> FileTime {
    let seconds = (ticks / 10_000_000) as i64 - 11_644_473_600;
    date(seconds, (ticks % 10_000_000) as u32 * 100)
}

/// Set the date of a file or folder. FAT drives hold only 1980 to 2107, in local
/// time. If the file system refuses a date, use the nearest one in that range.
fn set_date(time: FileTime, set: impl Fn(fs::FileTimes) -> io::Result<()>) -> io::Result<()> {
    let modified = |time: FileTime| fs::FileTimes::new().set_modified(time.into());
    match set(modified(time)) {
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
            let near = time.unix_seconds().clamp(315_619_200, 4_354_732_800);
            set(modified(FileTime::from_unix_time(near, 0)))
        }
        result => result,
    }
}

pub(crate) fn seven_error(error: sevenz_rust2::Error) -> anyhow::Error {
    match error {
        // Cancelling is neither a damaged archive nor a wrong password.
        sevenz_rust2::Error::Io(cause, _) | sevenz_rust2::Error::MaybeBadPassword(cause)
            if cause.to_string() == "Cancelled" =>
        {
            cause.into()
        }
        sevenz_rust2::Error::PasswordRequired => PasswordRequired.into(),
        sevenz_rust2::Error::MaybeBadPassword(ref cause)
            if matches!(
                cause.kind(),
                io::ErrorKind::InvalidData
                    | io::ErrorKind::InvalidInput
                    | io::ErrorKind::UnexpectedEof
                    | io::ErrorKind::Other
            ) =>
        {
            PasswordRejected.into()
        }
        other => other.into(),
    }
}

// sevenz treats any I/O error returned by the visitor as a possible bad
// password. Only allow that classification for errors from the decoder.
struct SevenInput<'a> {
    reader: &'a mut dyn Read,
    read_failed: bool,
}

impl Read for SevenInput<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let result = self.reader.read(buf);
        self.read_failed = result.is_err();
        result
    }
}

pub fn list(path: &Path, job: &Job) -> Result<Vec<Entry>> {
    Ok(list_with_index(path, job)?.0)
}

/// Return entries and selective extraction support from the same unlocked stream.
pub fn list_with_index(path: &Path, job: &Job) -> Result<(Vec<Entry>, bool)> {
    let mut scan = Scan::new(job, None, true);
    scan.run(path)?;
    Ok((scan.entries, scan.indexed))
}

pub fn test(path: &Path, job: &Job) -> Result<Summary> {
    Scan::new(job, None, false).run(path)
}

/// Test an archive that was made from another one. The reading that the job has
/// for the names is for the old one.
pub(crate) fn test_fresh(path: &Path, job: &Job) -> Result<Summary> {
    let mut scan = Scan::new(job, None, false);
    scan.fresh = true;
    scan.run(path)
}

pub fn extract(path: &Path, output: &Path, job: &Job) -> Result<Summary> {
    staged(output, job, |scan| scan.run(path))
}

/// Extract for an edit. Returns the Unix permissions of ZIP entries and the
/// exact names of entries that were read in order, both by folded name. The
/// extracted files do not have all of them.
pub(crate) fn extract_with_modes(
    path: &Path,
    output: &Path,
    job: &Job,
) -> Result<(HashMap<String, u32>, HashMap<String, String>)> {
    let mut modes = HashMap::new();
    let mut names = HashMap::new();
    staged(output, job, |scan| {
        scan.modes = Some(HashMap::new());
        scan.exact = Some(HashMap::new());
        let summary = scan.run(path)?;
        modes = scan.modes.take().unwrap_or_default();
        names = scan.exact.take().unwrap_or_default();
        Ok(summary)
    })?;
    Ok((modes, names))
}

/// Extract for a repack. Returns what the extracted files do not show.
pub(crate) fn extract_with_details(
    path: &Path,
    output: &Path,
    job: &Job,
) -> Result<(Summary, Kept)> {
    let mut kept = Kept::default();
    let summary = staged(output, job, |scan| {
        scan.modes = Some(HashMap::new());
        scan.kept = Some(Kept::default());
        let summary = scan.run(path)?;
        kept = scan.kept.take().unwrap_or_default();
        kept.modes = scan.modes.take().unwrap_or_default();
        #[cfg(windows)]
        {
            kept.mark = Mark::new(scan.zone);
        }
        Ok(summary)
    })?;
    Ok((summary, kept))
}

/// Stream a single root file from an unencrypted v6 archive into a caller's
/// writer. The caller must discard all bytes on error, including errors from
/// the final checksum. Use a bounded writer or set a suitable job byte limit.
pub fn extract_v6_file_to(path: &Path, output: &mut impl Write, job: &Job) -> Result<Summary> {
    job.check()?;
    job.begin("Extracting", Qf);
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    ensure!(meta.is_file(), "Expected a regular archive");
    let mut signature = [0; 8];
    file.read_exact(&mut signature)?;
    ensure!(
        &signature == indexed::V6,
        "Expected an unprotected v6 archive"
    );
    let dir = indexed::Directory::load(&mut file, job)?;
    let [record] = dir.records.as_slice() else {
        anyhow::bail!("Expected one entry")
    };
    let entry = &record.entry;
    ensure!(
        matches!(record.kind, indexed::Kind::File) && !entry.name.contains('/'),
        "Expected one root file"
    );
    job.total.store(entry.size, Relaxed);
    job.phase("Extracting", 1);
    job.file_item(0, &entry.name, entry.size);
    let mut data = qf::Decoder::open(
        BufReader::with_capacity(256 << 10, file.take(dir.end)),
        job.options.qfold_workers(true),
        Some(dir.frames),
        job.options.memory_mib,
    )?;
    let mut remaining = entry.size;
    while remaining > 0 {
        job.check()?;
        let n = remaining.min(1 << 20);
        data.copy_entry(n, output)?;
        job.done.fetch_add(n, Relaxed);
        remaining -= n;
    }
    ensure!(data.read(&mut [0])? == 0, "Unexpected QFold payload");
    output.flush()?;
    job.check()?;
    Ok(Summary {
        count: 1,
        bytes: entry.size,
        packed: meta.len(),
    })
}

#[derive(Clone, Copy)]
enum Selection<'a> {
    /// The chosen paths of the scan, or everything without them.
    Chosen,
    Member {
        name: &'a str,
        size: u64,
    },
}

/// Restore one regular file into a new directory, keeping its archive path.
/// Indexed QFold and ZIP can seek to a member. The other readers scan the
/// archive and discard unrelated data. Legacy QFold requires full extraction.
/// The name and byte count must match before any file is written. Matching
/// sizes do not establish that the content is unchanged since a prior listing.
pub fn extract_member(
    path: &Path,
    output: &Path,
    name: &str,
    expected_size: u64,
    job: &Job,
) -> Result<Summary> {
    job.check()?;
    let format = Format::detect(path)?;
    ensure!((1..=4096).contains(&name.len()), "Invalid member name");
    job.begin("Extracting selection", format);
    staged(output, job, |scan| {
        scan.one_member(path, format, name, expected_size)
    })
}

/// Read one regular file into memory, without writing anything to disk. The
/// rules for the name and the size are those of extract_member. A file above
/// the limit in bytes is refused before the archive is opened. Nothing is
/// returned before the size and the checksums of the format are verified.
pub fn read_member(
    path: &Path,
    name: &str,
    expected_size: u64,
    limit: u64,
    job: &Job,
) -> Result<Vec<u8>> {
    job.check()?;
    ensure!((1..=4096).contains(&name.len()), "Invalid member name");
    ensure!(
        expected_size <= limit,
        "{name} is larger than the limit of {limit} bytes"
    );
    let format = Format::detect(path)?;
    job.begin("Reading", format);
    job.reset_links();
    let mut scan = Scan::new(job, None, false);
    // As in an extraction, other entries need not fit together.
    scan.index = Index::default();
    scan.memory = Some(Vec::new());
    scan.one_member(path, format, name, expected_size)?;
    job.check()?;
    scan.memory.context("Member not found")
}

/// Extract only the entries with these paths. A folder includes its contents,
/// also if the archive has no entry for it. A path that is missing is an error.
/// ZIP and indexed QFold go straight to the chosen files. The other formats are
/// read from the start, and QFold without an index is refused.
pub fn extract_selected(
    path: &Path,
    output: &Path,
    names: &[String],
    job: &Job,
) -> Result<Summary> {
    let chosen = Chosen::new(names)?;
    let format = Format::detect(path)?;
    job.begin("Extracting selection", format);
    staged(output, job, |scan| {
        scan.chosen = Some(chosen);
        scan.pick(path, format)
    })
}

fn staged(
    output: &Path,
    job: &Job,
    run: impl FnOnce(&mut Scan) -> Result<Summary>,
) -> Result<Summary> {
    let output = destination(output)?;
    let (stage, summary) = fill(output.parent().unwrap(), job, run)?;
    destination(&output)?;
    fs::rename(stage.path(), output)?;
    let _ = stage.keep();
    Ok(summary)
}

/// Extract into a new hidden folder in `parent`. It is complete and has its
/// dates, but still has to get its name. Dropping it removes everything.
fn fill(
    parent: &Path,
    job: &Job,
    run: impl FnOnce(&mut Scan) -> Result<Summary>,
) -> Result<(tempfile::TempDir, Summary)> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder.prefix(".archive-").tempdir_in(parent)?;
    job.reset_links();
    let mut scan = Scan::new(job, Some(stage.path()), false);
    let summary = run(&mut scan)?;
    // Children and symbolic links change parent timestamps. Apply directory
    // metadata last, keeping the owner able to clean up on cancellation.
    scan.directories
        .sort_unstable_by_key(|(path, _, _)| std::cmp::Reverse(path.components().count()));
    for (dir, mtime, _mode) in scan.directories {
        job.check()?;
        if let Some(time) = mtime {
            set_date(time, |times| fs::set_times(&dir, times))?;
        }
        #[cfg(unix)]
        if let Some(mode) = _mode {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700 | (mode & 0o055)))?;
        }
    }
    job.check()?;
    Ok((stage, summary))
}

/// Name the entry that could not be created. If one name stands for a file and
/// for a folder, the system error does not say so.
fn restoring(base: &Path, name: &str, error: impl Into<anyhow::Error>) -> anyhow::Error {
    let kind = |name: &str| fs::symlink_metadata(base.join(name)).map(|meta| meta.is_dir());
    if name
        .match_indices('/')
        .any(|(n, _)| matches!(kind(&name[..n]), Ok(false)))
    {
        return anyhow::anyhow!("File used as a directory in {name}");
    }
    if matches!(kind(name), Ok(true))
        && let Ok(mut children) = fs::read_dir(base.join(name))
        && let Some(Ok(child)) = children.next()
    {
        let child = child.file_name();
        return anyhow::anyhow!("File used as a directory in {name}/{}", child.display());
    }
    error.into().context(format!("Restoring {name}"))
}

/// The type bits of a Unix mode.
const TYPE: u32 = 0o170000;
const FOLDER: u32 = 0o040000;
const LINK: u32 = 0o120000;

/// Pipes, character and block devices and sockets have no content to restore.
fn is_special(mode: u32) -> bool {
    matches!(mode & TYPE, 0o010000 | 0o020000 | 0o060000 | 0o140000)
}

const TARGET_BUFFER: usize = 128 << 10;

/// `Send`, because RAR hands its files to other threads.
type Receive<'a> = dyn FnMut(&[u8]) -> io::Result<()> + Send + 'a;

struct Target<'a> {
    file: Option<BufWriter<File>>,
    /// The content of a file that is not written to disk.
    memory: Option<Vec<u8>>,
    /// Takes the content piece by piece, without keeping it.
    receiver: Option<&'a mut Receive<'a>>,
    remaining: u64,
    job: &'a Job,
}
impl Write for Target<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.job.check()?;
        if data.len() as u64 > self.remaining {
            return Err(io::Error::other("Entry is larger than declared"));
        }
        // A short indexed file normally arrives in one verified slice.
        // Allocate its buffer only for split entries, before the first
        // fragment, so even one-byte frames still coalesce into one write.
        if data.len() as u64 != self.remaining
            && !data.is_empty()
            && self.file.as_ref().is_some_and(|f| f.capacity() == 0)
            && let Some(empty) = self.file.take()
        {
            let file = empty.into_inner().map_err(|e| e.into_error())?;
            let capacity = self.remaining.min(TARGET_BUFFER as u64) as usize;
            self.file = Some(BufWriter::with_capacity(capacity, file));
        }
        if let Some(f) = &mut self.file {
            f.write_all(data)?;
        }
        if let Some(bytes) = &mut self.memory {
            bytes.extend_from_slice(data);
        }
        if let Some(receive) = &mut self.receiver {
            // `write_all` would repeat this one, but the bytes are already out.
            receive(data).map_err(|e| match e.kind() {
                io::ErrorKind::Interrupted => io::Error::other(e),
                _ => e,
            })?;
        }
        self.remaining -= data.len() as u64;
        self.job.done.fetch_add(data.len() as u64, Relaxed);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Some(f) = &mut self.file {
            f.flush()?;
        }
        Ok(())
    }
}

// Streaming formats have no up-front uncompressed total. Count file reads
// below the buffer so tracking costs at most one update per buffer refill.
struct StreamInput<'a> {
    file: File,
    job: &'a Job,
    read: u64,
    /// The furthest position so far.
    seen: u64,
    packed: u64,
}
impl Read for StreamInput<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.job.check()?;
        let n = self.file.read(buf)?;
        self.read = self.read.saturating_add(n as u64);
        self.seen = self.seen.max(self.read);
        self.job.stream_progress(self.seen, self.packed);
        Ok(n)
    }
}

/// The TAR stream in a file of this format.
fn stream<'a>(format: Format, file: File, job: &'a Job, packed: u64) -> Result<Box<dyn Read + 'a>> {
    let input = BufReader::with_capacity(
        128 << 10,
        StreamInput {
            file,
            job,
            read: 0,
            seen: 0,
            packed,
        },
    );
    Ok(match format {
        Tar => Box::new(input),
        Zstd => Box::new(zstd::Decoder::with_buffer(input)?),
        Lz4 => Box::new(lz4::Frames::new(input)),
        Gzip => Box::new(flate2::read::MultiGzDecoder::new(input)),
        Brotli => Box::new(brotli::Decompressor::new(input, 128 << 10)),
        Bzip2 => bz2::reader(input, &job.options)?,
        Lzma => Box::new(lzma_rust2::LzmaReader::new_mem_limit(
            input,
            512 * 1024,
            None,
        )?),
        Lzip => Box::new(lzma_rust2::LzipReader::new(input)),
        Xz => Box::new(lzma_rust2::XzReader::new_mem_limit(input, true, 512 * 1024)),
        Snappy => Box::new(snap::read::FrameDecoder::new(input)),
        _ => unreachable!(),
    })
}

/// An entry with its name as lists show it. Nothing for the root folder.
fn clean_entry(name: &str, size: u64, dir: bool) -> Result<Option<Entry>> {
    ensure!(!name.starts_with('/'), "Absolute path in archive");
    let mut clean = name.trim_start_matches("./");
    if dir {
        clean = clean.trim_end_matches('/');
        if (clean.is_empty() || clean == ".") && size == 0 {
            return Ok(None);
        }
    }
    let name = clean.to_owned();
    Ok(Some(Entry { name, size, dir }))
}

struct StreamMember {
    name: String,
    size: u64,
    found: bool,
}

struct Scan<'a> {
    job: &'a Job,
    stage: Option<&'a Path>,
    #[cfg(windows)]
    zone: zone::Origin,
    listing: bool,
    member: Option<StreamMember>,
    /// Takes the selected file in place of the stage.
    memory: Option<Vec<u8>>,
    /// The only entries to restore or to visit. All names are checked anyway.
    chosen: Option<Chosen>,
    /// Takes the files in place of the stage.
    visitor: Option<Visitor<'a>>,
    entries: Vec<Entry>,
    directories: Vec<(PathBuf, Option<FileTime>, Option<u32>)>,
    skipped: usize,
    indexed: bool,
    index: Index,
    /// For names that do not say which alphabet they are in.
    names: names::Reader,
    /// QuarkFold has just written the archive, so all its names are Unicode.
    fresh: bool,
    modes: Option<HashMap<String, u32>>,
    /// Names as the archive spells them.
    exact: Option<HashMap<String, String>>,
    kept: Option<Kept>,
}
impl<'a> Scan<'a> {
    fn new(job: &'a Job, stage: Option<&'a Path>, listing: bool) -> Self {
        Self {
            job,
            stage,
            #[cfg(windows)]
            zone: zone::Origin::Local,
            listing,
            member: None,
            memory: None,
            chosen: None,
            visitor: None,
            entries: vec![],
            directories: vec![],
            skipped: 0,
            indexed: false,
            index: if stage.is_none() && !listing {
                Index::checked()
            } else {
                Index::default()
            },
            names: names::Reader::default(),
            fresh: false,
            modes: None,
            exact: None,
            kept: None,
        }
    }
    /// Forget what was read, to begin again with other names.
    fn restart(&mut self) -> Result<()> {
        for item in self
            .stage
            .map(fs::read_dir)
            .transpose()?
            .into_iter()
            .flatten()
        {
            let item = item?;
            if item.file_type()?.is_dir() {
                fs::remove_dir_all(item.path())?;
            } else {
                fs::remove_file(item.path())?;
            }
        }
        self.job.done.store(0, Relaxed);
        self.job.reset_links();
        let folders = self.index.folders.is_some();
        self.index = if folders {
            Index::checked()
        } else {
            Index::default()
        };
        self.entries.clear();
        self.directories.clear();
        self.skipped = 0;
        if let Some(member) = &mut self.member {
            member.found = false;
        }
        self.chosen.iter_mut().for_each(Chosen::reset);
        self.exact.iter_mut().for_each(HashMap::clear);
        self.memory.iter_mut().for_each(Vec::clear);
        self.modes.iter_mut().for_each(HashMap::clear);
        self.kept = self.kept.take().map(|_| Kept::default());
        Ok(())
    }
    fn register(&mut self, entry: &Entry) -> Result<()> {
        self.index.register(entry, self.job).inspect_err(|error| {
            if !entry.name.is_ascii() && !error.is::<io::Error>() {
                self.job.names_problem(error);
            }
        })
    }
    /// Find and write a single file, as for extract_member.
    fn one_member(
        &mut self,
        path: &Path,
        format: Format,
        name: &str,
        size: u64,
    ) -> Result<Summary> {
        match format {
            Zip => {
                let file = self.open_archive(path)?;
                self.zip_member(file, name, size)
            }
            Qf => self.selected(path, Selection::Member { name, size }),
            // Only opt in readers that send every file through write_validated.
            Tar | Zstd | Lz4 | Gzip | Brotli | Bzip2 | Lzma | Lzip | Xz | Snappy | Seven | Rar
            | Cab => {
                self.member = Some(StreamMember {
                    name: name.to_owned(),
                    size,
                    found: false,
                });
                let all = self.run_format(path, format)?;
                ensure!(
                    self.member.as_ref().is_some_and(|m| m.found),
                    "Member not found"
                );
                Ok(Summary {
                    bytes: size,
                    count: 1,
                    packed: all.packed,
                })
            }
        }
    }
    /// Whether files are restored, not only listed or tested.
    fn restores(&self) -> bool {
        self.stage.is_some() || self.memory.is_some() || self.visitor.is_some()
    }
    /// Buffer size for readers that seek to a file. Its neighbors are of no use
    /// to a single file in memory.
    fn read_ahead(&self) -> usize {
        if self.memory.is_some() {
            8 << 10
        } else {
            128 << 10
        }
    }
    fn lose(&mut self, what: Lost) {
        if let Some(kept) = &mut self.kept {
            kept.lose(what);
        }
    }
    /// Note Unix permissions for a repack. An edit writes only those of a ZIP.
    fn keep_mode(&mut self, name: &str, mode: u32) {
        if self.kept.is_some()
            && let Some(modes) = &mut self.modes
        {
            let clean = name.trim_start_matches("./").trim_end_matches('/');
            modes.insert(fold(clean), mode & 0o777);
            if mode & 0o7000 != 0 {
                self.lose(Lost::SpecialBits);
            }
        }
    }
    /// Read-only, hidden and system files.
    fn note_attributes(&mut self, attributes: u32) {
        if attributes & 7 != 0 {
            self.lose(Lost::Attributes);
        }
    }
    fn open_archive(&mut self, path: &Path) -> Result<File> {
        #[cfg(windows)]
        if self.stage.is_some() {
            return self.zone.open_archive(path);
        }
        Ok(File::open(path)?)
    }

    fn read_totals(&self, items: usize, bytes: impl FnOnce() -> Option<u64>) {
        if !self.listing && self.job.progress.is_some() {
            if let Some(total) = bytes() {
                self.job.total.store(total, Relaxed);
            }
            self.job.phase(
                if self.visitor.is_some() {
                    "Reading"
                } else if self.chosen.is_some() {
                    "Extracting selection"
                } else if self.restores() {
                    "Extracting"
                } else {
                    "Verifying"
                },
                items,
            );
        }
    }

    fn visit(
        &mut self,
        name: &str,
        size: u64,
        dir: bool,
        mtime: Option<FileTime>,
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        self.visit_entry(name, size, dir, (mtime, None), false, write)
    }

    fn visit_entry(
        &mut self,
        name: &str,
        size: u64,
        dir: bool,
        metadata: (Option<FileTime>, Option<u32>),
        parse_on_list: bool,
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        let Some(entry) = clean_entry(name, size, dir)? else {
            return Ok(());
        };
        let clean = entry.name.as_str();
        self.register(&entry)?;
        if let Some(kept) = &mut self.kept {
            kept.add(clean, dir, metadata.0);
        }
        if let Some(names) = &mut self.exact {
            names.insert(fold(clean), clean.to_owned());
        }
        self.job.file_item(
            self.index.names.len() - 1,
            clean,
            if self.listing { 0 } else { size },
        );
        if self.listing {
            if !parse_on_list {
                self.entries.push(entry);
                return Ok(());
            }
            self.entries.push(entry.clone());
        }
        if !self.take(clean, size) {
            return Ok(());
        }
        self.write_validated(clean, size, dir, metadata, write)
    }

    // Callers must register the original path and sizes through Index before
    // passing them here. Indexed QFold does that for the entire directory
    // before extraction, while streaming formats register one member at a time.
    fn write_validated(
        &mut self,
        clean: &str,
        size: u64,
        dir: bool,
        (mtime, _mode): (Option<FileTime>, Option<u32>),
        write: impl FnOnce(&mut Target) -> Result<()>,
    ) -> Result<()> {
        if let Some(visitor) = &mut self.visitor {
            return if dir {
                Ok(())
            } else {
                visitor.file(self.job, clean, size, write)
            };
        }
        // All entries still pass through Index, byte limits and their decoder
        // checks. Only the exact file may create a path in the staging tree.
        let mut chosen = true;
        match &mut self.member {
            Some(member) if member.name == clean => {
                ensure!(
                    !member.found && !dir && member.size == size,
                    "Expected one regular file with the selected name and size"
                );
                member.found = true;
            }
            Some(_) => chosen = false,
            None => {}
        }
        let stage = self.stage.filter(|_| chosen);
        let path = stage.map(|base| base.join(clean));
        if let Some(p) = &path {
            let folder = if dir { Some(p.as_path()) } else { p.parent() };
            if let Some(folder) = folder.filter(|_| dir || !self.indexed) {
                fs::create_dir_all(folder).map_err(|e| restoring(stage.unwrap(), clean, e))?;
            }
        }
        if dir {
            // Full indexed restores reuse checked records for timestamps.
            // Streaming and selective restores keep only visited directories.
            if !self.indexed
                && let Some(path) = path
                && (mtime.is_some() || _mode.is_some())
            {
                self.directories.push((path, mtime, _mode));
            }
            return Ok(());
        }
        #[cfg(windows)]
        let create = |path: &Path| {
            if self.indexed {
                self.zone.create_indexed(path)
            } else {
                self.zone.create(path)
            }
        };
        #[cfg(not(windows))]
        let create = |path: &Path| match File::create_new(path) {
            // Indexed trees cannot contain links. Most parents already exist,
            // even when a sibling folder was visited more recently.
            Err(e) if self.indexed && e.kind() == io::ErrorKind::NotFound => {
                let Some(parent) = path.parent() else {
                    return Err(e);
                };
                fs::create_dir_all(parent)?;
                File::create_new(path)
            }
            result => result,
        };
        let file = path
            .as_deref()
            .map(create)
            .transpose()
            .map_err(|e| restoring(stage.unwrap(), clean, e))?
            // A complete short entry bypasses BufWriter's copy. Start
            // with no allocation and let Target buffer fragmented writes.
            .map(|f| {
                let capacity = if self.indexed && size <= TARGET_BUFFER as u64 {
                    0
                } else {
                    TARGET_BUFFER
                };
                BufWriter::with_capacity(capacity, f)
            });
        let mut memory = self.memory.take_if(|_| chosen);
        if let Some(bytes) = &mut memory {
            // The caller limited the size. Refuse what does not fit into memory.
            bytes
                .try_reserve_exact(usize::try_from(size)?)
                .with_context(|| format!("Reading {clean}"))?;
        }
        let mut target = Target {
            file,
            memory,
            receiver: None,
            remaining: size,
            job: self.job,
        };
        write(&mut target).with_context(|| format!("Reading {clean}"))?;
        ensure!(target.remaining == 0, "Incomplete entry: {clean}");
        target.flush()?;

        if let Some(f) = &target.file {
            if let Some(time) = mtime {
                set_date(time, |times| f.get_ref().set_times(times))?;
            }
            #[cfg(unix)]
            // A repack reads the files again and knows their permissions.
            if let Some(mode) = _mode
                && self.kept.is_none()
            {
                use std::os::unix::fs::PermissionsExt;
                // Never restore privilege bits or group/other write access.
                f.get_ref()
                    .set_permissions(fs::Permissions::from_mode(mode & 0o755))?;
            }
        }
        if target.memory.is_some() {
            self.memory = target.memory;
        }
        Ok(())
    }
    fn omit_link(&mut self, name: &str) -> Result<bool> {
        // A visit writes nothing, so a link can do no harm there.
        let skips = self.restores() && self.job.options.links == LinkPolicy::Skip;
        if !skips && self.visitor.is_none() {
            return Ok(false);
        }
        let name = name.trim_start_matches("./");
        self.take(name, 0);
        self.register(&Entry {
            name: name.to_owned(),
            dir: false,
            size: 0,
        })?;
        self.job.skip_link(Path::new(name))?;
        self.lose(Lost::Links);
        self.skipped += 1;
        Ok(true)
    }
    fn run(&mut self, path: &Path) -> Result<Summary> {
        self.job.check()?;
        let format = Format::detect(path)?;
        self.job.begin(
            if self.listing {
                "Reading"
            } else if self.stage.is_some() {
                "Extracting"
            } else {
                "Verifying"
            },
            format,
        );
        self.run_format(path, format)
    }

    fn run_format(&mut self, path: &Path, format: Format) -> Result<Summary> {
        let file = self.open_archive(path)?;
        let mut packed = file.metadata()?.len();
        let buffered = |file| BufReader::with_capacity(128 << 10, file);
        match format {
            Zip if self.picks() => self.zip_chosen(file)?,
            Seven if self.picks() => self.seven_chosen(file)?,
            Zip => {
                let mut z = zip_member::open(file)?;
                ensure!(z.len() <= self.job.options.max_entries, "Too many entries");
                self.read_totals(z.len(), || z.decompressed_size()?.try_into().ok());
                self.names = zip_member::names(&z, self.job)?;
                let password = self.job.password();
                if !z.comment().is_empty() {
                    self.lose(Lost::Comments);
                }
                for i in 0..z.len() {
                    // ZIP stores names in the clear. Listing never needs the file contents.
                    let mut item = if self.listing {
                        z.by_index_raw(i)?
                    } else if let Some(password) = password {
                        match z.by_index_decrypt(i, password.as_bytes()) {
                            Err(zip::result::ZipError::InvalidPassword) => {
                                return Err(PasswordRejected.into());
                            }
                            result => result?,
                        }
                    } else {
                        if z.by_index_data(i)?.encrypted() {
                            return Err(PasswordRequired.into());
                        }
                        z.by_index(i)?
                    };
                    let marked = zip_member::marked(item.flags().as_u16());
                    let name = self.names.name(item.name_raw(), marked)?.into_owned();
                    if item.is_symlink() {
                        if self.omit_link(&name)? {
                            continue;
                        }
                        anyhow::bail!("Unsupported ZIP link {name:?}");
                    }
                    let mode = zip_member::mode(item.unix_mode(), item.system());
                    ensure!(
                        !is_special(mode.unwrap_or_default()),
                        "Unsupported ZIP special entry {name:?}"
                    );
                    let attributes = item.external_attributes();
                    let dir = zip_member::is_dir(&name, item.size(), mode, attributes);
                    // Other systems have no mode in the upper half. Windows has
                    // attributes of its own there.
                    if let Some(modes) = &mut self.modes
                        && item.system() == zip::System::Unix
                        && attributes >> 16 != 0
                    {
                        let clean = name.trim_start_matches("./").trim_end_matches('/');
                        modes.insert(fold(clean), attributes >> 16 & 0o777);
                    }
                    let mut date = item
                        .last_modified()
                        .and_then(|dt| time::PrimitiveDateTime::try_from(dt).ok())
                        .map(|dt| FileTime::from_unix_time(dt.assume_utc().unix_timestamp(), 0));
                    if let Some(kept) = &mut self.kept {
                        date = kept.zip_entry(&item).or(date);
                    }
                    self.visit_entry(&name, item.size(), dir, (date, mode), false, |to| {
                        io::copy(&mut item, to)?;
                        Ok(())
                    })?;
                }
            }
            Seven => {
                use sevenz_rust2::{ArchiveEntry, ArchiveReader, Password};
                let password = self.job.password().map(Password::new).unwrap_or_default();
                let mut z =
                    ArchiveReader::new_with_memory_limit(buffered(file), password, 512 * 1024)
                        .map_err(seven_error)?;
                let listing = self.listing;
                // Archives from other writers may encrypt data but leave names visible.
                if !listing
                    && self.job.password().is_none()
                    && (0..z.archive().files.len()).any(|i| z.archive().is_file_encrypted(i))
                {
                    return Err(PasswordRequired.into());
                }
                self.read_totals(z.archive().files.len(), || {
                    z.archive()
                        .files
                        .iter()
                        .try_fold(0u64, |sum, e| sum.checked_add(e.size))
                });
                let mut visit = |e: &ArchiveEntry, reader: &mut dyn Read| -> Result<()> {
                    if self.member.is_some() {
                        let kind = (e.windows_attributes >> 16) & 0o170000;
                        ensure!(
                            (kind == 0 || kind == if e.is_directory { 0o040000 } else { 0o100000 })
                                && (e.is_directory || e.windows_attributes & 0x10 == 0),
                            "Unsupported 7Z entry {:?}",
                            e.name
                        );
                    }
                    // This bit marks a Unix mode in the upper half. Windows has
                    // attributes of its own there.
                    let attributes = e.windows_attributes;
                    let unix = attributes & 0x8000 != 0;
                    let mode = if unix { attributes >> 16 } else { 0 };
                    let link = attributes & 0x400 != 0 || mode & TYPE == LINK;
                    if link && !e.is_anti_item {
                        if !self.omit_link(&e.name)? {
                            anyhow::bail!("Unsupported 7Z link {:?}", e.name);
                        }
                        // Read on in steps that can be cancelled.
                        let mut unused = Target {
                            file: None,
                            memory: None,
                            receiver: None,
                            remaining: e.size,
                            job: self.job,
                        };
                        io::copy(reader, &mut unused)?;
                        return Ok(());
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
                    if e.has_creation_date || e.has_access_date {
                        self.lose(Lost::OtherDates);
                    }
                    if mode != 0 {
                        self.keep_mode(&e.name, mode);
                    } else {
                        self.note_attributes(attributes);
                    }
                    self.visit(&e.name, e.size, e.is_directory, time, |to| {
                        io::copy(reader, to)?;
                        Ok(())
                    })
                };
                if listing {
                    for e in &z.archive().files {
                        visit(e, &mut io::empty())?;
                    }
                } else {
                    z.for_each_entries(|entry, reader| {
                        let mut source = SevenInput {
                            reader,
                            read_failed: false,
                        };
                        if let Err(err) = visit(entry, &mut source) {
                            if err.root_cause().to_string() == "Cancelled" {
                                return Err(io::Error::other("Cancelled").into());
                            }
                            if source.read_failed
                                && let Some(cause) = err.downcast_ref::<io::Error>()
                            {
                                return Err(io::Error::new(cause.kind(), format!("{err:#}")).into());
                            }
                            return Err(sevenz_rust2::Error::Other(format!("{err:#}").into()));
                        }
                        Ok(true)
                    })
                    .map_err(seven_error)?;
                }
            }
            Cab => self.cabinet(file)?,
            Rar => packed = self.rar(path, file)?,
            Qf => {
                let threads = if packed >= 1 << 20 {
                    self.job.options.qfold_workers(true)
                } else {
                    1
                };
                // Indexed archives seek between the header, trailer and directory
                // before reading payloads. Avoid reading 128 KiB on each probe.
                // Password-protected streams keep the larger ciphertext buffer.
                let file = if self.job.has_password() {
                    buffered(file)
                } else {
                    BufReader::with_capacity(8 << 10, file)
                };
                let mut input = BufReader::new(protection::reader(file, self.job)?);
                let prefix = io::BufRead::fill_buf(&mut input)?;
                if indexed::signature(prefix) {
                    self.indexed = true;
                    return self.v5(input.into_inner(), packed);
                }
                let decoder = qf::Decoder::with_threads(input, threads)?;
                let version = decoder.version();
                // QuarkFold wrote all of these names as Unicode.
                self.tar(decoder, version, None)?;
            }
            f if self.fresh => self.tar(stream(f, file, self.job, packed)?, 0, None)?,
            f => {
                let mut again = file.try_clone()?;
                self.names = names::Reader::new(self.job.options.names, false)?;
                let mut old = tar_records::OldNames::default();
                if self.visitor.is_some() {
                    // Most of these formats have one checksum at the very end,
                    // and a late name can change the reading of all others.
                    // Look at everything before the first file is handed out.
                    old.found = true;
                    self.job.phase("Verifying", 0);
                }
                self.tar(stream(f, file, self.job, packed)?, 0, Some(&mut old))?;
                if old.found {
                    // Only now all names are known, but one reading counts for all.
                    self.names = names::settle(&old.names(), false, self.job)?;
                    self.restart()?;
                    if self.visitor.is_some() {
                        self.job.phase("Reading", 0);
                    }
                    io::Seek::rewind(&mut again)?;
                    self.tar(stream(f, again, self.job, packed)?, 0, None)?;
                } else if old.any() {
                    names::found(&self.names, self.job);
                }
            }
        }
        self.index.check_folders(self.job)?;
        let mut summary = match &self.chosen {
            Some(chosen) => {
                chosen.check()?;
                chosen.summary(packed)
            }
            None => self.index.summary(packed),
        };
        summary.count -= self.skipped;
        Ok(summary)
    }

    /// With `old`, names that do not fit end the restore. The rest of the
    /// archive is then only read for its names, and `old.found` is set.
    fn tar(
        &mut self,
        reader: impl Read,
        version: u8,
        mut old: Option<&mut tar_records::OldNames>,
    ) -> Result<()> {
        let reader = reader.take(self.job.options.max_bytes.saturating_add(1 << 30));
        let records = tar_records::Records::default();
        let mut tar = tar::Archive::new(tar_records::Input::new(reader, &records));
        let mut end = 0;
        // Keys are zero-based TAR positions, including directories and references.
        // Only successfully visited regular files can become reference targets.
        let allow_refs = matches!(version, 3 | 4);
        let mut originals = recipe::Originals::new();
        let mut symlinks = tar_links::TarLinks::default();
        let track_targets = version == 0
            && (self.stage.is_none() || self.job.options.links == LinkPolicy::Preserve);
        for (position, item) in tar.entries()?.enumerate() {
            let mut item = item?;
            let kind = item.header().entry_type();
            let (pax, described) = records.entry(&item, &mut end);
            if version == 0 && kind.is_pax_global_extensions() {
                self.job.check()?;
                // The tar crate would give the records to this header, not to
                // the file after it.
                ensure!(
                    !described,
                    "Unsupported global TAR header between a record and its file"
                );
                let mut global = Vec::new();
                item.read_to_end(&mut global)?;
                tar_records::check_global(&global)?;
                if let Some(kept) = &mut self.kept {
                    kept.pax(&global);
                }
                continue;
            }
            // QuarkFold never wrote PAX records.
            ensure!(
                version == 0 || pax.is_empty(),
                "Unexpected PAX record in a QFold archive"
            );
            let reference = allow_refs && kind.as_byte() == b'Q';
            let recipe = version == 4 && kind.as_byte() == b'R';
            let raw = item.path_bytes().into_owned();
            let target = item.link_name_bytes().filter(|_| kind.is_symlink());
            let (named, linked) = tar_records::marked(&pax);
            if let Some(old) = &mut old {
                old.note(&raw, named, kind.is_dir(), &self.names)?;
                if let Some(target) = &target {
                    old.note_target(target, linked, &self.names)?;
                }
                if old.found {
                    self.job.check()?;
                    ensure!(
                        position < self.job.options.max_entries,
                        "Too many TAR entries"
                    );
                    continue;
                }
            }
            let path = self.names.name(&raw, named)?.into_owned();
            let exact = tar_records::check(&pax, &item, &raw, &path)?;
            if !self.wants(&path) && !kind.is_file() && !kind.is_dir() {
                self.pass(&path, 0, false)?;
                continue;
            }
            if version == 0 && (kind.is_symlink() || kind.is_hard_link()) {
                // TAR link creation bypasses the ordinary file writer.
                ensure!(self.member.is_none(), "Unsupported TAR link {path:?}");
                ensure!(item.size() == 0, "Unexpected data for TAR link {path:?}");
                if self.omit_link(&path)? {
                    continue;
                }
                ensure!(kind.is_symlink(), "Unsupported TAR hard link {path:?}");
                let target = target.context("Missing link target")?;
                let target = self.names.name(&target, linked)?.into_owned();
                symlinks.add(self, &path, &target)?;
                continue;
            }
            ensure!(
                kind.is_file() || kind.is_dir() || reference || recipe,
                "Unsupported TAR link or special entry {path:?}"
            );
            if allow_refs {
                ensure!(
                    position < self.job.options.max_entries,
                    "Too many TAR entries"
                );
            }
            // GNU TAR writes a date before 1970 as a negative number.
            let date = exact.or_else(|| Some(date(item.header().mtime().ok()? as i64, 0)));
            // Older QFold files made on Unix hold permissions, also in references.
            // Only a repack takes them.
            let mode = item.header().mode().ok();
            if let Some(kept) = &mut self.kept {
                kept.tar_entry(item.header(), &pax);
            }
            if let Some(mode) = mode {
                self.keep_mode(&path, mode);
            }
            let mode = mode.filter(|_| version == 0);
            let size = item.size();
            if reference || recipe {
                ensure!(
                    size == item.header().size()? && item.link_name_bytes().is_none(),
                    "Invalid QFold reference record"
                );
                let stage = self.stage;
                let visits = self.visitor.is_some();
                let mut payload = item.take(size);
                let value = recipe::read_u64(&mut payload)?;
                if recipe {
                    ensure!(
                        value >= 64 << 10 && value > size,
                        "Invalid QFold recipe size"
                    );
                    self.visit_entry(&path, value, false, (date, None), true, |to| {
                        ensure!(!visits, NoIndex);
                        recipe::restore(payload, &originals, stage, to)
                    })?;
                } else {
                    ensure!(size == 8, "Invalid QFold reference record");
                    let original = originals
                        .get(&value)
                        .context("Invalid QFold reference target")?;
                    self.visit(&path, original.size, false, date, |to| {
                        ensure!(!visits, NoIndex);
                        if let Some(base) = stage {
                            io::copy(&mut original.open(base)?, to)?;
                        } else {
                            to.job.done.fetch_add(original.size, Relaxed);
                            to.remaining = 0;
                        }
                        Ok(())
                    })?;
                }
                // Only this file cannot be read. The stream is in order.
                self.endured();
                continue;
            }
            if track_targets && kind.is_file() {
                symlinks
                    .files
                    .insert(path.trim_start_matches("./").to_owned());
            }
            self.visit_entry(&path, size, kind.is_dir(), (date, mode), false, |to| {
                io::copy(&mut item, to)?;
                Ok(())
            })?;
            self.go_on(&path, 0)?;
            if allow_refs && kind.is_file() && size >= 64 << 10 {
                let clean = self.stage.map(|_| Box::from(path.trim_start_matches("./")));
                originals.insert(position as u64, recipe::Original { size, clean });
            }
        }
        let names_only = old.is_some_and(|old| old.found);
        if names_only && self.visitor.is_none() {
            return Ok(());
        }
        // The TAR reader stops at the first zero block. Require the second and drain codec checksums.
        let mut tail = tar.into_inner().inner;
        let mut buf = [0; 8192];
        let mut bytes = 0;
        loop {
            self.job.check()?;
            let n = tail.read(&mut buf)?;
            if n == 0 {
                break;
            }
            ensure!(
                buf[..n].iter().all(|&b| b == 0),
                "Unexpected data after TAR marker"
            );
            bytes += n;
        }
        ensure!(
            tail.limit() > 0 && bytes >= 512 && bytes % 512 == 0,
            "Missing TAR terminator or oversized stream"
        );
        if names_only {
            return Ok(());
        }
        symlinks.finish(self)
    }
}

#[test]
fn single_file_stream_checks_shape_limits_and_final_checksum() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("file.qfold");
    let src = dir.path().join("input");
    let bytes = (0..=255).cycle().take((2 << 20) + 13).collect::<Vec<u8>>();
    fs::write(&src, &bytes)?;
    let job = Job::default();
    create(&archive, std::slice::from_ref(&src), &job)?;
    let mut restored = Vec::new();
    let summary = extract_v6_file_to(&archive, &mut restored, &job)?;
    assert_eq!(summary.count, 1);
    assert_eq!(summary.bytes, bytes.len() as u64);
    assert_eq!(job.done.load(Relaxed), summary.bytes);
    assert!(restored == bytes);
    restored.clear();
    let mut limited = Job::default();
    limited.options.max_bytes = 1024;
    assert!(extract_v6_file_to(&archive, &mut restored, &limited).is_err());
    assert!(restored.is_empty());
    limited.cancel();
    assert!(extract_v6_file_to(&archive, &mut restored, &limited).is_err());
    assert!(extract_v6_file_to(&archive, &mut &mut [0u8; 8][..], &job).is_err());
    let extra = dir.path().join("extra");
    fs::write(&extra, [])?;
    let many = dir.path().join("many.qfold");
    create(&many, &[src, extra.clone()], &job)?;
    assert!(extract_v6_file_to(&many, &mut restored, &job).is_err());
    let empty = dir.path().join("empty.qfold");
    create(&empty, std::slice::from_ref(&extra), &job)?;
    assert_eq!(extract_v6_file_to(&empty, &mut restored, &job)?.bytes, 0);
    let old = dir.path().join("old.qfold");
    limited = Job::default();
    limited.options.qfold_mode = QfoldMode::Indexed;
    create(&old, &[extra], &limited)?;
    assert!(extract_v6_file_to(&old, &mut restored, &job).is_err());
    assert!(restored.is_empty());
    let mut data = fs::read(&archive)?;
    let footer = data.len() - 56;
    let packed = u64::from_le_bytes(data[footer..footer + 8].try_into()?) as usize;
    data[footer - packed - 1] ^= 1;
    fs::write(&archive, data)?;
    assert!(extract_v6_file_to(&archive, &mut restored, &job).is_err());
    assert!(restored == bytes);
    Ok(())
}

#[test]
fn short_indexed_files_buffer_only_split_writes() -> Result<()> {
    let root = tempfile::tempdir()?;
    let job = Job::default();
    let mut scan = Scan::new(&job, Some(root.path()), false);
    scan.indexed = true;
    let capacity = |to: &Target<'_>| to.file.as_ref().unwrap().capacity();
    let bytes = vec![42; TARGET_BUFFER];
    scan.visit("whole", bytes.len() as u64, false, None, |to| {
        assert_eq!(capacity(to), 0);
        to.write_all(&bytes)?;
        assert_eq!(capacity(to), 0);
        Ok(())
    })?;
    scan.visit("split", 4, false, None, |to| {
        assert_eq!(capacity(to), 0);
        for byte in b"data" {
            to.write_all(&[*byte])?;
            assert_eq!(capacity(to), 4);
        }
        assert!(to.write_all(b"!").is_err());
        Ok(())
    })?;
    assert_eq!(fs::read(root.path().join("whole"))?, bytes);
    assert_eq!(fs::read(root.path().join("split"))?, b"data");
    assert_eq!(job.done.load(Relaxed), (TARGET_BUFFER + 4) as u64);
    Ok(())
}

#[test]
fn interrupted_restore_cleans_staging_and_permits_same_path_retry() -> Result<()> {
    let root = tempfile::tempdir()?;
    let output = root.path().join("restored");
    for (indexed, cancel) in [(false, true), (false, false), (true, true), (true, false)] {
        let job = Job::default();
        let result = staged(&output, &job, |scan| {
            scan.indexed = indexed;
            scan.visit("a", 4, false, None, |to| {
                to.write_all(b"data")?;
                Ok(())
            })?;
            scan.visit("b", 4, false, None, |to| {
                to.write_all(b"da")?;
                if cancel {
                    job.cancel();
                    to.write_all(b"ta")?;
                } else {
                    return Err(io::Error::other("simulated write failure").into());
                }
                Ok(())
            })?;
            Ok(scan.index.summary(8))
        });
        let cause = format!("{:#}", result.unwrap_err());
        assert!(cause.contains(if cancel {
            "Cancelled"
        } else {
            "simulated write failure"
        }));
        assert_eq!(fs::read_dir(root.path())?.count(), 0);
    }
    staged(&output, &Job::default(), |scan| {
        for name in ["a", "b"] {
            scan.visit(name, 4, false, None, |to| {
                to.write_all(b"data")?;
                Ok(())
            })?;
        }
        Ok(scan.index.summary(8))
    })?;
    for name in ["a", "b"] {
        assert_eq!(fs::read(output.join(name))?, b"data");
    }
    Ok(())
}

#[test]
fn a_refused_date_falls_back_to_the_nearest_one_fat_can_hold() {
    let refuse = |kind: io::ErrorKind| {
        let tries = std::cell::RefCell::new(Vec::new());
        let result = set_date(date(-86_400, 0), |times| {
            tries.borrow_mut().push(times);
            if tries.borrow().len() == 1 {
                Err(kind.into())
            } else {
                Ok(())
            }
        });
        (result.is_ok(), tries.into_inner())
    };
    let times = |seconds| {
        let time = FileTime::from_unix_time(seconds, 0);
        fs::FileTimes::new().set_modified(time.into())
    };
    let show = |tries: &[fs::FileTimes]| format!("{tries:?}");
    let (ok, tries) = refuse(io::ErrorKind::InvalidInput);
    assert!(ok);
    assert_eq!(show(&tries), show(&[times(-86_400), times(315_619_200)]));
    let (ok, tries) = refuse(io::ErrorKind::PermissionDenied);
    assert!(!ok);
    assert_eq!(tries.len(), 1);
}

#[test]
fn a_cancelled_job_says_so_in_every_format() -> Result<()> {
    let root = tempfile::tempdir()?;
    let inputs = ["a.bin", "b.bin"].map(|name| root.path().join(name));
    let mut state = 1u32;
    let noise = std::iter::repeat_with(|| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    });
    let noise: Vec<_> = noise.take(300_000).collect();
    for (input, bytes) in inputs.iter().zip(noise.chunks(150_000)) {
        fs::write(input, bytes)?;
    }
    let mut wrong = Vec::new();
    for format in Format::ALL {
        for protected in [false, true] {
            if matches!(format, Rar | Cab) || protected && !format.supports_password() {
                continue;
            }
            let job = |checks| -> Result<Job> {
                let mut job = Job::default();
                job.checks.store(checks, Relaxed);
                if protected {
                    // Small puts both files into one 7Z block.
                    job.options.preset = Preset::Small;
                    job.set_password("sample password".into())?;
                }
                Ok(job)
            };
            let archive = root.path().join(format!("{protected}.{}", format.ext()));
            crate::create(&archive, &inputs, &job(0)?)?;
            let new = root.path().join(format!("new.{}", format.ext()));
            let out = root.path().join("out");
            for name in ["create", "test", "extract"] {
                let mut checks = 1;
                loop {
                    let job = job(checks)?;
                    let result = match name {
                        "create" => crate::create(&new, &inputs, &job),
                        "test" => test(&archive, &job),
                        _ => extract(&archive, &out, &job),
                    };
                    let Err(e) = result else { break };
                    if e.root_cause().to_string() != "Cancelled" {
                        wrong.push(format!("{format:?} {protected} {name} {checks}: {e:#}"));
                    }
                    checks += checks / if protected { 1 } else { 4 } + 1;
                }
                assert!(checks > 1);
                fs::remove_file(&new).ok();
                fs::remove_dir_all(&out).ok();
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}
