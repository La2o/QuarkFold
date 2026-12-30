//! Extracting only the chosen entries, and reading files without writing them.
use anyhow::Result;
use quarkfold_engine::{
    Entry, Format, Job, LinkPolicy, NoIndex, PasswordRejected, PasswordRequired, Preset, QfoldMode,
    Receiver, create, extract, extract_selected, list, test, visit_files,
};
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// One test at a time, with a temporary folder that should stay empty.
fn alone() -> (MutexGuard<'static, ()>, &'static Path) {
    static LOCK: Mutex<()> = Mutex::new(());
    static TEMP: OnceLock<PathBuf> = OnceLock::new();
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = TEMP.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("select-{}", std::process::id()));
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

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// A folder "in" with a copy, an edited copy and folders in folders. Each item
/// has a date of its own.
fn input(dir: &Path) -> Result<PathBuf> {
    let root = dir.join("in");
    fs::create_dir_all(root.join("docs/deep"))?;
    fs::create_dir_all(root.join("docs/empty"))?;
    let first = noise(150_000);
    let mut edited = first.clone();
    edited.splice(70_000..70_000, *b"inserted");
    let text = b"One line of a longer text\n".repeat(4_000);
    let files: [(&str, &[u8]); 8] = [
        ("Größe.txt", &text),
        ("docs.txt", b"not in the folder"),
        ("docs/deep/last", b"nested"),
        ("docs/noise copy", &first),
        ("docs/noise edited", &edited),
        ("docs/zero", b""),
        ("noise", &first),
        ("short", b"short"),
    ];
    let folders = ["docs/deep", "docs/empty", "docs"];
    let start = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for (i, (name, data)) in files.into_iter().enumerate() {
        let path = root.join(name);
        fs::write(&path, data)?;
        let time = start + Duration::from_secs(i as u64 * 60);
        fs::File::options()
            .write(true)
            .open(path)?
            .set_modified(time)?;
    }
    for (i, name) in folders.into_iter().enumerate() {
        let time = start + Duration::from_secs(i as u64 * 60 + 6000);
        fs::set_times(root.join(name), fs::FileTimes::new().set_modified(time))?;
    }
    Ok(root)
}

