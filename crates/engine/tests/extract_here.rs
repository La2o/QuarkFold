//! Extract next to an archive: what comes out, under which name, and that
//! nothing that is already there changes.
use anyhow::Result;
use quarkfold_engine::{Job, LinkPolicy, Preset, create, extract_here};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const FORMATS: [&str; 4] = ["zip", "7z", "tar.zst", "qfold"];

/// A folder for the inputs and one for the archives.
fn places() -> Result<(tempfile::TempDir, PathBuf, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let (from, to) = (dir.path().join("from"), dir.path().join("to"));
    fs::create_dir(&from)?;
    fs::create_dir(&to)?;
    Ok((dir, from, to))
}

fn write(path: PathBuf, text: &str) -> Result<PathBuf> {
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, text)?;
    Ok(path)
}

fn pack(archive: PathBuf, inputs: &[PathBuf]) -> Result<PathBuf> {
    let mut job = Job::default();
    job.options.preset = Preset::Fast;
    create(&archive, inputs, &job)?;
    Ok(archive)
}

fn here(archive: &Path, name: &str) -> Result<PathBuf> {
    let parent = archive.parent().unwrap();
    let (_, created) = extract_here(archive, parent, name, &Job::default())?;
    assert_eq!(created.parent(), Some(parent));
    Ok(created)
}

/// Every file and folder below, with the text of the files.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_owned()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(dir).unwrap().display().to_string();
            found.push((name.replace('\\', "/"), fs::read(&path).ok()));
            if path.is_dir() {
                open.push(path);
            }
        }
    }
    found.sort();
    found
}

