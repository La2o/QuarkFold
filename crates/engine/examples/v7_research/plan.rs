//! Re-evaluate an already encoded Compact file, one verified frame at a time.
//! The old payload is always a legal solution. No name, extension or corpus hints.
use super::*;
use std::time::Instant;

const ZSTD: u8 = 2;
pub(super) const SOLID: &[u8; 8] = b"Q7SOL\r\n\x09";
const MAX_SOLID: usize = 32 << 20;

// Revision 9 assigns the first reserved header byte to the output digest.
// Earlier revisions and the SHA control still require five zero bytes.
pub(super) fn digest_flag(input: &mut Reader, planned: bool) -> Result<bool> {
    match input.field::<5>()? {
        [0, 0, 0, 0, 0] => Ok(false),
        [1, 0, 0, 0, 0] if planned => Ok(true),
        _ => bail!("Invalid standalone flags"),
    }
}

pub(super) enum FileHash {
    Sha(Sha256),
    Blake(Box<blake3::Hasher>),
}
impl FileHash {
    pub(super) fn new(fast: bool) -> Self {
        if fast {
            Self::Blake(Box::new(blake3::Hasher::new()))
        } else {
            Self::Sha(Sha256::new())
        }
    }
    pub(super) fn update(&mut self, raw: &[u8]) {
        match self {
            Self::Sha(h) => h.update(raw),
            Self::Blake(h) => {
                h.update(raw);
            }
        }
    }
    pub(super) fn finish(self) -> Hash {
        match self {
            Self::Sha(h) => h.finalize().into(),
            Self::Blake(h) => *h.finalize().as_bytes(),
        }
    }
}

fn start(dir: &Path, len: u64, magic: &[u8; 8], fast: bool) -> Result<Candidate> {
    let mut output = Candidate {
        out: BufWriter::new(NamedTempFile::new_in(dir)?),
        checksum: crc32fast::Hasher::new(),
        delta_bytes: 0,
        dict_bytes: 0,
    };
    output.emit(magic)?;
    output.emit(&len.to_le_bytes())?;
    output.emit(&[u8::from(fast), 0, 0, 0, 0])?;
    Ok(output)
}

// Keep only the Zstd history window and two transfer buffers. The caller
// writes to a private staging file, discarded if any late check fails.
pub(super) fn restore_solid(mut input: Reader, out: &mut File) -> Result<()> {
    use zstd::stream::raw::{DParameter, Decoder, Operation};

    let len = usize::try_from(u64::from_le_bytes(input.field()?))?;
    ensure!(
        (FRAME + 1..=MAX_SOLID).contains(&len),
        "Invalid solid header"
    );
    let fast = digest_flag(&mut input, true)?;
    input.check_body(0, 1, len as u64)?;
    let size = usize::try_from(input.stream.get_ref().metadata()?.len())?
        .checked_sub(57)
        .context("Short solid record")?;
    ensure!((1..=len).contains(&size), "Invalid solid size");
    let mut decoder = Decoder::new()?;
    // Enforce the history limit before Zstd sees the frame header.
    decoder.set_parameter(DParameter::WindowLogMax(MAX_SOLID.ilog2()))?;
    let mut packed = vec![0; size.min(128 << 10)];
    let mut raw = vec![0; 256 << 10];
    let mut hash = FileHash::new(fast);
    let (mut unread, mut remaining) = (size, len);
    let mut pending: &[u8] = &[];
    loop {
        if pending.is_empty() && unread != 0 {
            let n = unread.min(packed.len());
            input.get(&mut packed[..n])?;
            unread -= n;
            pending = &packed[..n];
        }
        // A final call can consume a frame checksum or drain buffered output
        // even with no new input. One spare byte exposes excess output.
        let cap = raw.len().min(remaining + 1);
        let step = decoder.run_on_buffers(pending, &mut raw[..cap])?;
        ensure!(step.bytes_written <= remaining, "Oversized solid output");
        pending = &pending[step.bytes_read..];
        remaining -= step.bytes_written;
        let chunk = &raw[..step.bytes_written];
        hash.update(chunk);
        out.write_all(chunk)?;
        if step.remaining == 0 {
            ensure!(unread == 0 && pending.is_empty(), "Trailing solid data");
            break;
        }
        ensure!(
            step.bytes_read != 0 || step.bytes_written != 0,
            "Short solid stream"
        );
    }
    ensure!(remaining == 0, "Short solid output");
    ensure!(input.finish()? == hash.finish(), "Solid digest mismatch");
    Ok(())
}