/// An archive of each format that QuarkFold writes, and of each kind of .qfold.
fn made(dir: &Path, source: &Path, password: Option<&str>) -> Result<Vec<PathBuf>> {
    let mut kinds: Vec<_> = Format::ALL
        .into_iter()
        .filter(|f| f.writable() && (password.is_none() || f.supports_password()))
        .map(|f| (f.ext(), None))
        .collect();
    kinds.push(("5.qfold", Some((QfoldMode::Indexed, Preset::Balanced))));
    kinds.push(("small.qfold", Some((QfoldMode::V6, Preset::Small))));
    kinds.push(("fast.qfold", Some((QfoldMode::V6, Preset::Fast))));
    let mut archives = vec![];
    for (ext, qfold) in kinds {
        let mut job = match password {
            Some(password) => protected(password)?,
            None => Job::default(),
        };
        if let Some((mode, preset)) = qfold {
            job.options.qfold_mode = mode;
            job.options.preset = preset;
        }
        let archive = dir.join(format!("made.{ext}"));
        create(&archive, &[source.to_owned()], &job)?;
        archives.push(archive);
    }
    Ok(archives)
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

/// RAR 5 archives: solid, and encrypted with the password "abc". With the parts
/// of a set, if it has any.
fn rars() -> Vec<PathBuf> {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rar-reader");
    let dir = vendor.join("tests/fixtures/quarkfold");
    ["solid.rar", "split.part1.rar", "locked.rar"]
        .map(|name| dir.join(name))
        .into()
}

/// A RAR 5 archive of empty files.
fn empty_rar(names: &[&str]) -> Vec<u8> {
    let block = |fields: &[u8], name: &str| {
        let size = fields.len() + name.len();
        let header = [&[size as u8], fields, name.as_bytes()].concat();
        [&crc32fast::hash(&header).to_le_bytes()[..], &header].concat()
    };
    let mut out = b"Rar!\x1a\x07\x01\0".to_vec();
    out.extend(block(&[1, 0, 0], ""));
    for name in names {
        let fields = [2, 2, 0, 4, 0, 0x20, 0, 0, 0, 0, 0, 0, name.len() as u8];
        out.extend(block(&fields, name));
    }
    out.extend(block(&[5, 0, 0], ""));
    out
}

/// The entries below a folder, with content and date. A folder has no content.
type Tree = BTreeMap<String, (Option<Vec<u8>>, SystemTime)>;

fn tree(root: &Path) -> Result<Tree> {
    fn add(root: &Path, dir: &Path, found: &mut Tree) -> Result<()> {
        for item in fs::read_dir(dir)? {
            let path = item?.path();
            let name = path.strip_prefix(root)?.to_str().unwrap();
            let meta = path.symlink_metadata()?;
            let data = (!meta.is_dir()).then(|| fs::read(&path)).transpose()?;
            found.insert(name.replace('\\', "/"), (data, meta.modified()?));
            if meta.is_dir() {
                add(root, &path, found)?;
            }
        }
        Ok(())
    }
    let mut found = Tree::new();
    add(root, root, &mut found)?;
    Ok(found)
}

/// Every file that was handed over: its content, or nothing if it failed.
#[derive(Default)]
struct Files {
    found: BTreeMap<String, Option<Vec<u8>>>,
    open: Option<(Entry, Vec<u8>)>,
    errors: Vec<String>,
    /// How many of the errors are no damage.
    unindexed: usize,
}

impl Receiver for Files {
    fn begin(&mut self, entry: &Entry) -> Result<bool> {
        assert!(self.open.is_none() && !entry.dir);
        self.open = Some((entry.clone(), Vec::new()));
        Ok(true)
    }
    fn data(&mut self, bytes: &[u8]) -> Result<()> {
        self.open.as_mut().unwrap().1.extend_from_slice(bytes);
        Ok(())
    }
    fn end(&mut self) -> Result<()> {
        let (entry, data) = self.open.take().unwrap();
        assert_eq!(data.len() as u64, entry.size, "{}", entry.name);
        assert!(self.found.insert(entry.name, Some(data)).is_none());
        Ok(())
    }
    fn failed(&mut self, error: anyhow::Error) -> Result<()> {
        let (entry, _) = self.open.take().unwrap();
        self.errors.push(format!("{error:#}"));
        self.unindexed += usize::from(error.is::<NoIndex>());
        assert!(self.found.insert(entry.name, None).is_none());
        Ok(())
    }
}

#[test]
fn a_selection_is_exactly_that_part_of_a_full_extraction() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = input(dir.path())?;
    let mut archives: Vec<_> = made(dir.path(), &source, None)?
        .into_iter()
        .map(|path| (path, Job::default(), 9))
        .collect();
    let locked = room()?;
    for path in made(locked.path(), &source, Some("a password"))? {
        // Every key takes a while.
        archives.push((path, protected("a password")?, 3));
    }
    let content: Vec<_> = tree(&source)?
        .into_iter()
        .filter_map(|(name, (data, _))| Some((format!("in/{name}"), data?)))
        .collect();
    let files: Vec<_> = content.iter().map(|(n, d)| (n.as_str(), &d[..])).collect();
    let path = dir.path().join("made.cab");
    fs::write(&path, cab(&files)?)?;
    archives.push((path, Job::default(), 9));
    let choices = [
        vec!["in/short"],
        vec!["in/docs"],
        vec!["in/docs/deep/last"],
        vec!["in/docs/noise copy", "in/Größe.txt"],
        vec!["in/docs/noise edited", "in/docs/", "in/docs/deep"],
        vec!["in/docs/empty"],
        vec!["in"],
    ];
    let mut cases: Vec<_> = archives
        .into_iter()
        .map(|(p, j, most)| (p, j, &choices[..most.min(choices.len())]))
        .collect();
    let rar_choices = [
        vec!["words.txt"],
        vec!["folder"],
        vec!["folder/inner/last.txt"],
        vec!["folder/note.txt", "noise.bin"],
    ];
    for path in rars() {
        cases.push((path, protected("abc")?, &rar_choices[..]));
    }
    for (archive, job, choices) in &cases {
        let room = room()?;
        let full = room.path().join("full");
        extract(archive, &full, job)?;
        let full = tree(&full)?;
        for (i, choice) in choices.iter().enumerate() {
            let within = |name: &str, part: &str| {
                let part = part.trim_end_matches('/');
                name.strip_prefix(part)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            };
            let chosen = |name: &str| choice.iter().any(|part| within(name, part));
            let out = room.path().join(i.to_string());
            if !full.keys().any(|name| chosen(name)) {
                // CAB has no empty folders.
                assert!(extract_selected(archive, &out, &paths(choice), job).is_err());
                continue;
            }
            let summary = extract_selected(archive, &out, &paths(choice), job)?;
            let part = tree(&out)?;
            let expected: Vec<_> = full.keys().filter(|name| chosen(name)).collect();
            let found: Vec<_> = part.keys().filter(|name| chosen(name)).collect();
            assert_eq!(found, expected, "{choice:?} in {archive:?}");
            for (name, (data, date)) in &part {
                if chosen(name) {
                    let (whole, time) = &full[name];
                    assert!(data == whole, "{name} in {archive:?}");
                    // Without an entry for it, a folder has the time of writing.
                    if data.is_some() || archive.extension().unwrap() != "cab" {
                        assert_eq!(date, time, "{name} in {archive:?}");
                    }
                } else {
                    let holds = |inner: &String| within(inner, name);
                    assert!(data.is_none() && found.iter().any(|f| holds(f)), "{name}");
                }
            }
            let listed = list(archive, job)?;
            let listed = listed.iter().filter(|e| chosen(&e.name));
            let sums = listed.fold((0, 0), |(n, sum), e| (n + 1, sum + e.size));
            assert_eq!((summary.count, summary.bytes), sums, "{archive:?}");
        }
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_selection_keeps_the_download_mark() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = input(dir.path())?;
    let mark = |path: &Path| PathBuf::from(format!("{}:Zone.Identifier", path.display()));
    let mut archives = made(dir.path(), &source, None)?;
    let path = dir.path().join("made.cab");
    fs::write(&path, cab(&[("in/short", b"short"), ("in/b", b"b")])?)?;
    archives.push(path);
    let path = dir.path().join("made.rar");
    fs::copy(&rars()[0], &path)?;
    archives.push(path);
    for (i, archive) in archives.iter().enumerate() {
        fs::write(mark(archive), b"[ZoneTransfer]\r\nZoneId=3\r\n")?;
        let out = dir.path().join(format!("out {i}"));
        let name = match archive.extension().unwrap() == "rar" {
            true => "words.txt",
            false => "in/short",
        };
        extract_selected(archive, &out, &paths(&[name]), &Job::default())?;
        let written = fs::read(mark(&out.join(name)))?;
        assert_eq!(written, b"[ZoneTransfer]\r\nZoneId=3\r\n", "{archive:?}");
    }
    Ok(())
}

/// Each archive stores the link "alias" and the file "target".
fn with_links(dir: &Path) -> Result<Vec<PathBuf>> {
    use std::io::Write;
    let mut archives = vec![];
    for (name, bytes) in [
        (
            "links.7z",
            &b"7z\xbc\xaf'\x1c\0\x04\x09\xd4xp\x0e\0\0\0\0\0\0\0Z\0\0\0\0\0\0\0\x9dO%Ttargetorigina\
          l\x01\x04\x06\0\x02\x09\x06\x08\0\x07\x0b\x02\0\x01\x01\0\x01\x01\0\x0c\x06\x08\0\
          \x08\x0a\x01\xfc/oF\x85pr/\0\0\x05\x02\x19\x05\0\0\0\0\0\x11\x1b\0a\0l\0i\0a\0s\0\0\
          \0t\0a\0r\0g\0e\0t\0\0\0\x19\0\x15\x0a\x01\0\0\x80\xff\xa1 \0\0\0\0\0"[..],
        ),
        (
            "links.rar",
            &b"Rar!\x1a\x07\x01\0\xc5\x1a32\x03\x01\0\0|\xcbQB\x14\x02\x02\x06\x04\x06\xff\xc3\x02\
          \xfc/oF\0\x01\x05aliastarget\x88e\xe3x\x15\x02\x02\x08\x04\x08\xa4\x83\x02\x85pr/\0\
          \x01\x06targetoriginal\x19\xb2:5\x03\x05\0\0"[..],
        ),
    ] {
        let path = dir.join(name);
        fs::write(&path, bytes)?;
        archives.push(path);
    }
    let path = dir.join("links.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&path)?);
    let options = zip::write::FileOptions::<()>::default();
    writer.add_symlink("alias", "target", options)?;
    writer.start_file("target", options)?;
    writer.write_all(b"original")?;
    writer.finish()?;
    archives.push(path);
    let path = dir.join("links.tar");
    let mut tar = tar::Builder::new(fs::File::create(&path)?);
    let mut link = tar::Header::new_gnu();
    link.set_size(0);
    link.set_entry_type(tar::EntryType::Symlink);
    tar.append_link(&mut link, "alias", "target")?;
    let mut file = tar::Header::new_gnu();
    file.set_size(8);
    tar.append_data(&mut file, "target", b"original".as_slice())?;
    tar.finish()?;
    archives.push(path);
    Ok(archives)
}

#[test]
fn only_a_chosen_link_follows_the_link_rule() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    for (i, archive) in with_links(dir.path())?.iter().enumerate() {
        let out = |name| dir.path().join(format!("{name} {i}"));
        let job = Job::default();
        assert!(extract(archive, &out("full"), &job).is_err());
        let summary = extract_selected(archive, &out("file"), &paths(&["target"]), &job)?;
        assert_eq!((summary.count, summary.bytes), (1, 8), "{archive:?}");
        assert_eq!(tree(&out("file"))?.len(), 1);
        assert_eq!(fs::read(out("file").join("target"))?, b"original");
        assert!(job.skipped_links().is_empty());

        let both = paths(&["alias", "target"]);
        let error = extract_selected(archive, &out("refused"), &both, &job).unwrap_err();
        assert!(format!("{error:#}").contains("alias"), "{error:#}");
        assert!(!out("refused").exists());

        let mut job = Job::default();
        job.options.links = LinkPolicy::Skip;
        let summary = extract_selected(archive, &out("skipped"), &both, &job)?;
        assert_eq!(summary.count, 1, "{archive:?}");
        assert_eq!(job.skipped_links(), [Path::new("alias")]);
        assert_eq!(tree(&out("skipped"))?.len(), 1);

        // Nothing is written, so a visit leaves links out by itself.
        let mut files = Files::default();
        let job = Job::default();
        assert_eq!(visit_files(archive, None, &job, &mut files)?.count, 1);
        assert_eq!(job.skipped_links(), [Path::new("alias")]);
        assert_eq!(files.found.len(), 1);
        assert_eq!(files.found["target"].as_deref(), Some(&b"original"[..]));
    }
    // A link alone would point to nothing.
    let mut job = Job::default();
    job.options.links = LinkPolicy::Preserve;
    let archive = dir.path().join("links.tar");
    let out = dir.path().join("alone");
    let error = extract_selected(&archive, &out, &paths(&["alias"]), &job).unwrap_err();
    assert!(format!("{error:#}").contains("not selected"), "{error:#}");
    assert!(!out.exists());
    Ok(())
}

#[test]
fn a_missing_path_or_a_stop_leaves_nothing() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = input(dir.path())?;
    let mut archives = made(dir.path(), &source, None)?;
    let path = dir.path().join("made.cab");
    fs::write(&path, cab(&[("in/short", b"short"), ("in/b", b"b")])?)?;
    archives.push(path);
    let path = dir.path().join("made.rar");
    fs::copy(&rars()[0], &path)?;
    archives.push(path);
    let before = fs::read_dir(dir.path())?.count();
    let out = dir.path().join("out");
    for archive in &archives {
        let good = match archive.extension().unwrap() == "rar" {
            true => "words.txt",
            false => "in/short",
        };
        let job = Job::default();
        for wrong in ["in/shor", "IN/SHORT", "in/short/x", "../in", "/in", "", "."] {
            let names = paths(&[good, wrong]);
            let error = extract_selected(archive, &out, &names, &job).unwrap_err();
            let text = format!("{error:#}");
            let expected = format!("One or more selected paths are missing: {wrong}");
            assert_eq!(text, expected, "{archive:?}");
            let mut files = Files::default();
            assert!(visit_files(archive, Some(&names), &job, &mut files).is_err());
        }
        assert!(extract_selected(archive, &out, &[], &job).is_err());
        assert!(visit_files(archive, Some(&[]), &job, &mut Files::default()).is_err());
        job.cancel();
        let error = extract_selected(archive, &out, &paths(&[good]), &job).unwrap_err();
        assert!(format!("{error:#}").contains("Cancelled"), "{archive:?}");
        assert_eq!(fs::read_dir(dir.path())?.count(), before, "{archive:?}");
    }
    Ok(())
}

