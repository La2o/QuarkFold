use quarkfold_engine::{
    Edits, FileStamp, Job, create, discard_backup, edit, edit_in_place, extract, list,
    recovery::{self, Amount, RepairData, Verdict},
    undo_edit,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T = ()> = anyhow::Result<T>;

fn names(archive: &Path, job: &Job) -> Result<Vec<String>> {
    let mut names: Vec<_> = list(archive, job)?.into_iter().map(|e| e.name).collect();
    names.sort();
    Ok(names)
}

fn files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = fs::read_dir(folder)?
        .map(|item| Ok(item?.path()))
        .collect::<Result<Vec<_>>>()?;
    files.sort();
    Ok(files)
}

fn remove(name: &str) -> Edits {
    Edits {
        remove: vec![name.into()],
        ..Edits::default()
    }
}

/// An archive of `docs/a` and `docs/b`.
fn sample(root: &Path, name: &str, job: &Job) -> Result<PathBuf> {
    let docs = root.join("source/docs");
    fs::create_dir_all(&docs)?;
    fs::write(docs.join("a"), b"first")?;
    fs::write(docs.join("b"), b"second")?;
    let folder = root.join("archives");
    fs::create_dir_all(&folder)?;
    let archive = folder.join(name);
    create(&archive, &[docs], job)?;
    Ok(archive)
}

#[test]
fn edits_in_place_keep_the_previous_archive_and_can_be_undone() -> Result {
    for extension in ["qfold", "7z", "zip"] {
        for password in [None, Some("test password")] {
            let dir = tempfile::tempdir()?;
            let mut job = Job::default();
            if let Some(password) = password {
                job.set_password(password.into())?;
            }
            let archive = sample(dir.path(), &format!("Photos.{extension}"), &job)?;
            let backup = archive.with_file_name(format!("Photos - before edit.{extension}"));
            let before = fs::read(&archive)?;
            let old = FileStamp::of(&archive)?;
            let new = dir.path().join("new");
            fs::write(&new, b"third")?;
            let changes = Edits {
                add_as: vec![(new, "docs/c".into())],
                ..remove("docs/a")
            };
            let summary = edit_in_place(&archive, &backup, &changes, &old, &job)?;
            assert_eq!(files(archive.parent().unwrap())?, [&*backup, &*archive]);
            assert!(fs::read(&backup)? == before);
            assert_eq!(fs::metadata(&archive)?.len(), summary.packed);
            let out = dir.path().join("out");
            assert_eq!(extract(&archive, &out, &job)?, summary);
            assert_eq!(names(&archive, &job)?, ["docs", "docs/b", "docs/c"]);
            assert_eq!(fs::read(out.join("docs/c"))?, b"third");
            if password.is_some() {
                let out = dir.path().join("refused");
                assert!(extract(&archive, &out, &Job::default()).is_err());
            }

            assert!(undo_edit(&archive, &backup, &old).is_err());
            undo_edit(&archive, &backup, &FileStamp::of(&archive)?)?;
            assert!(fs::read(&archive)? == before);
            assert_eq!(FileStamp::of(&archive)?, old);
            assert_eq!(files(archive.parent().unwrap())?, [archive]);
        }
    }
    Ok(())
}

const FITS: Verdict = Verdict::Undamaged {
    records_damaged: false,
};

