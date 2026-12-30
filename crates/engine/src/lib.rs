//! Archive operations shared by the desktop and command-line clients.
#![forbid(unsafe_code)]
use anyhow::{Context, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};
use unicode_normalization::UnicodeNormalization;

mod protection;
pub use protection::{PasswordRejected, PasswordRequired};
mod links;
pub use links::LinkPolicy;
pub mod checksum;
pub mod names;
pub mod naming;
pub use names::NameEncoding;
mod pack;
mod progress;
mod stage;
pub use progress::Progress;
pub mod chunk;
mod indexed;
#[cfg(test)]
#[path = "../../../fuzz/parsers.rs"]
mod parser_fuzz;
mod qf;
pub mod search;
mod unlock;
pub use indexed::{is_indexed, is_v6};
#[cfg(feature = "v7-lab")]
pub use qf::v7_lab;
pub use unlock::{Unlocks, unlocks};
#[cfg(feature = "v7-lab")]
pub mod v7_bundle;
pub use read::{extract_member, extract_selected, extract_v6_file_to, read_member};
mod read;
pub mod recovery;
mod repack;
pub mod volumes;
pub use pack::{
    Changes, Edits, FileStamp, Preview, Recommendation, changes, create, discard_backup, edit,
    edit_in_place, preview, preview_presets, recommend, undo_edit,
};
pub use read::{
    NoIndex, Receiver, extract, extract_here, list, list_with_index, test, visit_files,
};
pub use repack::{Repacked, repack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    Zstd,
    Seven,
    Gzip,
    Lz4,
    Brotli,
    Bzip2,
    Xz,
    Lzma,
    Lzip,
    Snappy,
    Tar,
    Qf,
    Rar,
    Cab,
}
use Format::*;

