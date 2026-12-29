//! Reading one file into memory.
use anyhow::Result;
use quarkfold_engine::{
    Format, Job, PasswordRejected, PasswordRequired, Preset, QfoldMode, create, extract_member,
    list, read_member, test,
};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};

const LIMIT: u64 = 16 << 20;

/// One test at a time, with a temporary folder that should stay empty.
fn alone() -> (MutexGuard<'static, ()>, &'static Path) {
    static LOCK: Mutex<()> = Mutex::new(());
    static TEMP: OnceLock<PathBuf> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = TEMP.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("read-member-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        tempfile::env::override_temp_dir(&dir).unwrap();
        dir
    });
    (guard, temp)
}

/// A folder for the archives, outside the temporary folder.
fn room() -> Result<tempfile::TempDir> {
    Ok(tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?)
}

fn noise(len: usize) -> Vec<u8> {
    let mut seed = 42u32;
    std::iter::repeat_with(|| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as u8
    })
    .take(len)
    .collect()
}

fn protected(password: &str) -> Result<Job> {
    let mut job = Job::default();
    job.set_password(password.to_owned())?;
    Ok(job)
}

/// A folder "in" with long and short files, a copy, an edited copy and an empty file.
fn input(dir: &Path) -> Result<PathBuf> {
    let root = dir.join("in");
    fs::create_dir_all(root.join("empty folder"))?;
    let text = b"One line of a longer text\n".repeat(4_000);
    let first = noise(150_000);
    let mut edited = first.clone();
    edited.splice(70_000..70_000, *b"inserted");
    fs::write(root.join("Größe.txt"), text)?;
    fs::write(root.join("noise"), &first)?;
    fs::write(root.join("noise copy"), &first)?;
    fs::write(root.join("noise edited"), edited)?;
    fs::write(root.join("short"), b"short")?;
    fs::write(root.join("zero"), b"")?;
    Ok(root)
}

fn cab(files: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    use cabinet::{CabinetBuilder, WriteCompression};
    let mut builder = CabinetBuilder::new(WriteCompression::MsZip);
    for (name, data) in files {
        builder.add_file(name, data)?;
    }
    let mut out = Cursor::new(Vec::new());
    builder.write(&mut out)?;
    Ok(out.into_inner())
}

/// A RAR 5 archive of stored files.
fn rar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let number = |mut n: usize| {
        let mut out = Vec::new();
        while n > 127 {
            out.push(n as u8 | 128);
            n >>= 7;
        }
        out.push(n as u8);
        out
    };
    let block = |fields: &[usize], rest: &[u8], data: &[u8]| {
        let mut body: Vec<u8> = fields.iter().flat_map(|&n| number(n)).collect();
        body.extend(rest);
        let mut header = number(body.len());
        header.extend(body);
        let mut out = crc32fast::hash(&header).to_le_bytes().to_vec();
        out.extend(header);
        out.extend(data);
        out
    };
    let mut out = b"Rar!\x1a\x07\x01\0".to_vec();
    out.extend(block(&[1, 0, 0], b"", b""));
    for (name, data) in files {
        let mut rest = crc32fast::hash(data).to_le_bytes().to_vec();
        rest.extend([0, 0]);
        rest.extend(number(name.len()));
        rest.extend(name.as_bytes());
        out.extend(block(&[2, 2, data.len(), 4, data.len(), 0x20], &rest, data));
    }
    out.extend(block(&[5, 0, 0], b"", b""));
    out
}

/// Every file must be the same as after an extraction, and nothing may be
/// written anywhere.
fn check(archive: &Path, job: &Job, temp: &Path, most: usize) -> Result<usize> {
    let beside = fs::read_dir(archive.parent().unwrap())?.count();
    let mut files = 0;
    for entry in list(archive, job)?.iter().filter(|e| !e.dir).take(most) {
        let bytes = read_member(archive, &entry.name, entry.size, entry.size, job)?;
        assert_eq!(fs::read_dir(temp)?.count(), 0);
        assert_eq!(fs::read_dir(archive.parent().unwrap())?.count(), beside);
        let dir = room()?;
        let out = dir.path().join("out");
        extract_member(archive, &out, &entry.name, entry.size, job)?;
        let expected = fs::read(out.join(&entry.name))?;
        assert_eq!(expected.len() as u64, entry.size);
        assert!(bytes == expected, "{} in {archive:?}", entry.name);
        files += 1;
    }
    Ok(files)
}

#[test]
fn every_format_gives_the_extracted_bytes_without_a_file() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let source = input(dir.path())?;
    for format in Format::ALL.into_iter().filter(|f| f.writable()) {
        let archive = dir.path().join(format!("plain.{}", format.ext()));
        create(&archive, std::slice::from_ref(&source), &Job::default())?;
        assert_eq!(check(&archive, &Job::default(), temp, 9)?, 6, "{format:?}");
        if format.supports_password() {
            let archive = dir.path().join(format!("protected.{}", format.ext()));
            let job = protected("a password")?;
            create(&archive, std::slice::from_ref(&source), &job)?;
            // Every key takes a while.
            assert_eq!(check(&archive, &job, temp, 1)?, 1, "{format:?}");
        }
    }
    for (name, mode, preset) in [
        ("v5", QfoldMode::Indexed, Preset::Balanced),
        ("small", QfoldMode::V6, Preset::Small),
        ("fast", QfoldMode::V6, Preset::Fast),
    ] {
        let mut job = Job::default();
        job.options.qfold_mode = mode;
        job.options.preset = preset;
        let archive = dir.path().join(format!("{name}.qfold"));
        create(&archive, std::slice::from_ref(&source), &job)?;
        assert_eq!(check(&archive, &Job::default(), temp, 9)?, 6, "{name}");
    }
    let (long, text) = (noise(100_000), b"text".repeat(5000));
    let files = [("a", &long[..]), ("sub/b", &text), ("c", b"")];
    for (name, bytes) in [("x.rar", rar(&files)), ("x.cab", cab(&files)?)] {
        let archive = dir.path().join(name);
        fs::write(&archive, bytes)?;
        assert_eq!(check(&archive, &Job::default(), temp, 9)?, 3, "{name}");
    }
    Ok(())
}

