//! Converting archives to other formats.
use anyhow::{Context, Result};
use quarkfold_engine::{
    Entry, Format, Job, LinkPolicy, PasswordRejected, PasswordRequired, QfoldMode, Repacked,
    create, extract, list, repack, test,
};
use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DATE: u64 = 1_700_000_000;

/// One test at a time, with a temporary folder that is empty in the end.
fn alone() -> (MutexGuard<'static, ()>, &'static Path) {
    static LOCK: Mutex<()> = Mutex::new(());
    static TEMP: OnceLock<PathBuf> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = TEMP.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("repack-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        tempfile::env::override_temp_dir(&dir).unwrap();
        dir
    });
    (guard, temp)
}

fn room() -> Result<tempfile::TempDir> {
    Ok(tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?)
}

fn protected(password: &str) -> Result<Job> {
    let mut job = Job::default();
    job.set_password(password.to_owned())?;
    Ok(job)
}

fn entries(archive: &Path, job: &Job) -> Result<Vec<Entry>> {
    let mut entries = list(archive, job)?;
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

/// Contents and dates of all files and folders that the archive lists.
type Tree = Vec<(String, Option<Vec<u8>>, SystemTime)>;
fn unpack(archive: &Path, job: &Job) -> Result<Tree> {
    let dir = room()?;
    let out = dir.path().join("out");
    extract(archive, &out, job)?;
    let mut tree = vec![];
    for entry in entries(archive, job)? {
        let path = out.join(&entry.name);
        let bytes = (!entry.dir).then(|| fs::read(&path)).transpose()?;
        tree.push((entry.name, bytes, fs::metadata(&path)?.modified()?));
    }
    Ok(tree)
}

fn save(new: &Repacked, dir: &Path) -> Result<PathBuf> {
    let path = dir.join(format!("saved.{}", new.format.ext()));
    new.save(&path, &Job::default())?;
    assert_eq!(fs::metadata(&path)?.len(), new.summary.packed);
    Ok(path)
}

/// A ZIP with a folder that has no entry of its own, an empty folder and names
/// outside ASCII.
fn zip(path: &Path) -> Result<()> {
    use zip::{DateTime, ZipWriter, write::SimpleFileOptions};
    let date = DateTime::from_date_and_time(2023, 11, 14, 22, 13, 20)?;
    let options = SimpleFileOptions::default()
        .last_modified_time(date)
        .system(zip::System::Dos);
    let mut zip = ZipWriter::new(fs::File::create(path)?);
    for (name, data) in [
        ("implied/folder/Größe.txt", b"text\n".repeat(5000)),
        ("z", b"last in the alphabet".to_vec()),
        ("zero", vec![]),
    ] {
        zip.start_file(name, options)?;
        zip.write_all(&data)?;
    }
    zip.add_directory("ordner/empty", options)?;
    zip.finish()?;
    Ok(())
}

fn tar_entry(name: &str, mode: u32, data: Option<&[u8]>) -> (tar::Header, Vec<u8>, String) {
    let mut header = tar::Header::new_gnu();
    header.set_mode(mode);
    header.set_mtime(DATE);
    header.set_size(data.map_or(0, |d| d.len() as u64));
    if data.is_none() {
        header.set_entry_type(tar::EntryType::Directory);
    }
    (
        header,
        data.unwrap_or_default().to_vec(),
        name.trim_end_matches('/').to_owned(),
    )
}

fn tar(entries: Vec<(tar::Header, Vec<u8>, String)>) -> Result<Vec<u8>> {
    let mut tar = tar::Builder::new(Vec::new());
    for (mut header, data, name) in entries {
        tar.append_data(&mut header, name, &data[..])?;
    }
    Ok(tar.into_inner()?)
}

fn cab(name: &str, data: &[u8]) -> Result<Vec<u8>> {
    use cabinet::{CabinetBuilder, WriteCompression};
    let mut builder = CabinetBuilder::new(WriteCompression::MsZip);
    builder.add_file(name, data)?;
    let mut out = Cursor::new(Vec::new());
    builder.write(&mut out)?;
    Ok(out.into_inner())
}

/// A RAR 5 archive with one short stored file and no date.
fn rar(name: &str, data: &[u8]) -> Vec<u8> {
    let block = |fields: &[u8], rest: &[u8], data: &[u8]| {
        let mut header = vec![(fields.len() + rest.len()) as u8];
        header.extend(fields);
        header.extend(rest);
        let sum = crc32fast::hash(&header).to_le_bytes();
        [&sum, &header[..], data].concat()
    };
    let size = data.len() as u8;
    let mut rest = crc32fast::hash(data).to_le_bytes().to_vec();
    rest.extend([0, 0, name.len() as u8]);
    rest.extend(name.as_bytes());
    [
        &b"Rar!\x1a\x07\x01\0"[..],
        &block(&[1, 0, 0], b"", b""),
        &block(&[2, 2, size, 4, size, 0x20], &rest, data),
        &block(&[5, 0, 0], b"", b""),
    ]
    .concat()
}

#[test]
fn contents_folders_and_dates_survive_every_conversion() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let first = dir.path().join("first.zip");
    zip(&first)?;
    let tree = unpack(&first, &Job::default())?;
    let names: Vec<_> = tree.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(
        names,
        ["implied/folder/Größe.txt", "ordner/empty", "z", "zero"]
    );
    assert_eq!(tree[2].2, UNIX_EPOCH + Duration::from_secs(DATE));
    let mut sources = vec![first];
    for format in [Format::Seven, Format::Gzip, Format::Qf, Format::Zip] {
        let new = repack(&sources[0], format, &Job::default())?;
        assert_eq!(new.lost, [""; 0], "{format:?}");
        let path = dir.path().join(format!("source.{}", format.ext()));
        new.save(&path, &Job::default())?;
        sources.push(path);
    }
    for (name, mode) in [("v5", QfoldMode::Indexed), ("v2", QfoldMode::Legacy)] {
        let mut job = Job::default();
        job.options.qfold_mode = mode;
        let path = dir.path().join(format!("{name}.qfold"));
        repack(&sources[0], Format::Qf, &job)?.save(&path, &job)?;
        sources.push(path);
    }
    for source in &sources {
        let before = fs::read(source)?;
        for format in Format::ALL.into_iter().filter(|f| f.writable()) {
            // The first archive goes to every format, all others to .qfold.
            if source != &sources[0] && format != Format::Qf {
                continue;
            }
            let new = repack(source, format, &Job::default())?;
            assert_eq!(new.before, before.len() as u64);
            assert_eq!((new.format, new.summary.count), (format, 4));
            let out = room()?;
            let saved = save(&new, out.path())?;
            assert!(
                unpack(&saved, &Job::default())? == tree,
                "{source:?} to {format:?}"
            );
            drop(new);
            assert_eq!(fs::read_dir(temp)?.count(), 0);
        }
        assert!(fs::read(source)? == before);
    }
    Ok(())
}

