//! Reversible, frame-local normalization of common relative addresses.
//! Never assume the input actually contains instructions.
use std::io;
use zstd::zstd_safe::{CParameter, Strategy};
const SHORT_BLOCK: usize = 2 << 20;
const BIAS: u32 = 1 << 27;
const MASK: u32 = 2 * BIAS - 1;

pub(super) fn promising(raw: &[u8]) -> bool {
    raw.len() >= 256 << 10 && dense_addresses(raw)
}

// Code and mixed binary data often have competing short matches. Look ahead
// two positions here, keeping the level-3 search depth and table budget.
// Avoid prose, packed streams and fixed-width records with a repeated lane.
fn binary_matches(raw: &[u8]) -> bool {
    // Keep the fast parser on short blocks. Their smaller archives did
    // not justify the extra short copies during single-worker extraction.
    if raw.len() <= SHORT_BLOCK {
        return false;
    }
    let mut hits = 0;
    for i in 1..=3 {
        let start = (raw.len() - 1024) * i / 4;
        let s = &raw[start..start + 1024];
        if s.iter().filter(|&&b| b == 0).count() >= 64
            && s.iter().filter(|&&b| b == b' ').count() < 32
            && s[..1020]
                .iter()
                .zip(&s[4..])
                .filter(|(a, b)| a == b)
                .count()
                < 240
        {
            hits += 1;
        }
    }
    hits >= 2
}

pub(super) fn select_matches(
    raw: &[u8],
    encoder: &mut zstd::bulk::Compressor<'_>,
) -> io::Result<()> {
    // Worker contexts are reused. Set level 3's usual double-fast strategy
    // explicitly on every other frame, including tails and transformed data.
    encoder.set_parameter(CParameter::Strategy(if binary_matches(raw) {
        Strategy::ZSTD_lazy2
    } else {
        Strategy::ZSTD_dfast
    }))
}

// Small can compare an extra candidate against the exact winning size.
// Keep the more conservative threshold for presets that commit on this probe.
pub(super) fn short_promising(raw: &[u8]) -> bool {
    (64 << 10..256 << 10).contains(&raw.len()) && dense_addresses(raw)
}

fn dense_addresses(raw: &[u8]) -> bool {
    let mut candidates = 0;
    let mut hits = 0;
    for i in [1, 3, 5, 7] {
        let start = (raw.len() - 4096) * i / 8;
        let sample = &raw[start..start + 4096];
        for p in memchr::memchr2_iter(0xe8, 0xe9, &sample[..4092]) {
            candidates += 1;
            let v = u32::from_le_bytes(sample[p + 1..p + 5].try_into().unwrap());
            hits += usize::from(v != 0 && v.wrapping_add(BIAS) <= MASK);
        }
    }
    hits >= 80 && hits * 2 >= candidates
}

pub(super) fn transform(bytes: &mut [u8], inverse: bool) {
    let mut pos = 0;
    while pos + 5 <= bytes.len() {
        let Some(i) = memchr::memchr2(0xe8, 0xe9, &bytes[pos..bytes.len() - 4]) else {
            break;
        };
        pos += i + 1;
        let word = &mut bytes[pos..pos + 4];
        let value = u32::from_le_bytes(word[..].try_into().unwrap()).wrapping_add(BIAS);
        // Select the result before storing it so mixed code and data need
        // no unpredictable branch. Out-of-range words keep their exact bits.
        let step = pos as u32;
        let shifted = if inverse {
            value.wrapping_sub(step)
        } else {
            value.wrapping_add(step)
        };
        let result = if value <= MASK { shifted & MASK } else { value };
        word.copy_from_slice(&result.wrapping_sub(BIAS).to_le_bytes());
        // Always skip the whole word. A marker inside an unchanged word
        // must not rewrite its high byte and change the inverse decision.
        pos += 4;
    }
}

// Look ahead on normalized addresses while the base stream stays intact.
// The second candidate must fit in the existing buffer and save at least 1/30.
fn refine_normalized(
    raw: &[u8],
    out: &mut Vec<u8>,
    encoder: &mut zstd::bulk::Compressor<'_>,
) -> io::Result<()> {
    use CParameter::*;
    let best = out.len();
    if raw.len() < 256 << 10 || best * 100 <= raw.len() || best * 2 > raw.len() {
        return Ok(());
    }
    let cap = best - best.div_ceil(30);
    if cap > out.capacity() - best {
        return Ok(());
    }
    for parameter in [
        CompressionLevel(9),
        ContentSizeFlag(false),
        WindowLog(22),
        ChainLog(17),
        HashLog(18),
        SearchLog(2),
        MinMatch(5),
        TargetLength(48),
        Strategy(zstd::zstd_safe::Strategy::ZSTD_lazy2),
    ] {
        encoder.set_parameter(parameter)?;
    }
    out.resize(best + cap, 0);
    if let Ok(n) = encoder.compress_to_buffer(raw, &mut out[best..]) {
        out.copy_within(best..best + n, 0);
        out.truncate(n);
    } else {
        out.truncate(best);
    }
    Ok(())
}