#[test]
fn older_qfold_streams_are_refused() -> Result<()> {
    let (_guard, _) = alone();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qfold");
    for version in 1..=6 {
        let archive = fixtures.join(format!("v{version}.qfold"));
        let job = Job::default();
        let entries = list(&archive, &job)?;
        let file = entries.iter().find(|e| !e.dir && e.size > 0).unwrap();
        let result = read_member(&archive, &file.name, file.size, LIMIT, &job);
        assert_eq!(result.is_ok(), version >= 5, "v{version}");
    }
    Ok(())
}

#[test]
fn a_file_above_the_limit_is_refused_before_the_archive_is_opened() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let missing = dir.path().join("missing.zip");
    let error = read_member(&missing, "in/photo", 11, 10, &Job::default()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "in/photo is larger than the limit of 10 bytes"
    );
    Ok(())
}

#[test]
fn wrong_names_and_sizes_folders_and_cancelled_jobs_give_nothing() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = input(dir.path())?;
    let mut archives = vec![];
    for format in Format::ALL.into_iter().filter(|f| f.writable()) {
        let archive = dir.path().join(format!("plain.{}", format.ext()));
        create(&archive, std::slice::from_ref(&source), &Job::default())?;
        archives.push((archive, "in/short", "in/empty folder"));
    }
    for (name, bytes) in [
        ("x.rar", rar(&[("a", b"short")])),
        ("x.cab", cab(&[("a", b"short")])?),
    ] {
        let archive = dir.path().join(name);
        fs::write(&archive, bytes)?;
        archives.push((archive, "a", "b"));
    }
    for (archive, name, folder) in archives {
        let read = |name: &str, size| read_member(&archive, name, size, LIMIT, &Job::default());
        assert_eq!(read(name, 5)?, b"short");
        for (name, size) in [
            (name, 4),
            (name, 6),
            (&name.to_uppercase(), 5),
            (&format!("./{name}"), 5),
            ("missing", 5),
            (folder, 0),
            ("", 0),
        ] {
            assert!(read(name, size).is_err(), "{name} {size} in {archive:?}");
        }
        let job = Job::default();
        job.cancel();
        let error = read_member(&archive, name, 5, LIMIT, &job).unwrap_err();
        assert!(format!("{error:#}").contains("Cancelled"));
    }
    Ok(())
}

#[test]
fn damaged_content_is_never_returned() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = dir.path().join("noise");
    let data = noise(200_000);
    fs::write(&source, &data)?;
    let mut archives = vec![];
    // TAR, Brotli and .lzma have no checksum of the content.
    for format in Format::ALL
        .into_iter()
        .filter(|f| f.writable() && !matches!(f, Format::Tar | Format::Brotli | Format::Lzma))
    {
        let archive = dir.path().join(format!("noise.{}", format.ext()));
        create(&archive, std::slice::from_ref(&source), &Job::default())?;
        archives.push(archive);
    }
    let archive = dir.path().join("noise.rar");
    fs::write(&archive, rar(&[("noise", &data)]))?;
    archives.push(archive);
    for archive in archives {
        let read = || read_member(&archive, "noise", 200_000, LIMIT, &Job::default());
        assert!(read()? == data);
        let mut bytes = fs::read(&archive)?;
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        fs::write(&archive, bytes)?;
        assert!(read().is_err(), "{archive:?}");
    }
    Ok(())
}

#[test]
fn zip_and_v6_do_not_read_other_files() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let (long, short) = (dir.path().join("long"), dir.path().join("short"));
    fs::write(&long, noise(9 << 20))?;
    fs::write(&short, b"short")?;
    for name in ["x.zip", "x.qfold"] {
        let archive = dir.path().join(name);
        create(&archive, &[long.clone(), short.clone()], &Job::default())?;
        let mut bytes = fs::read(&archive)?;
        bytes[1 << 20] ^= 1;
        fs::write(&archive, bytes)?;
        let job = Job::default();
        assert!(test(&archive, &job).is_err());
        assert!(read_member(&archive, "long", 9 << 20, LIMIT, &job).is_err());
        assert_eq!(read_member(&archive, "short", 5, LIMIT, &job)?, b"short");
    }
    Ok(())
}

#[test]
fn a_password_is_asked_for_and_checked() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = dir.path().join("note");
    fs::write(&source, b"sample")?;
    let right = protected("right")?;
    for ext in ["zip", "7z", "qfold"] {
        let archive = dir.path().join(format!("x.{ext}"));
        create(&archive, std::slice::from_ref(&source), &right)?;
        let read = |job: &Job| read_member(&archive, "note", 6, LIMIT, job);
        assert!(read(&Job::default()).unwrap_err().is::<PasswordRequired>());
        let wrong = read(&protected("wrong")?).unwrap_err();
        assert!(wrong.is::<PasswordRejected>(), "{ext}: {wrong:#}");
        assert_eq!(read(&right)?, b"sample");
    }
    Ok(())
}
