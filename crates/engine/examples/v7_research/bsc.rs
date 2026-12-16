//! Benchmark-only native codec. Accept only locally generated, independently
//! fingerprinted payloads. The external entropy decoder assumes trusted input.
use super::*;
use std::borrow::Cow;
use std::sync::OnceLock;

#[cfg(qfold_qlfc)]
#[path = "qlfc.rs"]
mod qlfc;
#[cfg(all(test, qfold_qlfc))]
#[path = "qlfc_tests.rs"]
mod qlfc_tests;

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
    #[cfg(not(qfold_qlfc))]
    fn bsc_qlfc_fast_decode_block(src: *const u8, dst: *mut u8) -> i32;
    fn libsais_unbwt_aux(
        src: *const u8,
        dst: *mut u8,
        scratch: *mut i32,
        n: i32,
        freq: *const i32,
        stride: i32,
        indexes: *const i32,
    ) -> i32;
    fn bsc_bwt_decode(
        buf: *mut u8,
        n: i32,
        index: i32,
        count: u8,
        indexes: *mut i32,
        features: i32,
    ) -> i32;
    #[cfg(test)]
    fn bsc_lzp_compress(
        src: *const u8,
        dst: *mut u8,
        n: i32,
        hash: i32,
        min: i32,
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
    let (size, jobs) = partition(stream, output)?;
    let decode = |(block, target): Job<'_>| -> Result<()> {
        if block.len() == target.len() {
            target.copy_from_slice(block);
            return Ok(());
        }
        let written = decode_stream(coder, block, target)?;
        ensure!(
            written == target.len() as i32,
            "Entropy block length mismatch"
        );
        Ok(())
    };
    if rayon::current_thread_index().is_some() {
        jobs.into_par_iter().try_for_each(decode)?;
    } else {
        jobs.into_iter().try_for_each(decode)?;
    }
    Ok(size as i32)
}

fn decode_stream(coder: i32, block: &[u8], target: &mut [u8]) -> Result<i32> {
    let decode = match coder {
        1 => bsc_qlfc_static_decode_block,
        2 => bsc_qlfc_adaptive_decode_block,
        #[cfg(not(qfold_qlfc))]
        3 => bsc_qlfc_fast_decode_block,
        #[cfg(qfold_qlfc)]
        3 => {
            return qlfc::decode(block, target)
                .map(|n| n as i32)
                .context("Invalid fast QLFC stream");
        }
        _ => bail!("Unsupported entropy coder"),
    };
    // SAFETY: The complete frame has a trusted local encoder fingerprint.
    // Each independent QLFC stream has a disjoint, correctly sized target.
    Ok(unsafe { decode(block.as_ptr(), target.as_mut_ptr()) })
}

type Job<'a> = (&'a [u8], &'a mut [u8]);

// Both QLFC and LZP describe independent blocks by raw and packed lengths.
// Validate the entire partition before starting any decoders.
fn partition<'a>(stream: &'a [u8], output: &'a mut [u8]) -> Result<(usize, Vec<Job<'a>>)> {
    let (&count, rest) = stream.split_first().context("Empty partition")?;
    ensure!(matches!(count, 2 | 4 | 6 | 8), "Invalid partition count");
    let (table, mut src) = rest
        .split_at_checked(8 * usize::from(count))
        .context("Truncated size table")?;
    let mut dst = output;
    let mut jobs = Vec::with_capacity(count as usize);
    let mut size = 0;
    for sizes in table.as_chunks::<8>().0 {
        let n = u32::from_le_bytes(sizes[..4].try_into()?) as usize;
        let m = u32::from_le_bytes(sizes[4..].try_into()?) as usize;
        ensure!(
            m > 0 && m <= n && m <= src.len() && n <= dst.len(),
            "Invalid block partition"
        );
        let (block, tail) = src.split_at(m);
        let (target, more) = dst.split_at_mut(n);
        jobs.push((block, target));
        size += n;
        src = tail;
        dst = more;
    }
    ensure!(src.is_empty(), "Trailing partition bytes");
    Ok((size, jobs))
}

