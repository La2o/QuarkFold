use quarkfold_engine::{
    Changes, Edits, FileStamp, Job, LinkPolicy, PasswordRequired, QfoldMode, changes, create, edit,
    edit_in_place, extract, list,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

type Result<T = ()> = anyhow::Result<T>;
/// The content, or nothing for a folder, and the date in seconds.
type Tree = BTreeMap<String, (Option<Vec<u8>>, u64)>;

fn tree(root: &Path) -> Result<Tree> {
    let mut found = Tree::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for item in fs::read_dir(folder)? {
            let path = item?.path();
            let meta = path.metadata()?;
            let name = path.strip_prefix(root)?.to_str().unwrap();
            let name = name.replace('\\', "/");
            let time = meta.modified()?.duration_since(UNIX_EPOCH)?.as_secs();
            let bytes = if meta.is_dir() {
                folders.push(path);
                None
            } else {
                Some(fs::read(path)?)
            };
            found.insert(name, (bytes, time));
        }
    }
    Ok(found)
}

fn date(path: &Path, seconds: f64) -> Result {
    let time = UNIX_EPOCH + Duration::from_secs_f64(seconds);
    fs::set_times(path, fs::FileTimes::new().set_modified(time))?;
    Ok(())
}

/// Dates with fractions, which the archive does not hold.
fn write(root: &Path, files: &[(&str, &str)]) -> Result {
    for (i, (name, text)) in files.iter().enumerate() {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, text)?;
        date(&path, 1_600_000_000.75 + i as f64)?;
    }
    Ok(())
}

fn contents(archive: &Path, job: &Job) -> Result<Tree> {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("out");
    extract(archive, &out, job)?;
    tree(&out)
}

/// Update the archive and compare it with a new one of the same sources.
fn update(archive: &Path, sources: &[PathBuf], job: &Job) -> Result<Changes> {
    let found = changes(archive, sources, job)?;
    let dir = tempfile::tempdir()?;
    let fresh = dir.path().join("fresh.qfold");
    create(&fresh, sources, job)?;
    let backup = dir.path().join("before.qfold");
    let output = dir.path().join("updated.qfold");
    edit(archive, &output, &found.edits(true), job)?;
    assert!(!job.unpacked());
    assert!(contents(&output, job)? == contents(&fresh, job)?);
    fs::rename(archive, backup)?;
    fs::copy(output, archive)?;
    let again = changes(archive, sources, job)?;
    assert!(again.is_empty(true), "{:?}", again.changed);
    Ok(found)
}

fn sorted(names: &[String]) -> Vec<&str> {
    let mut names: Vec<_> = names.iter().map(String::as_str).collect();
    names.sort();
    names
}

const FILES: &[(&str, &str)] = &[
    ("data/deleted.txt", "deleted"),
    ("data/folder/inside.txt", "inside"),
    ("data/folder/more/deep.txt", "deep"),
    ("data/gone/one.txt", "one"),
    ("data/gone/two.txt", "two"),
    ("data/longer.txt", "short"),
    ("data/same.txt", "same"),
    ("data/swapped.txt", "swapped"),
    ("data/touched.txt", "touched"),
];

