//! Bounded mutations exercise the public readers and the real extraction transaction.
use anyhow::{Context, Result, ensure};
use cabinet::{CabinetBuilder, WriteCompression};
use flate2::{Compression, write::GzEncoder};
use quarkfold_engine::{
    Format, Job, LinkPolicy, Preset, create, extract, extract_member, list, test,
};
use std::{
    env, fs,
    io::{Cursor, Write},
    path::Path,
    sync::atomic::Ordering::Relaxed,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const FIRST: &[u8] = b"First file.\n";
const SECOND: &[u8] = &[0x42; 1024];
const FILES: [(&str, &[u8]); 2] = [("first.txt", FIRST), ("second.bin", SECOND)];
const TOTAL: u64 = (FIRST.len() + SECOND.len()) as u64;

fn job(max_bytes: u64) -> Job {
    let mut job = Job::default();
    job.options.threads = 1;
    job.options.preset = Preset::Fast;
    job.options.max_entries = FILES.len();
    job.options.max_bytes = max_bytes;
    job
}

fn reject(archive: &Path, output: &Path, job: &Job) -> Result<()> {
    ensure!(test(archive, job).is_err(), "verification succeeded");
    ensure!(
        extract(archive, output, job).is_err(),
        "extraction succeeded"
    );
    ensure!(!output.try_exists()?, "failed extraction left output");
    ensure!(
        fs::read_dir(output.parent().unwrap())?.next().is_none(),
        "failed extraction left staging files"
    );
    Ok(())
}

// A clean retry at the same path also proves the original fixture was valid.
fn check_limits_and_retry(archive: &Path, output: &Path) -> Result<()> {
    let limited = job(TOTAL - 1);
    ensure!(list(archive, &limited).is_err(), "list ignored byte limit");
    reject(archive, output, &limited).context("one byte over budget")?;
    let member = output.with_file_name("member");
    let (name, data) = FILES[1];
    let size = data.len() as u64;
    ensure!(extract_member(archive, &member, name, size, &limited).is_err());
    let job = job(TOTAL);
    ensure!(extract_member(archive, &member, name, size + 1, &job).is_err());
    ensure!(extract_member(archive, &member, "missing", size, &job).is_err());
    ensure!(!member.try_exists()?);
    let one = extract_member(archive, &member, name, size, &job)?;
    ensure!(one.count == 1 && one.bytes == size && one.packed == archive.metadata()?.len());
    ensure!(fs::read_dir(&member)?.count() == 1 && fs::read(member.join(name))? == data);
    ensure!(list(archive, &job)?.len() == FILES.len());
    let summary = test(archive, &job)?;
    ensure!(summary.count == FILES.len() && summary.bytes == TOTAL);
    ensure!(extract(archive, output, &job)? == summary);
    for (name, bytes) in FILES {
        ensure!(fs::read(output.join(name))? == bytes, "{name} changed");
    }
    Ok(())
}

fn campaign(format: Format, clean: &[u8], mutate: impl Fn(u64) -> Result<Vec<u8>>) -> Result<()> {
    let first: u64 = env::var("QFOLD_FUZZ_SEED")
        .unwrap_or_else(|_| "12345".into())
        .parse()?;
    let cases: u64 = env::var("QFOLD_READER_CASES")
        .unwrap_or_else(|_| "8".into())
        .parse()?;
    ensure!((1..=256).contains(&cases));
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join(format!("sample.{}", format.ext()));
    let output = dir.path().join("restores/out");
    fs::create_dir(output.parent().unwrap())?;
    let job = job(TOTAL);
    for i in 0..cases {
        let seed = first.wrapping_add(i);
        // Spread consecutive seeds across the payload without depending on prior cases.
        let sample = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(17);
        let damaged = mutate(sample)?;
        ensure!(damaged.len() <= 8192);
        fs::write(&archive, damaged)?;
        reject(&archive, &output, &job).with_context(|| format!("{format:?} seed {seed}"))?;
        // A failure before the first write would leave nothing to roll back.
        if matches!(format, Format::Tar | Format::Gzip | Format::Zstd) {
            ensure!(
                job.done.load(Relaxed) >= FIRST.len() as u64,
                "{format:?} seed {seed} failed before the first file"
            );
        }
        // Streaming readers must discard the first file on a later error.
        // ZIP and RAR intentionally seek to just the selected entry.
        if !matches!(format, Format::Zip | Format::Rar) {
            ensure!(
                extract_member(&archive, &output, FILES[0].0, FIRST.len() as u64, &job).is_err()
            );
            ensure!(fs::read_dir(output.parent().unwrap())?.next().is_none());
        }
    }
    fs::write(&archive, clean)?;
    check_limits_and_retry(&archive, &output).with_context(|| format!("{format:?} original"))
}

// Two fixed RAR 4 stored files. This keeps RAR extraction under test
// without requiring a third-party executable or checking in binary fixtures.
fn stored_rar() -> Vec<u8> {
    fn block(out: &mut Vec<u8>, kind: u8, flags: u16, body: &[u8]) {
        let start = out.len();
        out.extend([0, 0, kind]);
        out.extend(flags.to_le_bytes());
        out.extend(((7 + body.len()) as u16).to_le_bytes());
        out.extend_from_slice(body);
        let crc = crc32fast::hash(&out[start + 2..]) as u16;
        out[start..start + 2].copy_from_slice(&crc.to_le_bytes());
    }

    let mut out = b"Rar!\x1a\x07\x00".to_vec();
    block(&mut out, 0x73, 0, &[0; 6]); // Main header
    for (name, data) in FILES {
        let size = (data.len() as u32).to_le_bytes();
        let mut file = [size, size].concat(); // Packed and unpacked sizes
        file.push(2); // Windows attributes
        file.extend(crc32fast::hash(data).to_le_bytes());
        file.extend(0x5021_0000u32.to_le_bytes()); // 2020-01-01 in DOS time
        file.extend([29, 0x30]); // Extract version and stored method
        file.extend((name.len() as u16).to_le_bytes());
        file.extend(0x20u32.to_le_bytes());
        file.extend_from_slice(name.as_bytes());
        block(&mut out, 0x74, 0x8000, &file);
        out.extend_from_slice(data);
    }
    block(&mut out, 0x7b, 0, &[]);
    out
}

#[test]
fn stored_payload_checksums_and_rollback() -> Result<()> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut cab = CabinetBuilder::new(WriteCompression::None);
    for (name, data) in FILES {
        zip.start_file(name, options)?;
        zip.write_all(data)?;
        cab.add_file(name, data)?;
    }
    let mut cabinet = Cursor::new(Vec::new());
    cab.write(&mut cabinet)?;
    for (format, clean) in [
        (Format::Zip, zip.finish()?.into_inner()),
        (Format::Cab, cabinet.into_inner()),
        (Format::Rar, stored_rar()),
    ] {
        let start = clean
            .windows(SECOND.len())
            .position(|w| w == SECOND)
            .context("missing stored bytes")?;
        campaign(format, &clean, |sample| {
            let mut bytes = clean.clone();
            let bit = sample as usize % (8 * SECOND.len());
            bytes[start + bit / 8] ^= 1 << (bit % 8);
            Ok(bytes)
        })?;
    }
    Ok(())
}

