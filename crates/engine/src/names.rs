//! Names in old ZIP, TAR and RAR files do not say which alphabet they are in.
//! Only the places are here: another reading than [`NameEncoding::Auto`] is
//! refused, so that no job ever uses other names than the list shows.
use super::*;
use {chardetng as _, encoding_rs as _};

/// How to read names that are stored without their alphabet. Names that are
/// marked as Unicode do not depend on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NameEncoding {
    /// Decide from all names of the archive.
    #[default]
    Auto,
    /// One alphabet for all of them, such as `Shift_JIS` or `IBM437`.
    Fixed(&'static str),
}

/// How the names of the last archive were read.
#[derive(Clone, Debug)]
pub struct NamesRead {
    /// Never `Auto`, so that later jobs cannot guess differently.
    pub encoding: NameEncoding,
    pub guessed: bool,
    pub choices: Vec<NameChoice>,
}

#[derive(Clone, Debug)]
pub struct NameChoice {
    pub encoding: NameEncoding,
    /// A name of this archive in this reading.
    pub example: String,
    /// Why this reading cannot be used, for example equal names.
    pub problem: Option<String>,
}

impl Job {
    /// Also after an error, if names were the reason. Nothing if no name of the
    /// archive depends on the reading.
    pub fn names_read(&self) -> Option<NamesRead> {
        self.names.lock().unwrap().clone()
    }
}

/// Choose one reading for all names. `hint` is the old alphabet of this PC.
pub fn decide(names: &[&[u8]], hint: NameEncoding) -> Result<NamesRead> {
    let _ = (names, hint);
    Err(not_ready())
}

/// Never uses replacement characters. A name that does not fit is an error.
pub fn decode(name: &[u8], encoding: NameEncoding) -> Result<String> {
    let _ = (name, encoding);
    Err(not_ready())
}

/// Refuse a reading that would not be used.
pub(crate) fn check(job: &Job, format: Format) -> Result<()> {
    let unicode = matches!(format, Qf | Seven | Cab);
    ensure!(
        unicode || job.options.names == NameEncoding::Auto,
        not_ready()
    );
    Ok(())
}

#[test]
fn a_chosen_alphabet_is_never_ignored() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("letter.txt");
    fs::write(&source, "words")?;
    let mut job = Job::default();
    job.options.names = NameEncoding::Fixed("Shift_JIS");
    let refused = |result: Result<()>, what: &str| {
        let error = result.expect_err(what).to_string();
        assert_eq!(error, not_ready().to_string(), "{what}");
    };
    for extension in ["zip", "tar", "tar.gz"] {
        let archive = dir.path().join("a").with_extension(extension);
        create(&archive, std::slice::from_ref(&source), &Job::default())?;
        refused(list(&archive, &job).map(drop), extension);
        refused(test(&archive, &job).map(drop), extension);
        let out = dir.path().join("out");
        refused(extract(&archive, &out, &job).map(drop), extension);
        // A single member of a ZIP file is read another way.
        let member = extract_member(&archive, &out, "letter.txt", 5, &job);
        refused(member.map(drop), extension);
        let member = read_member(&archive, "letter.txt", 5, 5, &job);
        refused(member.map(drop), extension);
        assert!(!out.exists(), "{extension}");
    }
    // These formats store all names as Unicode.
    for extension in ["qfold", "7z"] {
        let archive = dir.path().join("a").with_extension(extension);
        create(&archive, std::slice::from_ref(&source), &Job::default())?;
        assert_eq!(list(&archive, &job)?[0].name, "letter.txt");
    }
    Ok(())
}