// LZP mode 15/72. A four-byte context selects the last match position.
// A flag with no prior occurrence is literal. A flag at a known context
// is followed by an escape byte or a match length. Keep native entropy
// decoding behind its existing local fingerprint requirement.
fn lzp_block(mut packed: &[u8], output: &mut [u8]) -> Result<()> {
    const FLAG: u8 = 0xf2;
    ensure!(
        packed.len() >= 4 && packed.len() <= output.len(),
        "Invalid LZP block"
    );
    output[..4].copy_from_slice(&packed[..4]);
    packed = &packed[4..];
    let mut pos = 4;
    let mut last = vec![0u32; 1 << 15];
    while !packed.is_empty() {
        let n = memchr::memchr(FLAG, packed).unwrap_or(packed.len());
        ensure!(n <= output.len() - pos, "Oversized LZP literals");
        let end = pos + n;
        output[pos..end].copy_from_slice(&packed[..n]);
        packed = &packed[n..];
        // The final literal run has no later match to consult the dictionary.
        if packed.is_empty() {
            pos = end;
            break;
        }
        // Five overlapping big-endian 4-byte contexts fit in one load.
        // Bound six loads with one window, preserving the last occurrence
        // of each 15-bit hash in input order.
        while pos + 30 <= end {
            let window = &output[pos - 4..pos + 30];
            for x in 0..6 {
                let w = u64::from_be_bytes(window[x * 5..x * 5 + 8].try_into()?);
                let h = w ^ (w >> 3) ^ (w >> 15);
                for j in 0..5 {
                    last[((h >> (32 - 8 * j)) as usize) & 32767] = (pos + j) as u32;
                }
                pos += 5;
            }
        }
        while pos < end {
            let w = u32::from_be_bytes(output[pos - 4..pos].try_into()?);
            last[((w ^ (w >> 3) ^ (w >> 15)) as usize) & 32767] = pos as u32;
            pos += 1;
        }
        packed = &packed[1..];
        let w = u32::from_be_bytes(output[pos - 4..pos].try_into()?);
        let slot = &mut last[((w ^ (w >> 3) ^ (w >> 15)) as usize) & 32767];
        let source = *slot as usize;
        *slot = pos as u32;
        if source == 0 || packed.first() == Some(&255) {
            if source != 0 {
                packed = &packed[1..];
            }
            ensure!(pos < output.len(), "Oversized LZP escape");
            output[pos] = FLAG;
            pos += 1;
            continue;
        }
        // Only the match start enters the dictionary. Repeated copy
        // operations support overlaps, including a one-byte run.
        let mut len = 72;
        loop {
            let (&extra, rest) = packed.split_first().context("Short LZP match")?;
            packed = rest;
            len += usize::from(extra);
            ensure!(len <= output.len() - pos, "Oversized LZP match");
            if extra != 254 {
                break;
            }
        }
        while len > 0 {
            let part = (pos - source).min(len);
            output.copy_within(source..source + part, pos);
            pos += part;
            len -= part;
        }
    }
    ensure!(pos == output.len(), "Short LZP output");
    Ok(())
}

fn expand_lzp(stream: &[u8], output: &mut [u8]) -> Result<()> {
    use rayon::prelude::*;
    if let Some((&1, data)) = stream.split_first() {
        return lzp_block(data, output);
    }
    let len = output.len();
    let (size, jobs) = partition(stream, output)?;
    ensure!(size == len, "Invalid LZP size");
    let decode = |(src, dst): Job<'_>| {
        if src.len() == dst.len() {
            dst.copy_from_slice(src);
            Ok(())
        } else {
            lzp_block(src, dst)
        }
    };
    if rayon::current_thread_index().is_some() {
        jobs.into_par_iter().try_for_each(decode)
    } else {
        jobs.into_iter().try_for_each(decode)
    }
}

