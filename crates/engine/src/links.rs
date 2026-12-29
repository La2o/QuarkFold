use super::*;

/// Symbolic links are never followed when collecting inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LinkPolicy {
    #[default]
    Reject,
    Skip,
    /// TAR family only. Targets must be relative paths to regular members.
    Preserve,
}

impl Format {
    pub fn supports_links(self) -> bool {
        self.writable() && !matches!(self, Zip | Seven | Qf)
    }
}

impl Job {
    /// Paths omitted by an explicit Skip request. For extraction these are
    /// archive member names, never names resolved on the destination disk.
    pub fn skipped_links(&self) -> Vec<PathBuf> {
        self.skipped.lock().unwrap().clone()
    }

    pub(super) fn reset_links(&self) {
        self.set_links(Vec::new());
    }

    pub(super) fn set_links(&self, skipped: Vec<PathBuf>) {
        *self.skipped.lock().unwrap() = skipped;
    }

    pub(super) fn skip_link(&self, path: &Path) -> Result<()> {
        let mut skipped = self.skipped.lock().unwrap();
        ensure!(
            skipped.len() < self.options.max_entries,
            "Too many skipped links"
        );
        skipped.push(path.to_owned());
        Ok(())
    }
}

pub(super) fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

// Resolve only in the validated archive namespace. The caller must match the
// result exactly against a regular member, excluding chains and missing targets.
pub(super) fn resolve(name: &str, target: &str) -> Result<String> {
    let clean = target.trim_start_matches("./");
    ensure!(
        target.len() <= 4096
            && !clean.contains(['\\', ':'])
            && clean.split('/').all(|s| !matches!(s, "" | "." | "..")),
        "Unsafe symbolic link {name:?} to {target:?}"
    );
    Ok(match name.rsplit_once('/') {
        Some((parent, _)) => format!("{parent}/{clean}"),
        None => clean.to_owned(),
    })
}
