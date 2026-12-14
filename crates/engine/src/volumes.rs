//! Raw split volumes. The part files have no headers and concatenate in
//! filename order. The manifest detects corruption, not a malicious sender
//! who can also replace the checksums.
use crate::{Entry, Index, Job, destination};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs::{self, File, Metadata, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
};

pub const MANIFEST: &str = "SHA256SUMS";
pub const MAX_PARTS: usize = 9_999;
const MAX_LINE: u64 = 512;
const BUFFER: usize = 256 << 10;

// Reject symlinks, special files and Windows junctions before opening anything.
fn checked_metadata(path: &Path, directory: bool) -> Result<Metadata> {
    let meta = path
        .symlink_metadata()
        .with_context(|| format!("Cannot access {}", path.display()))?;
    ensure!(
        if directory {
            meta.is_dir()
        } else {
            meta.is_file()
        },
        "Unexpected file type or link: {}",
        path.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "Reparse points are unsupported"
        );
    }
    Ok(meta)
}

pub(super) fn open_file(path: &Path) -> Result<File> {
    let before = checked_metadata(path, false)?;
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT and FILE_SHARE_READ
        opts.custom_flags(0x0020_0000).share_mode(1);
    }
    let file = opts.open(path)?;
    let current = file.metadata()?;
    ensure!(
        current.is_file() && current.len() == before.len(),
        "File changed while opening"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            before.dev() == current.dev() && before.ino() == current.ino(),
            "File changed while opening"
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            current.file_attributes() & 0x400 == 0,
            "Reparse points are unsupported"
        );
    }
    Ok(file)
}

struct Set {
    name: String,
    total: u64,
    part_size: u64,
    count: usize,
}

impl Set {
    fn new(name: &str, total: u64, part_size: u64, job: &Job) -> Result<Self> {
        job.check()?;
        ensure!(part_size > 0, "Part size must be positive");
        let count = total.div_ceil(part_size).max(1);
        ensure!(
            count <= MAX_PARTS.min(job.options.max_entries) as u64,
            "Too many parts. Choose a larger part size."
        );
        // A single portable basename, with space left for ".9999".
        // Index also rejects separators, device names, control characters
        // and Windows alternate data streams. No row can supply a path.
        ensure!(
            !name.contains('/') && name.len() <= 250,
            "Invalid volume filename"
        );
        Index::default().register(
            &Entry {
                name: name.to_owned(),
                size: total,
                dir: false,
            },
            job,
        )?;
        Ok(Self {
            name: name.to_owned(),
            total,
            part_size,
            count: count as usize,
        })
    }

    fn part(&self, i: usize) -> (String, u64) {
        let width = if self.count > 999 { 4 } else { 3 };
        let name = format!("{}.{:0width$}", self.name, i + 1);
        let remaining = self.total - i as u64 * self.part_size;
        (name, remaining.min(self.part_size))
    }

    fn start(&self, job: &Job, phase: &'static str) {
        job.done.store(0, Relaxed);
        job.total.store(self.total, Relaxed);
        job.phase(phase, self.count);
    }
}

// A fixed per-line limit also bounds an unterminated, malicious manifest.
fn line(input: &mut impl BufRead) -> Result<String> {
    let mut s = String::new();
    input.take(MAX_LINE).read_line(&mut s)?;
    ensure!(s.ends_with('\n'), "Missing or oversized manifest line");
    s.pop();
    if s.ends_with('\r') {
        s.pop();
    }
    Ok(s)
}

fn read_header(folder: &Path, job: &Job) -> Result<(PathBuf, Set, BufReader<File>)> {
    job.check()?;
    // Remove a trailing separator before inspecting the directory itself.
    let folder: PathBuf = folder.components().collect();
    checked_metadata(&folder, true)?;
    let folder = folder.canonicalize()?;
    let file = open_file(&folder.join(MANIFEST))?;
    ensure!(
        file.metadata()?.len() <= MAX_LINE * (MAX_PARTS as u64 + 2),
        "Manifest too large"
    );
    let mut reader = BufReader::new(file);
    let header = line(&mut reader)?;
    let fields = header
        .strip_prefix("# QFV1 ")
        .context("Invalid QuarkFold manifest")?;
    let mut fields = fields.splitn(3, ' ');
    let total = fields.next().context("Missing original length")?.parse()?;
    let size = fields.next().context("Missing part size")?.parse()?;
    let name = fields.next().context("Missing original name")?;
    let set = Set::new(name, total, size, job)?;
    Ok((folder, set, reader))
}

/// A validated basename for the save dialog. Only join verifies the contents.
pub fn original_name(folder: &Path) -> Result<String> {
    Ok(read_header(folder, &Job::default())?.1.name)
}

fn hex(digest: Sha256) -> String {
    let mut s = String::with_capacity(64);
    for byte in digest.finalize() {
        write!(&mut s, "{byte:02x}").unwrap();
    }
    s
}