#[test]
fn an_update_equals_a_new_archive_of_the_folder() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let data = dir.path().join("data");
    write(dir.path(), FILES)?;
    fs::create_dir(data.join("empty"))?;
    let archive = dir.path().join("backup.qfold");
    let sources = [data.clone()];
    create(&archive, &sources, &job)?;
    let old = contents(&archive, &job)?;
    let found = changes(&archive, &sources, &job)?;
    assert!(found.is_empty(true));
    assert_eq!(found.unchanged, FILES.len() + 5);

    write(&data, &[("longer.txt", "much longer"), ("new/a.txt", "a")])?;
    fs::create_dir(data.join("new/empty"))?;
    date(&data.join("touched.txt"), 1_650_000_000.)?;
    fs::remove_file(data.join("deleted.txt"))?;
    fs::remove_dir_all(data.join("gone"))?;
    // A folder becomes a file and the reverse.
    fs::remove_dir_all(data.join("folder"))?;
    fs::write(data.join("folder"), b"a file now")?;
    fs::remove_file(data.join("swapped.txt"))?;
    write(&data, &[("swapped.txt/inside.txt", "a folder now")])?;
    date(&data.join("empty"), 1_660_000_000.)?;
    date(&data, 1_670_000_000.)?;

    // Without the removal, only what is gone stays.
    let found = changes(&archive, &sources, &job)?;
    let kept = dir.path().join("kept.qfold");
    edit(&archive, &kept, &found.edits(false), &job)?;
    let mut expected = tree(dir.path())?;
    expected.retain(|name, _| name.starts_with("data"));
    for name in [
        "data/deleted.txt",
        "data/gone",
        "data/gone/one.txt",
        "data/gone/two.txt",
    ] {
        expected.insert(name.into(), old[name].clone());
    }
    assert!(contents(&kept, &job)? == expected);

    let found = update(&archive, &sources, &job)?;
    assert_eq!(
        sorted(&found.added),
        [
            "data/new",
            "data/new/a.txt",
            "data/new/empty",
            "data/swapped.txt/inside.txt"
        ]
    );
    assert_eq!(
        sorted(&found.changed),
        [
            "data/folder",
            "data/folder/inside.txt",
            "data/folder/more",
            "data/folder/more/deep.txt",
            "data/longer.txt",
            "data/swapped.txt",
            "data/touched.txt"
        ]
    );
    assert_eq!(
        sorted(&found.removed),
        [
            "data/deleted.txt",
            "data/gone",
            "data/gone/one.txt",
            "data/gone/two.txt"
        ]
    );
    assert_eq!(found.unchanged, 3);
    Ok(())
}

#[test]
fn protected_archives_are_updated_and_stay_protected() -> Result {
    let dir = tempfile::tempdir()?;
    write(dir.path(), FILES)?;
    let sources = [dir.path().join("data")];
    let archive = dir.path().join("backup.qfold");
    let output = dir.path().join("updated.qfold");
    let mut job = Job::default();
    job.set_password("test password".into())?;
    create(&archive, &sources, &job)?;
    fs::write(sources[0].join("same.txt"), b"changed")?;
    let error = changes(&archive, &sources, &Job::default()).err().unwrap();
    assert!(error.is::<PasswordRequired>(), "{error:#}");
    let found = changes(&archive, &sources, &job)?;
    assert_eq!(found.changed, ["data/same.txt"]);
    edit(&archive, &output, &found.edits(true), &job)?;
    assert!(!job.unpacked());
    assert!(list(&output, &Job::default()).is_err());
    let same = &contents(&output, &job)?["data/same.txt"];
    assert_eq!(same.0.as_deref(), Some(&b"changed"[..]));
    Ok(())
}

#[test]
fn an_update_in_place_can_compress_everything_again() -> Result {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("data");
    write(dir.path(), FILES)?;
    let archive = dir.path().join("backup.qfold");
    let job = Job::default();
    create(&archive, std::slice::from_ref(&data), &job)?;
    let stamp = FileStamp::of(&archive)?;
    fs::remove_dir_all(data.join("folder/more"))?;
    write(&data, &[("same.txt", "changed")])?;
    date(&data.join("folder"), 1_650_000_000.)?;
    date(&data, 1_660_000_000.)?;
    let edits = Edits {
        recompress: true,
        ..changes(&archive, std::slice::from_ref(&data), &job)?.edits(true)
    };
    let backup = dir.path().join("before.qfold");
    edit_in_place(&archive, &backup, &edits, &stamp, &job)?;
    assert!(job.unpacked());
    let fresh = dir.path().join("fresh.qfold");
    create(&fresh, &[data], &job)?;
    assert!(contents(&archive, &job)? == contents(&fresh, &job)?);
    Ok(())
}

