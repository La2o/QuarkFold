//! Indexed QFold stores file metadata once, in a bounded compressed directory.
use super::*;
use io::{Seek, SeekFrom};
use sha2::{Digest, Sha256};

pub(crate) const MAGIC: &[u8; 8] = b"QFAR\r\n\x1a\x05";
pub(crate) const V6: &[u8; 8] = b"QFAR\r\n\x1a\x06";
// The indexed preview has the same frame semantics. Never emit its signature.
pub(crate) const LAB: &[u8; 8] = b"Q6LAB\r\n\x02";

pub(crate) fn signature(buf: &[u8]) -> bool {
    if buf.starts_with(LAB) || buf.starts_with(V6) {
        return true;
    }
    buf.starts_with(MAGIC)
}
const TRAILER: &[u8; 8] = b"QF5IDX\r\n";
const FOOTER: u64 = 56;
const LIMIT: usize = 128 << 20;
pub(crate) const MAX_FRAMES: usize = 1 << 20;

// The start of 1601, where Windows dates begin, and the end of 9999.
const FIRST_DATE: i64 = -11_644_473_600;
const LAST_DATE: i64 = 253_402_300_799;

/// The date that the directory holds for a file, in whole seconds.
pub(crate) fn stored_date(seconds: i64) -> i64 {
    // Released Windows versions cannot restore the very first date.
    seconds.clamp(FIRST_DATE + 1, LAST_DATE)
}

/// Check the visible signature only. For encrypted archives use list_with_index.
/// Whether an edit can copy compressed blocks. False for protected archives.
pub fn is_v6(path: &Path) -> bool {
    let mut sig = [0; 8];
    path.is_file()
        && File::open(path)
            .and_then(|mut f| f.read_exact(&mut sig))
            .is_ok()
        && sig == *V6
}

pub fn is_indexed(path: &Path) -> bool {
    let mut sig = [0; 8];
    path.is_file()
        && File::open(path)
            .and_then(|mut f| f.read_exact(&mut sig))
            .is_ok()
        && signature(&sig)
}

#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub raw: u32,
    pub packed: u32,
    pub crc: u32,
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    File,
    Directory,
    Copy(usize),
    Recipe(u64),
}

pub(crate) struct Record {
    pub entry: Entry,
    pub offset: u64,
    pub mtime: i64,
    pub kind: Kind,
}

pub(crate) struct Directory {
    pub hybrid: bool,
    pub records: Vec<Record>,
    pub frames: Vec<Frame>,
    pub end: u64,
}

pub(crate) struct Builder {
    data: Vec<u8>,
}
impl Builder {
    pub fn new(count: usize) -> Result<Self> {
        Ok(Self {
            data: u32::try_from(count)?.to_le_bytes().to_vec(),
        })
    }
    pub fn push(&mut self, entry: &Entry, mtime: i64, kind: Kind) -> Result<()> {
        let mtime = stored_date(mtime);
        let (tag, extra) = match kind {
            Kind::File => (0, 0),
            Kind::Directory => (1, 0),
            Kind::Copy(n) => (2, n as u64),
            Kind::Recipe(n) => (3, n),
        };
        let data = &mut self.data;
        ensure!(
            data.len() + 27 + entry.name.len() <= LIMIT,
            "QFold directory too large"
        );
        data.push(tag);
        data.extend(entry.size.to_le_bytes());
        data.extend(mtime.to_le_bytes());
        data.extend(extra.to_le_bytes());
        data.extend(u16::try_from(entry.name.len())?.to_le_bytes());
        data.extend(entry.name.as_bytes());
        Ok(())
    }

    pub fn finish(self, out: &mut dyn Write, frames: &[Frame]) -> Result<()> {
        let mut data = self.data;
        ensure!(
            frames.len() <= MAX_FRAMES && data.len() + 4 + 12 * frames.len() <= LIMIT,
            "QFold directory too large"
        );
        data.extend((frames.len() as u32).to_le_bytes());
        for frame in frames {
            data.extend(frame.raw.to_le_bytes());
            data.extend(frame.packed.to_le_bytes());
            data.extend(frame.crc.to_le_bytes());
        }
        let packed = zstd::bulk::compress(&data, 5)?;
        ensure!(packed.len() <= LIMIT, "QFold directory too large");
        out.write_all(&packed)?;
        out.write_all(&(packed.len() as u64).to_le_bytes())?;
        out.write_all(&(data.len() as u64).to_le_bytes())?;
        out.write_all(&Sha256::digest(&packed))?;
        out.write_all(TRAILER)?;
        Ok(())
    }
}

fn take<const N: usize>(s: &mut &[u8]) -> Result<[u8; N]> {
    let mut b = [0; N];
    s.read_exact(&mut b)?;
    Ok(b)
}
impl Directory {
    pub fn load(file: &mut (impl Read + Seek), job: &Job) -> Result<Self> {
        Self::load_with(file, job, Index::default())
    }

