//! Benchmark-only native codec. Accept only locally generated, independently
//! fingerprinted payloads. The external entropy decoder assumes trusted input.
use super::*;
use std::borrow::Cow;
use std::sync::OnceLock;

const HEADER: usize = 28;
const FEATURES: i32 = 1; // Fast mode, no internal parallelism.

#[cfg_attr(target_env = "msvc", link(name = "libbsc", kind = "static"))]
#[cfg_attr(target_env = "msvc", link(name = "advapi32"))]
#[cfg_attr(target_os = "linux", link(name = "bsc", kind = "static"))]
#[cfg_attr(target_os = "linux", link(name = "stdc++"))]
unsafe extern "C" {
    fn bsc_init(features: i32) -> i32;
    fn bsc_compress(
        src: *const u8,
        dst: *mut u8,
        n: i32,
        hash: i32,
        min: i32,
        sorter: i32,
        coder: i32,
        features: i32,
    ) -> i32;
    fn bsc_block_info(
        src: *const u8,
        n: i32,
        packed: *mut i32,
        raw: *mut i32,
        features: i32,
    ) -> i32;
    fn bsc_adler32(src: *const u8, n: i32, features: i32) -> u32;
    fn bsc_coder_decompress(src: *const u8, dst: *mut u8, coder: i32, features: i32) -> i32;
    fn bsc_qlfc_static_decode_block(src: *const u8, dst: *mut u8) -> i32;
    fn bsc_qlfc_adaptive_decode_block(src: *const u8, dst: *mut u8) -> i32;
    fn bsc_qlfc_fast_decode_block(src: *const u8, dst: *mut u8) -> i32;
    fn bsc_bwt_decode(
        buf: *mut u8,
        n: i32,
        index: i32,
        count: u8,
        indexes: *mut i32,
        features: i32,
    ) -> i32;
    fn bsc_lzp_decompress(
        src: *const u8,
        dst: *mut u8,
        n: i32,
        hash: i32,
        min: i32,
        checksum: *mut u32,
        features: i32,
    ) -> i32;
    #[cfg(test)]
    fn bsc_decompress(src: *const u8, n: i32, dst: *mut u8, raw: i32, features: i32) -> i32;
}

fn init() -> Result<()> {
    static STATUS: OnceLock<i32> = OnceLock::new();
    // SAFETY: Initialize global tables once, before any codec call.
    let status = STATUS.get_or_init(|| unsafe { bsc_init(FEATURES) });
    ensure!(*status == 0, "libbsc initialization failed");
    Ok(())
}

