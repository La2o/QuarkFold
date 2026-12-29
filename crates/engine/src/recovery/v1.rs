//! Version 1 of the records, which is only read. One XOR piece of 1 MiB
//! restores one damaged piece in each stripe of 64.
//!
//! Header: 8-byte magic, original byte count (little-endian u64).
//! Stripe: SHA-256 of each chunk, XOR parity, SHA-256(header || zero-based
//! stripe index as little-endian u64 || chunk hashes || parity).
//! Footer: SHA-256(header || all stripe checksums in order).
use super::*;

const MAGIC: &[u8; 8] = b"QFR1\r\n\x1a\n";
const CHUNK: usize = 1 << 20;
const STRIPE: usize = 64 * CHUNK;

struct Layout {
    length: u64,
    stripes: usize,
    header: [u8; 16],
}

impl Layout {
    fn new(length: u64, job: &Job) -> Result<Self> {
        ensure!(
            length <= job.options.max_bytes
                && length.div_ceil(CHUNK as u64) <= job.options.max_entries as u64,
            "File exceeds recovery limits"
        );
        let stripes = usize::try_from(length.div_ceil(STRIPE as u64))?;
        let mut header = [0; 16];
        header[..8].copy_from_slice(MAGIC);
        header[8..].copy_from_slice(&length.to_le_bytes());
        Ok(Self {
            length,
            stripes,
            header,
        })
    }

    fn sidecar_size(&self) -> u64 {
        let full = self.length / STRIPE as u64;
        let tail = self.length % STRIPE as u64;
        let parity = full * CHUNK as u64 + tail.min(CHUNK as u64);
        let hashes = self.stripes as u64 + self.length.div_ceil(CHUNK as u64) + 1;
        self.header.len() as u64 + parity + hashes * HASH as u64
    }

    fn stripe_len(&self, index: usize) -> usize {
        (self.length - index as u64 * STRIPE as u64).min(STRIPE as u64) as usize
    }

    fn checksum(&self, index: usize, record: &[u8]) -> Hash {
        Sha256::new()
            .chain_update(self.header)
            .chain_update((index as u64).to_le_bytes())
            .chain_update(record)
            .finalize()
            .into()
    }
}

fn record_size(bytes: usize) -> usize {
    bytes.div_ceil(CHUNK) * HASH + bytes.min(CHUNK)
}

// Missing bytes of a short final chunk contribute zero to the parity.
fn xor(parity: &mut [u8], data: &[u8]) {
    for (dst, byte) in parity.iter_mut().zip(data) {
        *dst ^= *byte;
    }
}

fn read_hash(file: &mut File) -> Result<Hash> {
    let mut hash = [0; HASH];
    file.read_exact(&mut hash)
        .context("Truncated recovery records")?;
    Ok(hash)
}

pub(super) fn matches(side: &mut File) -> Result<bool> {
    let mut magic = [0; 8];
    Ok(read_at(side, 0, &mut magic).is_ok() && &magic == MAGIC)
}

/// Restore the damaged chunks of a stripe whose record was verified. Return
/// None if there are too many.
fn restore(data: &mut [u8], damaged: &[usize], record: &mut [u8]) -> Result<Option<()>> {
    let (table, parity) = record.split_at_mut(data.len().div_ceil(CHUNK) * HASH);
    let table = table.as_chunks::<HASH>().0;
    let mut missing = None;
    for &i in damaged {
        // A proven zero chunk contributes nothing to XOR. Restore it
        // without consuming the single parity equation. The stored digest
        // covers the exact original length, including a short final chunk.
        let end = ((i + 1) * CHUNK).min(data.len());
        let chunk = &mut data[i * CHUNK..end];
        chunk.fill(0);
        if Sha256::digest(&*chunk)[..] != table[i] && missing.replace(i).is_some() {
            return Ok(None);
        }
    }
    let Some(index) = missing else {
        return Ok(Some(()));
    };
    // The missing chunk is zero now.
    for chunk in data.chunks(CHUNK) {
        xor(parity, chunk);
    }
    let start = index * CHUNK;
    let len = (data.len() - start).min(CHUNK);
    let recovered = &parity[..len];
    ensure!(
        Sha256::digest(recovered)[..] == table[index],
        "Repaired chunk failed SHA-256 verification"
    );
    data[start..start + len].copy_from_slice(recovered);
    Ok(Some(()))
}

