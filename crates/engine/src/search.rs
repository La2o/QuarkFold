//! Search for text in the files of an archive. Writes nothing to disk.
use super::*;
use regex as _;

pub struct Query {
    /// Taken exactly as typed.
    pub text: String,
    pub match_case: bool,
    /// The old alphabet of this PC, in addition to UTF-8 and UTF-16.
    pub legacy: Option<&'static str>,
    /// Also read pictures, films, music and archives.
    pub everything: bool,
}

pub struct Hit {
    pub name: String,
    /// The first line with the text, short and without control characters.
    pub line: String,
    pub matches: usize,
}

/// What was read, also if the search was cancelled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Searched {
    pub files: usize,
    pub skipped: usize,
    pub damaged: usize,
    /// More files have the text than are listed.
    pub more: bool,
}

/// `found` gets each file once its checksum is right.
pub fn search(
    path: &Path,
    query: &Query,
    job: &Job,
    found: &mut dyn FnMut(Hit),
) -> Result<Searched> {
    let _ = (path, query, job, found);
    Err(not_ready())
}