// A single serial restore owns the table, never a global or worker cache.
// libsais overwrites its scratch array, so no row survives as decoder state.
#[derive(Default)]
pub(super) struct Workspace {
    scratch: Vec<u8>,
    pub(super) output: Vec<u8>,
}

impl Workspace {
    // Between serial frames the inverse table is idle. Lend its allocation
    // to the reader until entropy decoding has consumed the entire payload.
    pub(super) fn input(&mut self, packed: usize) -> Vec<u8> {
        if self.scratch.capacity() < packed {
            return vec![0; packed];
        }
        let mut bytes = std::mem::take(&mut self.scratch);
        bytes.resize(packed, 0);
        bytes
    }

    fn inverse(
        &mut self,
        data: &mut [u8],
        primary: i32,
        indexes: &[i32],
        stride: usize,
    ) -> Result<()> {
        let n = data.len();
        ensure!(
            (1..=FRAME).contains(&n)
                && (1..=n as i32).contains(&primary)
                && stride >= 2
                && stride.is_power_of_two()
                && stride <= n
                && indexes.len() == (n - 1) / stride
                && indexes.len() < 16,
            "Invalid inverse partition"
        );
        let mut starts = [0i32; 16];
        starts[0] = primary;
        for (s, &index) in starts[1..].iter_mut().zip(indexes) {
            ensure!((0..n as i32).contains(&index), "Invalid inverse index");
            *s = index + 1;
        }
        // Auxiliary rows and LZP input never need to be live together.
        // Reserve another three bytes so even an unaligned byte allocation
        // has room for n + 1 aligned i32 slots. Avoid moving a large table
        // when adjacent near-full frames have slightly different lengths.
        self.scratch.clear();
        let slots = if n > FRAME / 2 { FRAME } else { n };
        self.scratch.try_reserve_exact(4 * (slots + 1) + 3)?;
        let base = self.scratch.as_mut_ptr();
        let rows = base.wrapping_add(base.align_offset(4)).cast::<i32>();
        let ptr = data.as_mut_ptr();
        // SAFETY: Pinned libsais permits in-place decoding and a null frequency
        // table. It gets n+1 writable i32 slots and exactly ceil(n/stride)
        // initialized, checked indexes, from a locally fingerprinted block.
        let status = unsafe {
            libsais_unbwt_aux(
                ptr,
                ptr,
                rows,
                n as i32,
                std::ptr::null(),
                stride as i32,
                starts.as_ptr(),
            )
        };
        ensure!(status == 0, "Inverse BWT failed");
        Ok(())
    }
}

