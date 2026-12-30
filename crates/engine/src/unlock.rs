//! Find out whether a password fits, without extracting the archive.
use super::*;
use io::{BufRead, BufReader, Seek, SeekFrom};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlocks {
    No,
    /// The archive accepts it, but no content proves it: only the short check
    /// of a ZIP fits, or all files are too large to be read for this.
    Likely,
    /// Proven by decrypted content.
    Yes,
}

/// A file with more bytes than this is not read to its end.
const LIMIT: u64 = 64 << 20;
/// The checksum of a shorter file could fit by chance.
const PROOF: u64 = 4;
const NOT_LOCKED: &str = "This archive needs no password";

/// Try a password. An error means that the archive could not be read, or that it
/// needs no password. `No` can also mean that the archive is damaged. The
/// password of `job` is not used.
pub fn unlocks(path: &Path, password: &str, job: &Job) -> Result<Unlocks> {
    job.check()?;
    let open = || File::open(path).with_context(|| format!("Cannot open {}", path.display()));
    let fits = match Format::detect(path)? {
        Qf => qfold(open()?, password),
        Zip => zip(open()?, password, job),
        Seven => seven(open, password, job),
        Rar => rar(open, path, password, job),
        _ => anyhow::bail!(NOT_LOCKED),
    };
    job.check()?;
    match fits {
        Err(e) if e.is::<PasswordRejected>() => Ok(Unlocks::No),
        fits => fits.with_context(|| format!("Reading {}", path.display())),
    }
}

/// Reads decrypted content only for its checksum.
struct Sink<'a> {
    left: u64,
    full: bool,
    job: &'a Job,
}

impl<'a> Sink<'a> {
    fn new(job: &'a Job) -> Self {
        Self {
            left: LIMIT,
            full: false,
            job,
        }
    }
}

impl Write for Sink<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.job.check()?;
        let Some(left) = self.left.checked_sub(data.len() as u64) else {
            self.full = true;
            return Err(io::Error::other("Too large"));
        };
        self.left = left;
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The best file for a trial comes first: a small one that is still a proof.
fn rank(size: u64) -> (bool, u64) {
    (size < PROOF, size)
}

fn proof(size: u64) -> Unlocks {
    if size < PROOF {
        Unlocks::Likely
    } else {
        Unlocks::Yes
    }
}

/// The key of the whole file is authenticated, so nothing else has to be read.
fn qfold(file: File, password: &str) -> Result<Unlocks> {
    let mut input = BufReader::new(file);
    ensure!(
        input.fill_buf()?.starts_with(b"age-encryption.org/v1\n"),
        NOT_LOCKED
    );
    let mut trial = Job::default();
    trial.set_password(password.to_owned())?;
    protection::reader(input, &trial)?;
    Ok(Unlocks::Yes)
}

fn zip(file: File, password: &str, job: &Job) -> Result<Unlocks> {
    use ::zip::{HasZipMetadata, ZipArchive, result::ZipError};
    let mut archive = ZipArchive::new(BufReader::with_capacity(128 << 10, file))?;
    ensure!(archive.len() <= job.options.max_entries, "Too many entries");
    let mut best = None;
    for i in 0..archive.len() {
        let item = archive.by_index_data(i)?;
        if item.encrypted() {
            // AES has a code of its own, which proves files of any size.
            let aes = item.get_metadata().aes_settings().is_some();
            let (short, size) = rank(item.size());
            let file = (short && !aes, size, i);
            best = Some(best.map_or(file, |other: (bool, u64, usize)| other.min(file)));
        }
    }
    let (short, _, index) = best.context(NOT_LOCKED)?;
    // A wrong password can pass the short check. Then the data makes no sense.
    let wrong = |error: io::Error| match error.raw_os_error() {
        Some(_) => Err(error.into()),
        None => Ok(Unlocks::No),
    };
    let mut item = match archive.by_index_decrypt(index, password.as_bytes()) {
        Err(ZipError::InvalidPassword | ZipError::InvalidArchive(_)) => return Ok(Unlocks::No),
        Err(ZipError::Io(error)) => return wrong(error),
        item => item?,
    };
    let mut sink = Sink::new(job);
    match io::copy(&mut item, &mut sink) {
        Ok(_) if short => Ok(Unlocks::Likely),
        Ok(_) => Ok(Unlocks::Yes),
        Err(_) if sink.full => Ok(Unlocks::Likely),
        Err(error) => wrong(error),
    }
}