#[test]
fn unsafe_names_are_refused_also_if_nobody_chose_them() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let mut archives = vec![];
    for name in ["../x", "/x", "a/../x", "C:/x", "TARGET", "target/x"] {
        let path = dir.path().join(format!("{}.zip", archives.len()));
        let mut writer = zip::ZipWriter::new(fs::File::create(&path)?);
        let options = zip::write::FileOptions::<()>::default();
        for name in ["target", name] {
            writer.start_file(name, options)?;
        }
        writer.finish()?;
        archives.push((name, path));
        let path = dir.path().join(format!("{}.tar", archives.len()));
        let mut tar = tar::Builder::new(fs::File::create(&path)?);
        for name in ["target", name] {
            let mut file = tar::Header::new_ustar();
            file.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            file.set_size(0);
            file.set_cksum();
            tar.append(&file, std::io::empty())?;
        }
        tar.finish()?;
        archives.push((name, path));
        let path = dir.path().join(format!("{}.7z", archives.len()));
        let mut writer = sevenz_rust2::ArchiveWriter::create(&path)?;
        for name in ["target", name] {
            let entry = sevenz_rust2::ArchiveEntry::new_file(name);
            writer.push_archive_entry(entry, None::<&[u8]>)?;
        }
        writer.finish()?;
        archives.push((name, path));
        let path = dir.path().join(format!("{}.rar", archives.len()));
        fs::write(&path, empty_rar(&["target", name]))?;
        archives.push((name, path));
    }
    let out = dir.path().join("out");
    for (name, archive) in &archives {
        let job = Job::default();
        let full = extract(archive, &out, &job).unwrap_err();
        let error = extract_selected(archive, &out, &paths(&["target"]), &job);
        let error = error.unwrap_err();
        let (error, full) = (format!("{error:#}"), format!("{full:#}"));
        // The 7Z reader wraps it.
        let wrapped = format!("Other({error:?})");
        assert!(
            full == error || full == wrapped,
            "{name} in {archive:?}: {error}"
        );
        assert!(!out.exists());
    }
    Ok(())
}

