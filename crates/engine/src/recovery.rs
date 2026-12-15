//! QFR1 protects the stored bytes of a file without parsing or decrypting it.
//! Keep the sidecar private: parity alone reveals a single-chunk stripe.
//! Checksums detect damage, but cannot authenticate an untrusted sidecar.
//!
//! Header: 8-byte magic, original byte count (little-endian u64).
//! Stripe: SHA-256 of each chunk, XOR parity, SHA-256(header || zero-based
//! stripe index as little-endian u64 || chunk hashes || parity).
//! Footer: SHA-256(header || all stripe checksums in order).
use crate::{Job, destination, volumes::open_file};
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, Metadata},
    io::{Read, Write},
    path::Path,
    sync::atomic::Ordering::Relaxed,
};
use tempfile::NamedTempFile;

const MAGIC: &[u8; 8] = b"QFR1\r\n\x1a\n";
const CHUNK: usize = 1 << 20;
const STRIPE: usize = 64 * CHUNK;
const HASH: usize = 32;
type Hash = [u8; HASH];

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

// Reuse one stripe and one record regardless of the archive size. Hashing
// independent chunks in parallel avoids one serial SHA pass over a large file.
struct Workspace {
    data: Vec<u8>,
    record: Vec<u8>,
    pool: Option<rayon::ThreadPool>,
}

impl Workspace {
    fn new(layout: &Layout, job: &Job, phase: &'static str) -> Result<Self> {
        job.check()?;
        job.done.store(0, Relaxed);
        job.total.store(layout.length, Relaxed);
        job.phase(phase, layout.stripes);
        let size = layout.length.min(STRIPE as u64) as usize;
        let threads = job.options.threads.min(8).min(size.div_ceil(CHUNK));
        let pool = if threads > 1 {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()?,
            )
        } else {
            None
        };
        Ok(Self {
            data: vec![0; size],
            record: vec![0; record_size(size)],
            pool,
        })
    }
}

fn record_size(bytes: usize) -> usize {
    bytes.div_ceil(CHUNK) * HASH + bytes.min(CHUNK)
}

fn read_stripe(file: &mut File, data: &mut [u8], job: &Job) -> Result<()> {
    for chunk in data.chunks_mut(CHUNK) {
        job.check()?;
        file.read_exact(chunk)?;
        job.done.fetch_add(chunk.len() as u64, Relaxed);
    }
    Ok(())
}

fn hashes(data: &[u8], pool: Option<&rayon::ThreadPool>) -> Vec<Hash> {
    fn digest(chunk: &[u8]) -> Hash {
        Sha256::digest(chunk).into()
    }
    if let Some(pool) = pool {
        pool.install(|| data.par_chunks(CHUNK).map(digest).collect())
    } else {
        data.chunks(CHUNK).map(digest).collect()
    }
}

// Missing bytes of a short final chunk contribute zero to the parity.
fn xor(parity: &mut [u8], data: &[u8]) {
    for (dst, byte) in parity.iter_mut().zip(data) {
        *dst ^= *byte;
    }
}

fn unchanged(file: &File, initial: &Metadata) -> Result<()> {
    let final_meta = file.metadata()?;
    ensure!(
        initial.len() == final_meta.len() && initial.modified()? == final_meta.modified()?,
        "Input changed during recovery operation"
    );
    Ok(())
}

fn publish(mut stage: NamedTempFile, path: &Path, job: &Job) -> Result<()> {
    stage.flush()?;
    job.check()?;
    stage.persist_noclobber(path)?;
    Ok(())
}

