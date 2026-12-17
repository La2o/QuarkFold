//! Standalone v7 directory experiment. Each member starts a new frame sequence.
//! Neither the native Compact decoder nor its trust list participates.
use super::{Codec, Decoder, LIMIT, MAX, ans, filters::Profile};
use anyhow::{Context, Result, ensure};
use quarkfold_engine::{Entry, Job, v7_bundle as bridge};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufRead, IsTerminal, Read, Seek, SeekFrom, Write},
    path::Path,
};
use tempfile::NamedTempFile;
use walkdir::WalkDir;

const MAGIC: &[u8; 8] = b"Q7BND\r\n\x01";
const INDEX_MAX: usize = 64 << 20;
const ANS: u8 = 16;

struct Member {
    entry: Entry,
    offset: u64,
    packed: u64,
    digest: [u8; 32],
}

#[derive(Default)]
struct Paths {
    names: bridge::Names,
    dirs: HashSet<String>,
}
impl Paths {
    fn register(&mut self, entry: &Entry, job: &Job) -> Result<()> {
        self.names.register(entry, job)?;
        if let Some((parent, _)) = entry.name.rsplit_once('/') {
            ensure!(self.dirs.contains(parent), "Missing parent directory");
        }
        if entry.dir {
            self.dirs.insert(entry.name.clone());
        }
        Ok(())
    }
}

fn ordinary(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_dir() || meta.is_file()
}

fn encode_frame(
    codec: &mut Codec,
    block: &[u8],
    profile: Option<Profile>,
    offset: u64,
) -> Result<super::Record> {
    let mut frame = codec.encode(block, profile, offset)?;
    if let Some(alternative) = ans::encode_with_limit(block, frame.payload.len().saturating_sub(1))
    {
        frame.kind = ANS;
        frame.payload = alternative;
    }
    Ok(frame)
}

fn write_contents(sources: &[&Path], keep: bool, out: &mut dyn Write, job: &Job) -> Result<()> {
    let mut out = io::BufWriter::with_capacity(256 << 10, out);
    let mut index = Vec::<u8>::new();
    let mut paths = Paths::default();
    // Bound both the working set and the number of frames awaiting ordered output.
    let width = job.options.threads.clamp(1, 4);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(width).build()?;
    let mut codecs = (0..width)
        .map(|_| Codec::new(&[]))
        .collect::<Result<Vec<_>>>()?;
    let mut buf = vec![0; MAX * width];
    out.write_all(MAGIC)?;
    // Walk in parent-before-child order. Avoid sorting unbounded source directories.
    for &src in sources {
        let base = if keep {
            src.parent().context("Missing parent")?
        } else {
            src
        };
        for item in WalkDir::new(src)
            .follow_root_links(false)
            .min_depth(usize::from(!keep))
        {
            let item = item?;
            let path = item.path();
            let meta = path.symlink_metadata()?;
            ensure!(ordinary(&meta), "Link or special file: {}", path.display());
            let name = path
                .strip_prefix(base)?
                .to_str()
                .context("Expected a UTF-8 name")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let entry = Entry {
                name,
                dir: meta.is_dir(),
                size: if meta.is_file() { meta.len() } else { 0 },
            };
            paths.register(&entry, job)?;
            ensure!(
                index.len() + 51 + entry.name.len() <= INDEX_MAX,
                "Bundle index too large"
            );
            let mut packed = 0u64;
            let mut sha = Sha256::new();
            if !entry.dir {
                let mut input = File::open(path)?;
                let mut profile = None;
                let mut offset = 0;
                while offset < entry.size {
                    bridge::check(job)?;
                    let n = (entry.size - offset).min(buf.len() as u64) as usize;
                    let batch = &mut buf[..n];
                    input.read_exact(batch)?;
                    sha.update(&*batch);
                    if profile.is_none() {
                        profile = Some(Profile::detect(&batch[..n.min(MAX)]));
                    }
                    let mut write_frame = |frame: super::Record| -> Result<()> {
                        out.write_all(&[frame.kind])?;
                        out.write_all(&u32::try_from(frame.payload.len())?.to_le_bytes())?;
                        out.write_all(&frame.payload)?;
                        packed += 5 + frame.payload.len() as u64;
                        Ok(())
                    };
                    if n <= MAX {
                        write_frame(encode_frame(&mut codecs[0], batch, profile, offset)?)?;
                    } else {
                        let frames = pool.install(|| {
                            batch
                                .par_chunks(MAX)
                                .zip(codecs.par_iter_mut())
                                .enumerate()
                                .map(|(i, (block, codec))| {
                                    encode_frame(codec, block, profile, offset + (i * MAX) as u64)
                                })
                                .collect::<Result<Vec<_>>>()
                        })?;
                        for frame in frames {
                            write_frame(frame)?;
                        }
                    }
                    offset += n as u64;
                }
                ensure!(input.read(&mut [0])? == 0, "Source size changed");
            }
            index.push(u8::from(entry.dir));
            index.extend(entry.size.to_le_bytes());
            index.extend(packed.to_le_bytes());
            index.extend(sha.finalize());
            index.extend(u16::try_from(entry.name.len())?.to_le_bytes());
            index.extend(entry.name.as_bytes());
        }
    }
    out.write_all(&index)?;
    out.write_all(&Sha256::digest(&index))?;
    out.write_all(&(index.len() as u32).to_le_bytes())?;
    out.flush()?;
    Ok(())
}