fn copy_part(
    input: &mut File,
    output: &mut File,
    mut remaining: u64,
    buffer: &mut [u8],
    whole: &mut Sha256,
    job: &Job,
) -> Result<String> {
    let mut hash = Sha256::new();
    while remaining != 0 {
        job.check()?;
        let n = remaining.min(buffer.len() as u64) as usize;
        let block = &mut buffer[..n];
        input.read_exact(block)?;
        output.write_all(block)?;
        hash.update(&*block);
        whole.update(&*block);
        remaining -= n as u64;
        job.done.fetch_add(n as u64, Relaxed);
    }
    Ok(hex(hash))
}

/// Split one regular file into a new directory of raw parts and SHA256SUMS.
/// The archive's bytes are opaque, so encrypted archives need no password.
pub fn split(
    archive: &Path,
    destination_folder: &Path,
    part_size: u64,
    job: &Job,
) -> Result<usize> {
    job.check()?;
    let out = destination(destination_folder)?;
    let mut source = open_file(archive)?;
    let meta = source.metadata()?;
    let name = archive
        .file_name()
        .and_then(|n| n.to_str())
        .context("Expected a UTF-8 filename")?;
    let set = Set::new(name, meta.len(), part_size, job)?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder
        .prefix(".qfold-split-")
        .tempdir_in(out.parent().unwrap())?;
    let mut manifest = File::create_new(stage.path().join(MANIFEST))?;
    writeln!(
        manifest,
        "# QFV1 {} {} {}",
        set.total, set.part_size, set.name
    )?;
    set.start(job, "Splitting archive");
    let mut buffer = vec![0; BUFFER];
    let mut whole = Sha256::new();
    for i in 0..set.count {
        job.check()?;
        let (name, len) = set.part(i);
        job.item(i, &name);
        let mut file = File::create_new(stage.path().join(&name))?;
        let digest = copy_part(&mut source, &mut file, len, &mut buffer, &mut whole, job)?;
        file.flush()?;
        writeln!(manifest, "{digest}  {name}")?;
    }
    let after = checked_metadata(archive, false)?;
    ensure!(
        source.read(&mut [0])? == 0
            && after.len() == meta.len()
            && after.modified()? == meta.modified()?,
        "Source changed during splitting"
    );
    writeln!(manifest, "# SHA256 {}", hex(whole))?;
    manifest.flush()?;
    drop(manifest);
    job.check()?;
    destination(&out)?;
    fs::rename(stage.path(), out)?;
    let _ = stage.keep();
    Ok(set.count)
}

