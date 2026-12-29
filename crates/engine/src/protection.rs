//! Password-protected .qfold is a binary age file containing a complete QFold
//! stream. Compression, deduplication and all archive metadata are inside it.
use super::*;
use age::secrecy::{ExposeSecret, SecretString};
use io::{BufRead, BufReader};

#[derive(Debug)]
pub struct PasswordRequired;

impl std::fmt::Display for PasswordRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("A password is required to read this archive")
    }
}
impl std::error::Error for PasswordRequired {}

/// Key checks cannot always distinguish an incorrect password from damage.
#[derive(Debug)]
pub struct PasswordRejected;

impl std::fmt::Display for PasswordRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Incorrect password or damaged encrypted archive")
    }
}
impl std::error::Error for PasswordRejected {}

impl Job {
    pub fn set_password(&mut self, password: String) -> Result<()> {
        let secret = SecretString::from(password);
        ensure!(
            !secret.expose_secret().is_empty(),
            "Enter a nonempty password"
        );
        self.password = Some(secret);
        Ok(())
    }
    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }
    pub(super) fn password(&self) -> Option<&str> {
        self.password.as_ref().map(|secret| secret.expose_secret())
    }
}

// age scrypt uses r=8 and p=1. Bound memory to approximately 128 MiB for
// the KDF, independently of the sender's machine and the archive size.
const WORK_FACTOR: u8 = 17;
// Unit tests derive many keys. The integration tests use the real cost.
const WRITE_FACTOR: u8 = if cfg!(test) { 10 } else { WORK_FACTOR };

pub(super) fn writer<W: Write>(out: W, job: &Job) -> Result<age::stream::StreamWriter<W>> {
    job.check()?;
    let mut recipient = age::scrypt::Recipient::new(job.password.clone().ok_or(PasswordRequired)?);
    recipient.set_work_factor(WRITE_FACTOR);
    let enc = age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))?;
    job.check()?;
    Ok(enc.wrap_output(out)?)
}

// Keep age's authenticated random access for the v5 directory and selected frames.
pub(super) trait ReadSeek: Read + io::Seek {}
impl<T: Read + io::Seek> ReadSeek for T {}

pub(super) fn reader(mut input: BufReader<File>, job: &Job) -> Result<Box<dyn ReadSeek>> {
    let prefix = input.fill_buf()?;
    if !prefix.starts_with(b"age-encryption.org/v1\n") {
        return Ok(Box::new(input));
    }
    let secret = job.password.clone().ok_or(PasswordRequired)?;
    // Preflight just the buffered prefix. Refuse oversized headers before
    // asking the streaming parser to read an untrusted file.
    let header = age::Decryptor::new(&prefix[..prefix.len().min(4096)])
        .context("Invalid or oversized encrypted QFold header")?;
    ensure!(header.is_scrypt(), "Expected password-protected QFold data");
    let mut identity = age::scrypt::Identity::new(secret);
    identity.set_max_work_factor(WORK_FACTOR);
    let decrypted = match age::Decryptor::new(input)?
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
    {
        Err(age::DecryptError::DecryptionFailed) => return Err(PasswordRejected.into()),
        result => result?,
    };
    job.check()?;
    Ok(Box::new(decrypted))
}