impl Format {
    pub const ALL: [Self; 15] = [
        Zip, Zstd, Seven, Gzip, Lz4, Brotli, Bzip2, Xz, Lzma, Lzip, Snappy, Tar, Qf, Rar, Cab,
    ];
    pub const BENCH: [Self; 7] = [Zip, Zstd, Lz4, Gzip, Brotli, Snappy, Qf];
    pub const BENCH_EXTRA: [Self; 3] = [Seven, Xz, Bzip2];
    pub fn ext(self) -> &'static str {
        match self {
            Zip => "zip",
            Zstd => "tar.zst",
            Seven => "7z",
            Gzip => "tar.gz",
            Lz4 => "tar.lz4",
            Brotli => "tar.br",
            Bzip2 => "tar.bz2",
            Xz => "tar.xz",
            Lzma => "tar.lzma",
            Lzip => "tar.lz",
            Snappy => "tar.sz",
            Tar => "tar",
            Qf => "qfold",
            Rar => "rar",
            Cab => "cab",
        }
    }
    pub fn method(self) -> &'static str {
        match self {
            Zip => "Deflate",
            Zstd => "Zstandard",
            Seven => "LZMA2",
            Gzip => "Gzip",
            Lz4 => "LZ4",
            Brotli => "Brotli",
            Bzip2 => "Bzip2",
            Xz => "XZ",
            Lzma => "LZMA",
            Lzip => "Lzip",
            Snappy => "Snappy",
            Tar => "Store",
            Qf => "QuarkFold v6 · Indexed",
            Rar => "RAR (read only)",
            Cab => "Microsoft Cabinet (read only)",
        }
    }
    pub fn supports_password(self) -> bool {
        matches!(self, Zip | Seven | Qf)
    }
    /// Whether a password can open archives that others made.
    pub fn reads_password(self) -> bool {
        self.supports_password() || self == Rar
    }
    /// Default for explicit creation. Benchmarks use a common preset for all formats.
    pub fn default_preset(self) -> Preset {
        match self {
            Seven => Preset::Small,
            _ => Preset::Balanced,
        }
    }

    pub fn tunable(self) -> bool {
        self.compression_level(Preset::Balanced).is_some()
    }

    /// The supported manual range for a single encoder. QFold adapts per block.
    pub fn custom_levels(self) -> Option<std::ops::RangeInclusive<u32>> {
        Some(match self {
            Zip | Gzip | Bzip2 => 1..=9,
            Seven | Xz | Lzma | Lzip => 0..=9,
            Zstd => 1..=22,
            Brotli => 0..=11,
            Qf | Lz4 | Snappy | Tar | Cab | Rar => return None,
        })
    }

    /// Base encoder setting. Indexed QFold adapts individual blocks.
    pub fn compression_level(self, preset: Preset) -> Option<u32> {
        Some(match self {
            Qf | Zstd => preset.level(1, 3, 12),
            Zip | Gzip | Bzip2 => preset.level(1, 6, 9),
            Seven => preset.level(1, 6, 6),
            Brotli => preset.level(2, 5, 10),
            Xz | Lzma | Lzip => preset.level(1, 5, 7),
            Lz4 | Snappy | Tar | Cab | Rar => return None,
        })
    }

    /// Short setting description shared by the CLI and the creation dialog.
    pub fn setting(self, preset: Preset) -> String {
        let level = self.compression_level(preset).unwrap_or_default();
        match self {
            Qf if preset == Preset::Small => "Compares LZMA, PPMd and specialized encodings by block.".into(),
            Qf => format!("Zstandard base {level}. Adapts by block."),
            Zip if preset == Preset::Balanced => "Deflate 6. Large files can use level 1 or 4 for similar sample sizes. Stores files if samples do not shrink.".into(),
            Zip => format!(
                "Deflate level {level}. Stores files unchanged if the sample does not shrink."
            ),
            Seven if preset == Preset::Small => format!(
                "Solid LZMA2 level {level}. Files share up to 32 MiB per group. Single-file extraction can take longer."
            ),
            Seven => format!("LZMA2 level {level}. Compresses each file independently."),
            Zstd => format!("Zstandard level {level}. Large inputs can use multiple threads."),
            Gzip => format!("Deflate level {level}. Compresses the TAR as one stream."),
            Bzip2 => format!(
                "Bzip2 uses {} kB blocks. Larger blocks use more memory.",
                level * 100
            ),
            Brotli => format!("Brotli quality {level}. Higher settings take more time."),
            Xz | Lzma | Lzip => format!(
                "{} preset {level}. Higher presets can use more memory.",
                self.method()
            ),
            Lz4 => "Fixed LZ4 framing with a content checksum.".into(),
            Snappy => "Fixed Snappy framing for fast streaming.".into(),
            Tar => "Stores the original bytes without compression.".into(),
            Rar | Cab => "Read only.".into(),
        }
    }
    pub fn writable(self) -> bool {
        !matches!(self, Rar | Cab)
    }
    pub const PACKAGES: &[(&str, Self)] = &[
        ("jar", Zip),
        ("war", Zip),
        ("ear", Zip),
        ("apk", Zip),
        ("aab", Zip),
        ("epub", Zip),
        ("whl", Zip),
        ("nupkg", Zip),
        ("vsix", Zip),
        ("xpi", Zip),
        ("kmz", Zip),
        ("cbz", Zip),
        ("cbr", Rar),
        ("cb7", Seven),
        ("cbt", Tar),
    ];
    fn package(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        Self::PACKAGES
            .iter()
            .find_map(|&(suffix, format)| ext.eq_ignore_ascii_case(suffix).then_some(format))
    }
    pub fn for_creation(path: &Path) -> Result<Self> {
        ensure!(
            Self::package(path).is_none(),
            "Package and comic book extensions are read-only"
        );
        ensure!(
            !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("q6lab")),
            "Earlier .q6lab archives are read-only. Create a .qfold archive instead."
        );
        let format = Self::detect(path)?;
        ensure!(format.writable(), ".{} is read-only", format.ext());
        Ok(format)
    }
    pub fn detect(path: &Path) -> Result<Self> {
        if let Some(format) = Self::package(path) {
            return Ok(format);
        }
        let name = path.to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".q6lab") {
            return Ok(Qf);
        }
        // Early local builds used .qf. Other applications use it too, so
        // require the full signature before treating it as a QuarkFold file.
        if name.ends_with(".qf") && qf::has_signature(path) {
            return Ok(Qf);
        }
        for (suffix, f) in [
            (".tgz", Gzip),
            (".tbz2", Bzip2),
            (".txz", Xz),
            (".tzst", Zstd),
            (".tar.zstd", Zstd),
            (".tbz", Bzip2),
            (".tlz4", Lz4),
            (".tlz", Lzma),
        ] {
            if name.ends_with(suffix) {
                return Ok(f);
            }
        }
        Self::ALL
            .into_iter()
            .find(|f| name.ends_with(&format!(".{}", f.ext())))
            .context("Unsupported file extension. See quarkfold formats.")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    Fast,
    #[default]
    Balanced,
    Small,
}
impl Preset {
    fn level(self, fast: u32, normal: u32, small: u32) -> u32 {
        match self {
            Self::Fast => fast,
            Self::Balanced => normal,
            Self::Small => small,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QfoldMode {
    /// Prefer v6 unless legacy deduplication was requested.
    #[default]
    Auto,
    /// Require indexed v6 without legacy deduplication.
    V6,
    /// Preserve the explicit indexed v5 writer for older readers.
    Indexed,
    /// Use the v2–v4 TAR stream writer.
    Legacy,
}

#[derive(Clone, Copy)]
pub struct Options {
    /// Override a preset only for this output format. None keeps automatic tuning.
    pub custom_level: Option<(Format, u32)>,
    pub links: LinkPolicy,
    /// How to read names that an archive stores without their alphabet.
    pub names: NameEncoding,
    /// Also save repair data beside a new archive. Only [`create`] uses this.
    pub repair: Option<recovery::Amount>,
    /// Also read the content when looking for changed files. Otherwise the same
    /// size and date are enough.
    pub compare_contents: bool,
    /// Include 7Z, XZ and Bzip2 in comparisons. These can take much longer.
    pub extended_benchmark: bool,
    pub qfold_mode: QfoldMode,
    /// Scan all eligible indexed inputs for shared sections even when sampling sees little reuse.
    pub thorough: bool,
    /// Allow this much percentage growth per Small v6 frame for faster extraction.
    /// Zero preserves the standard size-first choice.
    pub restore_overhead: u8,
    /// Soft working-memory target in MiB for QFold worker pools. Zero means automatic.
    pub memory_mib: usize,
    pub deduplicate: bool,
    pub deep_deduplicate: bool,
    pub preset: Preset,
    pub threads: usize,
    pub max_bytes: u64,
    pub max_entries: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            custom_level: None,
            links: LinkPolicy::Reject,
            names: NameEncoding::Auto,
            repair: None,
            compare_contents: false,
            extended_benchmark: false,
            qfold_mode: QfoldMode::Auto,
            thorough: false,
            restore_overhead: 0,
            memory_mib: 0,
            deduplicate: false,
            deep_deduplicate: false,
            preset: Preset::Balanced,
            threads: Self::max_threads().min(8),
            max_bytes: 256 << 30,
            max_entries: 1_000_000,
        }
    }
}

impl Options {
    fn level_for(self, format: Format) -> Result<u32> {
        if let Some((target, level)) = self.custom_level {
            ensure!(
                target == format && format.custom_levels().is_some_and(|r| r.contains(&level)),
                "Invalid compression level {level} for .{}",
                format.ext()
            );
            return Ok(level);
        }
        Ok(format.compression_level(self.preset).unwrap_or_default())
    }

