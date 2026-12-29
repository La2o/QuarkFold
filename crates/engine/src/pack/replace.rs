//! Changing an archive under its own name. Not ready yet.
use super::*;

/// Size and date of a file, to notice that another program changed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    size: u64,
    modified: std::time::SystemTime,
}

impl FileStamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        let meta = fs::metadata(path)?;
        Ok(Self {
            size: meta.len(),
            modified: meta.modified()?,
        })
    }
}

/// Edit an archive under its own name. The old archive ends up under `backup`,
/// which must not exist before.
pub fn edit_in_place(
    archive: &Path,
    _backup: &Path,
    _changes: &Edits,
    _expected: &FileStamp,
    _job: &Job,
) -> Result<Summary> {
    anyhow::bail!("Cannot change {} in place yet", archive.display())
}

/// Bring the old archive back. `expected` is the stamp of the edited archive.
pub fn undo_edit(archive: &Path, _backup: &Path, _expected: &FileStamp) -> Result<()> {
    anyhow::bail!("Cannot undo the edit of {} yet", archive.display())
}
