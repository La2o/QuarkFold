//! Converting an archive to another format. Not ready yet.
use super::*;

/// A finished and tested archive in a temporary folder of its own.
pub struct Repacked {
    pub format: Format,
    /// Size of the old archive.
    pub before: u64,
    pub summary: Summary,
    /// What the new archive cannot keep.
    pub lost: Vec<String>,
}

impl Repacked {
    pub fn save(&self, output: &Path, _job: &Job) -> Result<()> {
        anyhow::bail!("Cannot save {} yet", output.display())
    }
}

pub fn repack(archive: &Path, _format: Format, _job: &Job) -> Result<Repacked> {
    anyhow::bail!("Cannot convert {} yet", archive.display())
}
