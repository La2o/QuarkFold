//! Standalone Small and Compact records. No base, dictionary or history.
use super::*;
use quarkfold_engine::v7_lab::{self, FRAME};
use std::{collections::VecDeque, sync::mpsc::sync_channel};

pub(super) const MAGIC: &[u8; 8] = b"Q7LAB\r\n\x04";

const PREVIOUS: &[u8; 8] = b"Q7LAB\r\n\x05";
const FIELDS: &[u8; 8] = b"Q7LAB\r\n\x06";
const MIXED_VERSION: &[u8; 8] = b"Q7LAB\r\n\x07";
const COMPACT: &[u8; 8] = b"Q7LAB\r\n\x08";
const PLANNED: &[u8; 8] = b"Q7LAB\r\n\x09";
const ANS: u8 = 23;
#[path = "plan.rs"]
mod plan;
const JPEG: u8 = 22;
const MIXED: u8 = 21;
const BSC: u8 = 17;
const WRAPPED: u8 = 18;

#[cfg(qfold_bsc)]
#[path = "bsc.rs"]
mod bsc;

#[cfg(qfold_bsc)]
#[path = "mixed.rs"]
mod mixed;

#[path = "jpeg.rs"]
mod jpeg;

pub(super) fn recognizes(magic: &[u8; 8]) -> bool {
    magic == MAGIC
        || magic == PREVIOUS
        || magic == FIELDS
        || magic == MIXED_VERSION
        || magic == COMPACT
        || magic == PLANNED
        || magic == plan::SOLID
}

fn optimize(raw: &[u8], kind: u8, data: Vec<u8>) -> Result<(u8, Vec<u8>)> {
    if kind >= 9
        && let Some(packed) = v7_lab::predict_frame(raw, data.len())?
    {
        return Ok((v7_lab::PREDICT, packed));
    }
    #[cfg(qfold_bsc)]
    if kind == 10
        && let Some((tag, packed)) = bsc::choose(raw, data.len())?
    {
        // Independent record of the local encoder's output, never read from the archive.
        println!("trust={}", bsc::fingerprint(&packed));
        return Ok((tag, packed));
    }
    if kind == 10
        && let Some(packed) = v7_lab::pairs_frame(raw, data.len())?
    {
        return Ok((v7_lab::PAIRS, packed));
    }
    #[cfg(qfold_bsc)]
    if kind == 10
        && let Some(packed) = mixed::encode(raw, data.len())?
    {
        println!("trust={}", bsc::fingerprint(&packed));
        return Ok((MIXED, packed));
    }
    if kind == 10
        && let Some(packed) = jpeg::encode(raw, data.len())?
    {
        return Ok((JPEG, packed));
    }
    if kind == 9
        && let Some(packed) = v7_lab::lanes_frame(raw, data.len())?
    {
        return Ok((v7_lab::LANES, packed));
    }
    Ok((kind, data))
}

fn header(input: &mut Reader, planned: bool) -> Result<(u64, bool)> {
    let left = u64::from_le_bytes(input.field()?);
    ensure!(left <= LIMIT, "Oversized archive");
    let fast_digest = plan::digest_flag(input, planned)?;
    // Exactly one 13-byte frame header and at least one payload byte per frame.
    let frames = left.div_ceil(FRAME as u64);
    input.check_body(0, 14 * frames, 13 * frames + left)?;
    Ok((left, fast_digest))
}

fn frame_header(input: &mut Reader, n: usize, max_tag: u8) -> Result<(u8, usize, u32)> {
    let [kind] = input.field()?;
    let raw = input.number()?;
    let packed = input.number()?;
    let crc = u32::from_le_bytes(input.field()?);
    ensure!(raw == n && (1..=n).contains(&packed), "Invalid frame");
    ensure!(kind <= max_tag, "Unknown frame type");
    Ok((kind, packed, crc))
}

fn emit(output: &mut Candidate, raw: &[u8], kind: u8, data: &[u8]) -> Result<()> {
    output.emit(&[kind])?;
    output.emit(&(raw.len() as u32).to_le_bytes())?;
    output.emit(&(data.len() as u32).to_le_bytes())?;
    output.emit(&crc32fast::hash(raw).to_le_bytes())?;
    output.emit(data)
}