    /// Maximum requested worker count, respecting process limits and
    /// the engine's supported range. Codecs can use fewer workers.
    pub fn max_threads() -> usize {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(64))
    }

    // Capacity planning only. Codec workspaces and directory metadata vary by input.
    pub(crate) fn qfold_workers(self, decoding: bool) -> usize {
        if self.memory_mib == 0 {
            return self.threads;
        }
        let per_worker = if decoding {
            8
        } else {
            match self.preset {
                Preset::Fast => 12,
                Preset::Balanced => 24,
                Preset::Small => 56,
            }
        };
        let available = self.memory_mib.saturating_sub(16);
        self.threads.min((available / per_worker).max(1))
    }
}

#[test]
fn qfold_budget_only_reduces_workers() {
    let mut o = Options {
        threads: 8,
        memory_mib: 64,
        ..Options::default()
    };
    assert_eq!(o.qfold_workers(false), 2);
    assert_eq!(o.qfold_workers(true), 6);
    o.preset = Preset::Small;
    assert_eq!(o.qfold_workers(false), 1);
    o.memory_mib = 0;
    assert_eq!(o.qfold_workers(false), 8);
}

#[cfg(test)]
type Staged = Box<dyn Fn() + Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe>;

#[derive(Default)]
pub struct Job {
    skipped: std::sync::Mutex<Vec<PathBuf>>,
    names: std::sync::Mutex<Option<names::NamesRead>>,
    repair: std::sync::Mutex<Option<recovery::RepairData>>,
    #[cfg(test)]
    cancel_after_staging: bool,
    /// Runs when the archive is complete but not yet checked.
    #[cfg(test)]
    staged: Option<Staged>,
    /// Cancel at this many checks from now.
    #[cfg(test)]
    checks: std::sync::atomic::AtomicUsize,
    password: Option<age::secrecy::SecretString>,
    progress: Option<std::sync::Mutex<Progress>>,
    pub options: Options,
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancelled: AtomicBool,
    pub(crate) checkpoint: Option<std::sync::Arc<qf::Cache>>,
    unpacked: AtomicBool,
    paused: AtomicBool,
    gate: std::sync::Mutex<()>,
    wake: std::sync::Condvar,
}
impl Job {
    /// Whether the last edit unpacked its archive to a temporary folder.
    pub fn unpacked(&self) -> bool {
        self.unpacked.load(Relaxed)
    }