/// The files that a visit hands over, which must be those of the folder `full`.
fn visited(archive: &Path, names: Option<&[String]>, job: &Job, temp: &Path) -> Result<Files> {
    let beside = fs::read_dir(archive.parent().unwrap())?.count();
    let mut files = Files::default();
    visit_files(archive, names, job, &mut files)?;
    assert!(files.open.is_none());
    assert_eq!(files.errors, [""; 0], "{archive:?}");
    assert_eq!(fs::read_dir(temp)?.count(), 0);
    assert_eq!(fs::read_dir(archive.parent().unwrap())?.count(), beside);
    Ok(files)
}

#[test]
fn a_visit_gives_the_extracted_bytes_without_a_file() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let locked = room()?;
    let source = input(dir.path())?;
    let mut cases = vec![];
    for path in made(dir.path(), &source, None)? {
        cases.push((path, Job::default()));
    }
    for path in made(locked.path(), &source, Some("a password"))? {
        cases.push((path, protected("a password")?));
    }
    let long = noise(100_000);
    let path = dir.path().join("made.cab");
    fs::write(&path, cab(&[("a", &long), ("sub/b", b"text"), ("c", b"")])?)?;
    cases.push((path, Job::default()));
    for path in rars() {
        cases.push((path, protected("abc")?));
    }
    for (archive, job) in &cases {
        let room = room()?;
        extract(archive, &room.path().join("full"), job)?;
        let expected: BTreeMap<_, _> = tree(&room.path().join("full"))?
            .into_iter()
            .filter(|(_, (data, _))| data.is_some())
            .map(|(name, (data, _))| (name, data))
            .collect();
        let files = visited(archive, None, job, temp)?;
        assert!(files.found == expected, "{archive:?}");
        // One alone, also if it is a copy of another or was built from it.
        // Every key takes a while.
        let most = if job.has_password() { 2 } else { 9 };
        for (name, data) in expected.iter().take(most) {
            let names = [name.clone()];
            let files = visited(archive, Some(&names), job, temp)?;
            assert_eq!(files.found.len(), 1, "{name} in {archive:?}");
            assert!(files.found[name] == *data, "{name} in {archive:?}");
        }
    }
    Ok(())
}