type RichOptions = zip::write::FileOptions<'static, 'static, zip::write::ExtendedFileOptions>;

/// A ZIP with an empty file, whose DOS date is not the one of its extra fields.
fn zip_dated(
    path: &Path,
    year: u16,
    add: impl FnOnce(RichOptions) -> zip::result::ZipResult<RichOptions>,
) -> Result<()> {
    let options = RichOptions::default()
        .last_modified_time(zip::DateTime::from_date_and_time(year, 11, 14, 23, 13, 20)?);
    let options = add(options)?;
    let mut zip = zip::ZipWriter::new(fs::File::create(path)?);
    zip.start_file("file", options)?;
    zip.finish()?;
    Ok(())
}

#[test]
fn exact_zip_dates_count_more_than_the_dos_date() -> Result<()> {
    const ROUNDED: &str = "Exact dates. The new format rounds them.";
    const OTHER: &str = "Creation and access dates";
    let (_guard, _) = alone();
    let dir = room()?;
    let archive = dir.path().join("a.zip");
    let check = |expected: SystemTime, format: Format, lost: &[&str]| -> Result<()> {
        let new = repack(&archive, format, &Job::default())?;
        assert_eq!(new.lost, lost, "{format:?}");
        let out = room()?;
        let tree = unpack(&save(&new, out.path())?, &Job::default())?;
        assert_eq!(tree[0].2, expected, "{format:?}");
        Ok(())
    };
    let odd = UNIX_EPOCH + Duration::from_secs(DATE + 1);
    zip_dated(&archive, 2023, |options| {
        options.with_extended_timestamp(Some(DATE as u32 + 1), None, None)
    })?;
    check(odd, Format::Seven, &[])?;
    check(odd, Format::Qf, &[])?;
    check(odd - Duration::from_secs(1), Format::Zip, &[ROUNDED])?;
    // The directory of the ZIP only says that there is an access date.
    zip_dated(&archive, 2023, |options| {
        options.with_extended_timestamp(Some(DATE as u32 + 1), Some(1), None)
    })?;
    check(odd, Format::Seven, &[OTHER])?;
    // The field has a sign, but some writers use it for dates after 2038.
    zip_dated(&archive, 1980, |options| {
        options.with_extended_timestamp(Some(-5i32 as u32), None, None)
    })?;
    check(UNIX_EPOCH - Duration::from_secs(5), Format::Seven, &[])?;
    zip_dated(&archive, 2096, |options| {
        options.with_extended_timestamp(Some(4_000_000_001), None, None)
    })?;
    let late = UNIX_EPOCH + Duration::from_secs(4_000_000_001);
    check(late, Format::Seven, &[])?;
    // Windows counts in steps of 100 ns from 1601.
    let ticks = (11_644_473_600 + DATE + 1) * 10_000_000 + 5_000_000;
    zip_dated(&archive, 2023, |options| {
        options
            .with_extended_timestamp(Some(1), None, None)?
            .with_ntfs_times(ticks, ticks, ticks)
    })?;
    check(odd + Duration::from_millis(500), Format::Seven, &[OTHER])?;
    check(odd, Format::Qf, &[ROUNDED, OTHER])?;
    // Zero means that there is no date.
    zip_dated(&archive, 2023, |options| options.with_ntfs_times(0, 0, 0))?;
    let dos = UNIX_EPOCH + Duration::from_secs(DATE + 3600);
    check(dos, Format::Seven, &[OTHER])
}