    /// Wait when the disk is full, instead of failing. Not ready: the job still
    /// fails at once.
    pub fn wait_for_space(&mut self) {}

    /// The full drive or folder that the job waits for.
    pub fn disk_full(&self) -> Option<PathBuf> {
        None
    }

    /// Try again now, without waiting for the next attempt.
    pub fn retry_space(&self) {}

    /// Park workers at their next I/O or progress checkpoint. A codec already
    /// running can finish its current block before it reaches a checkpoint.
    pub fn pause(&self) {
        let _lock = self.gate.lock().unwrap();
        if !self.cancelled.load(Relaxed) {
            self.paused
                .store(true, std::sync::atomic::Ordering::Release);
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn resume(&self) {
        let _lock = self.gate.lock().unwrap();
        self.paused
            .store(false, std::sync::atomic::Ordering::Release);
        self.wake.notify_all();
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
        self.resume();
    }

    fn check(&self) -> io::Result<()> {
        // Unpaused work never takes the mutex. Always recheck the flag under
        // the lock so a racing Resume or Cancel cannot lose a wake-up.
        if self.is_paused() {
            let _guard = self
                .wake
                .wait_while(self.gate.lock().unwrap(), |_| self.is_paused())
                .unwrap();
        }
        #[cfg(test)]
        if self.checks.load(Relaxed) > 0 && self.checks.fetch_sub(1, Relaxed) == 1 {
            self.cancelled.store(true, Relaxed);
        }
        if self.cancelled.load(Relaxed) {
            return Err(io::Error::other("Cancelled"));
        }
        Ok(())
    }
}
/// For functions that have their place but do nothing yet.
fn not_ready() -> anyhow::Error {
    anyhow::anyhow!("This function is not ready in this version.")
}

struct Tracked<'a, R>(R, &'a Job);
impl<R: Read> Read for Tracked<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check()?;
        let n = self.0.read(buf)?;
        self.1.done.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub dir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub count: usize,
    pub bytes: u64,
    pub packed: u64,
}

/// The form in which names are compared. Windows folds letter by letter, while
/// the lower case of a whole string depends on the place of a Greek sigma.
pub fn fold(name: &str) -> String {
    // ASCII is already NFC. Avoid the slower path for common names.
    if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        name.nfc().flat_map(char::to_lowercase).collect()
    }
}

/// The folders of an archive, to find a file that is used as one. Neighbors
/// usually share their folder, so most entries cost one comparison of it.
#[derive(Default)]
struct Folders {
    last: String,
    /// Folders with an entry of their own (true) and direct parents without
    /// one so far. Other parents are not stored, so that long paths cannot
    /// take many times their own size.
    known: HashMap<String, bool>,
}
impl Folders {
    fn add(&mut self, key: &str, dir: bool) {
        if dir {
            self.known.insert(key.to_owned(), true);
        }
        if let Some((parent, _)) = key.rsplit_once('/')
            && parent != self.last
        {
            parent.clone_into(&mut self.last);
            if !self.known.contains_key(parent) {
                self.known.insert(parent.to_owned(), false);
            }
        }
    }
}

