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

#[cfg(test)]
mod tests {
    use super::*;
    use age::DecryptError;

    #[test]
    fn header_limits_come_before_the_password_step() -> Result<()> {
        let root = tempfile::tempdir()?;
        let input = root.path().join("private.bin");
        // Three encrypted chunks of 64 KiB.
        let mut state = 7u32;
        let data: Vec<u8> = (0..150_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        fs::write(&input, &data)?;
        let protected = |password: &str| -> Result<Job> {
            let mut job = Job::default();
            job.set_password(password.into())?;
            Ok(job)
        };
        let job = protected("example")?;
        let archive = root.path().join("sample.qfold");
        create(&archive, &[input], &job)?;
        let raw = fs::read(&archive)?;
        let lines: Vec<_> = raw.splitn(5, |b| *b == b'\n').collect();
        let [version, recipient, key, mac, stream] = lines[..] else {
            panic!("Unexpected header");
        };
        let salt = str::from_utf8(recipient)?
            .strip_prefix("-> scrypt ")
            .and_then(|rest| rest.strip_suffix(" 10"))
            .unwrap();
        let with = |recipient: &str| [version, recipient.as_bytes(), key, mac, stream].join(&b'\n');
        assert!(with(&format!("-> scrypt {salt} 10")) == raw);

        let changed = root.path().join("changed.qfold");
        let out = root.path().join("out");
        let count = fs::read_dir(root.path())?.count() + 1;
        let refused = |bytes: &[u8], job: &Job| -> Result<anyhow::Error> {
            fs::write(&changed, bytes)?;
            let error = extract(&changed, &out, job).unwrap_err();
            assert_eq!(fs::read_dir(root.path())?.count(), count, "{error:#}");
            Ok(error)
        };
        // The stream starts with a nonce of 16 bytes, which is checked with the header.
        let room = 4096 - (raw.len() - stream.len() + 16) - 1;
        let long = |n: usize| with(&format!("-> scrypt {salt} 10 {}", "a".repeat(n)));
        let other = "Expected password-protected QFold data";
        let oversized = "Invalid or oversized encrypted QFold header";
        // The password step would tell the wrong password from the right one.
        for job in [&job, &protected("wrong")?] {
            for cost in [18, 63] {
                let error = refused(&with(&format!("-> scrypt {salt} {cost}")), job)?;
                assert!(
                    matches!(
                        error.downcast_ref(),
                        Some(DecryptError::ExcessiveWork { required, .. }) if *required == cost
                    ),
                    "{error:#}"
                );
            }
            let error = refused(&with(&format!("-> X25519 {salt}")), job)?;
            assert_eq!(error.to_string(), other);
            let error = refused(&long(room + 1), job)?;
            assert_eq!(error.to_string(), oversized);
            // This header is wrong as well, but not too long.
            let error = refused(&long(room), job)?;
            assert_ne!(error.to_string(), oversized);
            assert!(matches!(
                error.downcast_ref(),
                Some(DecryptError::InvalidHeader)
            ));
        }
        let error = refused(&with(&format!("-> scrypt {salt} 18")), &Job::default())?;
        assert!(error.is::<PasswordRequired>());

        // The salt, the checksum of the header and the first two chunks.
        let start = raw.len() - stream.len();
        let salt = version.len() + 1 + "-> scrypt ".len();
        for at in [salt, start - 10, start + 100, start + 70_000] {
            let mut bytes = raw.clone();
            bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
            let error = refused(&bytes, &job)?;
            assert_eq!(error.is::<PasswordRejected>(), at == salt, "{error:#}");
            let header = matches!(error.downcast_ref(), Some(DecryptError::InvalidMac));
            assert_eq!(header, at == start - 10, "{error:#}");
        }
        extract(&archive, &out, &job)?;
        assert!(fs::read(out.join("private.bin"))? == data);
        Ok(())
    }
}
