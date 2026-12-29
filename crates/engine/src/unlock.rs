//! Find out whether a password fits, without extracting the archive.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlocks {
    No,
    /// The archive accepts it, but its old encryption lets some wrong ones pass.
    Likely,
    /// Proven by decrypted content.
    Yes,
}

/// Try a password. An error means that the archive could not be read, or that it
/// needs no password.
pub fn unlocks(path: &Path, password: &str, job: &Job) -> Result<Unlocks> {
    let _ = (path, password, job);
    Err(not_ready())
}