#[derive(Default)]
struct Index {
    names: HashSet<String>,
    bytes: u64,
    /// Only a test needs it. An extraction fails when it creates the entry,
    /// unless names differ in case and the drive keeps them apart.
    folders: Option<Folders>,
}
impl Index {
    /// The index of a test, which also finds files that are used as folders.
    fn checked() -> Self {
        Self {
            folders: Some(Folders::default()),
            ..Self::default()
        }
    }
    /// Call this after the last entry.
    fn check_folders(&self, job: &Job) -> Result<()> {
        let Some(Folders { known, .. }) = &self.folders else {
            return Ok(());
        };
        for (name, &listed) in known {
            job.check()?;
            // Known parents are checked in their own turn.
            let parents = name.rmatch_indices('/').map(|(n, _)| &name[..n]);
            let unknown = parents.take_while(|parent| !known.contains_key(*parent));
            let own = (!listed).then_some(name.as_str());
            for folder in own.into_iter().chain(unknown) {
                if self.names.contains(folder) {
                    let inside = |name: &&String| {
                        name.strip_prefix(folder)
                            .is_some_and(|rest| rest.starts_with('/'))
                    };
                    let name = self.names.iter().filter(inside).min();
                    anyhow::bail!("File used as a directory in {}", name.unwrap());
                }
            }
        }
        Ok(())
    }
    fn register(&mut self, entry: &Entry, job: &Job) -> Result<()> {
        job.check()?;
        let name = &entry.name;
        ensure!(
            !name.is_empty() && name.len() <= 4096 && name.split('/').count() <= 256,
            "Invalid path length or depth"
        );
        for part in name.split('/') {
            ensure!(
                !is_device(part)
                    && !part.is_empty()
                    && !part.ends_with([' ', '.'])
                    && !part
                        .chars()
                        .any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c)),
                "Unsafe or nonportable path: {name:?}"
            );
        }
        let key = fold(name);
        if let Some(folders) = &mut self.folders {
            folders.add(&key, entry.dir);
        }
        ensure!(self.names.insert(key), "Duplicate path: {name}");
        self.bytes = self
            .bytes
            .checked_add(entry.size)
            .context("Archive size overflow")?;
        ensure!(
            (!entry.dir || entry.size == 0)
                && self.bytes <= job.options.max_bytes
                && self.names.len() <= job.options.max_entries,
            "Archive exceeds limits or has invalid directory size"
        );
        Ok(())
    }
    fn summary(&self, packed: u64) -> Summary {
        Summary {
            count: self.names.len(),
            bytes: self.bytes,
            packed,
        }
    }
}

/// Whether Windows takes this file name for a device, such as `nul.txt`.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap();
    let stem = stem.trim_end().to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || ["COM", "LPT"].iter().any(|s| {
        stem.strip_prefix(s)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    })
}

fn destination(path: &Path) -> Result<PathBuf> {
    ensure!(
        fs::symlink_metadata(path).is_err(),
        "Destination already exists: {}",
        path.display()
    );
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(parent
        .canonicalize()
        .context("Destination folder must exist")?
        .join(path.file_name().context("Missing destination name")?))
}

#[derive(Clone, Debug)]
pub struct Measurement {
    pub format: Format,
    pub summary: Summary,
    pub packing: Duration,
    pub testing: Duration,
}
impl Measurement {
    fn throughput(&self, elapsed: Duration) -> Option<f64> {
        (!elapsed.is_zero())
            .then_some(self.summary.bytes as f64 / 1_048_576. / elapsed.as_secs_f64())
    }

    /// Original MiB processed per second of archive creation.
    pub fn create_mib_per_sec(&self) -> Option<f64> {
        self.throughput(self.packing)
    }

    /// Original MiB verified per second of archive testing.
    pub fn test_mib_per_sec(&self) -> Option<f64> {
        self.throughput(self.testing)
    }

    /// Net space saved per second of creation, including archive overhead.
    /// Expansion is negative. An unmeasurable duration has no rate.
    pub fn saved_mib_per_sec(&self) -> Option<f64> {
        if self.packing.is_zero() {
            return None;
        }
        let saved = i128::from(self.summary.bytes) - i128::from(self.summary.packed);
        Some(saved as f64 / 1_048_576. / self.packing.as_secs_f64())
    }
}

#[test]
fn savings_rate_includes_overhead_and_expansion() {
    let mut row = Measurement {
        format: Format::Qf,
        summary: Summary {
            count: 1,
            bytes: 4 << 20,
            packed: 1 << 20,
        },
        packing: Duration::from_millis(500),
        testing: Duration::from_secs(10),
    };
    assert_eq!(row.create_mib_per_sec(), Some(8.));
    assert_eq!(row.test_mib_per_sec(), Some(0.4));
    assert_eq!(row.saved_mib_per_sec(), Some(6.));
    row.summary.packed = 5 << 20;
    assert_eq!(row.saved_mib_per_sec(), Some(-2.));
    row.packing = Duration::ZERO;
    assert_eq!(row.saved_mib_per_sec(), None);
    assert_eq!(row.create_mib_per_sec(), None);
    row.testing = Duration::ZERO;
    assert_eq!(row.test_mib_per_sec(), None);
}

