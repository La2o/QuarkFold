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

// Try address-aware lookahead first. The former second pass needed to
// beat a half-size frame by 1/30, so larger streams always use the base
// encoder. Keep both candidates for unusually compressible data.
fn normalized(raw: &[u8], out: &mut Vec<u8>) -> io::Result<()> {
    use CParameter::*;
    let mut encoder = zstd::bulk::Compressor::new(9)?;
    for parameter in [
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
    encoder.compress_to_buffer(raw, out)?;
    Ok(())
}

/// Leave the normalized bytes in raw and their compressed form in out, or
/// restore the input if they do not shrink. A deep search first releases the
/// worker's idle encoder, since it brings its own, larger workspace.
pub(super) fn encode(
    raw: &mut [u8],
    out: &mut Vec<u8>,
    idle: &mut Option<zstd::bulk::Compressor<'static>>,
) -> io::Result<bool> {
    transform(raw, false);
    // The deep search beat both quick ones on every frame from real programs.
    // Start with it when four short samples already shrink enough.
    if raw.len() >= 256 << 10 {
        let sample: Vec<_> = [1, 3, 5, 7]
            .iter()
            .flat_map(|i| &raw[(raw.len() - 16384) * i / 8..][..16384])
            .copied()
            .collect();
        if zstd::bulk::compress(&sample, 3)?.len() * 10 <= sample.len() * 7 {
            *idle = None;
            super::hybrid::search_code(raw, out)?;
            if out.len() < raw.len() {
                return Ok(true);
            }
        }
    }
    if quick(raw, out)? {
        if super::hybrid::deep_candidate(raw.len(), out.len()) {
            *idle = None;
            super::hybrid::refine(raw, out)?;
        }
        return Ok(true);
    }
    transform(raw, true);
    out.clear();
    Ok(false)
}

fn quick(raw: &[u8], out: &mut Vec<u8>) -> io::Result<bool> {
    use zstd::zstd_safe::CParameter::{ContentSizeFlag, HashLog, MinMatch};
    let mut candidate = 0;
    if raw.len() >= 256 << 10 {
        normalized(raw, out)?;
        if out.len() * 60 <= raw.len() * 29 {
            if out.len() * 4 >= raw.len() {
                return Ok(true);
            }
            candidate = out.len();
        }
    }
    let mut encoder = zstd::bulk::Compressor::new(2)?;
    encoder.set_parameter(ContentSizeFlag(false))?;
    // Split the same 64K entries between short and long matches. Address
    // normalization often creates four-byte repeats with unrelated suffixes.
    encoder.set_parameter(CParameter::Strategy(Strategy::ZSTD_dfast))?;
    encoder.set_parameter(MinMatch(4))?;
    encoder.set_parameter(HashLog(15))?;
    encoder.set_parameter(CParameter::ChainLog(15))?;
    if candidate > 0 {
        // A bounded miss leaves the lookahead winner untouched.
        out.resize(candidate * 2, 0);
        if let Ok(n) = encoder.compress_to_buffer(raw, &mut out[candidate..]) {
            out.copy_within(candidate..candidate + n, 0);
            out.truncate(n);
        } else {
            out.truncate(candidate);
        }
        return Ok(true);
    }
    encoder.compress_to_buffer(raw, out)?;
    Ok(out.len() < raw.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_search_restores_the_input_on_a_miss() -> io::Result<()> {
        let mut state = 42u32;
        let mut raw: Vec<_> = (0..256 << 10)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        let original = raw.clone();
        let mut out = Vec::with_capacity(zstd::zstd_safe::compress_bound(raw.len()));
        assert!(!encode(&mut raw, &mut out, &mut None)?);
        assert!(out.is_empty());
        assert_eq!(raw, original);
        raw.fill(0xe8);
        assert!(encode(&mut raw, &mut out, &mut None)?);
        let mut restored = zstd::bulk::decompress(&out, raw.len())?;
        transform(&mut restored, true);
        assert!(restored.iter().all(|&v| v == 0xe8));
        Ok(())
    }

    #[test]
    fn one_search_matches_the_former_three_on_code() -> io::Result<()> {
        const N: usize = 1 << 20;
        let mut state = 7u32;
        let mut random = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 7) % n
        };
        // Calls to a few fixed targets between short groups of known bytes.
        let groups: Vec<[u8; 6]> = (0..60).map(|_| [0; 6].map(|_| random(256) as u8)).collect();
        let mut code = Vec::with_capacity(N + 64);
        while code.len() < N {
            let target = (random(40) * 4096).wrapping_sub(code.len() as u32 + 5);
            code.push(0xe8);
            code.extend_from_slice(&target.to_le_bytes());
            for _ in 0..random(5) {
                code.extend_from_slice(&groups[random(60) as usize]);
                code.push(random(16) as u8);
            }
        }
        // Noise at the four sample positions hides the code around it.
        let mut hidden = code.clone();
        for i in [1, 3, 5, 7] {
            let pos = (hidden.len() - 16384) * i / 8;
            hidden[pos..pos + 16384].fill_with(|| random(256) as u8);
        }
        for original in [code, hidden] {
            let mut raw = original.clone();
            transform(&mut raw, false);
            let bound = zstd::zstd_safe::compress_bound(raw.len());
            let mut former = Vec::with_capacity(bound);
            assert!(quick(&raw, &mut former)?);
            let first = former.len();
            assert!(super::super::hybrid::refine(&raw, &mut former)?);
            assert!(former.len() < first);
            let mut input = original.clone();
            let mut out = Vec::with_capacity(bound);
            assert!(encode(&mut input, &mut out, &mut None)?);
            assert!(out == former && input == raw);
            let mut restored = zstd::bulk::decompress(&out, raw.len())?;
            transform(&mut restored, true);
            assert!(restored == original);
        }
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
