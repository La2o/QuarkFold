//! Change an archive under its own name. The new archive is complete, tested
//! and written to the drive before it takes the name. The old one stays under
//! another name until the caller removes it.
//!
//! Recovery records beside the archive fit only that version. They stay with it
//! under its other name, and the new archive gets new ones.
use super::*;

/// Size and date of a file, to notice that another program changed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    size: u64,
    modified: std::time::SystemTime,
}

impl FileStamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        Self::from(&fs::metadata(path)?)
    }

    fn from(meta: &fs::Metadata) -> io::Result<Self> {
        Ok(Self {
            size: meta.len(),
            modified: meta.modified()?,
        })
    }
}

/// Edit an archive under its own name. The old archive ends up under `backup`,
/// which must not exist before and must be on the same drive. The same goes for
/// recovery records that belong to it. [`Job::repair_data`] tells what became of
/// the new ones. Without them, the edit is still complete.
/// On Windows, an archive with other access rights than a new file is refused.
pub fn edit_in_place(
    archive: &Path,
    backup: &Path,
    changes: &Edits,
    expected: &FileStamp,
    job: &Job,
) -> Result<Summary> {
    check(archive, expected)?;
    let backup = destination(backup)?;
    let folder = folder(archive);
    let records = Records::of(archive, &backup)?;
    let work = edit::workspace_in(folder)
        .with_context(|| format!("Cannot create files in {}", folder.display()))?;
    try_name(&backup, work.path()).with_context(|| kept_as(&backup))?;
    if let Some(records) = &records {
        try_name(&records.kept, work.path()).with_context(|| records.kept_as())?;
    }
    #[cfg(windows)]
    ensure!(
        !own_rights(archive, work.path())?,
        "{} has other access rights than a new file in its folder, and an edit in place cannot keep them. Save a new archive or adjust the rights.",
        archive.display()
    );
    let new = work
        .path()
        .join(archive.file_name().context("Missing archive name")?);
    let summary = edit(archive, &new, changes, job)?;
    prepare(archive, &new)?;
    let made = records.as_ref().map(|records| records.renew(&new, job));
    job.check()?;
    check(archive, expected)?;
    if let Some(records) = &records {
        check(&records.path, &records.stamp)?;
    }
    let saved = exchange(&new, archive, &backup, records.as_ref().zip(made), &|| {})?;
    *job.repair.lock().unwrap() = saved;
    Ok(summary)
}

/// The recovery records of an archive that is to be replaced.
struct Records {
    path: PathBuf,
    /// Their name beside the old archive.
    kept: PathBuf,
    stamp: FileStamp,
    amount: Amount,
}

impl Records {
    fn of(archive: &Path, backup: &Path) -> Result<Option<Self>> {
        let Some(amount) = recovery::belonging(archive)? else {
            return Ok(None);
        };
        let path = recovery::beside(archive);
        let stamp = FileStamp::of(&path)?;
        check(&path, &stamp)?;
        let kept = destination(&recovery::beside(backup))?;
        Ok(Some(Self {
            path,
            kept,
            stamp,
            amount,
        }))
    }

    fn kept_as(&self) -> String {
        let kept = self.kept.display();
        format!("Cannot keep the previous recovery records as {kept}")
    }

    /// Make the records of the new archive beside it, still in the work folder.
    fn renew(&self, new: &Path, job: &Job) -> Result<PathBuf> {
        let path = recovery::beside(new);
        recovery::create_with(new, &path, self.amount, job)?;
        prepare(&self.path, &path)?;
        Ok(path)
    }
}