#[test]
fn recovery_records_are_renewed_and_stay_with_their_version() -> Result {
    for (extension, password) in [
        ("qfold", Some("test password")),
        ("7z", None),
        ("zip", None),
    ] {
        let dir = tempfile::tempdir()?;
        let mut job = Job::default();
        if let Some(password) = password {
            job.set_password(password.into())?;
        }
        let archive = sample(dir.path(), &format!("Photos.{extension}"), &job)?;
        let backup = archive.with_file_name(format!("Photos - before edit.{extension}"));
        let [records, kept] = [&archive, &backup].map(|path| recovery::beside(path));
        recovery::create_with(&archive, &records, Amount::Strong, &job)?;
        let before = [&archive, &records].map(|path| fs::read(path).unwrap());
        let stamp = FileStamp::of(&archive)?;
        edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
        let size = fs::metadata(&records)?.len();
        assert_eq!(job.repair_data(), Some(RepairData::Saved(size)));
        assert_eq!(recovery::belonging(&archive)?, Some(Amount::Strong));
        assert_eq!(recovery::check(&archive, &records, &job)?, FITS);
        assert_eq!(recovery::check(&backup, &kept, &job)?, FITS);
        assert_eq!(files(archive.parent().unwrap())?.len(), 4);

        // The new ones repair the new archive.
        let good = fs::read(&archive)?;
        let mut bad = good.clone();
        let middle = bad.len() / 2;
        bad[middle] ^= 0xff;
        let [damaged, repaired] = ["bad", "good"].map(|name| dir.path().join(name));
        fs::write(&damaged, bad)?;
        recovery::repair(&damaged, &records, &repaired, &job)?;
        assert!(fs::read(&repaired)? == good);

        undo_edit(&archive, &backup, &FileStamp::of(&archive)?)?;
        assert!(before == [&archive, &records].map(|path| fs::read(path).unwrap()));
        assert_eq!(files(archive.parent().unwrap())?, [&*archive, &*records]);

        let stamp = FileStamp::of(&archive)?;
        edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
        discard_backup(&backup, &stamp)?;
        assert_eq!(files(archive.parent().unwrap())?, [&*archive, &*records]);
        assert_eq!(recovery::check(&archive, &records, &job)?, FITS);
    }
    Ok(())
}

#[test]
fn other_files_with_the_name_of_records_stay_untouched() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.zip", &job)?;
    let backup = archive.with_file_name("backup.zip");
    let [records, kept] = [&archive, &backup].map(|path| recovery::beside(path));
    let other = dir.path().join("other");
    fs::write(&other, [7; 5000])?;
    let foreign = dir.path().join("other.qfr");
    recovery::create(&other, &foreign, &job)?;
    for bytes in [fs::read(&foreign)?, b"a note".to_vec(), Vec::new()] {
        fs::write(&records, &bytes)?;
        fs::write(&kept, &bytes)?;
        assert_eq!(recovery::belonging(&archive)?, None);
        let old = FileStamp::of(&archive)?;
        edit_in_place(&archive, &backup, &remove("docs/a"), &old, &job)?;
        assert_eq!(job.repair_data(), None);
        undo_edit(&archive, &backup, &FileStamp::of(&archive)?)?;
        edit_in_place(&archive, &backup, &remove("docs/a"), &old, &job)?;
        discard_backup(&backup, &old)?;
        assert_eq!(files(archive.parent().unwrap())?.len(), 3);
        assert!(fs::read(&records)? == bytes && fs::read(&kept)? == bytes);
        fs::remove_file(&archive)?;
        sample(dir.path(), "a.zip", &job)?;
    }

    // The place for the present records is taken.
    fs::remove_file(&records)?;
    recovery::create(&archive, &records, &job)?;
    let before = fs::read(&archive)?;
    let stamp = FileStamp::of(&archive)?;
    let error = edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job).unwrap_err();
    assert!(format!("{error:#}").contains("backup.zip.qfr"), "{error:#}");
    assert!(fs::read(&archive)? == before && fs::read(&kept)?.is_empty());
    assert_eq!(files(archive.parent().unwrap())?.len(), 3);
    Ok(())
}

#[test]
fn old_records_are_replaced_by_new_ones() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.zip", &job)?;
    let backup = archive.with_file_name("backup.zip");
    let [records, kept] = [&archive, &backup].map(|path| recovery::beside(path));
    // The start is all that tells whose records of version 1 these are.
    let mut old = b"QFR1\r\n\x1a\n".to_vec();
    old.extend(fs::metadata(&archive)?.len().to_le_bytes());
    fs::write(&records, &old)?;
    let stamp = FileStamp::of(&archive)?;
    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    assert_eq!(recovery::check(&archive, &records, &job)?, FITS);
    assert!(fs::read(&kept)? == old);
    Ok(())
}