fn field<const N: usize>(input: &mut impl Read) -> Result<[u8; N]> {
    let mut b = [0; N];
    input.read_exact(&mut b)?;
    Ok(b)
}

fn directory(input: &mut (impl Read + Seek), job: &Job) -> Result<Vec<Member>> {
    ensure!(&field::<8>(input)? == MAGIC, "Expected a v7 bundle");
    let footer = input.seek(SeekFrom::End(-36))?;
    let digest = field::<32>(input)?;
    let size = u32::from_le_bytes(field(input)?) as usize;
    ensure!(
        size <= INDEX_MAX && footer >= 8 + size as u64,
        "Invalid bundle index length"
    );
    let end = footer - size as u64;
    input.seek(SeekFrom::Start(end))?;
    let mut index = vec![0; size];
    input.read_exact(&mut index)?;
    ensure!(
        <[u8; 32]>::from(Sha256::digest(&index)) == digest,
        "Invalid bundle index checksum"
    );
    let mut data = &index[..];
    let mut members = Vec::new();
    let mut offset = 8u64;
    let mut paths = Paths::default();
    while !data.is_empty() {
        let [kind] = field(&mut data)?;
        ensure!(kind <= 1, "Unknown bundle member");
        let size = u64::from_le_bytes(field(&mut data)?);
        let packed = u64::from_le_bytes(field(&mut data)?);
        let digest = field::<32>(&mut data)?;
        let len = u16::from_le_bytes(field(&mut data)?) as usize;
        let name =
            std::str::from_utf8(data.get(..len).context("Truncated bundle name")?)?.to_owned();
        data = &data[len..];
        let entry = Entry {
            name,
            size,
            dir: kind == 1,
        };
        paths.register(&entry, job)?;
        let frames = size.div_ceil(MAX as u64);
        ensure!(
            packed >= 6 * frames && packed <= size + 5 * frames && packed <= end - offset,
            "Invalid member length"
        );
        if size == 0 {
            ensure!(
                digest == <[u8; 32]>::from(Sha256::digest([])),
                "Invalid empty member digest"
            );
        }
        members.push(Member {
            entry,
            offset,
            packed,
            digest,
        });
        offset += packed;
    }
    ensure!(offset == end, "Unexpected bundle payload");
    Ok(members)
}