fn names(dir: &Path) -> Vec<String> {
    tree(dir).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn one_item_goes_beside_the_archive_and_several_into_a_folder() -> Result<()> {
    let (_dir, from, to) = places()?;
    write(from.join("photos/sub/a.txt"), "a")?;
    write(from.join("photos/b.txt"), "b")?;
    let file = write(from.join("notes.txt"), "notes")?;
    for ext in FORMATS {
        let folder = to.join(ext);
        fs::create_dir(&folder)?;
        let end = |name: &str| folder.join(format!("{name}.{ext}"));
        let one = pack(end("one"), &[from.join("photos")])?;
        let single = pack(end("single"), std::slice::from_ref(&file))?;
        let several = pack(end("several"), &[from.join("photos"), file.clone()])?;
        let created = here(&one, "one")?;
        assert_eq!(created, folder.join("photos"), "{ext}");
        assert_eq!(names(&created), ["b.txt", "sub", "sub/a.txt"], "{ext}");
        assert_eq!(fs::read(created.join("sub/a.txt"))?, b"a");
        let created = here(&single, "single")?;
        assert_eq!(created, folder.join("notes.txt"), "{ext}");
        assert_eq!(fs::read(&created)?, b"notes");
        let created = here(&several, "several")?;
        assert_eq!(created, folder.join("several"), "{ext}");
        assert_eq!(
            names(&created),
            [
                "notes.txt",
                "photos",
                "photos/b.txt",
                "photos/sub",
                "photos/sub/a.txt"
            ]
        );
        // Three archives, three results and no folder of the engine.
        assert_eq!(fs::read_dir(&folder)?.count(), 6, "{ext}");
    }
    Ok(())
}

#[test]
fn an_empty_archive_becomes_an_empty_folder() -> Result<()> {
    let (_dir, _, to) = places()?;
    let zip = to.join("nothing.zip");
    ZipWriter::new(fs::File::create(&zip)?).finish()?;
    let tar = to.join("blank.tar");
    fs::write(&tar, [0; 1024])?;
    for (archive, name) in [(zip, "nothing"), (tar, "blank")] {
        let created = here(&archive, name)?;
        assert_eq!(created, to.join(name));
        assert_eq!(fs::read_dir(created)?.count(), 0);
    }
    Ok(())
}

#[test]
fn a_taken_name_gets_the_next_number_and_keeps_its_bytes() -> Result<()> {
    let (_dir, from, to) = places()?;
    write(from.join("photos.old/new.txt"), "new")?;
    let file = write(from.join("report.pdf"), "new")?;
    for ext in FORMATS {
        let folder = to.join(ext);
        write(folder.join("photos.old/kept.txt"), "kept")?;
        // A file takes the name of a folder as well.
        write(folder.join("photos.old (2)"), "kept")?;
        write(folder.join("report.pdf"), "kept")?;
        fs::create_dir(folder.join("report (2).pdf"))?;
        write(folder.join("both"), "kept")?;
        write(folder.join("both (2)/kept.txt"), "kept")?;
        let before = tree(&folder);
        let work = tempfile::tempdir_in(&to)?;
        for (inputs, name, third) in [
            (vec![from.join("photos.old")], "one", "photos.old (3)"),
            (vec![file.clone()], "one", "report (3).pdf"),
            (
                vec![from.join("photos.old"), file.clone()],
                "both",
                "both (3)",
            ),
        ] {
            let archive = work.path().join(format!("a.{ext}"));
            pack(archive.clone(), &inputs)?;
            let (_, created) = extract_here(&archive, &folder, name, &Job::default())?;
            assert_eq!(created, folder.join(third), "{ext}");
            assert!(names(&folder).contains(&third.to_owned()));
            fs::remove_file(archive)?;
        }
        assert_eq!(fs::read(folder.join("report (3).pdf"))?, b"new");
        assert_eq!(fs::read(folder.join("photos.old (3)/new.txt"))?, b"new");
        let after = tree(&folder);
        assert!(before.iter().all(|entry| after.contains(entry)), "{ext}");
        assert_eq!(fs::read_dir(&folder)?.count(), 9);
    }
    Ok(())
}

#[test]
fn an_item_can_have_the_name_of_its_archive() -> Result<()> {
    let (_dir, from, to) = places()?;
    let file = write(from.join("data"), "inside")?;
    let archive = pack(to.join("data.zip"), &[file])?;
    assert_eq!(here(&archive, "data")?, to.join("data"));

    // The archive itself has the name that comes out of it.
    let bytes = fs::read(&archive)?;
    let copy = write(from.join("copy/data.zip"), "inside")?;
    let outer = pack(to.join("outer.zip"), &[copy])?;
    assert_eq!(here(&outer, "outer")?, to.join("data (2).zip"));
    assert_eq!(fs::read(&archive)?, bytes);

    write(from.join("more/data/file.txt"), "a")?;
    write(from.join("more/file.txt"), "b")?;
    fs::create_dir(to.join("both"))?;
    let both = pack(
        to.join("both/data.7z"),
        &[from.join("more/data"), from.join("more/file.txt")],
    )?;
    let created = here(&both, "data")?;
    assert_eq!(created, to.join("both/data"));
    assert_eq!(names(&created), ["data", "data/file.txt", "file.txt"]);
    Ok(())
}

#[test]
fn a_link_that_is_left_out_does_not_count() -> Result<()> {
    let (_dir, _, to) = places()?;
    let options = SimpleFileOptions::default();
    let zip = to.join("linked.zip");
    let mut writer = ZipWriter::new(fs::File::create(&zip)?);
    writer.start_file("photos/a.txt", options)?;
    writer.add_symlink("shortcut", "photos/a.txt", options)?;
    writer.finish()?;
    let tar = to.join("linked.tar");
    let mut writer = tar::Builder::new(fs::File::create(&tar)?);
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o644);
    header.set_size(0);
    writer.append_data(&mut header, "photos/a.txt", &[][..])?;
    header.set_entry_type(tar::EntryType::Symlink);
    writer.append_link(&mut header, "shortcut", "photos/a.txt")?;
    writer.into_inner()?;
    let before = tree(&to);
    for archive in [&zip, &tar] {
        assert!(here(archive, "linked").is_err());
        assert_eq!(tree(&to), before, "a refused link leaves nothing");
    }
    for (archive, created) in [(zip, "photos"), (tar, "photos (2)")] {
        let mut job = Job::default();
        job.options.links = LinkPolicy::Skip;
        let (_, path) = extract_here(&archive, &to, "linked", &job)?;
        assert_eq!(path, to.join(created));
        assert_eq!(names(&path), ["a.txt"]);
        assert_eq!(job.skipped_links(), [PathBuf::from("shortcut")]);
    }
    Ok(())
}