#[cfg(windows)]
#[test]
fn records_in_use_stop_the_edit_before_anything_changes() -> Result {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.zip", &job)?;
    let backup = archive.with_file_name("backup.zip");
    let [records, kept] = [&archive, &backup].map(|path| recovery::beside(path));
    recovery::create(&archive, &records, &job)?;
    let stamp = FileStamp::of(&archive)?;
    // Others may read and write, but not delete.
    let hold = |path: &Path| fs::File::options().read(true).share_mode(3).open(path);
    let open = hold(&records)?;
    let error = edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job).unwrap_err();
    assert!(format!("{error:#}").contains("a.zip.qfr"), "{error:#}");
    assert_eq!(files(archive.parent().unwrap())?, [&*archive, &*records]);
    assert_eq!(FileStamp::of(&archive)?, stamp);
    drop(open);

    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    let edited = FileStamp::of(&archive)?;
    for held in [&records, &kept] {
        let open = hold(held)?;
        assert!(undo_edit(&archive, &backup, &edited).is_err());
        drop(open);
        assert_eq!(files(archive.parent().unwrap())?.len(), 4);
        assert_eq!(recovery::check(&archive, &records, &job)?, FITS);
    }
    let open = hold(&kept)?;
    assert!(discard_backup(&backup, &stamp).is_err());
    drop(open);
    discard_backup(&backup, &stamp)?;
    assert_eq!(files(archive.parent().unwrap())?, [&*archive, &*records]);
    Ok(())
}

#[test]
fn refused_edits_leave_the_archive_and_no_other_file() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let folder = archive.parent().unwrap();
    let backup = folder.join("backup.qfold");
    let before = fs::read(&archive)?;
    let stamp = FileStamp::of(&archive)?;
    let refuse = |changes: &Edits, stamp: &FileStamp, reason: &str| -> Result {
        let count = files(folder)?.len();
        let error = edit_in_place(&archive, &backup, changes, stamp, &job).unwrap_err();
        assert!(format!("{error:#}").contains(reason), "{error:#}");
        assert!(fs::read(&archive)? == before);
        assert_eq!(files(folder)?.len(), count);
        Ok(())
    };
    let other = FileStamp::of(&dir.path().join("source/docs/a"))?;
    refuse(&remove("docs/a"), &other, "has changed")?;
    refuse(&remove("docs/x"), &stamp, "Missing archive path")?;
    refuse(&Edits::default(), &stamp, "at least one change")?;
    fs::write(&backup, b"another file")?;
    refuse(&remove("docs/a"), &stamp, "already exists")?;
    assert_eq!(fs::read(&backup)?, b"another file");
    fs::remove_file(&backup)?;

    // A name that cannot work is noticed before the edit, which would fail too.
    let long = folder.join("x".repeat(260));
    let error = edit_in_place(&archive, &long, &remove("docs/x"), &stamp, &job).unwrap_err();
    let error = format!("{error:#}");
    assert!(
        error.contains("Cannot keep the previous archive as"),
        "{error}"
    );
    assert_eq!(files(folder)?, [&*archive]);
    // So is one that leaves no room for the ending of the records.
    let records = recovery::beside(&archive);
    recovery::create(&archive, &records, &job)?;
    let long = folder.join("x".repeat(253));
    let error = edit_in_place(&archive, &long, &remove("docs/x"), &stamp, &job).unwrap_err();
    let error = format!("{error:#}");
    assert!(
        error.contains("Cannot keep the previous recovery records as"),
        "{error}"
    );
    assert_eq!(files(folder)?, [&*archive, &*records]);
    fs::remove_file(&records)?;

    let normal = fs::metadata(&archive)?.permissions();
    let mut protected = normal.clone();
    protected.set_readonly(true);
    fs::set_permissions(&archive, protected)?;
    refuse(&remove("docs/a"), &stamp, "write-protected")?;
    fs::set_permissions(&archive, normal)?;

    // A missing backup must not cost the archive.
    assert!(undo_edit(&archive, &backup, &stamp).is_err());
    assert!(fs::read(&archive)? == before);

    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    assert_eq!(names(&archive, &job)?, ["docs", "docs/b"]);
    Ok(())
}