fn restore_file(
    input: &mut (impl Read + Seek),
    member: &Member,
    mut out: File,
    decoder: &mut Decoder,
    job: &Job,
) -> Result<()> {
    input.seek(SeekFrom::Start(member.offset))?;
    let mut data = input.take(member.packed);
    let mut remaining = member.entry.size;
    let mut sha = Sha256::new();
    while remaining > 0 {
        bridge::check(job)?;
        let n = remaining.min(MAX as u64) as usize;
        let [kind] = field(&mut data)?;
        let len = u32::from_le_bytes(field(&mut data)?) as usize;
        ensure!(
            (1..=n).contains(&len) && len as u64 <= data.limit(),
            "Invalid bundle frame"
        );
        let mut stored = vec![0; len];
        data.read_exact(&mut stored)?;
        let block = if kind == ANS {
            ans::decode(&stored, n)?
        } else {
            decoder.decode(kind, stored, n)?
        };
        ensure!(block.len() == n, "Invalid frame output");
        sha.update(&block);
        out.write_all(&block)?;
        remaining -= n as u64;
    }
    out.flush()?;
    ensure!(
        data.limit() == 0 && member.digest == <[u8; 32]>::from(sha.finalize()),
        "Damaged bundle member"
    );
    Ok(())
}

fn job() -> Job {
    let mut job = Job::default();
    job.options.max_bytes = LIMIT;
    job.options.max_entries = 262_144;
    job
}

fn destination(dst: &Path) -> Result<std::path::PathBuf> {
    let parent = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let dst = parent.join(dst.file_name().context("Expected a destination name")?);
    ensure!(
        matches!(dst.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound),
        "Choose a new destination"
    );
    Ok(dst)
}

pub(super) fn roots(dst: &Path, sources: &[std::ffi::OsString]) -> Result<()> {
    let dst = destination(dst)?;
    ensure!(
        !sources.is_empty() && dst.extension().is_some_and(|s| s == "q7lab"),
        "Select directories and a .q7lab destination"
    );
    let parent = dst.parent().context("Missing parent")?;
    // Strip trailing separators before symlink_metadata so a directory
    // symlink with a trailing slash is checked as a link on Unix.
    let dirs: Vec<_> = sources
        .iter()
        .map(|s| Path::new(s).components().as_path())
        .collect();
    let job = job();
    let mut names = bridge::Names::default();
    for &src in &dirs {
        let meta = src.symlink_metadata()?;
        ensure!(
            ordinary(&meta) && meta.is_dir(),
            "Expected a regular directory"
        );
        ensure!(
            !parent.starts_with(src.canonicalize()?),
            "Choose an archive outside all sources"
        );
        let name = src
            .file_name()
            .and_then(|s| s.to_str())
            .context("Expected a named UTF-8 directory")?;
        names.register(
            &Entry {
                name: name.to_owned(),
                dir: true,
                size: 0,
            },
            &job,
        )?;
    }
    let mut file = NamedTempFile::new_in(parent)?;
    bridge::write(file.as_file_mut(), &job, |out| {
        write_contents(&dirs, true, out, &job)
    })?;
    file.persist_noclobber(dst)?;
    Ok(())
}