#[test]
fn names_that_differ_in_case_only_follow_the_folder() -> Result {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("data");
    write(dir.path(), FILES)?;
    let archive = dir.path().join("backup.qfold");
    let sources = [data.clone()];
    create(&archive, &sources, &Job::default())?;
    let rename = |from: &str, to: &str| -> Result {
        fs::rename(data.join(from), data.join("temporary"))?;
        fs::rename(data.join("temporary"), data.join(to))?;
        Ok(())
    };
    rename("same.txt", "Same.TXT")?;
    rename("folder", "Folder")?;
    rename("Folder/more", "Folder/More")?;
    fs::remove_file(data.join("Folder/inside.txt"))?;
    write(&data, &[("Folder/More/new.txt", "new")])?;

    // What is gone moves along with its folder.
    let found = changes(&archive, &sources, &Job::default())?;
    let kept = dir.path().join("kept.qfold");
    edit(&archive, &kept, &found.edits(false), &Job::default())?;
    let kept = contents(&kept, &Job::default())?;
    assert!(kept.contains_key("data/Folder/inside.txt"));
    assert_eq!(kept.len(), FILES.len() + 5);

    let found = update(&archive, &sources, &Job::default())?;
    assert_eq!(found.added, ["data/Folder/More/new.txt"]);
    assert_eq!(found.removed, ["data/folder/inside.txt"]);
    assert_eq!(
        sorted(&found.changed),
        ["data/Folder", "data/Folder/More", "data/Same.TXT"]
    );
    Ok(())
}

#[test]
fn content_is_compared_on_request() -> Result {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("data");
    // Whole and partial references, and files in shared and in several blocks.
    let mut x = 1u64;
    let mut noise = |n: usize| -> String {
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            char::from(b' ' + (x >> 40) as u8 % 95)
        };
        (0..n).map(|_| next()).collect()
    };
    let long = noise(3 << 20);
    let near = format!("{}{}{}", &long[..1 << 20], noise(70_000), &long[1 << 20..]);
    let files = [
        ("data/copy.bin", &*long),
        ("data/empty", ""),
        ("data/long.bin", &*long),
        ("data/near.bin", &*near),
        ("data/one.txt", "one"),
        ("data/two.txt", "two"),
    ];
    write(dir.path(), &files)?;
    let archive = dir.path().join("backup.qfold");
    let sources = [data];
    let mut job = Job::default();
    job.options.thorough = true;
    create(&archive, &sources, &job)?;
    job.options.compare_contents = true;
    assert!(changes(&archive, &sources, &job)?.is_empty(true));
    for (i, (name, text)) in files.iter().enumerate() {
        let Some(at) = text.len().checked_sub(1) else {
            continue;
        };
        let path = dir.path().join(name);
        fs::write(&path, format!("{}~", &text[..at]))?;
        date(&path, 1_600_000_000.25 + i as f64)?;
        job.options.compare_contents = false;
        assert!(changes(&archive, &sources, &job)?.is_empty(true));
        job.options.compare_contents = true;
        let found = changes(&archive, &sources, &job)?;
        assert_eq!(found.changed, [*name]);
        update(&archive, &sources, &job)?;
    }
    Ok(())
}

#[test]
fn a_folder_stands_for_the_top_of_the_archive_or_holds_it() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let data = dir.path().join("data");
    write(dir.path(), FILES)?;
    let archive = dir.path().join("backup.qfold");
    create(&archive, std::slice::from_ref(&data), &job)?;
    let moved = dir.path().join("moved");
    fs::rename(&data, &moved)?;
    let error = changes(&archive, std::slice::from_ref(&data), &job).err();
    assert!(format!("{:#}", error.unwrap()).contains("data"));
    assert!(changes(&archive, &[], &job).is_err());
    assert!(changes(&archive, std::slice::from_ref(&moved), &job)?.is_empty(true));
    fs::write(moved.join("same.txt"), b"changed")?;
    let found = changes(&archive, std::slice::from_ref(&moved), &job)?;
    assert_eq!(found.changed, ["data/same.txt"]);
    let output = dir.path().join("updated.qfold");
    edit(&archive, &output, &found.edits(true), &job)?;
    let same = &contents(&output, &job)?["data/same.txt"];
    assert_eq!(same.0.as_deref(), Some(&b"changed"[..]));

    // Several entries at the top.
    let parts = ["folder", "gone", "same.txt"].map(|name| moved.join(name));
    let archive = dir.path().join("parts.qfold");
    create(&archive, &parts, &job)?;
    for sources in [std::slice::from_ref(&moved), &parts] {
        assert!(changes(&archive, sources, &job)?.is_empty(true));
    }
    let error = changes(&archive, &parts[..2], &job).err().unwrap();
    assert!(format!("{error:#}").contains("same.txt"), "{error:#}");
    // What the archive never held is only mentioned.
    fs::write(moved.join("new.txt"), b"new")?;
    let inside = moved.join("inside.qfold");
    fs::copy(&archive, &inside)?;
    let found = changes(&inside, std::slice::from_ref(&moved), &job)?;
    assert!(found.is_empty(true));
    let mut others = FILES.iter().filter_map(|(name, _)| {
        let name = name.strip_prefix("data/")?;
        (!name.contains('/') && name != "same.txt").then_some(name)
    });
    assert!(others.all(|name| found.not_compared.iter().any(|n| n == name)));
    assert_eq!(found.not_compared.len(), 5);
    assert!(found.not_compared.contains(&"new.txt".into()));
    fs::remove_dir_all(moved.join("gone"))?;
    for sources in [std::slice::from_ref(&moved), &parts] {
        let error = changes(&archive, sources, &job).err().unwrap();
        assert!(format!("{error:#}").contains("gone"), "{error:#}");
    }
    Ok(())
}