/// Give all files their final names. In this order, an archive is without
/// records for a moment, but never beside those of another version. `done` runs
/// after each step, where a test can stop like a computer without power.
fn exchange(
    new: &Path,
    archive: &Path,
    backup: &Path,
    records: Option<(&Records, Result<PathBuf>)>,
    done: &dyn Fn(),
) -> Result<Option<RepairData>> {
    let folder = folder(archive);
    if let Some((records, _)) = &records {
        rename_new(&records.path, &records.kept).with_context(|| records.kept_as())?;
        sync(folder);
        done();
    }
    let link = |from: &Path, to: &Path| fs::hard_link(from, to).inspect(|()| done());
    if let Err(error) = swap(new, archive, backup, link) {
        if let Some((records, _)) = &records {
            let kept = records.kept.display();
            rename_new(&records.kept, &records.path)
                .with_context(|| format!("The recovery records are now at {kept}"))?;
        }
        return Err(error).with_context(|| format!("Cannot replace {}", archive.display()));
    }
    sync(folder);
    done();
    let Some((records, made)) = records else {
        return Ok(None);
    };
    let saved = made.and_then(|made| {
        let size = fs::metadata(&made)?.len();
        rename_new(&made, &records.path)
            .with_context(|| format!("Cannot save {}", records.path.display()))?;
        Ok(size)
    });
    sync(folder);
    done();
    Ok(Some(match saved {
        Ok(size) => RepairData::Saved(size),
        Err(error) => RepairData::Failed(format!("{error:#}")),
    }))
}

/// Bring the old archive back, and its recovery records. `expected` is the stamp
/// of the edited archive. Records that cannot get their name back, because
/// another file has it by now, stay where they are. Returns that place.
pub fn undo_edit(archive: &Path, backup: &Path, expected: &FileStamp) -> Result<Option<PathBuf>> {
    undo(archive, backup, expected, &|| {})
}

/// `done` is the same as in [`exchange`].
fn undo(
    archive: &Path,
    backup: &Path,
    expected: &FileStamp,
    done: &dyn Fn(),
) -> Result<Option<PathBuf>> {
    check(archive, expected)?;
    let meta = backup
        .symlink_metadata()
        .with_context(|| backup.display().to_string())?;
    ensure!(
        meta.is_file(),
        "Unexpected file type or link: {}",
        backup.display()
    );
    let folder = folder(archive);
    let (records, kept) = (recovery::beside(archive), recovery::beside(backup));
    let returns = recovery::belonging(backup)?.is_some();
    if returns {
        movable(&kept)?;
    }
    // Those of the edited archive go with it.
    let mut aside = None;
    if recovery::belonging(archive)?.is_some() {
        let work = edit::workspace_in(folder)
            .with_context(|| format!("Cannot create files in {}", folder.display()))?;
        let path = work.path().join("records");
        fs::rename(&records, &path)
            .with_context(|| format!("Cannot replace {}", records.display()))?;
        sync(folder);
        aside = Some((work, path));
        done();
    }
    if let Err(error) = fs::rename(backup, archive) {
        if let Some((work, path)) = aside
            && rename_new(&path, &records).is_err()
        {
            // Rather a folder too many than no records.
            let _ = work.keep();
        }
        return Err(error).with_context(|| format!("Cannot replace {}", archive.display()));
    }
    sync(folder);
    done();
    if returns {
        if rename_new(&kept, &records).is_err() {
            return Ok(Some(kept));
        }
        sync(folder);
        done();
    }
    Ok(None)
}

/// Remove the old archive for good, and its recovery records. `expected` is the
/// stamp of the archive. Another file that has the name by now stays, and so
/// does the one that Undo has moved away.
pub fn discard_backup(backup: &Path, expected: &FileStamp) -> io::Result<()> {
    if FileStamp::of(backup).is_ok_and(|now| now == *expected) {
        // Before the archive, so that the next try still finds them.
        if recovery::belonging(backup)
            .map_err(io::Error::other)?
            .is_some()
        {
            fs::remove_file(recovery::beside(backup))?;
        }
        fs::remove_file(backup)?;
    }
    Ok(())
}

/// Refuse an archive that is not the expected one or cannot be replaced.
fn check(archive: &Path, expected: &FileStamp) -> Result<()> {
    let meta = archive
        .symlink_metadata()
        .with_context(|| archive.display().to_string())?;
    // A new file would take the place of the link instead of the archive.
    ensure!(
        !meta.is_symlink(),
        "{} is a link. Choose the file or folder it points to.",
        archive.display()
    );
    ensure!(
        FileStamp::from(&meta)? == *expected,
        "{} has changed since it was opened. Open it again.",
        archive.display()
    );
    ensure!(
        !meta.permissions().readonly(),
        "{} is write-protected. Remove the protection or save a new archive.",
        archive.display()
    );
    movable(archive)
}