pub(super) fn encode(raw: &mut [u8], out: &mut Vec<u8>) -> io::Result<bool> {
    use zstd::zstd_safe::CParameter::{ContentSizeFlag, HashLog, MinMatch};
    let mut encoder = zstd::bulk::Compressor::new(2)?;
    encoder.set_parameter(ContentSizeFlag(false))?;
    // Split the same 64K entries between short and long matches. Address
    // normalization often creates four-byte repeats with unrelated suffixes.
    encoder.set_parameter(CParameter::Strategy(Strategy::ZSTD_dfast))?;
    encoder.set_parameter(MinMatch(4))?;
    encoder.set_parameter(HashLog(15))?;
    encoder.set_parameter(CParameter::ChainLog(15))?;
    transform(raw, false);
    encoder.compress_to_buffer(raw, out)?;
    if out.len() < raw.len() {
        refine_normalized(raw, out, &mut encoder)?;
        return Ok(true);
    }
    transform(raw, true);
    out.clear();
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_search_preserves_the_base_until_a_smaller_frame_fits() -> io::Result<()> {
        let mut state = 42u32;
        let noise: Vec<_> = (0..256 << 10)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        let mut encoder = zstd::bulk::Compressor::new(2)?;
        let mut out = Vec::with_capacity(noise.len());
        out.resize(noise.len() / 3, 17);
        let base = out.clone();
        refine_normalized(&noise, &mut out, &mut encoder)?;
        assert_eq!(out, base);
        let repeated = vec![0xe8; noise.len()];
        let mut full = base.clone();
        refine_normalized(&repeated, &mut full, &mut encoder)?;
        assert_eq!(full, base);
        refine_normalized(&repeated, &mut out, &mut encoder)?;
        assert!(out.len() <= base.len() - base.len().div_ceil(30));
        assert_eq!(zstd::bulk::decompress(&out, repeated.len())?, repeated);
        Ok(())
    }

    #[test]
    fn binary_search_skips_fixed_lanes_and_resets_for_text() -> io::Result<()> {
        let mut raw: Vec<_> = (0..3 << 20).map(|i| (i % 251 + 1) as u8).collect();
        for i in (0..raw.len()).step_by(4) {
            raw[i] = 0;
        }
        assert!(!binary_matches(&raw));
        for (i, b) in raw.iter_mut().enumerate() {
            *b = if i % 11 == 0 { 0 } else { (i % 251 + 1) as u8 };
        }
        assert!(!binary_matches(&raw[..SHORT_BLOCK]));
        assert!(binary_matches(&raw));
        let mut reused = zstd::bulk::Compressor::new(3)?;
        select_matches(&raw, &mut reused)?;
        let packed = reused.compress(&raw)?;
        assert_eq!(zstd::bulk::decompress(&packed, raw.len())?, raw);
        let text = b"ordinary text with repeated words and spaces ".repeat(8192);
        select_matches(&text, &mut reused)?;
        assert_eq!(reused.compress(&text)?, zstd::bulk::compress(&text, 3)?);
        Ok(())
    }

    #[test]
    fn reversible_at_wrap_and_overlapping_markers() {
        // Overlap used to change 0xf7 to 0xf8, making an out-of-range
        // first word appear to be in range during the reverse scan.
        let mut sample = vec![0xe8, 0xe8, 255, 255, 0xf7, 0, 0xe9, 0xe8, 0, 0, 8, 0];
        for v in [
            0,
            1,
            u32::MAX,
            BIAS - 1,
            BIAS,
            0u32.wrapping_sub(BIAS),
            0u32.wrapping_sub(BIAS + 1),
            0xe8e9e8e9,
        ] {
            sample.push(0xe8);
            sample.extend(v.to_le_bytes());
            sample.push(0xe9);
        }
        for n in 0..=sample.len() {
            let mut data = sample[..n].to_vec();
            transform(&mut data, false);
            transform(&mut data, true);
            assert_eq!(data, sample[..n]);
        }
    }
}