pub(super) fn fingerprint(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

#[path = "wrap.rs"]
mod wrap;

pub(super) fn choose(raw: &[u8], limit: usize) -> Result<Option<(u8, Vec<u8>)>> {
    if let Some(data) = encode(raw, limit, &[3])? {
        return Ok(Some((BSC, data)));
    }
    if let Some((width, text)) = wrap::encode(raw)
        && let Some(mut data) = encode(&text, limit.saturating_sub(1), &[3])?
    {
        data.push(width);
        return Ok(Some((WRAPPED, data)));
    }
    Ok(encode(raw, limit, &[1, 2])?.map(|data| (BSC, data)))
}

pub(super) fn encode(raw: &[u8], limit: usize, coders: &[i32]) -> Result<Option<Vec<u8>>> {
    if !(4096..=FRAME).contains(&raw.len()) || limit <= HEADER {
        return Ok(None);
    }
    init()?;
    let mut data = vec![0; raw.len() + HEADER];
    // The prior choice is the exact byte budget. If LZP was used, a
    // direct block can eliminate a decoding pass without spending a byte.
    let mut best = None;
    for &coder in coders {
        for (hash, min) in [(15, 72), (0, 0)] {
            // SAFETY: Disjoint buffers, n bounded by FRAME, worst case n + 28.
            let size = unsafe {
                bsc_compress(
                    raw.as_ptr(),
                    data.as_mut_ptr(),
                    raw.len() as i32,
                    hash,
                    min,
                    1,
                    coder,
                    FEATURES,
                )
            };
            if size > HEADER as i32 && size as usize <= limit.min(raw.len()) {
                let result = &data[..size as usize];
                if best
                    .as_ref()
                    .is_none_or(|old: &Vec<u8>| result.len() <= old.len())
                {
                    best = Some(result.to_vec());
                }
            }
            if hash != 0 && best.as_ref().is_none_or(|old| old[10] == 0) {
                break;
            }
        }
        if best.is_some() {
            break;
        }
    }
    Ok(best)
}

// The BWT's last column omits the unique sentinel at 'primary'. A packed
// row stores a symbol in its low byte and that occurrence's first-column
// rank above it. Following ranks yields the original bytes backwards.
// Auxiliary indexes give the row at each stride boundary, so independent
// workers can reconstruct disjoint output slices from the same table.
fn inverse_parallel(data: &mut [u8], primary: usize, indexes: &[i32], stride: usize) -> Result<()> {
    use rayon::prelude::*;
    let n = data.len();
    ensure!(
        (1..=FRAME).contains(&n)
            && (1..=n).contains(&primary)
            && (1..=n).contains(&stride)
            && indexes.len() == (n - 1) / stride
            && indexes.len() < 16,
        "Invalid inverse partition"
    );
    let mut start = [0usize; 16];
    for (s, &x) in start.iter_mut().zip(indexes) {
        ensure!((0..n as i32).contains(&x), "Invalid inverse index");
        *s = x as usize + 1;
    }
    // Split around the missing sentinel so the histogram and scatter loops
    // need no per-byte checks. Row zero starts the final, possibly short run.
    let mut rows = vec![0u32; n + 1];
    let mut parts = Vec::with_capacity(9);
    let span = n.div_ceil(8);
    let (prefix, suffix) = rows.split_at_mut(primary);
    for (src, dst) in [
        (&data[..primary], prefix),
        (&data[primary..], &mut suffix[1..]),
    ] {
        parts.extend(src.chunks(span).zip(dst.chunks_mut(span)));
    }
    let mut counts: Vec<[u32; 256]> = parts
        .par_iter()
        .map(|(src, _)| {
            // A single counter carries a dependency through every repeated
            // symbol. Use independent lanes for the runs common in BWT data.
            let mut bins = [[0u32; 256]; 4];
            let (words, rest) = src.as_chunks::<4>();
            for &[a, b, c, d] in words {
                bins[0][a as usize] += 1;
                bins[1][b as usize] += 1;
                bins[2][c as usize] += 1;
                bins[3][d as usize] += 1;
            }
            for &c in rest {
                bins[0][c as usize] += 1;
            }
            std::array::from_fn(|i| bins[0][i] + bins[1][i] + bins[2][i] + bins[3][i])
        })
        .collect();
    // Prefix sums in symbol and then input order give stable ranks.
    // Even the largest frame fits in the upper 24 bits.
    let mut first = 1u32;
    for sym in 0..256 {
        for c in &mut counts {
            let n = c[sym];
            c[sym] = first;
            first += n;
        }
    }
    parts
        .into_par_iter()
        .zip(counts)
        .for_each(|((src, dst), hist)| {
            let mut packed: [u32; 256] = std::array::from_fn(|i| (hist[i] << 8) | i as u32);
            for (&c, row) in src.iter().zip(dst) {
                let rank = &mut packed[c as usize];
                *row = *rank;
                *rank += 256;
            }
        });

    // Each rank lookup depends on the previous lookup in that chain.
    // Interleave four walks for near-full partitions, leaving four tasks
    // per frame when two inverse sorts share the eight-worker pool.
    // Fewer runs benefit from more tasks, so keep pairs on smaller tails.
    if indexes.len() >= 14 {
        walk_chains::<4>(data, &rows, &start, primary, stride)
    } else {
        walk_chains::<2>(data, &rows, &start, primary, stride)
    }
}

fn walk_chains<const LANES: usize>(
    data: &mut [u8],
    rows: &[u32],
    start: &[usize; 16],
    primary: usize,
    stride: usize,
) -> Result<()> {
    use rayon::prelude::*;
    data.par_chunks_mut(stride * LANES)
        .enumerate()
        .try_for_each(|(k, out)| -> Result<()> {
            let base = k * LANES;
            let mut cursors: [usize; LANES] = std::array::from_fn(|i| start[base + i]);
            let mut chunks = out.chunks_mut(stride);
            let mut runs: [&mut [u8]; LANES] =
                std::array::from_fn(|_| chunks.next().unwrap_or_default());
            for i in (0..runs[0].len()).rev() {
                for (run, pos) in runs.iter_mut().zip(&mut cursors) {
                    if let Some(byte) = run.get_mut(i) {
                        let x = rows[*pos];
                        *byte = x as u8;
                        *pos = (x >> 8) as usize;
                    }
                }
            }
            for (j, &cursor) in cursors.iter().enumerate() {
                let row = base + j;
                let expected = if row == 0 { primary } else { start[row - 1] };
                ensure!(
                    runs[j].is_empty() || cursor == expected,
                    "Inverse chain mismatch"
                );
            }
            Ok(())
        })
}

// libbsc splits its larger QLFC streams into independent sub-blocks.
// Only use the existing Rayon workers on parallel restores. Parse and
// validate the full partition before dispatching any native work.
fn decode_blocks(coder: i32, stream: &[u8], output: &mut [u8]) -> Result<i32> {
    use rayon::prelude::*;
    let decode = match coder {
        1 => bsc_qlfc_static_decode_block,
        2 => bsc_qlfc_adaptive_decode_block,
        3 => bsc_qlfc_fast_decode_block,
        _ => bail!("Unsupported entropy coder"),
    };
    let (&count, rest) = stream.split_first().context("Empty entropy stream")?;
    ensure!(
        matches!(count, 2 | 4 | 6 | 8),
        "Invalid entropy block count"
    );
    let (table, mut src) = rest
        .split_at_checked(8 * usize::from(count))
        .context("Truncated entropy table")?;
    let mut dst = output;
    let mut jobs = Vec::with_capacity(count as usize);
    let mut size = 0;
    for sizes in table.as_chunks::<8>().0 {
        let n = u32::from_le_bytes(sizes[..4].try_into()?) as usize;
        let m = u32::from_le_bytes(sizes[4..].try_into()?) as usize;
        ensure!(
            m > 0 && m <= n && m <= src.len() && n <= dst.len(),
            "Invalid entropy partition"
        );
        let (block, tail) = src.split_at(m);
        let (target, more) = dst.split_at_mut(n);
        jobs.push((block, target));
        size += n;
        src = tail;
        dst = more;
    }
    ensure!(src.is_empty(), "Trailing entropy bytes");
    jobs.into_par_iter()
        .try_for_each(|(block, target)| -> Result<()> {
            if block.len() == target.len() {
                target.copy_from_slice(block);
            } else {
                // SAFETY: The complete frame has a trusted local encoder fingerprint.
                // Each independent QLFC stream has a disjoint, correctly sized target.
                let written = unsafe { decode(block.as_ptr(), target.as_mut_ptr()) };
                ensure!(
                    written == target.len() as i32,
                    "Entropy block length mismatch"
                );
            }
            Ok(())
        })?;
    Ok(size as i32)
}

// Mirrors the pinned libbsc block checks. Call only after the independent
// encoder fingerprint, mode, header checksum, lengths and index table pass.
fn decode_block(
    buffer: Cow<'_, [u8]>,
    packed: usize,
    raw: i32,
    mode: u32,
    n: usize,
) -> Result<Vec<u8>> {
    let data = &buffer[..packed];
    let payload = &data[HEADER..];
    let plain_adler = u32::from_le_bytes(data[16..20].try_into()?);
    let packed_adler = u32::from_le_bytes(data[20..24].try_into()?);
    // SAFETY: The payload is at most FRAME bytes.
    let check = unsafe { bsc_adler32(payload.as_ptr(), payload.len() as i32, FEATURES) };
    ensure!(check == packed_adler, "Packed block checksum mismatch");
    let count = data[data.len() - 1];
    let table_end = data.len() - 1;
    let table = &data[table_end - 4 * usize::from(count)..table_end];
    let mut indexes = [0i32; 256];
    for (index, bytes) in indexes.iter_mut().zip(table.as_chunks::<4>().0) {
        *index = i32::from_le_bytes(*bytes);
    }
    let primary = i32::from_le_bytes(data[12..16].try_into()?);
    let mut out = Vec::with_capacity(if mode >> 8 == 0 { n } else { raw as usize });
    out.resize(raw as usize, 0);
    let coder = ((mode >> 5) & 7) as i32;
    let size = if payload[0] > 1 && rayon::current_thread_index().is_some() {
        decode_blocks(coder, &data[HEADER..table_end - table.len()], &mut out)?
    } else {
        // SAFETY: The locally fingerprinted block is encoder output. This native
        // API requires valid entropy data and a disjoint raw-sized output buffer.
        unsafe { bsc_coder_decompress(payload.as_ptr(), out.as_mut_ptr(), coder, FEATURES) }
    };
    ensure!(
        (1..=raw).contains(&size) && (1..=size).contains(&primary),
        "Invalid entropy output"
    );
    // The entropy pass consumed the compressed bytes. Release an owned
    // frame before allocating the larger inverse-sort workspace.
    drop(buffer);
    let stride = 1usize << ((size as usize / 8).max(1)).ilog2();
    if size >= 512 << 10
        && usize::from(count) == (size as usize - 1) / stride
        && rayon::current_thread_index().is_some()
        && rayon::current_num_threads() >= 4
    {
        inverse_parallel(
            &mut out[..size as usize],
            primary as usize,
            &indexes[..usize::from(count)],
            stride,
        )?;
    } else {
        // SAFETY: Entropy output fits out, and count cannot exceed 255.
        let status = unsafe {
            bsc_bwt_decode(
                out.as_mut_ptr(),
                size,
                primary,
                count,
                indexes.as_mut_ptr(),
                FEATURES,
            )
        };
        ensure!(status == 0, "Inverse BWT failed");
    }
    let check = if mode >> 8 == 0 {
        ensure!(size == raw, "Raw length mismatch");
        // SAFETY: out holds raw bytes.
        unsafe { bsc_adler32(out.as_ptr(), raw, FEATURES) }
    } else {
        let mut restored = Vec::with_capacity(n);
        restored.resize(raw as usize, 0);
        let mut adler = 0;
        // SAFETY: The prior mode check allows only these LZP settings. The
        // trusted block expands to the header length in a disjoint buffer.
        let written = unsafe {
            bsc_lzp_decompress(
                out.as_ptr(),
                restored.as_mut_ptr(),
                size,
                15,
                72,
                &mut adler,
                FEATURES,
            )
        };
        ensure!(written == raw, "LZP length mismatch");
        out = restored;
        adler
    };
    ensure!(check == plain_adler, "Raw block checksum mismatch");
    Ok(out)
}

pub(super) fn decode<'a>(
    kind: u8,
    buffer: impl Into<Cow<'a, [u8]>>,
    n: usize,
    crc: u32,
    trusted: &str,
) -> Result<Vec<u8>> {
    let buffer = buffer.into();
    let data = buffer.as_ref();
    ensure!(
        (4096..=FRAME).contains(&n) && (HEADER + 2..=n).contains(&data.len()),
        "Invalid block length"
    );
    let digest = fingerprint(data);
    ensure!(
        trusted.split(',').any(|id| id == digest),
        "Missing local encoder fingerprint"
    );
    let (data, width) = if kind == WRAPPED {
        let (&width, body) = data.split_last().context("Missing wrap width")?;
        (body, Some(width))
    } else {
        (data, None)
    };
    let mode = u32::from_le_bytes(data[8..12].try_into()?);
    ensure!(
        matches!(mode & 255, 33 | 65 | 97) && matches!(mode >> 8, 0 | 0x0f48),
        "Unexpected block mode"
    );
    ensure!(
        data.len() > HEADER + 1 + 4 * usize::from(data[data.len() - 1]),
        "Invalid auxiliary indexes"
    );
    init()?;
    let (mut packed, mut raw) = (0, 0);
    // SAFETY: Valid complete header, bounded input length, distinct writable sizes.
    let status = unsafe {
        bsc_block_info(
            data.as_ptr(),
            data.len() as i32,
            &mut packed,
            &mut raw,
            FEATURES,
        )
    };
    ensure!(
        status == 0
            && packed as usize == data.len()
            && (4096..=n).contains(&(raw as usize))
            && (width.is_some() || raw as usize == n),
        "Block header mismatch"
    );
    let mut out = decode_block(buffer, packed as usize, raw, mode, n)?;
    if let Some(width) = width {
        out = wrap::decode_owned(out, width, n).context("Invalid line wrapping")?;
    }
    ensure!(
        out.len() == n && crc32fast::hash(&out) == crc,
        "Block verification failed"
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_partition_checks_lengths_and_handles_stored_blocks() -> Result<()> {
        let mut stored = vec![2];
        for n in [3u32, 2] {
            stored.extend(n.to_le_bytes());
            stored.extend(n.to_le_bytes());
        }
        stored.extend(b"abcde");
        let mut dst = [0; 5];
        assert_eq!(decode_blocks(3, &stored, &mut dst)?, 5);
        assert_eq!(&dst, b"abcde");
        assert!(decode_blocks(3, &stored, &mut dst[..4]).is_err());
        for cutoff in [0, 1, 9, 16, 21] {
            assert!(decode_blocks(3, &stored[..cutoff], &mut dst).is_err());
        }
        for (offset, byte) in [(0, 3), (1, 4), (5, 0), (13, 3)] {
            let mut bad = stored.clone();
            bad[offset] = byte;
            assert!(decode_blocks(3, &bad, &mut dst).is_err());
        }
        stored.push(0);
        assert!(decode_blocks(3, &stored, &mut dst).is_err());
        Ok(())
    }

    #[test]
    fn inverse_partitions_match_suffix_order_and_reject_bad_indexes() -> Result<()> {
        for text in [
            b"banana".as_slice(),
            b"rrrrrrr",
            b"mississippi",
            // Stride two gives 14, 15 and 16 runs at the group boundary.
            // Cover a partial final group, a short last run and no tail.
            b"abcdefghijklmnopqrstuvwxyz01",
            b"abcdefghijklmnopqrstuvwxyz012",
            b"abcdefghijklmnopqrstuvwxyz01234",
            b"abcdefghijklmnopqrstuvwxyz012345",
            b"the quick brown fox jumped over the lazy dog",
            b"\xff\0\xfe\xff\x01\x02a\0",
        ] {
            // Generate the last column and boundary rows independently by
            // sorting all suffixes, including the empty sentinel suffix.
            let mut order: Vec<_> = (0..=text.len()).collect();
            order.sort_by_key(|&i| &text[i..]);
            let mut rank = vec![0; order.len()];
            let mut column = Vec::new();
            for (row, &i) in order.iter().enumerate() {
                rank[i] = row;
                if i > 0 {
                    column.push(text[i - 1]);
                }
            }
            for stride in text.len().div_ceil(16)..=text.len() {
                let indexes: Vec<_> = (stride..text.len())
                    .step_by(stride)
                    .map(|i| rank[i] as i32 - 1)
                    .collect();
                let mut decoded = column.clone();
                inverse_parallel(&mut decoded, rank[0], &indexes, stride)?;
                assert_eq!(decoded, text);
            }
        }
        // A mismatched boundary in the final four-way group must fail
        // even if every row still lies inside the table.
        let mut indexes: [i32; 15] = std::array::from_fn(|i| 29 - 2 * i as i32);
        inverse_parallel(&mut [b'a'; 32], 32, &indexes, 2)?;
        indexes[14] += 1;
        assert!(inverse_parallel(&mut [b'a'; 32], 32, &indexes, 2).is_err());
        let mut column = *b"annbaa";
        for indexes in [[-1, 0], [0, 6], [0, 0]] {
            assert!(inverse_parallel(&mut column, 4, &indexes, 2).is_err());
        }
        assert!(inverse_parallel(&mut column, 0, &[], 6).is_err());
        assert!(inverse_parallel(&mut column, 4, &[], 0).is_err());
        assert!(inverse_parallel(&mut column, 4, &[], 2).is_err());
        Ok(())
    }

    #[test]
    fn parallel_entropy_restores_all_native_coders() -> Result<()> {
        let mut state = 42u32;
        let raw: Vec<u8> = (0..524333)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                b'a' + (state >> 28) as u8
            })
            .collect();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
        let crc = crc32fast::hash(&raw);
        for coder in 1..=3 {
            let data = encode(&raw, raw.len(), &[coder])?.unwrap();
            assert!(data[HEADER] > 1);
            let trusted = fingerprint(&data);
            let decoded = pool.install(|| decode(BSC, data, raw.len(), crc, &trusted))?;
            assert_eq!(decoded, raw);
        }
        Ok(())
    }

    #[test]
    fn inverse_sort_handles_blocks_without_auxiliary_indexes() -> Result<()> {
        let raw = b"short block with repeated text".repeat(700);
        let data = encode(&raw, raw.len(), &[3])?.unwrap();
        assert_eq!(data.last(), Some(&0));
        let trusted = fingerprint(&data);
        assert_eq!(
            decode(BSC, &data, raw.len(), crc32fast::hash(&raw), &trusted)?,
            raw
        );
        Ok(())
    }

    #[test]
    fn requires_encoder_provenance_and_exact_lengths() -> Result<()> {
        let raw = b"a quick brown fox jumped over the lazy dog\n".repeat(5000);
        let mut data = encode(&raw, raw.len(), &[3])?.unwrap();
        let trusted = fingerprint(&data);
        let n = raw.len();
        let crc = crc32fast::hash(&raw);
        let mut reference = vec![0; n];
        // SAFETY: The encoder just produced data from n bytes, buffers are disjoint.
        let status = unsafe {
            bsc_decompress(
                data.as_ptr(),
                data.len() as i32,
                reference.as_mut_ptr(),
                n as i32,
                FEATURES,
            )
        };
        assert_eq!(status, 0);
        assert_eq!(decode(BSC, &data, n, crc, &trusted)?, reference);
        assert_eq!(reference, raw);
        assert!(decode(BSC, &data, n, crc, "").is_err());
        assert!(decode(BSC, &data, n - 1, crc, &trusted).is_err());
        assert!(decode(BSC, &data, n, crc ^ 1, &trusted).is_err());
        data[HEADER] ^= 1;
        assert!(decode(BSC, &data, n, crc, &trusted).is_err());
        assert!(encode(&raw, HEADER, &[3])?.is_none());
        Ok(())
    }
}