/// Write a separate recovery file without changing the original.
pub fn create(archive: &Path, records: &Path, job: &Job) -> Result<()> {
    job.check()?;
    let output = destination(records)?;
    let mut input = open_file(archive)?;
    let initial = input.metadata()?;
    let layout = Layout::new(initial.len(), job)?;
    let mut stage = NamedTempFile::new_in(output.parent().unwrap())?;
    stage.write_all(&layout.header)?;
    let mut root = Sha256::new().chain_update(layout.header);
    let mut work = Workspace::new(&layout, job, "Creating recovery records")?;
    let name = archive.file_name().unwrap_or_default().to_string_lossy();
    for i in 0..layout.stripes {
        job.item(i, &name);
        let len = layout.stripe_len(i);
        let data = &mut work.data[..len];
        read_stripe(&mut input, data, job)?;
        let record = &mut work.record[..record_size(len)];
        let (table, parity) = record.split_at_mut(len.div_ceil(CHUNK) * HASH);
        parity.fill(0);
        for ((chunk, entry), hash) in data
            .chunks(CHUNK)
            .zip(table.as_chunks_mut::<HASH>().0)
            .zip(hashes(data, work.pool.as_ref()))
        {
            job.check()?;
            entry.copy_from_slice(&hash);
            xor(parity, chunk);
        }
        let checksum = layout.checksum(i, record);
        stage.write_all(record)?;
        stage.write_all(&checksum)?;
        root.update(checksum);
    }
    stage.write_all(&root.finalize())?;
    unchanged(&input, &initial)?;
    publish(stage, &output, job)
}

fn read_hash(file: &mut File) -> Result<Hash> {
    let mut hash = [0; HASH];
    file.read_exact(&mut hash)
        .context("Truncated recovery records")?;
    Ok(hash)
}

// All checksums and parity have already been checked against the stripe tag.
// Healthy stripes need no XOR pass. A damaged stripe needs no second disk read.
fn restore(
    data: &mut [u8],
    present: usize,
    record: &mut [u8],
    pool: Option<&rayon::ThreadPool>,
    job: &Job,
) -> Result<usize> {
    let (table, parity) = record.split_at_mut(data.len().div_ceil(CHUNK) * HASH);
    let mut missing = None;
    let mut repaired = 0;
    let mut full_zero_digest: Option<Hash> = None;
    for (i, (hash, expected)) in hashes(data, pool)
        .iter()
        .zip(table.as_chunks::<HASH>().0)
        .enumerate()
    {
        job.check()?;
        if ((i + 1) * CHUNK).min(data.len()) > present || hash.as_slice() != expected {
            repaired += 1;
            // A proven zero chunk contributes nothing to XOR. Restore it
            // without consuming the single parity equation. The stored digest
            // covers the exact original length, including a short final chunk.
            let start = i * CHUNK;
            let end = (start + CHUNK).min(data.len());
            let chunk = &mut data[start..end];
            chunk.fill(0);
            let zeros: Hash = if chunk.len() == CHUNK {
                *full_zero_digest.get_or_insert_with(|| Sha256::digest(&*chunk).into())
            } else {
                Sha256::digest(&*chunk).into()
            };
            if zeros.as_slice() == expected {
                continue;
            }
            ensure!(
                missing.is_none(),
                "Multiple damaged chunks of unknown content in one stripe. Only one can be repaired."
            );
            missing = Some(i);
        }
    }
    let Some(index) = missing else {
        return Ok(repaired);
    };
    for (i, chunk) in data.chunks(CHUNK).enumerate() {
        job.check()?;
        if i != index {
            xor(parity, chunk);
        }
    }
    let start = index * CHUNK;
    let len = (data.len() - start).min(CHUNK);
    let recovered = &parity[..len];
    let hash: Hash = Sha256::digest(recovered).into();
    ensure!(
        hash.as_slice() == &table[index * HASH..(index + 1) * HASH],
        "Repaired chunk failed SHA-256 verification"
    );
    data[start..start + len].copy_from_slice(recovered);
    Ok(repaired)
}

