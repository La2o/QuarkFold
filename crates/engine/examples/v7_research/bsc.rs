//! Benchmark-only native codec. Accept only locally generated, independently
//! fingerprinted payloads. The external entropy decoder assumes trusted input.
use super::*;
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

fn encode(raw: &[u8], limit: usize, coders: &[i32]) -> Result<Option<Vec<u8>>> {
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

pub(super) fn decode(kind: u8, data: &[u8], n: usize, crc: u32, trusted: &str) -> Result<Vec<u8>> {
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
    let mut out = vec![0; raw as usize];
    // SAFETY: The in-memory block matches a trusted encoder record. The output
    // allocation matches its checked header size. Neither pointer escapes.
    let status = unsafe { bsc_decompress(data.as_ptr(), packed, out.as_mut_ptr(), raw, FEATURES) };
    ensure!(status == 0, "Native decode failed");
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
    fn requires_encoder_provenance_and_exact_lengths() -> Result<()> {
        let raw = b"a quick brown fox jumped over the lazy dog\n".repeat(5000);
        let mut data = encode(&raw, raw.len(), &[3])?.unwrap();
        let trusted = fingerprint(&data);
        let n = raw.len();
        let crc = crc32fast::hash(&raw);
        assert_eq!(decode(BSC, &data, n, crc, &trusted)?, raw);
        assert!(decode(BSC, &data, n, crc, "").is_err());
        assert!(decode(BSC, &data, n - 1, crc, &trusted).is_err());
        assert!(decode(BSC, &data, n, crc ^ 1, &trusted).is_err());
        data[HEADER] ^= 1;
        assert!(decode(BSC, &data, n, crc, &trusted).is_err());
        assert!(encode(&raw, HEADER, &[3])?.is_none());
        Ok(())
    }
}