#[test]
fn an_empty_folder_does_not_count_as_everything_deleted() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    write(dir.path(), FILES)?;
    let data = dir.path().join("data");
    let parts = [data.join("folder"), data.join("same.txt")];
    let whole = dir.path().join("whole.qfold");
    let several = dir.path().join("several.qfold");
    create(&whole, std::slice::from_ref(&data), &job)?;
    create(&several, &parts, &job)?;
    let empty = |path: &Path| -> Result {
        fs::remove_dir_all(path)?;
        fs::create_dir(path)?;
        Ok(())
    };
    empty(&parts[0])?;
    let refused = |archive: &Path, sources: &[PathBuf]| {
        let error = changes(archive, sources, &job).err().unwrap();
        assert!(format!("{error:#}").contains("is empty"), "{error:#}");
    };
    refused(&several, std::slice::from_ref(&data));
    refused(&several, &parts);
    // Folders below the chosen one can lose all their files.
    let sources = [data.clone()];
    assert_eq!(changes(&whole, &sources, &job)?.removed.len(), 3);
    empty(&data)?;
    refused(&whole, &sources);

    let archive = dir.path().join("empty.qfold");
    create(&archive, &sources, &job)?;
    assert!(changes(&archive, &sources, &job)?.is_empty(true));
    Ok(())
}

#[test]
fn the_folder_around_the_right_one_is_refused() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let parent = dir.path().join("parent");
    write(&parent, FILES)?;
    let archive = dir.path().join("backup.qfold");
    create(&archive, &[parent.join("data")], &job)?;
    let error = changes(&archive, &[parent], &job).err();
    let error = format!("{:#}", error.unwrap());
    assert!(error.contains("contains one called data"), "{error}");
    Ok(())
}

#[test]
fn other_archives_and_archives_in_the_folder_are_refused() -> Result {
    let dir = tempfile::tempdir()?;
    write(dir.path(), FILES)?;
    let sources = [dir.path().join("data")];
    let mut job = Job::default();
    let inside = sources[0].join("inside.qfold");
    let outside = dir.path().join("outside.qfold");
    create(&outside, &sources, &job)?;
    fs::copy(&outside, &inside)?;
    assert!(changes(&inside, &sources, &job).is_err());
    fs::remove_file(inside)?;
    job.options.qfold_mode = QfoldMode::Indexed;
    for name in ["old.qfold", "other.zip", "other.7z"] {
        if name != "old.qfold" {
            job.options.qfold_mode = QfoldMode::Auto;
        }
        let archive = dir.path().join(name);
        create(&archive, &sources, &job)?;
        let error = changes(&archive, &sources, &job).err().unwrap();
        assert!(format!("{error:#}").contains("another format"), "{error:#}");
    }
    job.cancel();
    assert!(changes(&outside, &sources, &job).is_err());
    Ok(())
}

