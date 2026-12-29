//! Extract next to an archive without asking for a folder.
use super::*;

/// Extract into `parent`. A single file or folder at the top of the archive goes
/// there under its own name, several go into a new folder called `name`. A name
/// that is taken gets a number. Returns what was created.
pub fn extract_here(
    path: &Path,
    parent: &Path,
    name: &str,
    job: &Job,
) -> Result<(Summary, PathBuf)> {
    let _ = (path, parent, name, job);
    Err(not_ready())
}