#[test]
fn rar_and_cab_can_be_converted() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    for (name, bytes) in [
        ("a.rar", rar("sub/file", b"content")),
        ("a.cab", cab("sub\\file", b"content")?),
    ] {
        let source = dir.path().join(name);
        fs::write(&source, &bytes)?;
        for format in [Format::Qf, Format::Seven] {
            let new = repack(&source, format, &Job::default())?;
            let out = room()?;
            let tree = unpack(&save(&new, out.path())?, &Job::default())?;
            assert_eq!(tree.len(), 1);
            assert_eq!(tree[0].0, "sub/file");
            assert_eq!(tree[0].1.as_deref(), Some(&b"content"[..]));
            let undated = new.lost.iter().any(|lost| lost.starts_with("File dates"));
            assert_eq!(undated, name == "a.rar", "{:?}", new.lost);
        }
        assert!(fs::read(&source)? == bytes);
    }
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    Ok(())
}

/// The Unix modes in a TAR, ZIP or 7Z, sorted by name.
fn modes(archive: &Path) -> Result<Vec<(String, u32)>> {
    let mut modes = vec![];
    match Format::detect(archive)? {
        Format::Tar => {
            for entry in tar::Archive::new(fs::File::open(archive)?).entries()? {
                let entry = entry?;
                let name = String::from_utf8(entry.path_bytes().into_owned())?;
                modes.push((name, entry.header().mode()?));
            }
        }
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
            for i in 0..zip.len() {
                let item = zip.by_index_raw(i)?;
                assert_eq!(item.system(), zip::System::Unix);
                let mode = item.external_attributes() >> 16;
                modes.push((item.name()?.into_owned(), mode & 0o7777));
            }
        }
        _ => {
            let password = sevenz_rust2::Password::empty();
            for file in &sevenz_rust2::ArchiveReader::open(archive, password)?
                .archive()
                .files
            {
                assert_eq!(file.windows_attributes & 0x8000, 0x8000);
                assert!(!file.has_creation_date && !file.has_access_date);
                let kind = if file.is_directory {
                    0o040000
                } else {
                    0o100000
                };
                let mode = file.windows_attributes >> 16;
                assert_eq!(mode & 0o170000, kind);
                modes.push((file.name.clone(), mode & 0o7777));
            }
        }
    }
    for (name, _) in &mut modes {
        *name = name.trim_end_matches('/').to_owned();
    }
    modes.sort();
    Ok(modes)
}

