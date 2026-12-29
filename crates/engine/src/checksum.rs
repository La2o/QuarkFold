//! Checksums of files, of the files inside an archive and of lists.
use super::*;
use {md5 as _, sha1 as _};

/// MD5 and SHA-1 are only for comparing. They show damage, but do not protect
/// against forgery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crc32,
    Md5,
    Sha1,
    Sha256,
}

/// In small hexadecimal digits, one for each [`Kind`] that was asked for.
pub type Sums = Vec<(Kind, String)>;

pub struct Member {
    pub name: String,
    pub size: u64,
    /// An error stands for a damaged file.
    pub sums: Result<Sums>,
}

/// What became of one line of a list.
#[derive(Debug)]
pub enum Checked {
    Fine,
    Changed,
    Missing,
    /// For example a path that leads out of the folder of the list.
    Refused(anyhow::Error),
}

/// The checksums of one file on disk.
pub fn file(path: &Path, kinds: &[Kind], job: &Job) -> Result<Sums> {
    let _ = (path, kinds, job);
    Err(not_ready())
}

/// The checksums of the `chosen` files inside an archive, or of all. Writes
/// nothing to disk. `found` gets each file as soon as it is read.
pub fn members(
    path: &Path,
    chosen: Option<&[String]>,
    kinds: &[Kind],
    job: &Job,
    found: &mut dyn FnMut(Member),
) -> Result<Summary> {
    let _ = (path, chosen, kinds, job, found);
    Err(not_ready())
}

/// Save a list in the form of `sha256sum`. Never replaces a file unless the user
/// has agreed to `replace` it.
pub fn write_list(output: &Path, rows: &[(String, String)], replace: bool) -> Result<()> {
    let _ = (output, rows, replace);
    Err(not_ready())
}

/// Check the files next to a list. `found` gets the path as the list has it.
pub fn check_list(list: &Path, job: &Job, found: &mut dyn FnMut(String, Checked)) -> Result<()> {
    let _ = (list, job, found);
    Err(not_ready())
}