#[test]
fn older_qfold_files_need_a_full_extraction() -> Result<()> {
    let (_guard, temp) = alone();
    let dir = room()?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qfold");
    for version in 1..=6 {
        let archive = fixtures.join(format!("v{version}.qfold"));
        let job = Job::default();
        let full = dir.path().join(format!("full {version}"));
        extract(&archive, &full, &job)?;
        let full = tree(&full)?;
        let (name, _) = full.iter().find(|(_, (data, _))| data.is_some()).unwrap();
        let out = dir.path().join(format!("part {version}"));
        let names = paths(&[name]);
        let result = extract_selected(&archive, &out, &names, &job);
        let alone = visit_files(&archive, Some(&names), &job, &mut Files::default());
        if version >= 5 {
            result?;
            alone?;
        } else {
            assert!(result.unwrap_err().is::<NoIndex>());
            assert!(alone.unwrap_err().is::<NoIndex>());
            assert!(!out.exists());
        }
        let mut files = Files::default();
        visit_files(&archive, None, &job, &mut files)?;
        // Repeated files of v3 and v4, and built ones of v4.
        let unindexed = [0, 0, 1, 2, 0, 0][version - 1];
        assert_eq!(files.unindexed, unindexed, "v{version}");
        assert_eq!(files.errors.len(), unindexed, "{:?}", files.errors);
        for (name, (data, _)) in &full {
            if data.is_some() && (files.found[name].is_some() || unindexed == 0) {
                assert!(files.found[name] == *data, "{name} in v{version}");
            }
        }
        assert_eq!(fs::read_dir(temp)?.count(), 0);
    }
    Ok(())
}