fn process(pack: bool, src: &Path, dst: &Path, selection: Option<&Path>, job: &Job) -> Result<()> {
    bridge::check(job)?;
    let dst = destination(dst)?;
    let parent = dst.parent().context("Missing parent")?;
    let meta = src.symlink_metadata()?;
    ensure!(
        ordinary(&meta) && meta.is_dir() == pack,
        "Expected a regular source directory or bundle"
    );
    if pack {
        ensure!(
            selection.is_none() && dst.extension().is_some_and(|s| s == "q7lab"),
            "Use bundle DIRECTORY OUTPUT.q7lab"
        );
        ensure!(
            !parent.starts_with(src.canonicalize()?),
            "Choose an archive outside the source directory"
        );
        let mut file = NamedTempFile::new_in(parent)?;
        bridge::write(file.as_file_mut(), job, |out| {
            write_contents(&[src], false, out, job)
        })?;
        file.persist_noclobber(dst)?;
    } else {
        let (mut input, create) = bridge::open(src, job)?;
        let members = directory(&mut input, job)?;
        let selected = selection
            .map(|s| {
                s.to_str()
                    .map(|s| s.replace(std::path::MAIN_SEPARATOR, "/"))
                    .context("Invalid selection")
            })
            .transpose()?;
        if let Some(name) = &selected {
            ensure!(
                members.iter().any(|m| &m.entry.name == name),
                "Member not found"
            );
        }
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let stage = builder.prefix(".q7bundle-").tempdir_in(parent)?;
        let mut decoder = Decoder::new(&[])?;
        for m in members {
            bridge::check(job)?;
            if let Some(name) = &selected
                && &m.entry.name != name
                && !m
                    .entry
                    .name
                    .strip_prefix(name)
                    .is_some_and(|tail| tail.starts_with('/'))
            {
                continue;
            }
            let path = stage.path().join(&m.entry.name);
            if selected.as_ref() == Some(&m.entry.name) {
                fs::create_dir_all(path.parent().context("Invalid member parent")?)?;
            }
            if m.entry.dir {
                fs::create_dir(&path)?;
            } else {
                restore_file(&mut input, &m, create(&path)?, &mut decoder, job)?;
            }
        }
        bridge::check(job)?;
        ensure!(
            matches!(dst.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound),
            "Destination already exists"
        );
        fs::rename(stage.path(), dst)?;
        let _ = stage.keep();
    }
    Ok(())
}

fn command_job(op: &str) -> Result<Job> {
    let mut job = job();
    if op.ends_with("-protected") {
        let stdin = io::stdin();
        ensure!(
            !stdin.is_terminal(),
            "Pipe one password line through standard input"
        );
        let mut line = String::new();
        stdin.lock().take(4097).read_line(&mut line)?;
        ensure!(line.len() <= 4096, "Password line too long");
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }
        job.set_password(line)?;
    }
    Ok(job)
}

pub(super) fn list(op: &str, src: &Path) -> Result<()> {
    let job = command_job(op)?;
    let meta = src.symlink_metadata()?;
    ensure!(
        ordinary(&meta) && meta.is_file(),
        "Expected a regular bundle"
    );
    let (mut input, _) = bridge::open(src, &job)?;
    let members = directory(&mut input, &job)?;
    let mut out = io::stdout().lock();
    writeln!(out, "Kind\tBytes\tStored\tName")?;
    for member in members {
        let e = member.entry;
        let kind = if e.dir { "dir" } else { "file" };
        writeln!(out, "{kind}\t{}\t{}\t{}", e.size, member.packed, e.name)?;
    }
    Ok(())
}