#[test]
fn damage_and_a_missing_folder_leave_nothing() -> Result<()> {
    let (_dir, from, to) = places()?;
    write(from.join("photos/a.txt"), &"some text ".repeat(9000))?;
    write(from.join("photos/b.txt"), &"other text ".repeat(9000))?;
    for ext in FORMATS {
        let archive = pack(to.join(format!("bad.{ext}")), &[from.join("photos")])?;
        let bytes = fs::read(&archive)?;
        for damage in [bytes.len() / 3, bytes.len() / 2, bytes.len() - 20] {
            let mut bytes = bytes.clone();
            let end = (damage + 16).min(bytes.len());
            bytes[damage..end].iter_mut().for_each(|b| *b ^= 0x5a);
            fs::write(&archive, bytes)?;
            let before = tree(&to);
            assert!(here(&archive, "bad").is_err(), "{ext} at {damage}");
            assert_eq!(tree(&to), before, "{ext} at {damage}");
        }
        fs::write(&archive, &bytes)?;
        let gone = to.join("gone");
        let error = extract_here(&archive, &gone, "bad", &Job::default()).unwrap_err();
        assert!(error.to_string().contains("gone"), "{error}");
        assert!(!gone.exists());
    }
    Ok(())
}

#[test]
fn moved_items_keep_their_dates() -> Result<()> {
    let (_dir, from, to) = places()?;
    let file = write(from.join("photos/a.txt"), "a")?;
    let date = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let times = fs::FileTimes::new().set_modified(date);
    fs::File::options()
        .write(true)
        .open(&file)?
        .set_times(times)?;
    let folder = from.join("photos");
    fs::set_times(&folder, times)?;
    for ext in ["zip", "7z", "tar.zst"] {
        let archive = pack(to.join(format!("a.{ext}")), std::slice::from_ref(&folder))?;
        let created = here(&archive, "a")?;
        assert_eq!(created.metadata()?.modified()?, date, "{ext}");
        assert_eq!(created.join("a.txt").metadata()?.modified()?, date);
        let archive = pack(to.join(format!("b.{ext}")), std::slice::from_ref(&file))?;
        assert_eq!(here(&archive, "b")?.metadata()?.modified()?, date, "{ext}");
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_moved_file_keeps_its_download_mark() -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    let (_dir, from, to) = places()?;
    let file = write(from.join("setup.txt"), "a")?;
    let archive = pack(to.join("a.zip"), &[file])?;
    let mark = |path: &Path| PathBuf::from(format!("{}:Zone.Identifier", path.display()));
    fs::write(mark(&archive), "[ZoneTransfer]\r\nZoneId=3\r\n")?;
    let created = here(&archive, "a")?;
    let text = fs::read_to_string(mark(&created))?;
    assert_eq!(text, "[ZoneTransfer]\r\nZoneId=3\r\n");
    // Neither hidden nor marked as temporary.
    assert_eq!(created.metadata()?.file_attributes() & 0x102, 0);
    Ok(())
}

#[test]
fn long_names_make_room_for_the_number() -> Result<()> {
    let (_dir, from, to) = places()?;
    let inputs = [write(from.join("a"), "a")?, write(from.join("b"), "b")?];
    let archive = pack(to.join("a.zip"), &inputs)?;
    let name = "n".repeat(255);
    assert_eq!(here(&archive, &name)?, to.join(&name));
    let second = "n".repeat(251) + " (2)";
    assert_eq!(here(&archive, &name)?, to.join(second));
    Ok(())
}