// Mirrors the pinned libbsc block checks. Call only after the independent
// encoder fingerprint, mode, header checksum, lengths and index table pass.
fn decode_block(
    work: &mut Workspace,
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
    let mut out = std::mem::take(&mut work.output);
    // Entropy decoding replaces every byte of the valid prefix.
    let capacity = if mode >> 8 == 0 { n } else { raw as usize };
    out.try_reserve_exact(capacity.saturating_sub(out.len()))?;
    out.resize(raw as usize, 0);
    let coder = ((mode >> 5) & 7) as i32;
    // The inverse-sort index table is not part of the range-coded stream.
    let stream = &data[HEADER..table_end - table.len()];
    let size = if cfg!(qfold_qlfc) && coder == 3 && stream.first() == Some(&1) {
        decode_stream(coder, &stream[1..], &mut out)?
    } else if (cfg!(qfold_qlfc) && coder == 3)
        || (payload[0] > 1 && rayon::current_thread_index().is_some())
    {
        decode_blocks(coder, stream, &mut out)?
    } else {
        // SAFETY: The locally fingerprinted block is encoder output. This native
        // API requires valid entropy data and a disjoint raw-sized output buffer.
        unsafe { bsc_coder_decompress(payload.as_ptr(), out.as_mut_ptr(), coder, FEATURES) }
    };
    ensure!(
        (1..=raw).contains(&size) && (1..=size).contains(&primary),
        "Invalid entropy output"
    );
    // Return a borrowed allocation before the inverse sort. Drop an
    // ordinary compressed frame rather than growing it into a row table.
    if let Cow::Owned(mut bytes) = buffer
        && bytes.capacity() >= 4 * (size as usize + 1) + 3
    {
        bytes.clear();
        work.scratch = bytes;
    }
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
    } else if size >= 512 << 10
        && usize::from(count) == (size as usize - 1) / stride
        && rayon::current_thread_index().is_none()
    {
        work.inverse(
            &mut out[..size as usize],
            primary,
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
    if mode >> 8 == 0 {
        ensure!(size == raw, "Raw length mismatch");
    } else {
        let packed = &out[..size as usize];
        if work.scratch.capacity() >= packed.len() {
            // The native call has returned and retained no pointers. Copy the
            // smaller stream into the idle table and expand into the output.
            work.scratch.clear();
            work.scratch.extend_from_slice(packed);
            expand_lzp(&work.scratch, &mut out)?;
        } else {
            let mut restored = Vec::with_capacity(n);
            restored.resize(raw as usize, 0);
            expand_lzp(packed, &mut restored)?;
            out = restored;
        }
    }
    // SAFETY: out contains exactly raw initialized bytes.
    let check = unsafe { bsc_adler32(out.as_ptr(), raw, FEATURES) };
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
    decode_cached(&mut Workspace::default(), kind, buffer, n, crc, trusted)
}

pub(super) fn decode_cached<'a>(
    work: &mut Workspace,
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
    let mut out = decode_block(work, buffer, packed as usize, raw, mode, n)?;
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
    fn lzp_follows_native_encoder_for_all_frame_partitions() -> Result<()> {
        init()?;
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
        for (n, count) in [
            (131071, 1),
            (262145, 2),
            (1048589, 4),
            (2359317, 6),
            (FRAME, 8),
        ] {
            // Repeating a short pattern produces overlapping copies. A
            // nonrepeating second segment exercises the stored block path.
            let mut raw: Vec<_> = [0xf2, 0xff, 0xf2, 0xfe, b'a', b'b', b'c']
                .into_iter()
                .cycle()
                .take(n)
                .collect();
            if count > 1 {
                let block = n / count;
                let mut state = 19u32;
                for b in &mut raw[block..2 * block] {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    *b = (state >> 24) as u8;
                }
            }
            let mut packed = vec![0; n];
            // SAFETY: The pinned encoder accepts disjoint n-byte buffers,
            // reports failure for expansion, and uses the lab's settings.
            let size = unsafe {
                bsc_lzp_compress(
                    raw.as_ptr(),
                    packed.as_mut_ptr(),
                    n as i32,
                    15,
                    72,
                    FEATURES,
                )
            };
            assert!(size > 0 && (size as usize) < n);
            packed.truncate(size as usize);
            assert_eq!(usize::from(packed[0]), count);
            let mut out = vec![0; n];
            expand_lzp(&packed, &mut out)?;
            assert!(out == raw);
            out.fill(1);
            pool.install(|| expand_lzp(&packed, &mut out))?;
            assert!(out == raw);
            assert!(expand_lzp(&packed[..packed.len() - 1], &mut out).is_err());
        }
        Ok(())
    }

    #[test]
    fn lzp_match_across_context_windows_preserves_literal_tail() -> Result<()> {
        for n in [29, 30, 31, 59, 60, 61] {
            // The second "abcd" selects the context at position four.
            let mut packed = b"abcd".to_vec();
            packed.resize(n, b'x');
            packed.extend_from_slice(b"abcd");
            let mut expected = packed.clone();
            expected.extend(packed[4..].iter().cycle().take(72));
            expected.extend_from_slice(b"tail");
            packed.extend_from_slice(b"\xf2\x00tail");
            let mut out = vec![0; expected.len()];
            lzp_block(&packed, &mut out)?;
            assert_eq!(out, expected);
            out.push(0);
            assert!(lzp_block(&packed, &mut out).is_err());
        }
        Ok(())
    }

    #[test]
    fn lzp_rejects_invalid_lengths_and_handles_escaped_flags() -> Result<()> {
        let mut out = [0u8; 77];
        expand_lzp(b"\x01aaaaa\xf2\x00", &mut out)?;
        assert_eq!(&out, &[b'a'; 77]);
        let mut escaped = [0u8; 83];
        expand_lzp(b"\x01aaaaa\xf2\xffaaaaa\xf2\x00", &mut escaped)?;
        assert_eq!(&escaped[..6], b"aaaaa\xf2");
        assert_eq!(&escaped[6..], &[b'a'; 77]);
        expand_lzp(b"\x01abcd\xf2", &mut out[..5])?;
        assert_eq!(&out[..5], b"abcd\xf2");
        for invalid in [
            b"\x01aaa".as_slice(),
            b"\x01aaaaa\xf2",
            b"\x01aaaaa\xf2\x01",
            b"\x01aaaaa\xf2\xfe",
            b"\x01abcd",
        ] {
            assert!(expand_lzp(invalid, &mut out).is_err());
        }
        let mut extended = [0u8; 333];
        expand_lzp(b"\x01aaaaa\xf2\xfe\x02", &mut extended)?;
        assert_eq!(&extended, &[b'a'; 333]);
        Ok(())
    }

    #[test]
    fn lzp_validates_partitions_before_decoding() -> Result<()> {
        let mut data = vec![2];
        for n in [77u32, 7, 3, 3] {
            data.extend(n.to_le_bytes());
        }
        data.extend(b"aaaaa\xf2\x00xyz");
        let mut out = [0u8; 80];
        for split in 0..data.len() {
            assert!(expand_lzp(&data[..split], &mut out).is_err());
        }
        assert!(expand_lzp(&data, &mut out[..79]).is_err());
        expand_lzp(&data, &mut out)?;
        assert_eq!(out[..77], [b'a'; 77]);
        assert_eq!(&out[77..], b"xyz");
        data.push(1);
        assert!(expand_lzp(&data, &mut out).is_err());
        Ok(())
    }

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
    fn serial_workspace_decodes_different_sizes_and_rejects_bad_boundaries() -> Result<()> {
        let mut work = Workspace::default();
        let mut state = 319u32;
        for n in [1_143_137, 795_285, 1_304_119] {
            let mut raw: Vec<_> = (0..n)
                .map(|_| {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    b'a' + (state >> 28) as u8
                })
                .collect();
            // Require an LZP match on the middle block.
            if n == 795_285 {
                for chunk in raw.chunks_exact_mut(8192) {
                    chunk.copy_within(..2048, 2048);
                }
            }
            let data = encode(&raw, n, &[3])?.unwrap();
            if n == 795_285 {
                assert_ne!(&data[9..12], &[0; 3]);
            }
            let trusted = fingerprint(&data);
            let prior = work.scratch.as_ptr();
            let reused = work.scratch.capacity() >= data.len();
            let mut input = work.input(data.len());
            if reused {
                assert_eq!(input.as_ptr(), prior);
            }
            input.copy_from_slice(&data);
            let decoded = decode_cached(&mut work, BSC, input, n, crc32fast::hash(&raw), &trusted)?;
            assert_eq!(decoded, raw);
            assert!(work.scratch.capacity() >= 4 * (512 << 10));
            work.output = decoded;
        }
        let mut block = *b"annbaa";
        for (primary, idx, stride) in [
            (0, [0, 1], 2),
            (4, [0, 1], 0),
            (4, [0, 1], 3),
            (4, [-1, 0], 2),
            (4, [0, 6], 2),
        ] {
            assert!(work.inverse(&mut block, primary, &idx, stride).is_err());
        }
        assert_eq!(&block, b"annbaa");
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