    pub fn load_with(file: &mut (impl Read + Seek), job: &Job, mut index: Index) -> Result<Self> {
        job.check()?;
        file.seek(SeekFrom::Start(0))?;
        let mut sig = [0; 8];
        file.read_exact(&mut sig)?;
        ensure!(signature(&sig), "Expected an indexed QFold archive");
        let footer = file.seek(SeekFrom::End(-(FOOTER as i64)))?;
        let mut bytes = [0u8; FOOTER as usize];
        file.read_exact(&mut bytes)?;
        let mut s = &bytes[..];
        let packed = u64::from_le_bytes(take(&mut s)?);
        let raw = u64::from_le_bytes(take(&mut s)?);
        let hash = take::<32>(&mut s)?;
        ensure!(
            s == TRAILER
                && (1..=LIMIT as u64).contains(&packed)
                && (8..=LIMIT as u64).contains(&raw)
                && footer >= packed + 21,
            "Invalid indexed QFold trailer"
        );
        let end = footer - packed;
        file.seek(SeekFrom::Start(end))?;
        let mut buf = vec![0; packed as usize];
        file.read_exact(&mut buf)?;
        ensure!(
            Sha256::digest(&buf)[..] == hash,
            "QFold directory checksum failed"
        );
        let data = zstd::bulk::decompress(&buf, raw as usize)?;
        // Directory validation builds a temporary set of normalized paths.
        // Release the packed bytes before that set grows.
        drop(buf);
        ensure!(data.len() == raw as usize, "Wrong QFold directory size");
        let mut s = &data[..];
        let count = u32::from_le_bytes(take(&mut s)?) as usize;
        ensure!(
            count > 0 && count <= job.options.max_entries && count <= s.len() / 28,
            "Invalid QFold entry count"
        );
        let mut offset = 0u64;
        let mut records = Vec::<Record>::with_capacity(count.min(16384));
        for i in 0..count {
            let [tag] = take(&mut s)?;
            let size = u64::from_le_bytes(take(&mut s)?);
            let mtime = i64::from_le_bytes(take(&mut s)?);
            ensure!(
                (FIRST_DATE..=LAST_DATE).contains(&mtime),
                "Invalid QFold timestamp"
            );
            let extra = u64::from_le_bytes(take(&mut s)?);
            let n = u16::from_le_bytes(take(&mut s)?) as usize;
            ensure!(n <= 4096 && n <= s.len(), "Invalid QFold name");
            let name = std::str::from_utf8(&s[..n])?.to_owned();
            s = &s[n..];
            let entry = Entry {
                name,
                dir: tag == 1,
                size,
            };
            index.register(&entry, job)?;
            let (kind, stored) = match tag {
                0 if extra == 0 => (Kind::File, size),
                1 if extra == 0 => (Kind::Directory, 0),
                2 if extra < i as u64 && size > 0 => {
                    let from = &records[extra as usize];
                    ensure!(
                        matches!(from.kind, Kind::File) && from.entry.size == size,
                        "Invalid QFold copy"
                    );
                    (Kind::Copy(extra as usize), 0)
                }
                3 if size >= 65536 && (29..size).contains(&extra) => (Kind::Recipe(extra), extra),
                _ => anyhow::bail!("Invalid QFold record"),
            };
            if i == records.capacity() && count - i < i {
                // Keep gradual growth for untrusted counts, but bound the
                // last allocation to the actual number of records.
                records.reserve_exact(count - i);
            }
            records.push(Record {
                entry,
                mtime,
                kind,
                offset,
            });
            offset = offset.checked_add(stored).context("Invalid QFold size")?;
        }
        index.check_folders(job)?;
        drop(index);
        let n = u32::from_le_bytes(take(&mut s)?) as usize;
        ensure!(
            n <= MAX_FRAMES && s.len() == n * 12,
            "Invalid QFold frame count"
        );
        let hybrid = &sig != MAGIC;
        let max_frame = if hybrid { qf::LARGE as u32 } else { 2 << 20 };
        let mut frames = Vec::with_capacity(n);
        let (mut decoded, mut encoded) = (0u64, 21u64);
        for _ in 0..n {
            let raw = u32::from_le_bytes(take(&mut s)?);
            let packed = u32::from_le_bytes(take(&mut s)?);
            let crc = u32::from_le_bytes(take(&mut s)?);
            ensure!(
                raw > 0 && raw <= max_frame && packed > 0 && packed <= raw,
                "Invalid QFold frame"
            );
            frames.push(Frame { raw, packed, crc });
            decoded += u64::from(raw);
            encoded += 13 + u64::from(packed);
        }
        ensure!(
            decoded == offset && encoded == end,
            "QFold directory and data disagree"
        );
        file.seek(SeekFrom::Start(0))?;
        Ok(Self {
            hybrid,
            records,
            frames,
            end,
        })
    }
}