pub(super) fn pack(src: &Path, dir: &Path, op: &str) -> Result<NamedTempFile> {
    let file = File::open(src)?;
    if matches!(op, "plan" | "plan-sha" | "plan-deep") {
        return plan::repack(file, dir, op != "plan-sha", op != "plan");
    }
    if op == "refine" {
        // Reuse a verified Small trial to avoid repeating the expensive encoder search.
        let mut input = Reader {
            stream: BufReader::new(file),
            checksum: crc32fast::Hasher::new(),
        };
        ensure!(&input.field::<8>()? == MAGIC, "Expected v7 Small");
        let (mut left, _) = header(&mut input, false)?;
        let mut output = Candidate::new(dir, left, None, &[], COMPACT)?;
        let mut hash = Sha256::new();
        while left > 0 {
            let n = left.min(FRAME as u64) as usize;
            let (kind, packed, crc) = frame_header(&mut input, n, 15)?;
            let mut data = vec![0; packed];
            input.get(&mut data)?;
            let raw = v7_lab::decode(kind, data.clone(), n, crc)?;
            hash.update(&raw);
            let (kind, data) = optimize(&raw, kind, data)?;
            emit(&mut output, &raw, kind, &data)?;
            left -= n as u64;
        }
        let digest = Hash::from(hash.finalize());
        ensure!(input.finish()? == digest, "Source digest mismatch");
        return output.finish(&digest);
    }
    let mut input = file;
    let mut left = file_size(&input)?;
    let magic = if op == "compact" { COMPACT } else { MAGIC };
    let mut output = Candidate::new(dir, left, None, &[], magic)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; left.min(FRAME as u64) as usize];
    while left > 0 {
        let n = left.min(FRAME as u64) as usize;
        let raw = &mut buffer[..n];
        input.read_exact(raw)?;
        hash.update(&*raw);
        let (kind, payload) = v7_lab::encode(raw)?;
        let (kind, payload) = if op == "compact" {
            optimize(raw, kind, payload)?
        } else {
            (kind, payload)
        };
        emit(&mut output, raw, kind, &payload)?;
        left -= n as u64;
    }
    ensure!(input.read(&mut [0])? == 0, "Source grew while archiving");
    output.finish(&hash.finalize().into())
}

fn decode(
    decoder: &mut v7_lab::Decoder,
    kind: u8,
    data: Vec<u8>,
    n: usize,
    crc: u32,
) -> Result<Vec<u8>> {
    if kind == ANS {
        *decoder = v7_lab::Decoder::default();
        let raw = ans::decode(&data, n)?;
        ensure!(crc32fast::hash(&raw) == crc, "Bad rANS checksum");
        return Ok(raw);
    }
    if kind == JPEG {
        *decoder = v7_lab::Decoder::default();
        return jpeg::decode(&data, n, crc);
    }
    if matches!(kind, BSC | WRAPPED | MIXED) {
        *decoder = v7_lab::Decoder::default();
        #[cfg(qfold_bsc)]
        {
            let trusted = env::var("QFOLD_BSC_TRUST").unwrap_or_default();
            return if kind == MIXED {
                mixed::decode(&data, n, crc, &trusted)
            } else {
                bsc::decode(kind, data, n, crc, &trusted)
            };
        }
        #[cfg(not(qfold_bsc))]
        bail!("This lab build does not support native BSC frames");
    }
    Ok(decoder.decode(kind, data, n, crc)?)
}