#[cfg(windows)]
#[test]
fn an_archive_in_use_is_left_alone() -> Result {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let backup = archive.with_file_name("backup.qfold");
    let before = fs::read(&archive)?;
    let stamp = FileStamp::of(&archive)?;
    let start = |share| {
        fs::File::options()
            .read(true)
            .share_mode(share)
            .open(&archive)
    };
    // Others may read and write, but not delete.
    let open = start(3)?;
    let error = edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job).unwrap_err();
    assert!(format!("{error:#}").contains("Cannot replace"), "{error:#}");
    assert_eq!(files(archive.parent().unwrap())?, [&*archive]);
    assert!(fs::read(&archive)? == before);
    drop(open);

    // Another program may keep reading the old archive.
    let mut open = start(7)?;
    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut open, &mut bytes)?;
    assert!(bytes == before);
    Ok(())
}

#[cfg(windows)]
#[test]
fn archives_with_other_access_rights_than_new_files_are_refused() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let icacls = |path: &Path, args: &[&str]| -> Result {
        let done = std::process::Command::new("icacls")
            .arg(path)
            .args(args)
            .output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(())
    };
    // Files must take rights from their folder, which some temporary folders do
    // not give. Without any, new files have the same rights as the archive.
    icacls(dir.path(), &["/grant", "*S-1-3-4:(OI)(CI)(F)"])?;
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let backup = archive.with_file_name("backup.qfold");
    let before = fs::read(&archive)?;
    let stamp = FileStamp::of(&archive)?;
    // What Windows says about a file, to explain a failure.
    let rights = |path: &Path| {
        let done = std::process::Command::new("icacls").arg(path).output();
        done.map(|done| String::from_utf8_lossy(&done.stdout).into_owned())
    };
    let refuse = |step: &str| -> Result {
        let old = rights(&archive);
        let error = edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job);
        let Err(error) = error else {
            panic!("{step}: edited\n{old:?}\n{:?}", rights(&archive));
        };
        let error = format!("{error:#}");
        assert!(error.contains("other access rights"), "{error}");
        assert_eq!(files(archive.parent().unwrap())?, [&*archive]);
        assert!(fs::read(&archive)? == before);
        Ok(())
    };
    // The rights of the folder no longer apply, or there is one more.
    for change in [&["/inheritance:d"][..], &["/grant", "*S-1-1-0:(R)"]] {
        icacls(&archive, change)?;
        refuse(change[0])?;
        icacls(&archive, &["/reset"])?;
    }
    // A move keeps the rights of the former folder.
    let other = dir.path().join("other");
    fs::create_dir(&other)?;
    icacls(&other, &["/grant", "*S-1-1-0:(OI)(CI)(R)"])?;
    let moved = other.join("a.qfold");
    fs::rename(&archive, &moved)?;
    icacls(&moved, &["/reset"])?;
    fs::rename(&moved, &archive)?;
    refuse("moved")?;
    icacls(&archive, &["/reset"])?;
    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    Ok(())
}

#[cfg(windows)]
#[test]
fn folders_that_refuse_new_files_and_download_marks_are_respected() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let folder = archive.parent().unwrap();
    let backup = folder.join("backup.qfold");
    let mark = |path: &Path| format!("{}:Zone.Identifier", path.display());
    let original = "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/\r\n";
    fs::write(mark(&archive), original)?;
    let before = fs::read(&archive)?;
    let stamp = FileStamp::of(&archive)?;
    let icacls = |args: &[&str]| -> Result {
        let done = std::process::Command::new("icacls")
            .arg(folder)
            .args(args)
            .output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(())
    };
    // Everyone is refused new files and folders.
    icacls(&["/deny", "*S-1-1-0:(WD,AD)"])?;
    let result = edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job);
    icacls(&["/remove:d", "*S-1-1-0"])?;
    let error = result.unwrap_err();
    assert!(
        format!("{error:#}").contains("Cannot create files in"),
        "{error:#}"
    );
    assert!(fs::read(&archive)? == before);
    assert_eq!(files(folder)?, [&*archive]);

    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    let new = fs::read_to_string(mark(&archive))?;
    assert_eq!(new, "[ZoneTransfer]\r\nZoneId=3\r\n");
    assert_eq!(fs::read_to_string(mark(&backup))?, original);
    Ok(())
}

