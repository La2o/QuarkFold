//! Change an archive under its own name. The new archive is complete, tested
//! and written to the drive before it takes the name. The old one stays under
//! another name until the caller removes it.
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
/// which must not exist before and must be on the same drive.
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
    let folder = archive
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = edit::workspace_in(folder)
        .with_context(|| format!("Cannot create files in {}", folder.display()))?;
    try_name(&backup, work.path()).with_context(|| kept_as(&backup))?;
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
    job.check()?;
    check(archive, expected)?;
    swap(&new, archive, &backup, |from, to| fs::hard_link(from, to))
        .with_context(|| format!("Cannot replace {}", archive.display()))?;
    sync(folder);
    Ok(summary)
}

/// Bring the old archive back. `expected` is the stamp of the edited archive.
pub fn undo_edit(archive: &Path, backup: &Path, expected: &FileStamp) -> Result<()> {
    check(archive, expected)?;
    let meta = backup
        .symlink_metadata()
        .with_context(|| backup.display().to_string())?;
    ensure!(
        meta.is_file(),
        "Unexpected file type or link: {}",
        backup.display()
    );
    fs::rename(backup, archive).with_context(|| format!("Cannot replace {}", archive.display()))?;
    if let Some(folder) = archive.parent() {
        sync(folder);
    }
    Ok(())
}

/// Remove the old archive for good. `expected` is its stamp. Another file that
/// has the name by now stays, and so does the one that Undo has moved away.
pub fn discard_backup(backup: &Path, expected: &FileStamp) -> io::Result<()> {
    if FileStamp::of(backup).is_ok_and(|now| now == *expected) {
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
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        // Windows cannot replace a file that another program keeps open. Say
        // so before the work, and before there is a second name for the file,
        // which could not be removed either.
        File::options()
            .access_mode(DELETE)
            .open(archive)
            .with_context(|| format!("Cannot replace {}", archive.display()))?;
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

    #[test]
    fn cancelling_at_any_point_leaves_only_the_old_archive() -> Result<()> {
        for extension in ["qfold", "7z", "zip"] {
            let dir = tempfile::tempdir()?;
            let archive = sample(dir.path(), extension)?;
            let folder = archive.parent().unwrap();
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
                assert_eq!(fs::read(&archive)?, before);
                assert_eq!(count(folder)?, 1);
                n += 1;
            }
            assert!(n > 10, "{extension} {n}");
            assert_eq!(fs::read(&backup)?, before);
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