#[test]
fn unix_permissions_carry_over_where_the_format_has_them() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let first = dir.path().join("first.tar");
    let entries = vec![
        tar_entry("bin", 0o750, None),
        tar_entry("bin/run", 0o755, Some(b"run")),
        tar_entry("bin/secret", 0o600, Some(b"secret")),
        tar_entry("bin/shared", 0o666, Some(b"shared")),
        tar_entry("bin/unreadable", 0o222, Some(b"text")),
    ];
    fs::write(&first, tar(entries)?)?;
    let expected = modes(&first)?;
    let mut sources = vec![first];
    for format in [Format::Zip, Format::Seven] {
        let path = dir.path().join(format!("second.{}", format.ext()));
        repack(&sources[0], format, &Job::default())?.save(&path, &Job::default())?;
        sources.push(path);
    }
    // QFold v1 to v4 contain a TAR.
    let mut job = Job::default();
    job.options.qfold_mode = QfoldMode::Legacy;
    let path = dir.path().join("second.qfold");
    repack(&sources[0], Format::Qf, &job)?.save(&path, &job)?;
    sources.push(path);
    for source in &sources {
        for format in [Format::Tar, Format::Zip, Format::Seven] {
            let new = repack(source, format, &Job::default())?;
            assert_eq!(new.lost, [""; 0]);
            let out = room()?;
            assert_eq!(modes(&save(&new, out.path())?)?, expected, "{source:?}");
        }
        let new = repack(source, Format::Qf, &Job::default())?;
        assert_eq!(new.lost, ["Unix permissions"]);
    }
    Ok(())
}

#[test]
fn copies_in_an_older_qfold_keep_their_own_permissions() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let first = dir.path().join("first.tar");
    let text = b"the same text\n".repeat(10_000);
    let entries = vec![
        tar_entry("a", 0o644, Some(&text)),
        tar_entry("b", 0o600, Some(&text)),
    ];
    fs::write(&first, tar(entries)?)?;
    let mut job = Job::default();
    job.options.qfold_mode = QfoldMode::Legacy;
    job.options.deduplicate = true;
    let second = dir.path().join("second.qfold");
    repack(&first, Format::Qf, &job)?.save(&second, &job)?;
    assert_eq!(fs::read(&second)?[..8], *b"QFAR\r\n\x1a\x03");
    let new = repack(&second, Format::Tar, &Job::default())?;
    let out = room()?;
    assert_eq!(modes(&save(&new, out.path())?)?, modes(&first)?);
    Ok(())
}

#[test]
fn a_new_tar_does_not_name_the_user_who_repacks() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let first = dir.path().join("first.tar");
    let entries = vec![
        tar_entry("d", 0o755, None),
        tar_entry("d/a", 0o644, Some(b"a")),
    ];
    fs::write(&first, tar(entries)?)?;
    let new = repack(&first, Format::Tar, &Job::default())?;
    assert_eq!(new.lost, [""; 0]);
    let out = room()?;
    let saved = fs::File::open(save(&new, out.path())?)?;
    for entry in tar::Archive::new(saved).entries()? {
        let entry = entry?;
        assert_eq!((entry.header().uid()?, entry.header().gid()?), (0, 0));
    }
    Ok(())
}

/// Give the extra field "BB" of 11 bytes an ID that the writer reserves.
fn name_field(archive: &Path, id: [u8; 2]) -> Result<()> {
    let mut bytes = fs::read(archive)?;
    for at in 0..bytes.len() - 4 {
        if &bytes[at..at + 4] == b"BB\x0b\0" {
            bytes[at..at + 2].copy_from_slice(&id);
        }
    }
    Ok(fs::write(archive, bytes)?)
}