#[cfg(unix)]
#[test]
fn permissions_stay_and_links_are_refused() -> Result {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let backup = archive.with_file_name("backup.qfold");
    fs::set_permissions(&archive, fs::Permissions::from_mode(0o640))?;
    let stamp = FileStamp::of(&archive)?;
    let link = archive.with_file_name("link.qfold");
    symlink(&archive, &link)?;
    let error = edit_in_place(&link, &backup, &remove("docs/a"), &stamp, &job).unwrap_err();
    assert!(format!("{error:#}").contains("is a link"), "{error:#}");
    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    let mode = |path| -> Result<u32> { Ok(fs::metadata(path)?.permissions().mode() & 0o777) };
    assert_eq!((mode(&archive)?, mode(&backup)?), (0o640, 0o640));
    Ok(())
}

#[cfg(unix)]
#[test]
fn the_group_stays() -> Result {
    use std::os::unix::fs::{MetadataExt, chown};
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let own = fs::metadata(&archive)?.gid();
    let groups = std::process::Command::new("id").arg("-G").output()?.stdout;
    let groups = String::from_utf8(groups)?;
    // Users without a second group cannot test this.
    let Some(other) = groups
        .split_whitespace()
        .filter_map(|id| id.parse().ok())
        .find(|&id: &u32| id != own)
    else {
        return Ok(());
    };
    chown(&archive, None, Some(other))?;
    let stamp = FileStamp::of(&archive)?;
    let backup = archive.with_file_name("backup.qfold");
    edit_in_place(&archive, &backup, &remove("docs/a"), &stamp, &job)?;
    assert_eq!(fs::metadata(&archive)?.gid(), other);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn access_lists_stay_and_none_is_added() -> Result {
    use rustix::fs::{XattrFlags, getxattr, setxattr};
    const LIST: &str = "system.posix_acl_access";
    // One more user may read. The group may not, though the mode says so.
    let mut list = 2u32.to_le_bytes().to_vec();
    for (tag, rights, id) in [
        (1u16, 7u16, u32::MAX),
        (2, 4, 12345),
        (4, 0, u32::MAX),
        (16, 4, u32::MAX),
        (32, 0, u32::MAX),
    ] {
        list.extend(tag.to_le_bytes());
        list.extend(rights.to_le_bytes());
        list.extend(id.to_le_bytes());
    }
    let read = |path: &Path| {
        let mut bytes = vec![0; 1024];
        let n = getxattr(path, LIST, &mut bytes[..]).ok()?;
        bytes.truncate(n);
        Some(bytes)
    };
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = sample(dir.path(), "a.qfold", &job)?;
    let folder = archive.parent().unwrap();
    // New files in this folder get the list, but this archive has none.
    if setxattr(
        folder,
        "system.posix_acl_default",
        &list,
        XattrFlags::empty(),
    )
    .is_err()
    {
        return Ok(());
    }
    let edit = |backup: &str, name: &str| -> Result {
        let stamp = FileStamp::of(&archive)?;
        edit_in_place(&archive, &folder.join(backup), &remove(name), &stamp, &job)?;
        Ok(())
    };
    edit("one", "docs/a")?;
    assert_eq!(read(&archive), None);
    setxattr(&archive, LIST, &list, XattrFlags::empty())?;
    edit("two", "docs/b")?;
    assert_eq!(read(&archive), Some(list));
    Ok(())
}

#[test]
fn additions_go_to_their_exact_path() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let (one, two) = (root.join("one/same.txt"), root.join("two/same.txt"));
    let tree = root.join("tree");
    for (path, bytes) in [
        (&one, "one"),
        (&two, "two"),
        (&tree.join("sub/deep.txt"), "deep"),
    ] {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    let job = Job::default();
    for extension in ["qfold", "7z", "zip"] {
        let archive = sample(root, &format!("a.{extension}"), &job)?;
        let output = root.join(format!("edited.{extension}"));
        let changes = Edits {
            add_as: vec![
                (one.clone(), "docs/same.txt".into()),
                (two.clone(), "new/folder/same.txt".into()),
                (two.clone(), "docs/a".into()),
                (tree.clone(), "docs/branch".into()),
            ],
            ..remove("docs/a")
        };
        let summary = edit(&archive, &output, &changes, &job)?;
        let out = root.join(extension);
        assert_eq!(extract(&output, &out, &job)?, summary);
        for (name, bytes) in [
            ("docs/a", "two"),
            ("docs/b", "second"),
            ("docs/same.txt", "one"),
            ("docs/branch/sub/deep.txt", "deep"),
            ("new/folder/same.txt", "two"),
        ] {
            assert_eq!(fs::read_to_string(out.join(name))?, bytes, "{name}");
        }

        let refused = root.join(format!("refused.{extension}"));
        let long = format!("docs/{}", "x".repeat(256));
        for (path, name, reason) in [
            (&one, "docs/b", "Duplicate path"),
            (&tree, "docs", "Duplicate path"),
            (&one, "docs/b/below", "File used as a directory"),
            (&one, "../outside", "Unsafe"),
            (&one, "docs\\c", "Unsafe"),
            (&one, "docs/", "Unsafe"),
            (&one, "", "Invalid path"),
            (&one, &long, "longer than 255"),
            (&root.join("missing"), "docs/c", "missing"),
        ] {
            let changes = Edits {
                add_as: vec![(path.clone(), name.into())],
                ..Edits::default()
            };
            let error = edit(&archive, &refused, &changes, &job).unwrap_err();
            assert!(format!("{error:#}").contains(reason), "{name}: {error:#}");
            assert!(!refused.exists());
        }
    }
    Ok(())
}

#[test]
fn edits_below_a_renamed_folder_use_the_original_path() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    for extension in ["qfold", "7z", "zip"] {
        let archive = sample(dir.path(), &format!("a.{extension}"), &job)?;
        let output = dir.path().join(format!("edited.{extension}"));
        let rename = |inner: &str| Edits {
            rename: vec![
                ("docs".into(), "Docs".into()),
                (inner.into(), "Docs/c".into()),
            ],
            ..Edits::default()
        };
        edit(&archive, &output, &rename("docs/b"), &job)?;
        assert_eq!(names(&output, &job)?, ["Docs", "Docs/a", "Docs/c"]);
        fs::remove_file(&output)?;
        let changes = Edits {
            remove: vec!["docs/a".into()],
            ..rename("docs/b")
        };
        edit(&archive, &output, &changes, &job)?;
        assert_eq!(names(&output, &job)?, ["Docs", "Docs/c"]);
        fs::remove_file(&output)?;
        assert!(edit(&archive, &output, &rename("docs/x"), &job).is_err());
        assert!(!output.exists());
    }
    Ok(())
}