/// Damage in the first of three files. Only what an archive keeps separately
/// can still be read, and nothing wrong is ever given as good.
#[test]
fn a_damaged_file_never_ends_well() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let folder = dir.path().join("in");
    fs::create_dir(&folder)?;
    let data = noise(3 << 20);
    for (i, name) in ["a", "b", "c"].into_iter().enumerate() {
        fs::write(folder.join(name), &data[i << 20..(i + 1) << 20])?;
    }
    let expected = tree(&folder)?;
    let files: Vec<_> = expected
        .iter()
        .map(|(name, (data, _))| (name.as_str(), data.as_deref().unwrap()))
        .collect();
    // TAR, Brotli and .lzma have no checksum of the content.
    let mut archives: Vec<_> = made(dir.path(), &folder, None)?
        .into_iter()
        .filter(|path| {
            let ends = |ext: &Format| path.to_str().unwrap().ends_with(ext.ext());
            !ends(&Format::Brotli) && !ends(&Format::Lzma) && path.extension().unwrap() != "tar"
        })
        .collect();
    archives.push(dir.path().join("made.cab"));
    fs::write(archives.last().unwrap(), cab(&files)?)?;
    let path = dir.path().join("blocks.7z");
    let mut writer = sevenz_rust2::ArchiveWriter::create(&path)?;
    for (name, data) in &files {
        let entry = sevenz_rust2::ArchiveEntry::new_file(name);
        writer.push_archive_entry(entry, Some(*data))?;
    }
    writer.finish()?;
    archives.push(path);
    for archive in archives {
        let mut bytes = fs::read(&archive)?;
        bytes[500_000] ^= 1;
        fs::write(&archive, bytes)?;
        let job = Job::default();
        assert!(test(&archive, &job).is_err(), "{archive:?}");
        let mut files = Files::default();
        let result = visit_files(&archive, None, &job, &mut files);
        for (name, data) in &files.found {
            if let Some(data) = data {
                let name = name.rsplit('/').next().unwrap();
                assert_ne!(name, "a", "{archive:?}");
                assert!(
                    Some(data) == expected[name].0.as_ref(),
                    "{name} {archive:?}"
                );
            }
        }
        let name = archive.file_name().unwrap().to_str().unwrap();
        let single = name.contains(".tar.");
        assert_eq!(result.is_err(), single, "{archive:?}");
        if single {
            assert!(files.found.is_empty(), "{archive:?}");
            continue;
        }
        assert_eq!(files.found.len(), 3, "{archive:?}");
        assert!(files.errors.iter().all(|e| e.starts_with("Reading ")));
        if matches!(name, "made.zip" | "made.qfold" | "blocks.7z") {
            assert_eq!(files.errors.len(), 1, "{archive:?}: {:?}", files.errors);
        }
        // An extraction of the others does not need the damaged one.
        if matches!(name, "made.zip" | "blocks.7z") {
            let last = files.found.keys().last().unwrap().clone();
            let out = dir.path().join(format!("{name} out"));
            extract_selected(&archive, &out, &[last], &job)?;
        }
    }
    Ok(())
}

/// The files that a visit reports as damaged. The others must be right.
fn damaged(archive: &Path, job: &Job, expected: &[(&str, &[u8])]) -> Result<Vec<String>> {
    let mut files = Files::default();
    visit_files(archive, None, job, &mut files)?;
    assert_eq!(files.found.len(), expected.len(), "{archive:?}");
    for (name, data) in expected {
        let found = files.found[*name].as_deref();
        assert!(found.is_none_or(|found| found == *data), "{name}");
    }
    let bad = files.found.into_iter().filter(|(_, data)| data.is_none());
    Ok(bad.map(|(name, _)| name).collect())
}