/// Reassemble the parts in manifest order into a new file. No file is
/// published until all sizes, part hashes and the whole-file hash match.
pub fn join(folder: &Path, output: &Path, job: &Job) -> Result<usize> {
    job.check()?;
    let output = destination(output)?;
    let (folder, set, mut reader) = read_header(folder, job)?;
    set.start(job, "Verifying and joining");
    let mut stage = tempfile::NamedTempFile::new_in(output.parent().unwrap())?;
    let mut buffer = vec![0; BUFFER];
    let mut whole = Sha256::new();
    for i in 0..set.count {
        job.check()?;
        let (name, len) = set.part(i);
        job.item(i, &name);
        let record = line(&mut reader)?;
        let (expected, listed) = record.split_once("  ").context("Invalid checksum line")?;
        ensure!(
            listed == name && expected.len() == 64,
            "Expected manifest record for {name}"
        );
        let mut file = open_file(&folder.join(&name))?;
        ensure!(file.metadata()?.len() == len, "Wrong size for {name}");
        let digest = copy_part(
            &mut file,
            stage.as_file_mut(),
            len,
            &mut buffer,
            &mut whole,
            job,
        )?;
        ensure!(
            file.read(&mut [0])? == 0 && digest == expected,
            "SHA-256 mismatch for {name}"
        );
    }
    ensure!(
        line(&mut reader)? == format!("# SHA256 {}", hex(whole)) && reader.fill_buf()?.is_empty(),
        "Invalid manifest ending or archive SHA-256 mismatch"
    );
    stage.flush()?;
    job.check()?;
    stage.persist_noclobber(output)?;
    Ok(set.count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_parts_are_contiguous_and_reassemble_exactly() -> Result<()> {
        let mut job = Job::default();
        job.track_items();
        for (len, part_size, count) in [
            (0, 8, 1),
            (8, 8, 1),
            (24, 8, 3),
            (2 * BUFFER + 7, BUFFER + 1, 3),
        ] {
            let dir = tempfile::tempdir()?;
            let input = dir.path().join("ملفات 1.qfold");
            let parts = dir.path().join("volumes");
            let output = dir.path().join("new.qfold");
            let bytes: Vec<_> = (0..len).map(|i| (i % 251) as u8).collect();
            fs::write(&input, &bytes)?;
            assert_eq!(split(&input, &parts, part_size as u64, &job)?, count);
            assert_eq!(original_name(&parts)?, "ملفات 1.qfold");
            let mut concat = Vec::new();
            for i in 1..=count {
                let data = fs::read(parts.join(format!("ملفات 1.qfold.{i:03}")))?;
                assert!(data.len() <= part_size);
                concat.extend(data);
            }
            assert_eq!(concat, bytes);
            assert_eq!(join(&parts, &output, &job)?, count);
            assert_eq!(fs::read(&output)?, bytes);
            assert_eq!(job.total.load(Relaxed), len as u64);
            assert_eq!(job.done.load(Relaxed), len as u64);
            assert_eq!(job.progress().unwrap().items, count);
            assert!(join(&parts, &input, &job).is_err());
            assert!(split(&input, &parts, 1, &job).is_err());
            assert_eq!(fs::read(input)?, bytes);
        }
        Ok(())
    }

    #[test]
    fn missing_changed_or_truncated_parts_publish_nothing() -> Result<()> {
        let job = Job::default();
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("test.zip");
        let parts = dir.path().join("parts");
        let output = dir.path().join("output");
        fs::write(&input, b"abcdef")?;
        split(&input, &parts, 3, &job)?;
        let manifest = parts.join(MANIFEST);
        let text = fs::read_to_string(&manifest)?;
        assert!(text.contains(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  test.zip.001"
        ));
        let second = parts.join("test.zip.002");
        fs::remove_file(&second)?;
        assert!(join(&parts, &output, &job).is_err());
        for tampered in ["xyz", "de", "defg"] {
            fs::write(&second, tampered)?;
            assert!(join(&parts, &output, &job).is_err());
            assert!(!output.exists());
        }
        fs::write(&second, "def")?;
        for broken in [
            text.replace("test.zip.002", "../outside"),
            text.replace("test.zip.002", "test.zip.001"),
            text.replace("# SHA256 ", "# SHA256 0"),
            text.split("# SHA256").next().unwrap().to_owned(),
            format!("{text}extra\n"),
        ] {
            fs::write(&manifest, broken)?;
            assert!(join(&parts, &output, &job).is_err());
            assert!(!output.exists());
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        Ok(())
    }

    #[test]
    fn rejects_unsafe_manifest_names_and_excessive_sizes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let manifest = dir.path().join(MANIFEST);
        for bad in [
            "../x",
            r"..\x",
            "C:x",
            "name:stream",
            "/abs",
            "x/y",
            "NUL.zip",
            ".",
            "..",
            "",
        ] {
            fs::write(&manifest, format!("# QFV1 2 1 {bad}\n"))?;
            assert!(original_name(dir.path()).is_err(), "{bad}");
        }
        for bad in [
            "# QFV1 1 0 x\n",
            "# QFV1 10000 1 x\n",
            "# QFV1 18446744073709551615 18446744073709551615 x\n",
            "# QFV1 100 50 missing-newline",
        ] {
            fs::write(&manifest, bad)?;
            assert!(original_name(dir.path()).is_err());
        }
        fs::write(&manifest, vec![b' '; 8192])?;
        assert!(original_name(dir.path()).is_err());
        let set = Set::new("x", 1000, 1, &Job::default())?;
        assert_eq!(set.part(0).0, "x.0001");
        assert_eq!(set.part(999).0, "x.1000");
        Ok(())
    }

    #[test]
    fn limits_and_cancellation_prevent_publication() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("in.zip");
        let parts = dir.path().join("out");
        let output = dir.path().join("new.zip");
        fs::write(&input, b"1234")?;
        let mut job = Job::default();
        assert!(split(&input, &parts, 0, &job).is_err());
        job.options.max_entries = 1;
        assert!(split(&input, &parts, 2, &job).is_err());
        job.options.max_bytes = 3;
        assert!(split(&input, &parts, 4, &job).is_err());
        job.cancel();
        assert!(split(&input, &parts, 4, &job).is_err());
        assert!(!parts.exists());
        split(&input, &parts, 2, &Job::default())?;
        let mut cancelled = Job::default();
        cancelled.cancel();
        assert!(join(&parts, &output, &cancelled).is_err());
        cancelled = Job::default();
        cancelled.options.max_bytes = 3;
        assert!(join(&parts, &output, &cancelled).is_err());
        assert!(!output.exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symbolic_links_even_when_checksums_match() -> Result<()> {
        use std::os::unix::fs::symlink;
        let job = Job::default();
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("test.zip");
        let parts = dir.path().join("parts");
        let output = dir.path().join("output");
        fs::write(&input, b"abc")?;
        split(&input, &parts, 3, &job)?;
        let alias = dir.path().join("alias");
        symlink(&parts, &alias)?;
        assert!(join(&alias, &output, &job).is_err());
        for basename in ["test.zip.001", MANIFEST] {
            let path = parts.join(basename);
            let outside = dir.path().join(basename);
            fs::rename(&path, &outside)?;
            symlink(&outside, &path)?;
            assert!(join(&parts, &output, &job).is_err());
            assert!(!output.exists());
            fs::remove_file(&path)?;
            fs::rename(&outside, &path)?;
        }
        Ok(())
    }
}