/// Windows cannot replace a file that another program keeps open. Say so before
/// the work, and before there is a second name for the file, which could not be
/// removed either.
fn movable(file: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        File::options()
            .access_mode(DELETE)
            .open(file)
            .with_context(|| format!("Cannot replace {}", file.display()))?;
    }
    #[cfg(not(windows))]
    let _ = file;
    Ok(())
}

fn folder(archive: &Path) -> &Path {
    archive
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Rename a file, but never onto another one.
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from).inspect_err(|_| {
            let _ = fs::remove_file(to);
        })?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error.into()),
        // FAT drives have no hard links.
        Err(_) => {
            destination(to)?;
            fs::rename(from, to)?;
        }
    }
    Ok(())
}

fn kept_as(backup: &Path) -> String {
    format!("Cannot keep the previous archive as {}", backup.display())
}

/// Find out before the work if a file can have the name for the old archive,
/// and if it is on the same drive as the new one.
fn try_name(backup: &Path, work: &Path) -> io::Result<()> {
    File::create_new(backup)?;
    let moved = fs::rename(backup, work.join("name"));
    if moved.is_err() {
        fs::remove_file(backup)?;
    }
    moved
}

/// Whether the archive has other access rights than a new file, for example
/// after a move from another folder. More people could read the new archive.
#[cfg(windows)]
fn own_rights(archive: &Path, work: &Path) -> Result<bool> {
    let sample = work.join("sample");
    File::create_new(&sample)?;
    let same = rights(archive, work)
        .and_then(|old| Ok(old == rights(&sample, work)?))
        .with_context(|| format!("Cannot replace {}", archive.display()))?;
    Ok(!same)
}

/// The access rights as text, for example (A;;FA;;;SY)(A;ID;FA;;;BA).
#[cfg(windows)]
fn rights(file: &Path, work: &Path) -> io::Result<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let list = work.join("rights");
    let done = std::process::Command::new(Path::new(&system).join("System32/icacls.exe"))
        .arg(file.canonicalize()?)
        .arg("/save")
        .arg(&list)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    match done.status.code() {
        Some(0) => {}
        // Some file systems have no access rights.
        Some(1 | 50) => return Ok(String::new()),
        code => return Err(io::Error::from_raw_os_error(code.unwrap_or_default())),
    }
    let bytes = fs::read(list)?;
    let units = bytes.as_chunks::<2>().0.iter().copied();
    let text = String::from_utf16_lossy(&units.map(u16::from_le_bytes).collect::<Vec<_>>());
    // The second line follows the file name. It starts with flags that can
    // differ between files with the same rights.
    let line = text.lines().nth(1).ok_or(io::ErrorKind::InvalidData)?;
    Ok(line.find('(').map_or("", |n| &line[n..]).to_owned())
}