#[test]
fn damage_in_a_7z_block_ends_with_the_block() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let path = dir.path().join("made.7z");
    let mut writer = sevenz_rust2::ArchiveWriter::create(&path)?;
    writer.set_content_methods(vec![sevenz_rust2::EncoderMethod::COPY.into()]);
    let names = ["a", "b", "c", "d", "e", "f"];
    let files = names.map(|name| (name, name.repeat(100).into_bytes()));
    for block in files.chunks(2) {
        let entry = |(name, _): &(&str, _)| sevenz_rust2::ArchiveEntry::new_file(name);
        let entries = block.iter().map(entry).collect();
        let data = block.iter().map(|(_, data)| (&data[..]).into()).collect();
        writer.push_archive_entries::<&[u8]>(entries, data)?;
    }
    writer.finish()?;
    let files: Vec<_> = files.iter().map(|(n, d)| (*n, &d[..])).collect();
    let whole = fs::read(&path)?;
    // The content begins after 32 bytes.
    for (at, expected) in [(40, &["a", "b"][..]), (340, &["d"])] {
        let mut bytes = whole.clone();
        bytes[at] ^= 1;
        fs::write(&path, bytes)?;
        assert_eq!(damaged(&path, &Job::default(), &files)?, expected);
    }
    Ok(())
}

/// Each file after the damage makes the reader begin again.
#[test]
fn a_visit_of_a_damaged_cab_ends_at_some_point() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let path = dir.path().join("made.cab");
    let names: Vec<_> = (10..40).map(|n| n.to_string()).collect();
    let files: Vec<_> = names.iter().map(|n| (n.as_str(), n.as_bytes())).collect();
    let mut bytes = cab(&files)?;
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&path, bytes)?;
    let mut files = Files::default();
    let error = visit_files(&path, None, &Job::default(), &mut files).unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("after 26 cannot be read"), "{text}");
    assert_eq!(files.errors.len(), 17);
    Ok(())
}

/// A password that opened one file is not wrong for the next.
#[test]
fn a_damaged_file_does_not_ask_for_the_password_again() -> Result<()> {
    use std::io::Write;
    let (_guard, _) = alone();
    let dir = room()?;
    let path = dir.path().join("made.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&path)?);
    let options =
        zip::write::SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "abc");
    let files = [("a", &b"first"[..]), ("b", b"second"), ("c", b"third")];
    for (name, data) in files {
        writer.start_file(name, options)?;
        writer.write_all(data)?;
    }
    writer.finish()?;
    let mut archive = zip::ZipArchive::new(fs::File::open(&path)?)?;
    let start = archive.by_index_raw(1)?.data_start().unwrap() as usize;
    drop(archive);
    let mut bytes = fs::read(&path)?;
    bytes[start + 16] ^= 1; // After the salt, this checks the password.
    fs::write(&path, bytes)?;
    assert_eq!(damaged(&path, &protected("abc")?, &files)?, ["b"]);
    Ok(())
}

/// The checksum is right, but the list promises one more byte.
#[test]
fn a_file_that_is_too_short_never_ends_well() -> Result<()> {
    use std::io::Write;
    let (_guard, _) = alone();
    let dir = room()?;
    let path = dir.path().join("made.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&path)?);
    let files = [("a", &b"first"[..]), ("b", b"second")];
    for (name, data) in files {
        writer.start_file(name, zip::write::SimpleFileOptions::default())?;
        writer.write_all(data)?;
    }
    writer.finish()?;
    let mut bytes = fs::read(&path)?;
    let entry = bytes.windows(4).position(|b| b == b"PK\x01\x02").unwrap();
    assert_eq!(bytes[entry + 24], 5);
    bytes[entry + 24] += 1;
    fs::write(&path, bytes)?;
    assert_eq!(damaged(&path, &Job::default(), &files)?, ["a"]);
    Ok(())
}

/// Small reads several frames at once, also those of the next file.
#[test]
fn damage_in_a_later_frame_spares_the_file_before_it() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let mut data = noise(8 << 20); // A frame for each file.
    data.iter_mut().for_each(|b| *b = b'a' + *b % 16);
    let (first, second) = data.split_at(4 << 20);
    let sources = ["a", "b"].map(|name| dir.path().join(name));
    fs::write(&sources[0], first)?;
    fs::write(&sources[1], second)?;
    let path = dir.path().join("made.qfold");
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    job.options.threads = 4;
    create(&path, &sources, &job)?;
    let mut bytes = fs::read(&path)?;
    let at = bytes.len() - 100_000;
    bytes[at] ^= 1;
    fs::write(&path, bytes)?;
    assert_eq!(damaged(&path, &job, &[("a", first), ("b", second)])?, ["b"]);
    Ok(())
}