/// A ZIP of stored files without folder entries, as other programs write it.
fn plain_zip(archive: &Path, names: &[&str], comment: &[u8]) -> Result {
    let mut zip = zip::ZipWriter::new(fs::File::create(archive)?);
    zip.set_raw_comment(comment.into())?;
    for name in names {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())?;
        std::io::Write::write_all(&mut zip, name.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

#[test]
fn a_zip_keeps_its_comment() -> Result {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("a.zip");
    let output = dir.path().join("b.zip");
    let comment = b"About this archive \xff";
    plain_zip(&archive, &["a", "b"], comment)?;
    edit(&archive, &output, &remove("a"), &Job::default())?;
    let new = zip::ZipArchive::new(fs::File::open(&output)?)?;
    assert_eq!(new.comment(), comment);
    Ok(())
}

/// Drives that keep such names apart refuse the edit.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn folders_that_differ_only_in_case_stay_apart() -> Result {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let archive = dir.path().join("a.zip");
    plain_zip(
        &archive,
        &["Trip/a", "trip/b", "Trip/x/c", "trip/X/d", "e"],
        b"",
    )?;
    let rename = Edits {
        rename: vec![("trip".into(), "Holiday".into())],
        ..Edits::default()
    };
    let output = dir.path().join("b.zip");
    for (changes, expected) in [
        (remove("Trip"), &["e", "trip/X/d", "trip/b"][..]),
        (remove("trip"), &["Trip/a", "Trip/x/c", "e"]),
        (remove("e"), &["Trip/a", "Trip/x/c", "trip/X/d", "trip/b"]),
        (
            rename,
            &["Holiday/X/d", "Holiday/b", "Trip/a", "Trip/x/c", "e"],
        ),
    ] {
        edit(&archive, &output, &changes, &job)?;
        let files = list(&output, &job)?.into_iter().filter(|e| !e.dir);
        let mut files: Vec<_> = files.map(|e| e.name).collect();
        files.sort();
        assert_eq!(files, expected);
        fs::remove_file(&output)?;
    }
    Ok(())
}
