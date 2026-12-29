//! Read the files of an archive without writing them anywhere.
use super::*;

/// Gets one file after another: `begin`, any number of `data`, then `end` or
/// `failed`. An error from any of them stops the visit.
pub trait Receiver {
    /// Returns whether the content is wanted. Without it there is no `data`, and
    /// no `end` either.
    fn begin(&mut self, entry: &Entry) -> Result<bool>;

    fn data(&mut self, bytes: &[u8]) -> Result<()>;

    /// The size and the checksums of the format are right.
    fn end(&mut self) -> Result<()>;

    /// The file is damaged. Without an error from here, the visit goes on with
    /// the next file where the format allows it.
    fn failed(&mut self, error: anyhow::Error) -> Result<()> {
        Err(error)
    }
}

/// Visit the `chosen` files, or all. A folder includes its contents. A path that
/// is missing is an error, and links are left out and noted in the job.
pub fn visit_files(
    path: &Path,
    chosen: Option<&[String]>,
    job: &Job,
    receiver: &mut dyn Receiver,
) -> Result<Summary> {
    let _ = (path, chosen, job, receiver);
    Err(not_ready())
}

#[test]
fn a_receiver_gets_the_bytes_that_pass_the_checks() -> Result<()> {
    let job = Job::default();
    let mut got = Vec::new();
    let mut receive = |bytes: &[u8]| {
        got.extend_from_slice(bytes);
        Ok(())
    };
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut receive),
        remaining: 5,
        job: &job,
    };
    target.write_all(b"abc")?;
    target.write_all(b"de")?;
    assert!(target.write_all(b"f").is_err());
    assert_eq!(target.remaining, 0);
    assert_eq!(got, b"abcde");
    let mut full = |_: &[u8]| Err(io::Error::other("full"));
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut full),
        remaining: 1,
        job: &job,
    };
    assert_eq!(target.write_all(b"a").unwrap_err().to_string(), "full");

    // `write_all` repeats an interrupted write, but the bytes are already out.
    let mut got = Vec::new();
    let mut interrupted = |bytes: &[u8]| {
        got.extend_from_slice(bytes);
        match got.len() {
            3 => Err(io::ErrorKind::Interrupted.into()),
            _ => Ok(()),
        }
    };
    let mut target = Target {
        file: None,
        memory: None,
        receiver: Some(&mut interrupted),
        remaining: 3,
        job: &job,
    };
    assert!(target.write_all(b"abc").is_err());
    assert_eq!(got, b"abc");
    Ok(())
}