pub(super) fn restore(
    mut input: Reader,
    out: &mut File,
    parallel: bool,
    magic: &[u8; 8],
) -> Result<()> {
    if magic == plan::SOLID {
        return plan::restore_solid(input, out);
    }
    let (left, fast_digest) = header(&mut input, magic == PLANNED)?;
    let max_tag = if magic == PLANNED {
        ANS
    } else if magic == COMPACT {
        JPEG
    } else if magic == MIXED_VERSION {
        MIXED
    } else if magic == FIELDS {
        v7_lab::LANES
    } else if magic == PREVIOUS {
        WRAPPED
    } else {
        15
    };
    // A single native block can still contain independent entropy streams.
    // Peek without consuming bytes so frame reads and checksums stay unchanged.
    let frames = left.div_ceil(FRAME as u64) as usize;
    let inner_parallel = if cfg!(qfold_bsc) && parallel && left >= 256 << 10 {
        use std::io::BufRead;
        matches!(
            input.stream.fill_buf()?.first().copied(),
            Some(BSC | WRAPPED | MIXED)
        )
    } else {
        false
    };
    if !parallel || (frames <= 1 && !inner_parallel) {
        return records(input, out, left, max_tag, fast_digest, None);
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(if inner_parallel { 8 } else { frames.min(8) });
    if workers == 1 {
        return records(input, out, left, max_tag, fast_digest, None);
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    // Drive I/O and ordered hashing on the caller so a blocked receiver
    // cannot starve the pool. Join all decoders even on malformed input.
    pool.in_place_scope_fifo(|scope| {
        records(
            input,
            out,
            left,
            max_tag,
            fast_digest,
            Some((scope, workers)),
        )
    })
}

const BUDGET: usize = 80;
const LZMA_COST: usize = 12;

fn frame_cost(kind: u8, n: usize) -> usize {
    // Plain LZMA keeps a dictionary alongside its output. Limit it
    // to six active decoders. Finished frames can release the dictionary.
    // BSC entropy streams can use idle workers within the same pool.
    // All native inverse sorts, even those inside mixed frames, must
    // stay within two active tables. Use queue admission rather than
    // blocking a worker that another nested Rayon job could need.
    match kind {
        0 | 2 => 8,
        9 => LZMA_COST,
        // A partial tail only needs a fraction of the normal token
        // and output buffers. It cannot be followed by another frame.
        v7_lab::PAIRS if n <= 1 << 20 => 8,
        BSC | WRAPPED | MIXED => 28,
        _ => 20,
    }
}

struct Pending {
    cost: usize,
    recv: std::sync::mpsc::Receiver<Result<Vec<u8>>>,
    raw: Option<Vec<u8>>,
}

impl Pending {
    // A later job may have freed its dictionary before the head is ready.
    // Keep its checked output in order. Never wait for it here.
    fn release_dictionary(&mut self) -> Result<usize> {
        if self.cost == LZMA_COST
            && let Ok(result) = self.recv.try_recv()
        {
            self.raw = Some(result?);
            self.cost = FRAME >> 20;
            return Ok(LZMA_COST - self.cost);
        }
        Ok(0)
    }

    fn finish(self) -> Result<Vec<u8>> {
        match self.raw {
            Some(data) => Ok(data),
            None => self.recv.recv()?,
        }
    }
}

fn records(
    mut input: Reader,
    out: &mut File,
    mut left: u64,
    max_tag: u8,
    fast_digest: bool,
    parallel: Option<(&rayon::ScopeFifo<'_>, usize)>,
) -> Result<()> {
    let mut hash = plan::FileHash::new(fast_digest);
    let mut write = |raw: &[u8]| {
        hash.update(raw);
        out.write_all(raw)
    };
    let mut pending = VecDeque::<Pending>::new();
    let mut used = 0;
    let mut serial = v7_lab::Decoder::default();
    let mut scratch = Vec::new();
    #[cfg(qfold_bsc)]
    let mut native = bsc::Workspace::default();
    while left > 0 {
        let n = left.min(FRAME as u64) as usize;
        let (kind, packed, crc) = frame_header(&mut input, n, max_tag)?;
        if parallel.is_none() && matches!(kind, 0 | 9 | 10) {
            #[cfg(qfold_bsc)]
            {
                native = bsc::Workspace::default();
            }
            // Keep the high-water mark for adjacent streams. A smaller record
            // sees only its own bytes. Never pass the unused tail to a codec.
            let size = if kind == 0 {
                packed.min(256 << 10)
            } else {
                packed
            };
            if scratch.len() < size {
                drop(scratch);
                scratch = vec![0; size];
            }
            let block = &mut scratch[..size];
            // All three paths write only to the private staging file. Late
            // checksum failures discard it before publishing the destination.
            if kind == 0 {
                ensure!(packed == n, "Invalid stored frame");
                serial = v7_lab::Decoder::default();
                let mut checksum = crc32fast::Hasher::new();
                let mut remaining = n;
                while remaining > 0 {
                    let count = remaining.min(size);
                    let bytes = &mut block[..count];
                    input.get(bytes)?;
                    checksum.update(bytes);
                    write(bytes)?;
                    remaining -= count;
                }
                ensure!(checksum.finalize() == crc, "Stored frame checksum mismatch");
            } else {
                input.get(block)?;
                if kind == 9 {
                    serial.stream_lzma(block, n, crc, &mut write)?;
                } else {
                    serial.stream_ppmd(block, n, crc, &mut write)?;
                }
            }
            left -= n as u64;
            continue;
        }
        scratch = Vec::new();
        #[cfg(qfold_bsc)]
        if parallel.is_none() && matches!(kind, BSC | WRAPPED) {
            serial = v7_lab::Decoder::default();
            let mut data = native.input(packed);
            input.get(&mut data)?;
            let trusted = env::var("QFOLD_BSC_TRUST").unwrap_or_default();
            let raw = bsc::decode_cached(&mut native, kind, data, n, crc, &trusted)?;
            write(&raw)?;
            native.output = raw;
            left -= n as u64;
            continue;
        } else {
            native = bsc::Workspace::default();
        }
        let mut data = vec![0; packed];
        input.get(&mut data)?;
        if let Some((scope, workers)) = parallel {
            let cost = frame_cost(kind, n);
            let mut ready = None;
            while used + cost > BUDGET || pending.len() >= workers {
                if kind == 9 && pending.len() < workers {
                    for slot in &mut pending {
                        used -= slot.release_dictionary()?;
                    }
                    if used + cost <= BUDGET {
                        break;
                    }
                }
                let slot = pending.pop_front().unwrap();
                let released = slot.cost;
                used -= released;
                let raw = slot.finish()?;
                // Overlap a dictionary decode or the next native block
                // with the final write when cycling the same workspace.
                if (kind == 9 || (matches!(kind, BSC | WRAPPED) && released == cost))
                    && used + cost <= BUDGET
                {
                    ready = Some(raw);
                } else {
                    write(&raw)?;
                }
            }
            let (send, recv) = sync_channel(1);
            used += cost;
            pending.push_back(Pending {
                cost,
                recv,
                raw: None,
            });
            scope.spawn_fifo(move |_| {
                let _ = send.send(decode(&mut v7_lab::Decoder::default(), kind, data, n, crc));
            });
            if let Some(raw) = ready {
                write(&raw)?;
            }
        } else {
            write(&decode(&mut serial, kind, data, n, crc)?)?;
        }
        left -= n as u64;
    }
    for frame in pending {
        write(&frame.finish()?)?;
    }
    ensure!(input.finish()? == hash.finish(), "Output digest mismatch");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn refine_matches_direct_compact_and_rejects_bad_inputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let src = root.join("source");
        let small = root.join("small.q7lab");
        let direct = root.join("compact.q7lab");
        let refined = root.join("refined.q7lab");
        let dest = root.join("result");
        let raw = b"hello world".repeat(110);
        fs::write(&src, &raw)?;
        run("small", &src, &small, None)?;
        run("compact", &src, &direct, None)?;
        run("refine", &small, &refined, None)?;
        assert_eq!(fs::read(&direct)?, fs::read(&refined)?);
        assert!(fs::metadata(&direct)?.len() <= fs::metadata(&small)?.len());
        assert!(run("refine", &small, &refined, None).is_err());
        assert!(run("compact", &src, &root.join("bad.q7lab"), Some(&src)).is_err());
        run("unpack-parallel", &direct, &dest, None)?;
        assert_eq!(fs::read(&dest)?, raw);
        fs::remove_file(&refined)?;
        assert!(run("refine", &direct, &refined, None).is_err());
        let mut wire = fs::read(&small)?;
        let end = wire.len() - 4;
        wire[end - 1] ^= 1;
        let crc = crc32fast::hash(&wire[..end]);
        wire[end..].copy_from_slice(&crc.to_le_bytes());
        fs::write(&small, wire)?;
        assert!(run("refine", &small, &refined, None).is_err());
        assert!(!refined.exists());
        Ok(())
    }

    #[test]
    fn predicted_frame_requires_revision_five() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("sample.q7lab");
        let dest = dir.path().join("result");
        let raw: Vec<_> = (0..60_000u32)
            .flat_map(|i| ((i % 371 * 31 + i / 371) as u16).to_le_bytes())
            .collect();
        let (tag, data) = optimize(&raw, 9, raw.clone())?;
        assert_eq!(tag, v7_lab::PREDICT);
        for magic in [MAGIC, PREVIOUS, FIELDS, MIXED_VERSION, COMPACT] {
            let mut writer = Candidate::new(dir.path(), raw.len() as u64, None, &[], magic)?;
            emit(&mut writer, &raw, tag, &data)?;
            writer
                .finish(&Sha256::digest(&raw).into())?
                .persist(&archive)?;
            let result = run("unpack", &archive, &dest, None);
            if magic == MAGIC {
                assert!(result.is_err() && !dest.exists());
            } else {
                result?;
                assert_eq!(fs::read(&dest)?, raw);
                fs::remove_file(&dest)?;
            }
        }
        Ok(())
    }

    #[test]
    fn stored_stream_trim_and_late_crc_failure() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("raw.q7lab");
        let dest = dir.path().join("result");
        let mut raw = vec![27; FRAME];
        raw.extend(vec![53; (256 << 10) + 11]);
        let mut writer = Candidate::new(dir.path(), raw.len() as u64, None, &[], COMPACT)?;
        emit(&mut writer, &raw[..FRAME], 0, &raw[..FRAME])?;
        let second = writer.out.stream_position()? as usize;
        emit(&mut writer, &raw[FRAME..], 0, &raw[FRAME..])?;
        writer
            .finish(&Sha256::digest(&raw).into())?
            .persist(&archive)?;
        run("unpack", &archive, &dest, None)?;
        assert_eq!(fs::read(&dest)?, raw);
        fs::remove_file(&dest)?;

        // Keep the outer checksum valid when testing a short payload and
        // a bad final frame CRC after every byte has reached staging.
        let wire = fs::read(&archive)?;
        for field in [second + 5, second + 9] {
            let mut bad = wire.clone();
            bad[field] ^= 1;
            let end = bad.len() - 4;
            let crc = crc32fast::hash(&bad[..end]);
            bad[end..].copy_from_slice(&crc.to_le_bytes());
            fs::write(&archive, bad)?;
            assert!(run("unpack", &archive, &dest, None).is_err());
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
            assert!(!dest.exists());
        }
        Ok(())
    }

    #[test]
    fn late_crc_failure_discards_streamed_lzma_output() -> Result<()> {
        use lzma_rust2::{LzmaOptions, LzmaWriter};
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("stream.q7lab");
        let dst = dir.path().join("output");
        let raw = b"partial writes must never leak".repeat(21_000);
        let mut opts = LzmaOptions::with_preset(6);
        opts.dict_size = raw.len() as u32;
        let mut encoder = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
        encoder.write_all(&raw)?;
        let payload = encoder.finish()?;
        let mut writer = Candidate::new(dir.path(), raw.len() as u64, None, &[], COMPACT)?;
        emit(&mut writer, &raw, 9, &payload)?;
        writer.finish(&Sha256::digest(&raw).into())?.persist(&src)?;
        run("unpack", &src, &dst, None)?;
        assert_eq!(fs::read(&dst)?, raw);
        fs::remove_file(&dst)?;
        let mut wire = fs::read(&src)?;
        wire[30] ^= 1; // First frame CRC, leaving the compressed stream intact.
        let end = wire.len() - 4;
        let crc = crc32fast::hash(&wire[..end]);
        wire[end..].copy_from_slice(&crc.to_le_bytes());
        fs::write(&src, wire)?;
        assert!(run("unpack", &src, &dst, None).is_err());
        assert!(!dst.exists());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn adjacent_ppmd_streams_reject_a_late_crc_without_publishing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("mixed.q7lab");
        let dst = dir.path().join("output");
        let raw = [vec![3; FRAME], vec![71; FRAME], vec![33; (256 << 10) + 23]];
        let size = raw.iter().map(|frame| frame.len() as u64).sum();
        let mut writer = Candidate::new(dir.path(), size, None, &[], MAGIC)?;
        emit(&mut writer, &raw[0], 2, &zstd::bulk::compress(&raw[0], 1)?)?;
        let mut last_crc = 0;
        for frame in &raw[1..] {
            // Reference encoder, fresh order-8 model for each frame.
            let mut enc = ppmd_rust::Ppmd7Encoder::new(Vec::new(), 8, 16 << 20)
                .map_err(std::io::Error::other)?;
            enc.write_all(frame)?;
            last_crc = writer.out.stream_position()? as usize + 9;
            emit(&mut writer, frame, 10, &enc.finish(false)?)?;
        }
        let expected = raw.concat();
        writer
            .finish(&Sha256::digest(&expected).into())?
            .persist(&src)?;
        for mode in ["unpack", "unpack-parallel"] {
            run(mode, &src, &dst, None)?;
            assert_eq!(fs::read(&dst)?, expected);
            fs::remove_file(&dst)?;
        }
        let mut wire = fs::read(&src)?;
        wire[last_crc] ^= 1;
        let end = wire.len() - 4;
        let crc = crc32fast::hash(&wire[..end]);
        wire[end..].copy_from_slice(&crc.to_le_bytes());
        fs::write(&src, wire)?;
        for mode in ["unpack", "unpack-parallel"] {
            assert!(run(mode, &src, &dst, None).is_err());
            assert!(!dst.exists());
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn completed_dictionary_releases_only_scratch_once() -> Result<()> {
        let (send, recv) = sync_channel(1);
        let mut slot = Pending {
            cost: LZMA_COST,
            recv,
            raw: None,
        };
        assert_eq!(slot.release_dictionary()?, 0);
        send.send(Ok(vec![7; 23]))?;
        assert_eq!(slot.release_dictionary()?, LZMA_COST - (FRAME >> 20));
        assert_eq!(slot.release_dictionary()?, 0);
        assert_eq!(slot.cost, FRAME >> 20);
        assert_eq!(slot.finish()?, vec![7; 23]);

        let (send, recv) = sync_channel(1);
        let mut slot = Pending {
            cost: LZMA_COST,
            recv,
            raw: None,
        };
        send.send(Err(anyhow::anyhow!("late CRC mismatch")))?;
        assert!(slot.release_dictionary().is_err());
        assert!(slot.raw.is_none());
        assert_eq!(slot.cost, LZMA_COST);
        Ok(())
    }

    #[test]
    fn native_queue_bounds_include_mixed_blocks_and_short_tails() {
        for kind in [BSC, WRAPPED, MIXED] {
            for len in [1 << 19, FRAME] {
                let cost = frame_cost(kind, len);
                assert_eq!(BUDGET / cost, 2);
            }
        }
        let dictionary = frame_cost(9, FRAME);
        assert_eq!(BUDGET / dictionary, 6);
        // A short final token frame can start while the preceding
        // dictionary and native blocks are still being processed.
        let active = frame_cost(14, FRAME) + 2 * dictionary + frame_cost(BSC, FRAME);
        assert!(active + frame_cost(v7_lab::PAIRS, 1 << 20) <= BUDGET);
        assert!(active + frame_cost(v7_lab::PAIRS, FRAME) > BUDGET);
    }

    #[test]
    fn parallel_restore_orders_frames_and_discards_failed_outputs() -> Result<()> {
        use lzma_rust2::{LzmaOptions, LzmaWriter};
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("many.q7lab");
        let dest = dir.path().join("restored");
        let mut wire = MAGIC.to_vec();
        wire.extend((9 * FRAME as u64 + 73).to_le_bytes());
        wire.extend([0; 5]);
        let mut hash = Sha256::new();
        let mut last_crc = 0;
        // Fill the queue with light records. Admitting the last LZMA
        // record can release two frames, whose writes must stay ordered.
        for i in 0..10u8 {
            let raw = vec![i; if i == 9 { 73 } else { FRAME }];
            let (kind, packed) = match i {
                8 => (0, raw.clone()),
                9 => {
                    let mut opts = LzmaOptions::with_preset(6);
                    opts.dict_size = 4096;
                    let mut encoder = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
                    encoder.write_all(&raw)?;
                    (9, encoder.finish()?)
                }
                _ => (2, zstd::bulk::compress(&raw, 1)?),
            };
            wire.push(kind);
            wire.extend((raw.len() as u32).to_le_bytes());
            wire.extend((packed.len() as u32).to_le_bytes());
            last_crc = wire.len();
            wire.extend(crc32fast::hash(&raw).to_le_bytes());
            wire.extend(packed);
            hash.update(&raw);
        }
        let digest = wire.len();
        wire.extend(hash.finalize());
        wire.extend(crc32fast::hash(&wire).to_le_bytes());
        fs::write(&archive, &wire)?;
        run("unpack-parallel", &archive, &dest, None)?;
        {
            let mut restored = File::open(&dest)?;
            let mut data = vec![0; FRAME];
            for i in 0..10u8 {
                let n = if i == 9 { 73 } else { FRAME };
                restored.read_exact(&mut data[..n])?;
                assert!(data[..n].iter().all(|&b| b == i));
            }
            assert_eq!(restored.read(&mut [0])?, 0);
        }
        fs::remove_file(&dest)?;
        for pos in [last_crc, digest] {
            let mut bad = wire.clone();
            bad[pos] ^= 1;
            let end = bad.len() - 4;
            let crc = crc32fast::hash(&bad[..end]);
            bad[end..].copy_from_slice(&crc.to_le_bytes());
            fs::write(&archive, bad)?;
            assert!(run("unpack-parallel", &archive, &dest, None).is_err());
            assert!(!dest.exists());
        }
        // Abort while earlier decodes are still in flight.
        fs::write(&archive, &wire[..last_crc - 1])?;
        assert!(run("unpack-parallel", &archive, &dest, None).is_err());
        assert!(!dest.exists());
        Ok(())
    }
}