fn solid(
    raw: &[u8],
    budget: u64,
    digest: &Hash,
    dir: &Path,
    fast: bool,
    deep: bool,
) -> Result<Option<NamedTempFile>> {
    let limit = (budget - 57).min(raw.len() as u64) as usize;
    for level in [19, 22] {
        let bytes = if !deep && level == 22 {
            // Cap the match table independently of the history window.
            // This avoids the default level-22 hash table for a near miss.
            let mut encoder = zstd::bulk::Compressor::new(level)?;
            encoder.set_parameter(zstd::zstd_safe::CParameter::HashLog(22))?;
            encoder.compress(raw)?
        } else {
            zstd::bulk::compress(raw, level)?
        };
        println!("solid={level} bytes={} limit={limit}", bytes.len());
        if bytes.len() <= limit {
            ensure!(
                zstd::bulk::decompress(&bytes, raw.len())? == raw,
                "Solid trial mismatch"
            );
            let mut candidate = start(dir, raw.len() as u64, SOLID, fast)?;
            candidate.emit(&bytes)?;
            return Ok(Some(candidate.finish(digest)?));
        }
        if bytes.len() > limit + limit / 20 {
            break;
        }
    }
    Ok(None)
}

// A compact solid stream can still be slower than independently decoded
// frames. Compare complete staged restores, alternating order, before using it.
fn faster_solid(framed: &NamedTempFile, solid: &NamedTempFile, dir: &Path) -> Result<bool> {
    let mut times = [[0; 3]; 2];
    for round in 0..4 {
        for index in [round % 2, 1 - round % 2] {
            let mut destination = NamedTempFile::new_in(dir)?;
            let source = [framed, solid][index].reopen()?;
            let start = Instant::now();
            unpack(source, destination.as_file_mut(), None)?;
            if round > 0 {
                times[index][round - 1] = start.elapsed().as_nanos();
            }
        }
    }
    let [frames_ns, solid_ns] = times.map(median);
    println!("frames_ns={frames_ns} solid_ns={solid_ns}");
    Ok(solid_ns * 100 <= frames_ns * 95)
}

fn median(mut times: [u128; 3]) -> u128 {
    times.sort_unstable();
    times[1]
}

// Charge both paths the normal frame verification. Copying the stored input
// and comparing with the source are outside the timing interval.
fn measure(tag: u8, bytes: &[u8], raw: &[u8], crc: u32) -> Result<u128> {
    let mut decoder = v7_lab::Decoder::default();
    let mut times = [0; 3];
    for i in 0..4 {
        let data = bytes.to_vec();
        let start = Instant::now();
        let restored = decode(&mut decoder, tag, data, raw.len(), crc)?;
        let ns = start.elapsed().as_nanos();
        ensure!(restored == raw, "Planner candidate mismatch");
        if i > 0 {
            times[i - 1] = ns;
        }
    }
    Ok(median(times))
}

fn choose(raw: &[u8], kind: u8, data: Vec<u8>, crc: u32, deep: bool) -> Result<(u8, Vec<u8>)> {
    let limit = data.len();
    let mut best = (kind, data);
    let mut best_ns = None;
    let mut offer = |tag: u8, trial: Vec<u8>| -> Result<()> {
        println!("candidate={tag} bytes={} limit={limit}", trial.len());
        if trial.len() > limit || (tag == best.0 && trial == best.1) {
            return Ok(());
        }
        let trial_ns = measure(tag, &trial, raw, crc)?;
        let old_ns = match best_ns {
            Some(t) => t,
            None => measure(best.0, &best.1, raw, crc)?,
        };
        // Require a meaningful speed advantage, or a smaller representation
        // with no measured slowdown. Retain the incumbent on ties.
        if trial_ns * 100 <= old_ns * 95 || (trial_ns <= old_ns && trial.len() < best.1.len()) {
            best = (tag, trial);
            best_ns = Some(trial_ns);
        } else {
            best_ns = Some(old_ns);
        }
        Ok(())
    };
    if let Some(bytes) = ans::encode_with_limit(raw, if deep { usize::MAX } else { limit }) {
        offer(ANS, bytes)?;
    }
    // Zstandard uses FSE for sequences. Compare the whole codec including
    // the match finder and literal coding, never report this as standalone FSE.
    let quick = zstd::bulk::compress(raw, 3)?;
    // Compact already tried a tuned level 19 before selecting dense codecs.
    // A second search with default parameters is useful only near the budget.
    // This is a heuristic. plan-deep retains the exhaustive comparison.
    let close = quick.len() <= limit + limit / 10;
    offer(ZSTD, quick)?;
    if kind != ZSTD && raw.len() >= 4096 && (deep || kind < 9 || close) {
        offer(ZSTD, zstd::bulk::compress(raw, 19)?)?;
    }
    Ok(best)
}