pub(super) fn run(op: &str, src: &Path, dst: &Path, selection: Option<&Path>) -> Result<()> {
    let job = command_job(op)?;
    process(
        matches!(op, "bundle" | "bundle-protected"),
        src,
        dst,
        selection,
        &job,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn roots_preserve_only_selected_directories() -> Result<()> {
        let root = tempfile::tempdir()?;
        let p = root.path();
        fs::create_dir_all(p.join("left/alpha"))?;
        fs::create_dir_all(p.join("right/beta/empty"))?;
        fs::write(p.join("left/alpha/file"), b"first")?;
        fs::write(p.join("right/beta/file"), b"second")?;
        fs::write(p.join("left/other"), b"omit")?;
        let dirs = [
            p.join("left/alpha").into_os_string(),
            p.join("right/beta/").into_os_string(),
        ];
        let archive = p.join("out.q7lab");
        roots(&archive, &dirs)?;
        let all = p.join("all");
        process(false, &archive, &all, None, &job())?;
        assert_eq!(fs::read_dir(&all)?.count(), 2);
        assert_eq!(fs::read(all.join("alpha/file"))?, b"first");
        assert_eq!(fs::read(all.join("beta/file"))?, b"second");
        assert!(all.join("beta/empty").is_dir());
        let partial = p.join("partial");
        process(
            false,
            &archive,
            &partial,
            Some(Path::new("beta/file")),
            &job(),
        )?;
        assert_eq!(fs::read(partial.join("beta/file"))?, b"second");
        assert!(!partial.join("alpha").exists());
        assert!(roots(&archive, &dirs).is_err());
        let invalid = p.join("right/beta/empty/out.q7lab");
        assert!(roots(&invalid, &dirs).is_err() && !invalid.exists());
        let bad = p.join("bad.q7lab");
        assert!(roots(&bad, &[]).is_err());
        assert!(roots(&bad, &[dirs[0].clone(), dirs[0].clone()]).is_err());
        assert!(roots(&bad, &[p.join("left/other").into_os_string()]).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(p.join("left/alpha"), p.join("link"))?;
            assert!(roots(&bad, &[p.join("link/").into_os_string()]).is_err());
        }
        assert!(!bad.exists());
        Ok(())
    }

    #[test]
    fn batch_preserves_frame_order_and_bytes() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let data: Vec<_> = (0..(9 * MAX + 123))
            .map(|i| (i / MAX + i % 233) as u8)
            .collect();
        fs::write(dir.join("ordered"), data)?;
        let mut serial = Vec::new();
        let mut parallel = Vec::new();
        let mut j = job();
        j.options.threads = 1;
        write_contents(&[dir], false, &mut serial, &j)?;
        j.options.threads = 4;
        write_contents(&[dir], false, &mut parallel, &j)?;
        assert!(serial == parallel);
        Ok(())
    }

    #[test]
    fn round_trip_and_selected_directory() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir_all(src.join("alpha/empty"))?;
        let data = vec![0x34; 2 * MAX + 51];
        fs::write(src.join("alpha/こんにちは"), &data)?;
        fs::write(src.join("alpha/zero"), [])?;
        fs::write(src.join("alphabet"), b"excluded")?;
        let archive = dir.join("out.q7lab");
        let j = job();
        process(true, &src, &archive, None, &j)?;
        let all = dir.join("all");
        process(false, &archive, &all, None, &j)?;
        assert_eq!(fs::read(all.join("alpha/こんにちは"))?, data);
        assert_eq!(fs::read(all.join("alphabet"))?, b"excluded");
        assert!(all.join("alpha/empty").is_dir());
        assert_eq!(fs::metadata(all.join("alpha/zero"))?.len(), 0);
        let some = dir.join("some");
        process(false, &archive, &some, Some(Path::new("alpha")), &j)?;
        assert_eq!(fs::read(some.join("alpha/こんにちは"))?, data);
        assert!(some.join("alpha/empty").is_dir());
        assert!(!some.join("alphabet").exists());
        assert!(process(false, &archive, &all, None, &j).is_err());
        assert!(process(true, &src, &src.join("recursive.q7lab"), None, &j).is_err());
        Ok(())
    }

    #[test]
    fn selection_skips_other_frames_but_requires_valid_index() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir(&src)?;
        fs::write(src.join("ok"), b"intact")?;
        fs::write(src.join("damaged"), vec![7; MAX + 11])?;
        let archive = dir.join("out.q7lab");
        let j = job();
        process(true, &src, &archive, None, &j)?;
        let mut data = fs::read(&archive)?;
        let list = directory(&mut Cursor::new(&data), &j)?;
        let offset = list
            .iter()
            .find(|m| m.entry.name == "damaged")
            .unwrap()
            .offset as usize;
        data[offset] = 255;
        fs::write(&archive, &data)?;
        let partial = dir.join("selection");
        process(false, &archive, &partial, Some(Path::new("ok")), &j)?;
        assert_eq!(fs::read(partial.join("ok"))?, b"intact");
        assert!(!partial.join("damaged").exists());
        let failed = dir.join("failed");
        for selection in [None, Some(Path::new("missing")), Some(Path::new("damaged"))] {
            assert!(process(false, &archive, &failed, selection, &j).is_err());
            assert!(!failed.exists());
        }
        let trailer = data.len() - 36;
        data[trailer] ^= 1;
        fs::write(&archive, &data)?;
        assert!(process(false, &archive, &failed, Some(Path::new("ok")), &j).is_err());
        assert!(!failed.exists());
        assert_eq!(fs::read_dir(dir)?.count(), 3);
        Ok(())
    }

    #[test]
    fn invalid_directories_are_rejected_after_checksum_validation() {
        let j = job();
        for names in [
            &["../bad"][..],
            &["/root"],
            &["nul.txt"],
            &["C:stream"],
            &["a\\b"],
            &["ok", "OK"],
            &["e\u{301}", "é"],
            &["missing/child"],
            &["file", "file/child"],
        ] {
            let mut index = Vec::new();
            for name in names {
                index.extend([0u8; 17]);
                index.extend(Sha256::digest([]));
                index.extend((name.len() as u16).to_le_bytes());
                index.extend(name.as_bytes());
            }
            let mut data = MAGIC.to_vec();
            data.extend(&index);
            data.extend(Sha256::digest(&index));
            data.extend((index.len() as u32).to_le_bytes());
            assert!(directory(&mut Cursor::new(data), &j).is_err(), "{names:?}");
        }
    }

    #[test]
    fn limits_and_cancellation_prevent_publication() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir(&src)?;
        fs::write(src.join("file"), b"bounded")?;
        let archive = dir.join("out.q7lab");
        let mut j = job();
        j.options.max_bytes = 2;
        assert!(process(true, &src, &archive, None, &j).is_err());
        assert!(!archive.exists());
        process(true, &src, &archive, None, &job())?;
        let dst = dir.join("failed");
        assert!(process(false, &archive, &dst, None, &j).is_err());
        assert!(!dst.exists());
        let j = job();
        j.cancel();
        assert!(process(false, &archive, &dst, None, &j).is_err());
        assert!(!dst.exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn link_is_not_followed() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir(&src)?;
        std::os::unix::fs::symlink("..", src.join("escape"))?;
        let dst = dir.join("links.q7lab");
        assert!(process(true, &src, &dst, None, &job()).is_err());
        assert!(!dst.exists());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn selection_propagates_windows_download_mark() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir(&src)?;
        fs::write(src.join("sample.cmd"), b"rem inert")?;
        let archive = dir.join("out.q7lab");
        process(true, &src, &archive, None, &job())?;
        let mark = b"[ZoneTransfer]\r\nZoneId=3\r\n";
        fs::write(dir.join("out.q7lab:Zone.Identifier"), mark)?;
        let dst = dir.join("selection");
        process(false, &archive, &dst, Some(Path::new("sample.cmd")), &job())?;
        assert_eq!(fs::read(dst.join("sample.cmd:Zone.Identifier"))?, mark);
        Ok(())
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "production scrypt cost, use --release")]
    fn protected_selection_and_wrong_password() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let src = dir.join("source");
        fs::create_dir_all(src.join("private"))?;
        // Exercise age seeks across multiple authenticated chunks.
        let mut state = 31u32;
        let bytes: Vec<u8> = (0..MAX + 123)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state >> 24) as u8
            })
            .collect();
        fs::write(src.join("private/message"), &bytes)?;
        fs::write(src.join("private/skip"), b"other")?;
        let mut j = job();
        j.set_password(format!("{:?}", dir.file_name()))?;
        let archive = dir.join("out.q7lab");
        process(true, &src, &archive, None, &j)?;
        assert!(
            !fs::read(&archive)?
                .windows(15)
                .any(|w| w == b"private/message")
        );
        let dst = dir.join("result");
        let selector = Some(Path::new("private/message"));
        assert!(process(false, &archive, &dst, selector, &job()).is_err());
        let mut wrong = job();
        wrong.set_password(format!("{:?}-wrong", dir.file_name()))?;
        assert!(process(false, &archive, &dst, selector, &wrong).is_err());
        assert!(!dst.exists());
        process(false, &archive, &dst, selector, &j)?;
        assert_eq!(fs::read(dst.join("private/message"))?, bytes);
        assert!(!dst.join("private/skip").exists());
        Ok(())
    }
}
