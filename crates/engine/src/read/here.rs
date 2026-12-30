//! Extract next to an archive without asking for a folder.
use super::*;
use crate::naming::{fitted, numbered};
use tempfile::TempPath;

/// Extract into `parent`. A single file or folder at the top of the archive goes
/// there under its own name, several go into a new folder called `name`. A name
/// that is taken gets a number. Returns what was created.
pub fn extract_here(
    path: &Path,
    parent: &Path,
    name: &str,
    job: &Job,
) -> Result<(Summary, PathBuf)> {
    // The full path has no limit of 260 characters on Windows.
    let folder = parent
        .canonicalize()
        .with_context(|| format!("Cannot access {}", parent.display()))?;
    let (stage, summary) = fill(&folder, job, |scan| scan.run(path))?;
    // Look at what is really there. A link can have been left out.
    let mut items = fs::read_dir(stage.path())?;
    let only = items.next().transpose()?;
    let only = only.filter(|_| items.next().is_none());
    drop(items); // Windows does not rename a folder that is being read.
    let created = match only {
        Some(item) => {
            let own = item.file_name();
            let own = own.to_str().context("Filename is not UTF-8")?;
            let dir = item.file_type()?.is_dir();
            publish(item.path(), &folder, |n| match n {
                1 => own.to_owned(),
                n if dir => fitted(own, &format!(" ({n})")),
                n => numbered(own, n),
            })?
        }
        None => {
            let created = publish(stage.path().to_owned(), &folder, |n| match n {
                1 => fitted(name, ""),
                n => fitted(name, &format!(" ({n})")),
            })?;
            let _ = stage.keep();
            created
        }
    };
    Ok((summary, parent.join(created)))
}

/// Move `item` into `folder` under the first name that is free. Looking first and
/// renaming afterwards could replace a file that appears in between.
fn publish(item: PathBuf, folder: &Path, name: impl Fn(u32) -> String) -> Result<String> {
    let mut item = TempPath::try_from_path(item)?;
    let mut number = 1;
    loop {
        let name = name(number);
        let output = folder.join(&name);
        let taken = |e: &io::Error| {
            e.kind() == io::ErrorKind::AlreadyExists || fs::symlink_metadata(&output).is_ok()
        };
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut error = match item.persist_noclobber(&output) {
            Ok(()) => return Ok(name),
            Err(e) => {
                // Dropping this path would delete the file.
                item = e.path;
                e.error
            }
        };
        #[cfg(unix)]
        if !taken(&error) {
            match claim(&item, &output) {
                Ok(()) => {
                    let _ = item.keep();
                    return Ok(name);
                }
                Err(e) if taken(&e) => error = e,
                Err(_) => (),
            }
        }
        if !taken(&error) {
            return Err(error).with_context(|| format!("Cannot create {name}"));
        }
        number += 1;
    }
}

/// For file systems that cannot rename without replacing. Take the name with
/// something empty first, because a rename replaces only that: a folder that has
/// got contents in the meantime makes it fail.
#[cfg(unix)]
fn claim(item: &Path, output: &Path) -> io::Result<()> {
    let dir = fs::symlink_metadata(item)?.is_dir();
    if dir {
        fs::create_dir(output)?;
    } else {
        File::create_new(output)?;
    }
    fs::rename(item, output).inspect_err(|_| {
        let _ = if dir {
            fs::remove_dir(output)
        } else {
            fs::remove_file(output)
        };
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_leaves_nothing_at_any_step() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("photos");
        fs::create_dir(&input)?;
        fs::write(input.join("one"), "one")?;
        fs::write(input.join("two"), "two")?;
        let archive = dir.path().join("album.zip");
        crate::create(&archive, &[input], &Job::default())?;
        let parent = dir.path().join("target");
        fs::create_dir(&parent)?;
        for step in 1.. {
            let job = Job::default();
            job.checks.store(step, Relaxed);
            match extract_here(&archive, &parent, "album", &job) {
                Ok((_, created)) => {
                    assert!(step > 5, "only {step} steps");
                    assert_eq!(created, parent.join("photos"));
                    assert_eq!(fs::read_dir(&parent)?.count(), 1);
                    return Ok(());
                }
                Err(e) => {
                    assert_eq!(e.root_cause().to_string(), "Cancelled");
                    assert_eq!(fs::read_dir(&parent)?.count(), 0);
                }
            }
        }
        unreachable!()
    }

    #[cfg(unix)]
    #[test]
    fn a_claimed_name_never_replaces_anything() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = |name: &str| dir.path().join(name);
        fs::write(path("new"), "new")?;
        fs::create_dir(path("folder"))?;
        fs::write(path("folder/file"), "inside")?;
        fs::write(path("old"), "old")?;
        fs::create_dir(path("empty"))?;
        for item in ["new", "folder"] {
            for taken in ["old", "empty"] {
                let error = claim(&path(item), &path(taken)).unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
            }
        }
        assert_eq!(fs::read_to_string(path("old"))?, "old");
        claim(&path("new"), &path("one"))?;
        claim(&path("folder"), &path("two"))?;
        assert_eq!(fs::read_to_string(path("one"))?, "new");
        assert_eq!(fs::read_to_string(path("two/file"))?, "inside");
        // A folder cannot go into itself. Nothing is left of the name.
        assert!(claim(&path("two"), &path("two/three")).is_err());
        assert!(!path("two/three").exists());
        Ok(())
    }
}