#[test]
fn what_the_new_archive_does_not_keep_is_listed() -> Result<()> {
    use zip::write::{ExtendedFileOptions, FileOptions};
    let (_guard, _) = alone();
    let dir = room()?;
    let archive = dir.path().join("rich.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive)?);
    zip.set_comment("About this archive")?;
    let mut options: FileOptions<ExtendedFileOptions> = FileOptions::default()
        .system(zip::System::Dos)
        .external_attributes(0x22);
    let ids = b"\x01\x04\xe8\x03\0\0\x04\xe8\x03\0\0";
    options.add_extra_field(u16::from_le_bytes(*b"BB"), ids.as_slice(), false)?;
    zip.start_file("hidden", options)?;
    zip.finish()?;
    name_field(&archive, *b"ux")?;
    let lost = repack(&archive, Format::Qf, &Job::default())?.lost;
    assert_eq!(
        lost,
        [
            "Read-only, hidden and system attributes",
            "Owners and groups",
            "Comments"
        ]
    );

    // Windows access rights, and a mark of JAR files that says nothing.
    for (id, expected) in [
        (
            0x4453u16,
            &["Extended attributes and other extra records"][..],
        ),
        (0xcafe, &[]),
    ] {
        zip_dated(&archive, 2023, |mut options| {
            options.add_extra_field(u16::from_le_bytes(*b"BB"), b"any content", false)?;
            Ok(options)
        })?;
        name_field(&archive, id.to_le_bytes())?;
        let lost = repack(&archive, Format::Qf, &Job::default())?.lost;
        assert_eq!(lost, expected);
    }

    let archive = dir.path().join("rich.tar");
    let (mut header, data, name) = tar_entry("tool", 0o4755, Some(b"tool"));
    header.set_uid(1000);
    let mut builder = tar::Builder::new(Vec::new());
    let odd = format!("{}.5", DATE + 1);
    builder.append_pax_extensions([
        ("mtime", odd.as_bytes()),
        ("atime", b"1"),
        ("SCHILY.xattr.user.note", b"x"),
    ])?;
    builder.append_data(&mut header, name, &data[..])?;
    fs::write(&archive, builder.into_inner()?)?;
    let shared = [
        "Creation and access dates",
        "Set-user-ID, set-group-ID and sticky bits",
        "Owners and groups",
        "Extended attributes and other extra records",
    ];
    // 7Z can hold parts of a second.
    let lost = repack(&archive, Format::Seven, &Job::default())?.lost;
    assert_eq!(lost, shared);
    for format in [Format::Zip, Format::Tar] {
        let lost = repack(&archive, format, &Job::default())?.lost;
        assert_eq!(lost[0], "Exact dates. The new format rounds them.");
        assert_eq!(lost[1..], shared);
    }
    Ok(())
}

#[test]
fn a_protected_archive_stays_protected() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let plain = dir.path().join("plain.zip");
    zip(&plain)?;
    let job = protected("right")?;
    // Few pairs, because every key takes a while.
    for (from, to) in [
        (Format::Zip, Format::Qf),
        (Format::Qf, Format::Seven),
        (Format::Seven, Format::Zip),
    ] {
        let archive = dir.path().join(format!("protected.{}", from.ext()));
        repack(&plain, from, &job)?.save(&archive, &Job::default())?;
        let failure = |job: &Job| repack(&archive, to, job).err().context("Opened");
        assert!(failure(&Job::default())?.is::<PasswordRequired>());
        if from != Format::Qf {
            assert!(failure(&protected("wrong")?)?.is::<PasswordRejected>());
        }
        let new = repack(&archive, to, &job)?;
        let out = room()?;
        let saved = save(&new, out.path())?;
        let error = test(&saved, &Job::default()).unwrap_err();
        assert!(error.is::<PasswordRequired>(), "{from:?} to {to:?}");
        assert_eq!(test(&saved, &job)?, new.summary);
        // Only a ZIP shows the names.
        let shown = new.lost.iter().any(|lost| lost.starts_with("Hidden"));
        assert_eq!(shown, from != Format::Zip && to == Format::Zip);
        let error = repack(&archive, Format::Gzip, &job).err().context("TAR")?;
        assert!(error.to_string().contains("requires ZIP, 7Z or QFold"));
    }
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    Ok(())
}