/// Takes only the file "b", and stops at the given call.
struct Stops(&'static str, Vec<String>);

impl Stops {
    fn call(&mut self, name: &str) -> Result<()> {
        self.1.push(name.to_owned());
        anyhow::ensure!(self.0 != name, "Enough");
        Ok(())
    }
}

impl Receiver for Stops {
    fn begin(&mut self, entry: &Entry) -> Result<bool> {
        self.call("begin")?;
        Ok(entry.name.ends_with('b'))
    }
    fn data(&mut self, _: &[u8]) -> Result<()> {
        self.call("data")
    }
    fn end(&mut self) -> Result<()> {
        self.call("end")
    }
    fn failed(&mut self, error: anyhow::Error) -> Result<()> {
        Err(error)
    }
}

#[test]
fn the_receiver_can_leave_files_out_and_stop() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let folder = dir.path().join("in");
    fs::create_dir(&folder)?;
    for name in ["a", "b", "c"] {
        fs::write(folder.join(name), name)?;
    }
    let mut archives = made(dir.path(), &folder, None)?;
    let path = dir.path().join("made.cab");
    fs::write(&path, cab(&[("a", b"a"), ("b", b"b"), ("c", b"c")])?)?;
    archives.push(path);
    let path = dir.path().join("links.rar");
    with_links(dir.path())?;
    archives.push(path);
    for archive in archives {
        let rar = archive.extension().unwrap() == "rar";
        let visit = |at| {
            let mut stops = Stops(at, vec![]);
            let result = visit_files(&archive, None, &Job::default(), &mut stops);
            (result, stops.1)
        };
        let (result, calls) = visit("never");
        result?;
        let expected: &[_] = if rar {
            &["begin"]
        } else {
            &["begin", "begin", "data", "end", "begin"]
        };
        assert_eq!(calls, expected, "{archive:?}");
        for at in ["begin", "data", "end"] {
            if rar && at != "begin" {
                continue;
            }
            let (result, calls) = visit(at);
            assert_eq!(result.unwrap_err().to_string(), "Enough");
            assert_eq!(calls.last().unwrap(), at, "{archive:?}");
        }
    }
    Ok(())
}

#[test]
fn a_password_is_needed_only_for_protected_files() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let source = dir.path().join("note");
    fs::write(&source, b"sample")?;
    let mut archives = vec![];
    for ext in ["zip", "7z", "qfold"] {
        let archive = dir.path().join(format!("x.{ext}"));
        create(&archive, std::slice::from_ref(&source), &protected("abc")?)?;
        archives.push((archive, "note"));
    }
    archives.push((rars()[2].clone(), "words.txt"));
    let out = dir.path().join("out");
    for (archive, name) in archives {
        let names = paths(&[name]);
        for result in [
            extract_selected(&archive, &out, &names, &Job::default()),
            visit_files(&archive, None, &Job::default(), &mut Files::default()),
        ] {
            let error = result.unwrap_err();
            assert!(error.is::<PasswordRequired>(), "{archive:?}: {error:#}");
        }
        let wrong = protected("wrong")?;
        for result in [
            extract_selected(&archive, &out, &names, &wrong),
            visit_files(&archive, None, &wrong, &mut Files::default()),
        ] {
            let error = result.unwrap_err();
            assert!(error.is::<PasswordRejected>(), "{archive:?}: {error:#}");
        }
        assert!(!out.exists());
    }
    let archive = dir.path().join("mixed.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&archive)?);
    let plain = zip::write::SimpleFileOptions::default();
    writer.start_file("open", plain)?;
    let locked = plain.with_aes_encryption(zip::AesMode::Aes256, "abc");
    writer.start_file("locked", locked)?;
    writer.finish()?;
    extract_selected(&archive, &out, &paths(&["open"]), &Job::default())?;
    assert_eq!(tree(&out)?.len(), 1);
    Ok(())
}

/// The last name shows that the first ones are not Unicode. No file may go out
/// under a name that changes later.
#[test]
fn a_visit_knows_all_names_before_the_first_file() -> Result<()> {
    let (_guard, _) = alone();
    let dir = room()?;
    let path = dir.path().join("old.tar");
    let mut tar = tar::Builder::new(fs::File::create(&path)?);
    for name in [&b"plain"[..], b"Stra\xe1e", b"Gr\x94\xe1e", b"sch\x94n"] {
        let mut file = tar::Header::new_ustar();
        file.as_mut_bytes()[..name.len()].copy_from_slice(name);
        file.set_size(1);
        file.set_cksum();
        tar.append(&file, &b"x"[..])?;
    }
    tar.finish()?;
    drop(tar);
    let names: Vec<_> = list(&path, &Job::default())?
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(names.len(), 4);
    let mut files = Files::default();
    visit_files(&path, None, &Job::default(), &mut files)?;
    assert!(names.iter().all(|name| files.found.contains_key(name)));
    assert_eq!(files.found.len(), 4);
    let out = dir.path().join("out");
    let last = [names[3].clone()];
    extract_selected(&path, &out, &last, &Job::default())?;
    assert!(tree(&out)?.keys().eq(&last));
    Ok(())
}
