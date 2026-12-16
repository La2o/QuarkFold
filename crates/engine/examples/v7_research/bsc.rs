//! Benchmark-only native codec. Accept only locally generated, independently
//! fingerprinted payloads. The external entropy decoder assumes trusted input.
use super::*;
use std::borrow::Cow;
use std::sync::{Condvar, Mutex, OnceLock};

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

// The inverse BWT needs four bytes of scratch per output byte. Limit that
// stage to two slots while allowing other workers to run the entropy decoder.
static BWT_AVAILABLE: Mutex<u8> = Mutex::new(2);
static BWT_READY: Condvar = Condvar::new();

struct BwtSlot;

impl BwtSlot {
    fn acquire() -> Self {
        let mut slots = BWT_READY
            .wait_while(BWT_AVAILABLE.lock().unwrap(), |n| *n == 0)
            .unwrap();
        *slots -= 1;
        Self
    }
}

impl Drop for BwtSlot {
    fn drop(&mut self) {
        *BWT_AVAILABLE.lock().unwrap() += 1;
        BWT_READY.notify_one();
    }
}

// Mirrors the pinned libbsc block checks. Call only after the independent
// encoder fingerprint, mode, header checksum, lengths and index table pass.
fn decode_block(buffer: Cow<'_, [u8]>, packed: usize, raw: i32, mode: u32) -> Result<Vec<u8>> {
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
    let mut out = vec![0; raw as usize];
    // SAFETY: The locally fingerprinted block is encoder output. This native
    // API requires valid entropy data and a disjoint raw-sized output buffer.
    let size = unsafe {
        bsc_coder_decompress(
            payload.as_ptr(),
            out.as_mut_ptr(),
            ((mode >> 5) & 7) as i32,
            FEATURES,
        )
    };
    ensure!(
        (1..=raw).contains(&size) && (1..=size).contains(&primary),
        "Invalid entropy output"
    );
    // The entropy pass consumed the compressed bytes. Release an owned
    // frame before waiting for the much larger inverse-sort workspace.
    drop(buffer);
    {
        let _slot = BwtSlot::acquire();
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
        let mut restored = vec![0; raw as usize];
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
    let mut out = decode_block(buffer, packed as usize, raw, mode)?;
    if let Some(width) = width {
        out = wrap::decode(&out, width, n).context("Invalid line wrapping")?;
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