#[test]
fn links_follow_the_chosen_policy() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let archive = dir.path().join("links.tar");
    let mut builder = tar::Builder::new(Vec::new());
    let (mut file, data, _) = tar_entry("", 0o644, Some(b"data"));
    builder.append_data(&mut file, "dir/target", &data[..])?;
    let (mut link, ..) = tar_entry("", 0o777, Some(b""));
    link.set_entry_type(tar::EntryType::Symlink);
    builder.append_link(&mut link, "dir/alias", "target")?;
    fs::write(&archive, builder.into_inner()?)?;
    let mut job = Job::default();
    let error = repack(&archive, Format::Qf, &job).err().context("Link")?;
    assert!(format!("{error:#}").contains("dir/alias"));
    job.options.links = LinkPolicy::Skip;
    let new = repack(&archive, Format::Qf, &job)?;
    assert_eq!(new.lost, ["Links"]);
    assert_eq!(new.summary.count, 1);
    assert_eq!(job.skipped_links(), [Path::new("dir/alias")]);
    drop(new);
    job.options.links = LinkPolicy::Preserve;
    assert!(repack(&archive, Format::Qf, &job).is_err());
    #[cfg(unix)]
    {
        let new = repack(&archive, Format::Gzip, &job)?;
        let out = room()?;
        let names: Vec<_> = entries(&save(&new, out.path())?, &job)?
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["dir/alias", "dir/target"]);
    }
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    Ok(())
}

#[test]
fn packages_and_read_only_formats_are_refused() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let archive = dir.path().join("a.zip");
    zip(&archive)?;
    for name in ["app.jar", "app.apk", "comic.CBZ"] {
        let package = dir.path().join(name);
        fs::copy(&archive, &package)?;
        let error = repack(&package, Format::Qf, &Job::default())
            .err()
            .context("Repacked")?;
        assert!(error.to_string().contains(name));
    }
    assert!(repack(&archive, Format::Rar, &Job::default()).is_err());
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    Ok(())
}

#[test]
fn saving_never_replaces_a_file_or_leaves_a_part() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let archive = dir.path().join("a.zip");
    zip(&archive)?;
    let new = repack(&archive, Format::Qf, &Job::default())?;
    let out = room()?;
    let path = out.path().join("new.qfold");
    let job = Job::default();
    job.cancel();
    assert!(new.save(&path, &job).is_err());
    assert!(
        new.save(&path.with_extension("7z"), &Job::default())
            .is_err()
    );
    assert_eq!(fs::read_dir(out.path())?.count(), 0);
    fs::write(&path, b"present")?;
    assert!(new.save(&path, &Job::default()).is_err());
    assert_eq!(fs::read(&path)?, b"present");
    assert_eq!(fs::read_dir(out.path())?.count(), 1);
    // A failed attempt does not use up the result.
    let other = out.path().join("other.qfold");
    new.save(&other, &Job::default())?;
    assert_eq!(test(&other, &Job::default())?, new.summary);
    drop(new);
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    Ok(())
}

#[test]
fn a_damaged_archive_gives_no_result() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let input = dir.path().join("text");
    fs::write(&input, b"some text to pack\n".repeat(3000))?;
    for ext in ["zip", "7z", "qfold", "tar.gz"] {
        let archive = dir.path().join(format!("a.{ext}"));
        create(&archive, std::slice::from_ref(&input), &Job::default())?;
        let mut bytes = fs::read(&archive)?;
        bytes[60] ^= 1;
        fs::write(&archive, bytes)?;
        assert!(repack(&archive, Format::Qf, &Job::default()).is_err());
        assert_eq!(fs::read_dir(temp)?.count(), 0);
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn the_windows_download_mark_carries_over() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let archive = dir.path().join("a.zip");
    zip(&archive)?;
    let mark = |path: &Path| PathBuf::from(format!("{}:Zone.Identifier", path.display()));
    let out = room()?;
    let saved = save(&repack(&archive, Format::Qf, &Job::default())?, out.path())?;
    assert!(fs::read(mark(&saved)).is_err());
    fs::write(mark(&archive), b"[ZoneTransfer]\r\nZoneId=3\r\n")?;
    let out = room()?;
    let saved = save(&repack(&archive, Format::Qf, &Job::default())?, out.path())?;
    assert_eq!(fs::read(mark(&saved))?, b"[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok(())
}