/// Give the new archive the group and permissions of the old one.
#[cfg(unix)]
fn copy_rights(archive: &Path, new: &File) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, fchown};
    let old = fs::metadata(archive)?;
    // Only root can give a file to another user.
    let _ = fchown(new, Some(old.uid()), None);
    let same_group =
        new.metadata()?.gid() == old.gid() || fchown(new, None, Some(old.gid())).is_ok();
    let mut mode = old.mode() & 0o777;
    if !same_group {
        // Another group must not get these rights. The old one now has those
        // of all others, which must not be more than before.
        mode &= 0o700 | (mode >> 3 & 0o007);
    }
    new.set_permissions(fs::Permissions::from_mode(mode))?;
    // With an access list, the mode shows only the most that it allows.
    #[cfg(target_os = "linux")]
    if same_group {
        use rustix::{fs as sys, io::Errno};
        const LIST: &str = "system.posix_acl_access";
        let mut list = vec![0; 64 << 10];
        match sys::getxattr(archive, LIST, &mut list[..]) {
            Ok(n) => sys::fsetxattr(new, LIST, &list[..n], sys::XattrFlags::empty())?,
            Err(Errno::NODATA) => match sys::fremovexattr(new, LIST) {
                Ok(()) | Err(Errno::NODATA) => {}
                Err(error) => return Err(error.into()),
            },
            Err(Errno::OPNOTSUPP) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Give the new archive the download mark or the permissions of the old one,
/// and wait until all of it is on the drive.
fn prepare(archive: &Path, new: &Path) -> Result<()> {
    let file = File::options().write(true).open(new)?;
    #[cfg(windows)]
    crate::read::copy_mark(archive, new)?;
    #[cfg(unix)]
    copy_rights(archive, &file)?;
    file.sync_all()?;
    Ok(())
}

/// Give the old archive a second name, then replace it. With hard links, the
/// first name stands for a complete archive at any time.
fn swap(
    new: &Path,
    archive: &Path,
    backup: &Path,
    link: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<()> {
    match link(archive, backup) {
        Ok(()) => {
            if let Err(error) = fs::rename(new, archive) {
                // The archive still has its first name.
                fs::remove_file(backup)
                    .with_context(|| format!("Cannot remove {}", backup.display()))?;
                return Err(error.into());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(error).with_context(|| kept_as(backup));
        }
        // FAT drives have no hard links. For a moment, only the second name
        // exists.
        Err(_) => {
            destination(backup)?;
            fs::rename(archive, backup).with_context(|| kept_as(backup))?;
            if let Err(error) = fs::rename(new, archive) {
                fs::rename(backup, archive)
                    .with_context(|| format!("The archive is now at {}", backup.display()))?;
                return Err(error.into());
            }
        }
    }
    Ok(())
}

/// Make the new names survive a power loss. Windows has no such call for
/// folders, and some file systems refuse it. The archive is complete anyway.
fn sync(folder: &Path) {
    #[cfg(unix)]
    let _ = File::open(folder).and_then(|f| f.sync_all());
    #[cfg(not(unix))]
    let _ = folder;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(root: &Path, extension: &str) -> Result<PathBuf> {
        let source = root.join("sample");
        fs::write(&source, b"sample content")?;
        let folder = root.join("archives");
        fs::create_dir_all(&folder)?;
        let archive = folder.join(format!("a.{extension}"));
        create(&archive, &[source], &Job::default())?;
        Ok(archive)
    }

    fn rename() -> Edits {
        Edits {
            rename: vec![("sample".into(), "renamed".into())],
            ..Edits::default()
        }
    }

    fn count(folder: &Path) -> Result<usize> {
        Ok(fs::read_dir(folder)?.count())
    }

    /// Files by name.
    fn contents(folder: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>> {
        let mut files = fs::read_dir(folder)?
            .map(|item| {
                let path = item?.path();
                let bytes = fs::read(&path)?;
                Ok((path, bytes))
            })
            .collect::<Result<Vec<_>>>()?;
        files.sort();
        Ok(files)
    }

    #[test]
    fn a_stop_after_any_step_never_leaves_records_of_another_version() -> Result<()> {
        use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
        let dir = tempfile::tempdir()?;
        let first = sample(dir.path(), "zip")?;
        let (old, job) = (fs::read(&first)?, Job::default());
        let edited = dir.path().join("edited.zip");
        edit(&first, &edited, &rename(), &job)?;
        let new = fs::read(&edited)?;
        assert_ne!(old.len(), new.len());
        let right = |archive: &Path| -> Result<bool> {
            let records = recovery::beside(archive);
            Ok(!records.exists()
                || recovery::check(archive, &records, &job)?
                    == recovery::Verdict::Undamaged {
                        records_damaged: false,
                    })
        };
        for undoing in [false, true] {
            let mut stop = 1;
            loop {
                let folder = tempfile::tempdir_in(dir.path())?;
                let [archive, backup] = ["a.zip", "a - before.zip"].map(|n| folder.path().join(n));
                fs::write(&archive, &old)?;
                recovery::create(&archive, &recovery::beside(&archive), &job)?;
                let records = Records::of(&archive, &backup)?.context("no records")?;
                let work = edit::workspace_in(folder.path())?;
                let made = work.path().join("a.zip");
                fs::write(&made, &new)?;
                let fresh = records.renew(&made, &job);
                let step = std::cell::Cell::new(0);
                let done = || {
                    step.set(step.get() + 1);
                    if step.get() == stop {
                        // No message, unlike a real panic.
                        resume_unwind(Box::new("stop"));
                    }
                };
                let swap = |done: &dyn Fn()| {
                    exchange(&made, &archive, &backup, Some((&records, fresh)), done)
                };
                let ended = if undoing {
                    swap(&|| {})?;
                    let stamp = FileStamp::of(&archive)?;
                    catch_unwind(AssertUnwindSafe(|| {
                        undo(&archive, &backup, &stamp, &done).map(drop)
                    }))
                } else {
                    catch_unwind(AssertUnwindSafe(|| swap(&done).map(drop)))
                };
                let now = fs::read(&archive)?;
                assert!(now == old || now == new, "{undoing} {stop}");
                assert!(right(&archive)?, "{undoing} {stop}");
                assert!(!backup.exists() || right(&backup)?, "{undoing} {stop}");
                assert!(now == old || fs::read(&backup)? == old, "{undoing} {stop}");
                let kept = [&archive, &backup].map(|a| recovery::beside(a).exists());
                if let Ok(ended) = ended {
                    ended?;
                    assert_eq!(stop, 4 + usize::from(!undoing));
                    assert!(if undoing { now == old } else { now == new });
                    assert_eq!(kept, [true, !undoing]);
                    break;
                }
                stop += 1;
            }
        }
        Ok(())
    }

    #[test]
    fn a_failed_swap_gives_the_records_their_name_back() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), "zip")?;
        let folder = archive.parent().unwrap();
        recovery::create(&archive, &recovery::beside(&archive), &Job::default())?;
        let before = contents(folder)?;
        let backup = folder.join("backup.zip");
        let records = Records::of(&archive, &backup)?.context("no records")?;
        let made = || Some((&records, Ok(folder.join("none"))));
        // Nothing can take the place of the archive.
        assert!(exchange(&folder.join("new"), &archive, &backup, made(), &|| {}).is_err());
        assert!(contents(folder)? == before);
        // Another file got the name for the records during the work.
        fs::write(&records.kept, "other")?;
        assert!(exchange(&folder.join("new"), &archive, &backup, made(), &|| {}).is_err());
        assert_eq!(fs::read(&records.kept)?, b"other");
        fs::remove_file(&records.kept)?;
        assert!(contents(folder)? == before);
        Ok(())
    }

    #[test]
    fn an_edit_is_complete_without_its_new_records() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), "zip")?;
        let (beside, old) = (recovery::beside(&archive), fs::read(&archive)?);
        recovery::create(&archive, &beside, &Job::default())?;
        let backup = archive.with_file_name("backup.zip");
        let records = Records::of(&archive, &backup)?.context("no records")?;
        let new = dir.path().join("new.zip");
        edit(&archive, &new, &rename(), &Job::default())?;
        let made = Err(anyhow::anyhow!("no room"));
        let saved = exchange(&new, &archive, &backup, Some((&records, made)), &|| {})?;
        assert_eq!(saved, Some(RepairData::Failed("no room".into())));
        assert!(!beside.exists() && recovery::beside(&backup).exists());
        undo_edit(&archive, &backup, &FileStamp::of(&archive)?)?;
        assert!(fs::read(&archive)? == old && beside.exists());
        Ok(())
    }

    #[test]
    fn cancelling_at_any_point_leaves_only_the_old_archive() -> Result<()> {
        for (extension, records) in [
            ("qfold", false),
            ("7z", false),
            ("zip", false),
            ("zip", true),
        ] {
            let dir = tempfile::tempdir()?;
            let archive = sample(dir.path(), extension)?;
            let folder = archive.parent().unwrap();
            if records {
                recovery::create(&archive, &recovery::beside(&archive), &Job::default())?;
            }
            let all = contents(folder)?;
            let backup = folder.join("backup");
            let before = fs::read(&archive)?;
            let stamp = FileStamp::of(&archive)?;
            let mut n = 1;
            loop {
                let job = Job {
                    checks: n.into(),
                    ..Job::default()
                };
                if edit_in_place(&archive, &backup, &rename(), &stamp, &job).is_ok() {
                    break;
                }
                assert!(job.cancelled.load(Relaxed), "{extension} {n}");
                assert!(contents(folder)? == all, "{extension} {n}");
                n += if records { 1 + n / 25 } else { 1 };
            }
            assert!(n > 10, "{extension} {n}");
            assert_eq!(fs::read(&backup)?, before);
            assert_eq!(count(folder)?, 2 * all.len());
        }
        Ok(())
    }

    #[test]
    fn an_archive_that_changes_during_the_edit_is_not_replaced() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), "qfold")?;
        let folder = archive.parent().unwrap();
        let stamp = FileStamp::of(&archive)?;
        let other = archive.clone();
        let job = Job {
            staged: Some(Box::new(move || {
                fs::write(&other, b"from another program").unwrap();
            })),
            ..Job::default()
        };
        let backup = folder.join("backup");
        let error = edit_in_place(&archive, &backup, &rename(), &stamp, &job).unwrap_err();
        assert!(format!("{error:#}").contains("has changed"), "{error:#}");
        assert_eq!(fs::read(&archive)?, b"from another program");
        assert_eq!(count(folder)?, 1);
        Ok(())
    }

    #[test]
    fn records_that_change_during_the_edit_are_not_moved() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), "zip")?;
        let folder = archive.parent().unwrap();
        let records = recovery::beside(&archive);
        recovery::create(&archive, &records, &Job::default())?;
        let (before, other) = (fs::read(&archive)?, records.clone());
        let job = Job {
            staged: Some(Box::new(move || {
                fs::write(&other, b"from another program").unwrap();
            })),
            ..Job::default()
        };
        let stamp = FileStamp::of(&archive)?;
        let backup = folder.join("backup.zip");
        let error = edit_in_place(&archive, &backup, &rename(), &stamp, &job).unwrap_err();
        assert!(format!("{error:#}").contains("has changed"), "{error:#}");
        assert_eq!(fs::read(&records)?, b"from another program");
        assert!(fs::read(&archive)? == before);
        assert_eq!(count(folder)?, 2);
        Ok(())
    }

    #[test]
    fn a_failed_swap_restores_the_name_with_and_without_hard_links() -> Result<()> {
        type Link = fn(&Path, &Path) -> io::Result<()>;
        let links: [Link; 2] = [
            |from, to| fs::hard_link(from, to),
            |_, _| Err(io::ErrorKind::Unsupported.into()),
        ];
        for link in links {
            let dir = tempfile::tempdir()?;
            let [new, archive, backup] = ["new", "archive", "backup"].map(|n| dir.path().join(n));
            fs::write(&archive, b"old")?;
            // Nothing can take the place of the archive.
            assert!(swap(&new, &archive, &backup, link).is_err());
            assert_eq!(fs::read(&archive)?, b"old");
            assert_eq!(count(dir.path())?, 1);

            fs::write(&new, b"new")?;
            fs::write(&backup, b"another file")?;
            assert!(swap(&new, &archive, &backup, link).is_err());
            assert_eq!(fs::read(&archive)?, b"old");
            assert_eq!(fs::read(&backup)?, b"another file");

            fs::remove_file(&backup)?;
            swap(&new, &archive, &backup, link)?;
            assert_eq!(fs::read(&archive)?, b"new");
            assert_eq!(fs::read(&backup)?, b"old");
            assert_eq!(count(dir.path())?, 2);
        }
        Ok(())
    }
}
