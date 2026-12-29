//! What changed on disk since an archive was made. Not ready yet.
use super::*;

/// Archive paths by what happened to them on disk.
#[derive(Default)]
pub struct Changes {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub unchanged: usize,
    pub skipped_links: Vec<PathBuf>,
}

impl Changes {
    /// `remove`: also delete from the archive what is gone from disk.
    pub fn is_empty(&self, remove: bool) -> bool {
        self.added.is_empty() && self.changed.is_empty() && (!remove || self.removed.is_empty())
    }

    pub fn edits(&self, _remove: bool) -> Edits {
        Edits::default()
    }
}

pub fn changes(archive: &Path, _sources: &[PathBuf], _job: &Job) -> Result<Changes> {
    anyhow::bail!("Cannot compare {} with a folder yet", archive.display())
}