pub fn benchmark(paths: &[PathBuf], job: &Job, mut report: impl FnMut(Measurement)) -> Result<()> {
    run_trials(paths, job, false, &mut report).map(|_| ())
}

/// Keeps the smallest tested archive and a ZIP for sharing until dismissed.
pub struct VerifiedArchives {
    dir: tempfile::TempDir,
    smallest: Format,
    summary: Summary,
    zip: Summary,
}

impl VerifiedArchives {
    pub fn smallest(&self) -> Format {
        self.smallest
    }

    pub fn zip_extra_bytes(&self) -> u64 {
        self.zip.packed - self.summary.packed
    }

    /// Copy the snapshot matching the selected extension without re-reading the inputs.
    pub fn save(&self, output: &Path, job: &Job) -> Result<Summary> {
        ensure!(
            !job.has_password(),
            "Create a new archive to add password protection"
        );
        let format = Format::for_creation(output)?;
        let summary = match format {
            Zip => self.zip,
            f if f == self.smallest => self.summary,
            _ => anyhow::bail!("No saved archive with this extension"),
        };
        let path = self.dir.path().join(format!("sample.{}", format.ext()));
        let output = destination(output)?;
        job.check()?;
        job.total.store(summary.packed, Relaxed);
        job.done.store(0, Relaxed);
        let mut stage = tempfile::NamedTempFile::new_in(output.parent().unwrap())?;
        let mut source = Tracked(File::open(path)?, job);
        let copied = io::copy(&mut source, &mut stage)?;
        ensure!(copied == summary.packed, "Incomplete archive copy");
        job.check()?;
        stage.persist_noclobber(output)?;
        Ok(summary)
    }
}

pub fn compare_and_keep(
    paths: &[PathBuf],
    job: &Job,
) -> Result<(Vec<Measurement>, VerifiedArchives)> {
    let mut results = vec![];
    let winner =
        run_trials(paths, job, true, &mut |m| results.push(m))?.context("No benchmark result")?;
    Ok((results, winner))
}

fn run_trials(
    paths: &[PathBuf],
    job: &Job,
    retain: bool,
    report: &mut impl FnMut(Measurement),
) -> Result<Option<VerifiedArchives>> {
    ensure!(
        !job.has_password(),
        "Password protection is unavailable during comparison"
    );
    let dir = tempfile::tempdir()?;
    let mut best: Option<(PathBuf, Format, Summary)> = None;
    let mut formats = Vec::with_capacity(Format::BENCH.len() + Format::BENCH_EXTRA.len());
    formats.extend(Format::BENCH);
    if job.options.extended_benchmark {
        formats.extend(Format::BENCH_EXTRA);
    }
    // Try ZIP last to keep temporary storage bounded to two archives.
    if retain {
        formats.sort_by_key(|&f| f == Zip);
    }
    let mut expected = None;
    for format in formats {
        job.check()?;
        let output = dir.path().join(format!("sample.{}", format.ext()));
        let start = Instant::now();
        let summary = pack::create_mode(
            &output,
            paths,
            job,
            format,
            if format == Qf {
                job.options.qfold_mode
            } else {
                QfoldMode::Auto
            },
        )?;
        let packing = start.elapsed();
        // Catch additions, removals and size changes between trials without
        // rescanning the selection or including this check in the timings.
        let input = (summary.count, summary.bytes);
        ensure!(
            *expected.get_or_insert(input) == input,
            "The number of entries or input size changed during comparison"
        );
        let start = Instant::now();
        ensure!(
            test(&output, job)? == summary,
            "Benchmark verification failed"
        );
        report(Measurement {
            format,
            summary,
            packing,
            testing: start.elapsed(),
        });
        if retain && format == Zip {
            let (old, smallest, best_summary) = best.context("No previous trial")?;
            let (smallest, best_summary) = if summary.packed <= best_summary.packed {
                fs::remove_file(old)?;
                (Zip, summary)
            } else {
                (smallest, best_summary)
            };
            return Ok(Some(VerifiedArchives {
                dir,
                smallest,
                summary: best_summary,
                zip: summary,
            }));
        }
        if retain
            && best
                .as_ref()
                .is_none_or(|(_, _, prior)| summary.packed < prior.packed)
        {
            if let Some((old, _, _)) = best.replace((output, format, summary)) {
                fs::remove_file(old)?;
            }
        } else {
            fs::remove_file(output)?;
        }
    }
    Ok(None)
}