/// Compare the archive with its records and try all repairs. `original` gets
/// the repaired archive in order, with zeros for what is beyond repair.
pub(super) fn run(
    input: &mut impl Source,
    side: &mut File,
    phase: &'static str,
    mut original: impl FnMut(u64, &[u8]) -> Result<()>,
    job: &Job,
) -> Result<Found> {
    let mut header = [0u8; 16];
    read_at(side, 0, &mut header).context("Truncated recovery header")?;
    let layout = Layout::new(u64::from_le_bytes(header[8..].try_into()?), job)?;
    ensure!(
        layout.sidecar_size() == side.metadata()?.len(),
        "Incorrect recovery file size"
    );
    begin(job, phase, layout.length);
    let length = input.seek(SeekFrom::End(0))?;
    let mut found = Found {
        extra: length > layout.length,
        same_length: length == layout.length,
        ..Found::default()
    };
    let mut root = Sha256::new().chain_update(header);
    let size = layout.length.min(STRIPE as u64) as usize;
    let mut data = vec![0; size];
    let mut record = vec![0; record_size(size)];
    for i in 0..layout.stripes {
        job.check()?;
        let len = layout.stripe_len(i);
        let record = &mut record[..record_size(len)];
        side.read_exact(record)
            .context("Truncated recovery stripe")?;
        let expected = read_hash(side)?;
        ensure!(
            layout.checksum(i, record) == expected,
            "Damaged recovery records for stripe {}",
            i + 1
        );
        root.update(expected);
        let data = &mut data[..len];
        let start = i as u64 * STRIPE as u64;
        let present = length.saturating_sub(start).min(len as u64) as usize;
        let mut bad = Vec::new();
        for (n, part) in data[..present].chunks_mut(8 * CHUNK).enumerate() {
            let first = n * 8;
            let at = start + (first * CHUNK) as u64;
            bad.extend(
                read_pieces(input, at, part, CHUNK, job)?
                    .iter()
                    .map(|i| first + i),
            );
        }
        data[present..].fill(0);
        job.done.fetch_add((len - present) as u64, Relaxed);
        let table = record.as_chunks::<HASH>().0;
        let mut damaged = Vec::new();
        for (n, hash) in digests(data, CHUNK).iter().enumerate() {
            let full = ((n + 1) * CHUNK).min(len) <= present;
            found.present += u64::from(full);
            if full && !bad.contains(&n) && *hash == table[n] {
                found.matched += 1;
            } else {
                damaged.push(n);
            }
        }
        let restored = restore(data, &damaged, record)
            .with_context(|| format!("Cannot repair stripe {}", i + 1))?;
        if restored.is_none() {
            found.hopeless = true;
        }
        let first = i as u64 * 64;
        found.lost.extend(damaged.iter().map(|&n| first + n as u64));
        original(start, data)?;
    }
    ensure!(
        root.finalize()[..] == read_hash(side)?,
        "Damaged recovery file checksum"
    );
    found.whole = found.lost.is_empty() && !found.extra;
    Ok(found)
}