/// Recover verified zero chunks plus at most one unknown chunk per stripe.
/// Write a new file and return the number of repaired chunks.
pub fn repair(archive: &Path, records: &Path, output: &Path, job: &Job) -> Result<usize> {
    job.check()?;
    let output = destination(output)?;
    let mut input = open_file(archive)?;
    let mut sidecar = open_file(records)?;
    let initial = input.metadata()?;
    let sidecar_meta = sidecar.metadata()?;
    let mut header = [0u8; 16];
    sidecar
        .read_exact(&mut header)
        .context("Truncated recovery header")?;
    ensure!(&header[..8] == MAGIC, "Invalid recovery format or version");
    let layout = Layout::new(u64::from_le_bytes(header[8..].try_into()?), job)?;
    ensure!(
        layout.sidecar_size() == sidecar_meta.len(),
        "Incorrect recovery file size"
    );
    ensure!(
        initial.len() <= layout.length,
        "Input is larger than the original archive"
    );
    let mut root = Sha256::new().chain_update(header);
    let mut stage = NamedTempFile::new_in(output.parent().unwrap())?;
    let mut work = Workspace::new(&layout, job, "Verifying and repairing")?;
    let name = archive.file_name().unwrap_or_default().to_string_lossy();
    let mut repaired = 0;
    let mut remaining = initial.len();
    for i in 0..layout.stripes {
        job.check()?;
        job.item(i, &name);
        let len = layout.stripe_len(i);
        let record = &mut work.record[..record_size(len)];
        sidecar
            .read_exact(record)
            .context("Truncated recovery stripe")?;
        let expected = read_hash(&mut sidecar)?;
        ensure!(
            layout.checksum(i, record) == expected,
            "Damaged recovery records for stripe {}",
            i + 1
        );
        root.update(expected);
        let data = &mut work.data[..len];
        let present = remaining.min(len as u64) as usize;
        remaining -= present as u64;
        read_stripe(&mut input, &mut data[..present], job)?;
        data[present..].fill(0);
        repaired += restore(data, present, record, work.pool.as_ref(), job)
            .with_context(|| format!("Cannot repair stripe {}", i + 1))?;
        job.done.fetch_add((len - present) as u64, Relaxed);
        for chunk in data.chunks(CHUNK) {
            job.check()?;
            stage.write_all(chunk)?;
        }
    }
    let actual: Hash = root.finalize().into();
    ensure!(
        actual == read_hash(&mut sidecar)?,
        "Damaged recovery file checksum"
    );
    unchanged(&input, &initial)?;
    unchanged(&sidecar, &sidecar_meta)?;
    publish(stage, &output, job)?;
    Ok(repaired)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Seek, SeekFrom},
    };

    #[test]
    fn repairs_one_chunk_in_each_stripe_including_truncated_tail() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("file.qfold");
        let records = dir.path().join("file.qfr");
        let output = dir.path().join("fixed.qfold");
        let mut job = Job::default();
        job.track_items();
        let mut file = File::create(&input)?;
        file.write_all(b"abc")?;
        file.seek(SeekFrom::Start(CHUNK as u64))?;
        file.write_all(b"xyz")?;
        file.seek(SeekFrom::Start(STRIPE as u64))?;
        file.write_all(b"end")?;
        drop(file);
        create(&input, &records, &job)?;
        let mut file = File::options().write(true).open(&input)?;
        file.write_all(b"bad")?;
        file.set_len(STRIPE as u64)?;
        drop(file);
        assert_eq!(repair(&input, &records, &output, &job)?, 2);
        assert_eq!(job.progress().unwrap().items, 2);
        assert_eq!(job.done.load(Relaxed), (STRIPE + 3) as u64);
        assert_eq!(fs::metadata(&input)?.len(), STRIPE as u64);
        let mut file = File::open(&output)?;
        let mut bytes = [0; 3];
        for (offset, expected) in [(0, b"abc"), (CHUNK, b"xyz"), (STRIPE, b"end")] {
            file.seek(SeekFrom::Start(offset as u64))?;
            file.read_exact(&mut bytes)?;
            assert_eq!(&bytes, expected);
        }
        assert_eq!(file.metadata()?.len(), (STRIPE + 3) as u64);
        Ok(())
    }

    #[test]
    fn verifies_clean_empty_and_small_files_without_overwriting() -> Result<()> {
        let job = Job::default();
        for bytes in [b"".as_slice(), b"abc"] {
            let dir = tempfile::tempdir()?;
            let input = dir.path().join("store");
            let records = dir.path().join("store.qfr");
            let output = dir.path().join("copy");
            fs::write(&input, bytes)?;
            create(&input, &records, &job)?;
            assert!(create(&input, &records, &job).is_err());
            assert!(repair(&input, &records, &input, &job).is_err());
            assert_eq!(repair(&input, &records, &output, &job)?, 0);
            assert_eq!(fs::read(&output)?, bytes);
            assert!(repair(&input, &records, &output, &job).is_err());
            assert_eq!(fs::read(&input)?, bytes);
        }
        Ok(())
    }

    #[test]
    fn zero_chunks_leave_parity_available_and_cancellation_allows_retry() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("source");
        let side = temp.path().join("source.qfr");
        let out = temp.path().join("fixed");
        let mut original = vec![0; 3 * CHUNK + 173];
        original[CHUNK + 7] = 17;
        fs::write(&source, &original)?;
        create(&source, &side, &Job::default())?;
        let damaged = vec![99; CHUNK + 128];
        fs::write(&source, &damaged)?;
        let cancelled = Job::default();
        cancelled.cancel();
        assert!(repair(&source, &side, &out, &cancelled).is_err());
        assert!(!out.exists());
        assert_eq!(repair(&source, &side, &out, &Job::default())?, 4);
        assert_eq!(fs::read(&source)?, damaged);
        assert_eq!(fs::read(&out)?, original);
        fs::write(&source, &original[..2 * CHUNK])?;
        let tail = temp.path().join("tail");
        assert_eq!(repair(&source, &side, &tail, &Job::default())?, 2);
        assert_eq!(fs::read(tail)?, original);
        Ok(())
    }

    #[test]
    fn multiple_losses_in_one_stripe_fail_without_publication() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("store");
        let records = dir.path().join("store.qfr");
        let output = dir.path().join("copy");
        let mut job = Job::default();
        job.options.threads = 1;
        let mut data = vec![7; CHUNK + 3];
        fs::write(&input, &data)?;
        create(&input, &records, &job)?;
        data[5] ^= 1;
        data[CHUNK] ^= 2;
        fs::write(&input, &data)?;
        let err = repair(&input, &records, &output, &job).unwrap_err();
        assert!(format!("{err:#}").contains("Multiple damaged chunks"));
        assert_eq!(fs::read(&input)?, data);
        assert!(!output.exists());
        data[5] ^= 1;
        fs::write(&input, &data)?;
        assert_eq!(repair(&input, &records, &output, &job)?, 1);
        data[CHUNK] ^= 2;
        assert_eq!(fs::read(&output)?, data);
        Ok(())
    }

    #[test]
    fn invalid_records_or_incorrect_reconstruction_publish_nothing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("store");
        let records = dir.path().join("store.qfr");
        let output = dir.path().join("copy");
        let job = Job::default();
        fs::write(&input, b"abc")?;
        create(&input, &records, &job)?;
        let mut bytes = fs::read(&records)?;
        fs::write(&input, b"bad")?;
        for i in [0, 8, 16, 16 + HASH, 16 + HASH + 3, bytes.len() - 1] {
            bytes[i] ^= 1;
            fs::write(&records, &bytes)?;
            assert!(repair(&input, &records, &output, &job).is_err());
            bytes[i] ^= 1;
        }
        fs::write(&records, &bytes[..bytes.len() - 1])?;
        assert!(repair(&input, &records, &output, &job).is_err());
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
        fs::write(&records, &bytes)?;
        let err = repair(&input, &records, &output, &job).unwrap_err();
        assert!(format!("{err:#}").contains("failed SHA-256 verification"));
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        assert_eq!(fs::read(input)?, b"bad");
        Ok(())
    }

    #[test]
    fn limits_and_cancellation_apply_before_processing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("store");
        let records = dir.path().join("store.qfr");
        let output = dir.path().join("copy");
        fs::write(&input, b"abc")?;
        let mut job = Job::default();
        job.options.max_bytes = 2;
        assert!(create(&input, &records, &job).is_err());
        let cancelled = Job::default();
        cancelled.cancel();
        assert!(create(&input, &records, &cancelled).is_err());
        create(&input, &records, &Job::default())?;
        assert!(repair(&input, &records, &output, &job).is_err());
        assert!(repair(&input, &records, &output, &cancelled).is_err());
        assert!(!output.exists());
        Ok(())
    }
}