pub(super) fn repack(file: File, dir: &Path, fast: bool, deep: bool) -> Result<NamedTempFile> {
    let original = file_size(&file)?;
    let mut input = Reader {
        stream: BufReader::new(file),
        checksum: crc32fast::Hasher::new(),
    };
    ensure!(
        &input.field::<8>()? == COMPACT,
        "Expected a revision 8 Compact archive"
    );
    let (mut left, _) = header(&mut input, false)?;
    let mut whole = (left > FRAME as u64 && left <= MAX_SOLID as u64)
        .then(|| Vec::with_capacity(left as usize));
    let mut expensive = false;
    let mut output = start(dir, left, PLANNED, fast)?;
    let mut destination = fast.then(blake3::Hasher::new);
    let mut hash = Sha256::new();
    let mut decoder = v7_lab::Decoder::default();
    while left > 0 {
        let n = left.min(FRAME as u64) as usize;
        let (kind, packed, crc) = frame_header(&mut input, n, JPEG)?;
        let mut data = vec![0; packed];
        input.get(&mut data)?;
        let raw = decode(&mut decoder, kind, data.clone(), n, crc)?;
        hash.update(&raw);
        if let Some(ref mut h) = destination {
            h.update(&raw);
        }
        if let Some(buf) = &mut whole {
            buf.extend_from_slice(&raw);
        }
        let (tag, body) = choose(&raw, kind, data, crc, deep)?;
        ensure!(body.len() <= packed, "Exceeded frame budget");
        println!(
            "selection={tag} old={kind} bytes={} limit={packed}",
            body.len()
        );
        expensive |= !matches!(tag, 0 | ZSTD | ANS);
        emit(&mut output, &raw, tag, &body)?;
        left -= n as u64;
    }
    let digest: Hash = hash.finalize().into();
    ensure!(input.finish()? == digest, "Source digest mismatch");
    let digest = destination.map_or(digest, |h| *h.finalize().as_bytes());
    let file = output.finish(&digest)?;
    ensure!(
        file.as_file().metadata()?.len() <= original,
        "Exceeded archive budget"
    );
    if expensive
        && let Some(raw) = whole
        && let Some(trial) = solid(
            &raw,
            file.as_file().metadata()?.len(),
            &digest,
            dir,
            fast,
            deep,
        )?
    {
        // plan-sha preserves the initial size-only solid trial as a control.
        if !fast || faster_solid(&file, &trial, dir)? {
            return Ok(trial);
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn flags_and_output_digest_are_checked_independently_of_archive_crc() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let raw = b"verified contents".repeat(1024);
        let old: Hash = Sha256::digest(&raw).into();
        let fast = *blake3::hash(&raw).as_bytes();
        let body = ans::encode(&raw);
        for (i, (magic, flag, digest, ok)) in [
            (PLANNED, 0, old, true),
            (PLANNED, 1, fast, true),
            (PLANNED, 1, old, false),
            (PLANNED, 0, fast, false),
            (PLANNED, 2, old, false),
            (COMPACT, 1, fast, false),
        ]
        .into_iter()
        .enumerate()
        {
            let mut candidate = start(dir.path(), raw.len() as u64, magic, flag == 1)?;
            if flag == 2 {
                // Deliberately construct invalid flags with a valid outer CRC.
                candidate.out.flush()?;
                candidate.out.get_mut().as_file_mut().rewind()?;
                candidate.checksum = crc32fast::Hasher::new();
                candidate.emit(magic)?;
                candidate.emit(&(raw.len() as u64).to_le_bytes())?;
                candidate.emit(&[flag, 0, 0, 0, 0])?;
            }
            if magic == COMPACT {
                emit(&mut candidate, &raw, 0, &raw)?;
            } else {
                emit(&mut candidate, &raw, ANS, &body)?;
            }
            let src = candidate.finish(&digest)?;
            let dst = dir.path().join(format!("out-{i}"));
            let result = run("unpack", src.path(), &dst, None);
            if ok {
                result?;
                assert_eq!(fs::read(dst)?, raw);
            } else {
                assert!(result.is_err() && !dst.exists());
            }
        }
        Ok(())
    }

    #[test]
    fn solid_stream_crosses_buffers_and_checks_terminators() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut raw = vec![0; FRAME + 123];
        let mut x = 91u32;
        for byte in &mut raw[..333_333] {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            *byte = (x >> 24) as u8;
        }
        let mut encoder = zstd::stream::Encoder::new(Vec::new(), 1)?;
        encoder.include_checksum(true)?;
        encoder.include_contentsize(false)?;
        encoder.write_all(&raw)?;
        let z = encoder.finish()?;
        assert!(z.len() > 2 * (128 << 10));
        assert_eq!(z[4] & 32, 0); // Explicit window descriptor.
        let digest = *blake3::hash(&raw).as_bytes();
        let archive = |n: usize, bytes: &[u8]| -> Result<NamedTempFile> {
            let mut candidate = start(dir.path(), n as u64, SOLID, true)?;
            candidate.emit(bytes)?;
            candidate.finish(&digest)
        };
        let good = archive(raw.len(), &z)?;
        let dest = dir.path().join("ok");
        run("unpack", good.path(), &dest, None)?;
        assert_eq!(fs::read(dest)?, raw);

        // All of these have a valid outer checksum and output digest.
        // The truncated frame lacks only the last byte of its Zstd checksum.
        let mut too_wide = z.clone();
        too_wide[5] = 16 << 3; // 64 MiB.
        let rejected = dir.path().join("bad");
        for file in [
            archive(raw.len() + 1, &z)?,
            archive(raw.len(), &too_wide)?,
            archive(raw.len(), &z[..z.len() - 1])?,
        ] {
            assert!(run("unpack", file.path(), &rejected, None).is_err());
            assert!(!rejected.exists());
        }

        // Corrupt just the outer CRC after every output byte has been staged.
        let mut damaged = fs::read(good.path())?;
        *damaged.last_mut().unwrap() ^= 1;
        fs::write(good.path(), damaged)?;
        assert!(run("unpack", good.path(), &rejected, None).is_err());
        assert!(!rejected.exists());
        Ok(())
    }

    #[test]
    fn solid_is_bounded_and_rejects_second_stream() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let raw = vec![41; FRAME + 71];
        let digest: Hash = Sha256::digest(&raw).into();
        let good = solid(&raw, raw.len() as u64, &digest, dir.path(), false, false)?.unwrap();
        for op in ["unpack", "unpack-parallel"] {
            let dest = dir.path().join(op);
            run(op, good.path(), &dest, None)?;
            assert_eq!(fs::read(dest)?, raw);
        }
        let z = zstd::bulk::compress(&raw, 1)?;
        for (n, body, expected) in [
            (raw.len(), [z.as_slice(), &z].concat(), digest),
            (raw.len(), z[..z.len() - 1].to_vec(), digest),
            (raw.len(), z.clone(), [1; 32]),
            (MAX_SOLID + 1, z.clone(), digest),
            (FRAME, z.clone(), digest),
            (raw.len() - 1, z, digest),
        ] {
            let mut candidate = Candidate::new(dir.path(), n as u64, None, &[], SOLID)?;
            candidate.emit(&body)?;
            let file = candidate.finish(&expected)?;
            let dest = dir.path().join("rejected");
            assert!(run("unpack", file.path(), &dest, None).is_err());
            assert!(!dest.exists());
        }
        Ok(())
    }

    #[test]
    fn plan_is_size_capped_and_rejects_bad_source() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = |name: &str| dir.path().join(name);
        fs::write(path("raw"), b"one two three ".repeat(700))?;
        let src = path("old.q7lab");
        let dst = path("new.q7lab");
        run("compact", &path("raw"), &src, None)?;
        run("plan", &src, &dst, None)?;
        ensure!(dst.metadata()?.len() <= src.metadata()?.len());
        run("unpack", &dst, &path("out"), None)?;
        ensure!(fs::read(path("raw"))? == fs::read(path("out"))?);
        let mut bad = fs::read(&src)?;
        *bad.last_mut().unwrap() ^= 1;
        fs::write(&src, bad)?;
        ensure!(run("plan", &src, &path("bad.q7lab"), None).is_err());
        ensure!(!path("bad.q7lab").exists());
        Ok(())
    }

    #[test]
    fn ans_is_revision_gated_and_checks_bytes_before_publish() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let raw = b"abracadabra".repeat(9000);
        let data = ans::encode(&raw);
        let digest: Hash = Sha256::digest(&raw).into();
        for (i, (version, corrupt)) in [(COMPACT, false), (PLANNED, true), (PLANNED, false)]
            .into_iter()
            .enumerate()
        {
            let mut w = Candidate::new(root, raw.len() as u64, None, &[], version)?;
            let mut claimed = raw.clone();
            if corrupt {
                claimed[0] ^= 1;
            }
            emit(&mut w, &claimed, ANS, &data)?;
            let archive = w.finish(&digest)?;
            for op in ["unpack", "unpack-parallel"] {
                let dst = root.join(format!("{i}-{op}"));
                let result = run(op, archive.path(), &dst, None);
                if i == 2 {
                    result?;
                    assert_eq!(fs::read(dst)?, raw);
                } else {
                    assert!(result.is_err() && !dst.exists());
                }
            }
        }
        Ok(())
    }
}