fn wrap(format: Format, tar: &[u8]) -> Result<Vec<u8>> {
    match format {
        Format::Tar => Ok(tar.to_vec()),
        Format::Gzip => {
            let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
            gzip.write_all(tar)?;
            Ok(gzip.finish()?)
        }
        Format::Zstd => Ok(zstd::bulk::compress(tar, 1)?),
        _ => unreachable!(),
    }
}

#[test]
fn late_tar_errors_discard_earlier_files() -> Result<()> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in FILES {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, data)?;
    }
    let tar = builder.into_inner()?;
    let payload = tar
        .windows(SECOND.len())
        .position(|w| w == SECOND)
        .context("missing second file")?;
    for format in [Format::Tar, Format::Gzip, Format::Zstd] {
        campaign(format, &wrap(format, &tar)?, |sample| {
            let mut bytes = tar.clone();
            let offset = (sample >> 8) as usize;
            match sample % 3 {
                0 => bytes.truncate(payload + offset % SECOND.len()),
                // Change a mode digit in the second header without updating its checksum.
                1 => bytes[payload - 512 + 100 + offset % 7] ^= 1,
                _ => bytes[tar.len() - 512 + offset % 512] = 1,
            }
            // Keep the outer codec stream valid so its reader reaches the TAR failure.
            wrap(format, &bytes)
        })?;
    }
    Ok(())
}

#[test]
fn member_never_creates_tar_links_or_unselected_directories() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("members.tar");
    let output = dir.path().join("out");
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Directory);
    header.set_size(0);
    header.set_mode(0o755);
    builder.append_data(&mut header, "unused", std::io::empty())?;
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(FIRST.len() as u64);
    builder.append_data(&mut header, "nested/file", FIRST)?;
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    builder.append_link(&mut header, "link", "nested/file")?;
    fs::write(&archive, builder.into_inner()?)?;
    let mut job = Job::default();
    for policy in [LinkPolicy::Reject, LinkPolicy::Skip, LinkPolicy::Preserve] {
        job.options.links = policy;
        for (name, size) in [
            ("nested/file", FIRST.len() as u64),
            ("link", 0),
            ("unused", 0),
        ] {
            ensure!(extract_member(&archive, &output, name, size, &job).is_err());
            ensure!(fs::read_dir(dir.path())?.count() == 1);
        }
    }
    Ok(())
}

#[test]
fn byte_budget_and_retry_across_writable_formats() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let inputs = FILES.map(|(name, _)| dir.path().join(name));
    for (path, (_, bytes)) in inputs.iter().zip(FILES) {
        fs::write(path, bytes)?;
    }
    for format in Format::ALL.into_iter().filter(|f| f.writable()) {
        let archive = dir.path().join(format!("sample.{}", format.ext()));
        let output = dir.path().join(format.ext()).join("out");
        fs::create_dir(output.parent().unwrap())?;
        create(&archive, &inputs, &job(TOTAL))?;
        check_limits_and_retry(&archive, &output)
            .with_context(|| format!("{format:?} round trip"))?;
    }
    Ok(())
}