/// The writer up to 0.15.1, to test the reader.
#[cfg(test)]
pub(super) fn create(input: &Path, records: &Path) -> Result<()> {
    let bytes = std::fs::read(input)?;
    let layout = Layout::new(bytes.len() as u64, &Job::default())?;
    let mut out = layout.header.to_vec();
    let mut root = Sha256::new().chain_update(layout.header);
    for (i, data) in bytes.chunks(STRIPE).enumerate() {
        let mut parity = vec![0; data.len().min(CHUNK)];
        let start = out.len();
        for chunk in data.chunks(CHUNK) {
            out.extend(Sha256::digest(chunk));
            xor(&mut parity, chunk);
        }
        out.extend(parity);
        let checksum = layout.checksum(i, &out[start..]);
        out.extend(checksum);
        root.update(checksum);
    }
    out.extend(root.finalize());
    std::fs::write(records, out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Files {
        _dir: tempfile::TempDir,
        input: PathBuf,
        records: PathBuf,
        output: PathBuf,
    }

    fn files(bytes: &[u8]) -> Result<Files> {
        let dir = tempfile::tempdir()?;
        let path = |name: &str| dir.path().join(name);
        let files = Files {
            input: path("file.bin"),
            records: path("file.qfr"),
            output: path("fixed.bin"),
            _dir: dir,
        };
        fs::write(&files.input, bytes)?;
        create(&files.input, &files.records)?;
        Ok(files)
    }

    #[test]
    fn repairs_one_chunk_in_each_stripe_including_truncated_tail() -> Result<()> {
        let mut original = vec![0; STRIPE + 3];
        original[..3].copy_from_slice(b"abc");
        original[CHUNK..CHUNK + 3].copy_from_slice(b"xyz");
        original[STRIPE..].copy_from_slice(b"end");
        let f = files(&original)?;
        let mut damaged = original.clone();
        damaged[..3].copy_from_slice(b"bad");
        damaged.truncate(STRIPE);
        fs::write(&f.input, &damaged)?;
        let job = Job::default();
        assert_eq!(repair(&f.input, &f.records, &f.output, &job)?, 2);
        assert!(fs::read(&f.output)? == original);
        assert!(fs::read(&f.input)? == damaged);
        Ok(())
    }

    #[test]
    fn zero_chunks_leave_parity_available_and_cancellation_allows_retry() -> Result<()> {
        let mut original = vec![0; 3 * CHUNK + 173];
        original[CHUNK + 7] = 17;
        let f = files(&original)?;
        fs::write(&f.input, vec![99; CHUNK + 128])?;
        let cancelled = Job::default();
        cancelled.cancel();
        assert!(repair(&f.input, &f.records, &f.output, &cancelled).is_err());
        assert!(!f.output.exists());
        assert_eq!(repair(&f.input, &f.records, &f.output, &Job::default())?, 4);
        assert!(fs::read(&f.output)? == original);
        Ok(())
    }

    #[test]
    fn two_unknown_losses_in_one_stripe_are_too_much() -> Result<()> {
        let original: Vec<u8> = (0..3 * CHUNK).map(|i| (i / 7) as u8).collect();
        let f = files(&original)?;
        let mut damaged = original.clone();
        damaged[CHUNK - 1] ^= 1;
        damaged[CHUNK] ^= 1;
        fs::write(&f.input, &damaged)?;
        let job = Job::default();
        assert_eq!(check(&f.input, &f.records, &job)?, Verdict::TooMuch);
        assert!(repair(&f.input, &f.records, &f.output, &job).is_err());
        assert!(!f.output.exists());
        Ok(())
    }

    #[test]
    fn invalid_records_or_incorrect_reconstruction_publish_nothing() -> Result<()> {
        let f = files(b"abc")?;
        let job = Job::default();
        let mut bytes = fs::read(&f.records)?;
        fs::write(&f.input, b"bad")?;
        for i in [0, 8, 16, 16 + HASH, 16 + HASH + 3, bytes.len() - 1] {
            bytes[i] ^= 1;
            fs::write(&f.records, &bytes)?;
            assert!(repair(&f.input, &f.records, &f.output, &job).is_err());
            bytes[i] ^= 1;
        }
        fs::write(&f.records, &bytes[..bytes.len() - 1])?;
        assert!(repair(&f.input, &f.records, &f.output, &job).is_err());
        // Recompute both tags for deliberately incorrect parity. The
        // recovered chunk must still match its original independent digest.
        let layout = Layout::new(3, &job)?;
        let end = 16 + HASH + 3;
        bytes[16 + HASH] ^= 1;
        let tag = layout.checksum(0, &bytes[16..end]);
        bytes[end..end + HASH].copy_from_slice(&tag);
        let root = Sha256::new()
            .chain_update(layout.header)
            .chain_update(tag)
            .finalize();
        bytes[end + HASH..].copy_from_slice(&root);
        fs::write(&f.records, &bytes)?;
        let err = repair(&f.input, &f.records, &f.output, &job).unwrap_err();
        assert!(format!("{err:#}").contains("failed SHA-256 verification"));
        assert!(!f.output.exists());
        assert_eq!(fs::read(&f.input)?, b"bad");
        Ok(())
    }
}