fn seven(open: impl Fn() -> Result<File>, password: &str, job: &Job) -> Result<Unlocks> {
    use sevenz_rust2::{ArchiveReader, BlockDecoder, Password};
    const MEMORY_KIB: usize = 512 * 1024;
    let read = |password| -> Result<_> {
        ArchiveReader::new_with_memory_limit(BufReader::new(open()?), password, MEMORY_KIB)
            .map_err(read::seven_error)
    };
    let password = Password::new(password);
    let reader = match read(Password::empty()) {
        // The names are encrypted too, and they have a checksum.
        Err(e) if e.is::<PasswordRequired>() => {
            read(password)?;
            return Ok(Unlocks::Yes);
        }
        reader => reader?,
    };
    let archive = reader.archive();
    // The first file of a block needs no other one to be unpacked before it.
    let mut best: Option<((bool, u64), usize)> = None;
    let mut last = None;
    let mut locked = false;
    for (i, file) in archive.files.iter().enumerate() {
        if !archive.is_file_encrypted(i) {
            continue;
        }
        locked = true;
        let block = archive.stream_map.file_block_index[i];
        if let Some(number) = block
            && file.has_stream
            && block != last
        {
            last = block;
            let file = (rank(file.size), number);
            best = Some(best.map_or(file, |other| other.min(file)));
        }
    }
    ensure!(locked, NOT_LOCKED);
    let Some((_, block)) = best else {
        return Ok(Unlocks::Likely);
    };
    let mut source = BufReader::with_capacity(128 << 10, open()?);
    let mut sink = Sink::new(job);
    let mut proven = 0;
    let decoder =
        BlockDecoder::new_with_memory_limit(1, MEMORY_KIB, block, archive, &password, &mut source);
    let result = decoder.for_each_entries(&mut |file, reader| {
        io::copy(reader, &mut sink)?;
        if file.has_crc {
            proven += file.size;
        }
        Ok(proven < PROOF)
    });
    match result {
        Ok(_) => Ok(proof(proven)),
        Err(_) if sink.full => Ok(Unlocks::Likely),
        // PPMd says this about data that a wrong password made unreadable.
        Err(sevenz_rust2::Error::Other(text)) if text.contains("range decoder") => Ok(Unlocks::No),
        Err(error) => Err(read::seven_error(error)),
    }
}

/// Making a key can take long. The reader asks for no bytes in between.
struct Input<'a>(File, &'a Job);

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check()?;
        self.0.read(buf)
    }
}

impl Seek for Input<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

fn rar(open: impl Fn() -> Result<File>, path: &Path, password: &str, job: &Job) -> Result<Unlocks> {
    use rar_reader::{Archive, Error, Limits, volume_path};
    let mut limits = Limits::default();
    // As for reading the archive.
    limits.max_memory = 528 << 20;
    limits.max_entry_size = job.options.max_bytes;
    limits.max_total_size = job.options.max_bytes;
    limits.max_ratio = u64::MAX;
    limits.max_entries = u32::try_from(job.options.max_entries)?.saturating_add(1000);
    let next = |i| match volume_path(path, i).map(File::open) {
        None => Ok(None),
        Some(Err(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Some(file) => file.map(|file| Some(Input(file, job))),
    };
    let read = |password| -> Result<_> {
        let first = Input(open()?, job);
        Ok(Archive::with_password(
            first,
            next,
            limits.clone(),
            password,
        ))
    };
    let names = matches!(read(None)?, Err(Error::PasswordRequired));
    let mut archive = match read(Some(password))? {
        Err(Error::WrongPassword) => return Ok(Unlocks::No),
        archive => archive?,
    };
    if names {
        return Ok(Unlocks::Yes);
    }
    // A file in a solid stream needs those before it.
    let solid = archive.is_solid();
    let mut before = 0u64;
    let mut best = None;
    for (i, item) in archive.entries().iter().enumerate() {
        let cost = before.saturating_add(item.size);
        if solid {
            before = cost;
        }
        if item.encrypted && item.is_file() {
            let file = (item.size < PROOF, cost, i, item.size);
            best = Some(best.map_or(file, |other: (bool, u64, usize, u64)| other.min(file)));
        }
    }
    let (_, _, index, size) = best.context(NOT_LOCKED)?;
    let mut sink = Sink::new(job);
    match archive.extract(index, &mut sink) {
        Ok(_) => Ok(proof(size)),
        Err(Error::WrongPassword) => Ok(Unlocks::No),
        Err(_) if sink.full => Ok(Unlocks::Likely),
        Err(error) => Err(error.into()),
    }
}
