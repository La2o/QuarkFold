//! Reversible, frame-local normalization of common relative addresses.
//! Never assume the input actually contains instructions.
use std::io;
const BIAS: u32 = 1 << 27;
const MASK: u32 = 2 * BIAS - 1;

pub(super) fn promising(raw: &[u8]) -> bool {
    raw.len() >= 256 << 10 && dense_addresses(raw)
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
        // Rotate inside a closed interval. Both directions agree on which
        // operands to skip, even on overlapping markers and arbitrary data.
        if value <= MASK {
            let step = pos as u32;
            let shifted = if inverse {
                value.wrapping_sub(step)
            } else {
                value.wrapping_add(step)
            };
            word.copy_from_slice(&(shifted & MASK).wrapping_sub(BIAS).to_le_bytes());
        }
        // Always skip the whole word. A marker inside an unchanged word
        // must not rewrite its high byte and change the inverse decision.
        pos += 4;
    }
}

pub(super) fn encode(raw: &mut [u8], out: &mut Vec<u8>) -> io::Result<bool> {
    use zstd::zstd_safe::CParameter::{ContentSizeFlag, HashLog, MinMatch};
    let mut encoder = zstd::bulk::Compressor::new(2)?;
    encoder.set_parameter(ContentSizeFlag(false))?;
    encoder.set_parameter(MinMatch(5))?;
    encoder.set_parameter(HashLog(16))?;
    transform(raw, false);
    encoder.compress_to_buffer(raw, out)?;
    if out.len() < raw.len() {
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