#[test]
fn folders_without_an_entry_are_stored_with_the_next_change() -> Result {
    let dir = tempfile::tempdir()?;
    write(dir.path(), FILES)?;
    let data = dir.path().join("data");
    let sources = [data.clone()];
    let first = dir.path().join("first.qfold");
    let archive = dir.path().join("backup.qfold");
    let job = Job::default();
    create(&first, &sources, &job)?;
    write(&data, &[("a/b/new.txt", "new")])?;
    let edits = Edits {
        add_as: vec![(data.join("a/b/new.txt"), "data/a/b/new.txt".into())],
        ..Edits::default()
    };
    edit(&first, &archive, &edits, &job)?;
    assert!(!list(&archive, &job)?.iter().any(|e| e.name == "data/a/b"));
    let found = changes(&archive, &sources, &job)?;
    assert!(found.is_empty(true), "{:?}", found.added);
    fs::write(data.join("same.txt"), b"changed")?;
    let found = update(&archive, &sources, &job)?;
    assert_eq!(found.changed, ["data/same.txt"]);
    Ok(())
}

/// A symbolic link on Unix and a junction on Windows, which needs no rights.
fn link(target: &Path, path: &Path) -> Result {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, path)?;
    #[cfg(windows)]
    {
        let done = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command",
                   "New-Item -ItemType Junction -Path $env:QF_LINK -Target $env:QF_TARGET -ErrorAction Stop | Out-Null"])
            .env("QF_LINK", path)
            .env("QF_TARGET", target)
            .output()?;
        assert!(done.status.success(), "{done:?}");
    }
    Ok(())
}

#[test]
fn links_are_reported_and_never_count_as_deleted() -> Result {
    let dir = tempfile::tempdir()?;
    write(dir.path(), FILES)?;
    let data = dir.path().join("data");
    let sources = [data.clone()];
    let archive = dir.path().join("backup.qfold");
    let mut job = Job::default();
    create(&archive, &sources, &job)?;
    let moved = dir.path().join("moved");
    fs::rename(data.join("gone"), &moved)?;
    link(&moved, &data.join("gone"))?;
    fs::remove_file(data.join("deleted.txt"))?;
    let error = changes(&archive, &sources, &job).err().unwrap();
    assert!(format!("{error:#}").contains("gone"), "{error:#}");
    job.options.links = LinkPolicy::Skip;
    let found = changes(&archive, &sources, &job)?;
    assert_eq!(found.skipped_links.len(), 1);
    assert!(found.skipped_links[0].ends_with("data/gone"));
    assert_eq!(found.removed, ["data/deleted.txt"]);
    let output = dir.path().join("updated.qfold");
    edit(&archive, &output, &found.edits(true), &job)?;
    let names = contents(&output, &job)?;
    assert!(names.contains_key("data/gone/one.txt") && !names.contains_key("data/deleted.txt"));

    // A file that becomes a link after the comparison keeps its copy too.
    for name in ["longer.txt", "same.txt"] {
        fs::write(data.join(name), b"changed")?;
    }
    let found = changes(&archive, &sources, &job)?;
    assert_eq!(found.changed, ["data/longer.txt", "data/same.txt"]);
    fs::remove_file(data.join("same.txt"))?;
    link(&moved, &data.join("same.txt"))?;
    let refused = dir.path().join("refused.qfold");
    let error = edit(&archive, &refused, &found.edits(false), &job).unwrap_err();
    assert!(format!("{error:#}").contains("is a link"), "{error:#}");
    assert!(!refused.exists());

    // A link in place of the folder itself would leave nothing to compare.
    let place = dir.path().join("place");
    link(&data, &place)?;
    let error = changes(&archive, &[place], &job).err().unwrap();
    assert!(format!("{error:#}").contains("is a link"), "{error:#}");
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_file_in_use_is_named() -> Result {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let data = dir.path().join("data");
    fs::create_dir(&data)?;
    let sources = [data.clone()];
    // Small, larger and possibly equal files are opened in different places.
    for size in [10, 70_000, 3_000_000] {
        for twin in [false, true] {
            fs::write(data.join("held.bin"), vec![7; size])?;
            fs::write(data.join("other.bin"), vec![7; size + usize::from(!twin)])?;
            let held = fs::File::options()
                .read(true)
                .share_mode(0)
                .open(data.join("held.bin"))?;
            let archive = dir.path().join(format!("{size}-{twin}.qfold"));
            let error = create(&archive, &sources, &job).err().unwrap();
            assert!(
                format!("{error:#}").contains("held.bin"),
                "{size} {twin}: {error:#}"
            );
            drop(held);
        }
    }
    Ok(())
}
