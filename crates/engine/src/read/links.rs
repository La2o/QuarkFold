use super::*;

#[derive(Default)]
pub(super) struct TarLinks {
    pub(super) files: HashSet<String>,
    pending: Vec<(String, String)>,
}

impl TarLinks {
    pub(super) fn add(&mut self, scan: &mut Scan<'_>, path: &str, target: &str) -> Result<()> {
        let name = path.trim_start_matches("./").to_owned();
        let entry = Entry {
            name: name.clone(),
            dir: false,
            size: 0,
        };
        scan.index.register(&entry, scan.job)?;
        scan.take(&name, 0);
        if let Some(kept) = &mut scan.kept {
            kept.add_link(&name);
        }
        ensure!(
            scan.stage.is_none() || scan.job.options.links == LinkPolicy::Preserve,
            "TAR symbolic link {name:?}. Choose Skip to omit links or Preserve for safe relative file links."
        );
        if scan.listing {
            scan.entries.push(entry);
        }
        self.pending.push((name, target.to_owned()));
        Ok(())
    }

    // Validate every destination against the complete regular-file member
    // set. No archive member is opened through a restored link, even when a
    // link preceded its target in the archive.
    pub(super) fn finish(self, scan: &Scan<'_>) -> Result<()> {
        for (name, target) in self.pending {
            scan.job.check()?;
            let member = crate::links::resolve(&name, &target)?;
            ensure!(
                self.files.contains(&member),
                "Link {name:?} does not target a regular archive member"
            );
            ensure!(
                scan.wants(&member),
                "Link {name:?} points to {member:?}, which is not selected"
            );
            if let Some(base) = scan.stage {
                let path = base.join(&name);
                fs::create_dir_all(path.parent().unwrap())
                    .map_err(|e| restoring(base, &name, e))?;
                let meta = base.join(&member).symlink_metadata()?;
                ensure!(
                    meta.is_file() && !crate::links::is_link(&meta),
                    "Expected regular target for {name:?}"
                );
                create_link(Path::new(&target), &path)
                    .map_err(|e| restoring(base, &name, e))
                    .with_context(|| format!("Cannot restore symbolic link {name:?}"))?;
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
use std::os::unix::fs::symlink as create_link;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as create_link;

#[cfg(not(any(unix, windows)))]
fn create_link(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}
