//! Reversible prediction for spatially correlated little-endian 16-bit samples.
//! Store the inferred stride and predictor, so decoding never repeats the probe.
use std::io;

const MIN_WORDS: usize = 16_384;
const MAX_STRIDE: usize = 4096;

#[inline]
fn word(bytes: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]])
}

#[inline]
fn predict(left: u16, above: u16, diagonal: u16, mean: bool) -> u16 {
    let sum = i32::from(left) + i32::from(above);
    if mean {
        (sum >> 1) as u16
    } else {
        // Median edge detector, with widened arithmetic across the wrap point.
        (sum - i32::from(diagonal)).clamp(i32::from(left.min(above)), i32::from(left.max(above)))
            as u16
    }
}

fn probe(raw: &[u8]) -> Option<(usize, bool)> {
    let words = raw.len() / 2;
    if words < MIN_WORDS {
        return None;
    }
    let mut small = 0;
    let mut changes = 0;
    let offsets: [usize; 160] = std::array::from_fn(|i| {
        let pos = words * (2 + i / 32) / 8 + (i % 32) * 47;
        let diff = word(raw, pos).abs_diff(word(raw, pos - 1));
        small += usize::from(diff < 128);
        changes += usize::from(diff != 0);
        pos
    });
    if small < 120 || changes < 20 {
        return None;
    }

    // Rank candidate row widths on a cheap sample, then distinguish close
    // lags and multiples using a larger sample spanning the entire frame.
    let mut costs: Vec<_> = (8..=MAX_STRIDE)
        .map(|stride| {
            let cost = offsets
                .iter()
                .map(|&i| u32::from(word(raw, i).abs_diff(word(raw, i - stride))))
                .sum::<u32>();
            (cost, stride)
        })
        .collect();
    let (best, _, _) = costs.select_nth_unstable(16);
    let samples = (0..8192)
        .map(|k| MAX_STRIDE + 1 + (k as u64 * (words - MAX_STRIDE - 1) as u64 / 8192) as usize);
    let (_, stride) = best
        .iter()
        .map(|&(_, stride)| {
            let cost = samples
                .clone()
                .map(|i| u32::from(word(raw, i).abs_diff(word(raw, i - stride))))
                .sum::<u32>();
            (cost, stride)
        })
        .min()?;
    let mut residuals = [0u32; 2];
    for i in samples {
        let left = word(raw, i - 1);
        let above = word(raw, i - stride);
        let diagonal = word(raw, i - stride - 1);
        for (mode, sum) in residuals.iter_mut().enumerate() {
            let estimate = predict(left, above, diagonal, mode == 1);
            *sum += u32::from(word(raw, i).abs_diff(estimate));
        }
    }
    Some((stride, residuals[1] < residuals[0]))
}

fn transform(raw: &[u8], stride: usize, mean: bool) -> Vec<u8> {
    let pairs = raw.len() / 2;
    let mut planes = vec![0; raw.len()];
    let (mut left, mut diagonal) = (0, 0);
    for i in 0..pairs {
        let above = if i >= stride {
            word(raw, i - stride)
        } else {
            0
        };
        let sample = word(raw, i);
        let delta = sample.wrapping_sub(predict(left, above, diagonal, mean)) as i16;
        let code = ((delta << 1) ^ (delta >> 15)) as u16;
        [planes[i], planes[i + pairs]] = code.to_le_bytes();
        (left, diagonal) = (sample, above);
    }
    if !raw.len().is_multiple_of(2) {
        planes[2 * pairs] = raw[2 * pairs];
    }
    planes
}

pub(super) fn encode(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    let Some((stride, mean)) = probe(raw) else {
        return Ok(None);
    };
    let planes = transform(raw, stride, mean);
    let packed = zstd::bulk::compress(&planes, 3)?;
    if packed.len() + 3 > limit {
        return Ok(None);
    }
    let mut data = Vec::with_capacity(packed.len() + 3);
    data.extend_from_slice(&(stride as u16).to_le_bytes());
    data.push(u8::from(mean));
    data.extend_from_slice(&packed);
    Ok(Some(data))
}

pub(super) fn decode(data: Vec<u8>, n: usize) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let [lo, hi, mode, compressed @ ..] = data.as_slice() else {
        return Err(invalid());
    };
    let stride = u16::from_le_bytes([*lo, *hi]) as usize;
    if !(MIN_WORDS * 2..=super::FRAME).contains(&n)
        || !(8..=MAX_STRIDE).contains(&stride)
        || *mode > 1
        || zstd::zstd_safe::find_frame_compressed_size(compressed) != Ok(compressed.len())
    {
        return Err(invalid());
    }
    let mut planes = zstd::bulk::decompress(compressed, n)?;
    if planes.len() != n {
        return Err(invalid());
    }

    restore(&mut planes, stride, *mode == 1, data);
    Ok(planes)
}

fn restore(planes: &mut [u8], stride: usize, mean: bool, mut low: Vec<u8>) {
    let pairs = planes.len() / 2;
    // Keep only the low-byte plane as scratch. At sample i the high byte
    // is at pairs + i, at or beyond output byte 2*i + 1. Read it before
    // writing the sample. The odd literal tail never moves.
    // Reuse the spent compressed frame. If it is too small, release it
    // before copying instead of retaining three buffers during prediction.
    if low.capacity() < pairs {
        drop(low);
        low = planes[..pairs].to_vec();
    } else {
        low.clear();
        low.extend_from_slice(&planes[..pairs]);
    }
    if mean {
        restore_words::<true>(planes, &low, stride);
    } else {
        restore_words::<false>(planes, &low, stride);
    }
}

fn unzigzag(code: u16) -> u16 {
    (code >> 1) ^ 0u16.wrapping_sub(code & 1)
}

fn restore_words<const MEAN: bool>(out: &mut [u8], low: &[u8], stride: usize) {
    let pairs = low.len();
    assert!(out.len() >= 2 * pairs);
    let (mut left, mut diagonal) = (0u16, 0u16);
    // The mean predictor has one serial dependency. Load eight previous
    // row samples and residuals together, then carry only the left sample
    // through the group. The on-wire minimum stride is eight words.
    let mut start = 0;
    if MEAN {
        for (i, &lo) in low[..stride].iter().enumerate() {
            let code = u16::from_le_bytes([lo, out[pairs + i]]);
            left = (left >> 1).wrapping_add(unzigzag(code));
            [out[2 * i], out[2 * i + 1]] = left.to_le_bytes();
        }
        start = stride;
        while start + 8 <= pairs {
            let mut above = [0u16; 8];
            let prev = &out[2 * (start - stride)..][..16];
            for (v, word) in above.iter_mut().zip(prev.as_chunks::<2>().0) {
                *v = u16::from_le_bytes(*word);
            }
            let mut deltas = [0u16; 8];
            let hi = &out[pairs + start..][..8];
            let lo = &low[start..][..8];
            for j in 0..8 {
                deltas[j] = unzigzag(u16::from_le_bytes([lo[j], hi[j]]));
            }
            let dst = &mut out[start * 2..][..16];
            for j in 0..8 {
                left = predict(left, above[j], 0, true).wrapping_add(deltas[j]);
                [dst[2 * j], dst[2 * j + 1]] = left.to_le_bytes();
            }
            start += 8;
        }
    }
    for (i, &lo) in low.iter().enumerate().skip(start) {
        let above = if i >= stride {
            word(out, i - stride)
        } else {
            0
        };
        let code = u16::from_le_bytes([lo, out[pairs + i]]);
        let delta = unzigzag(code);
        let sample = if MEAN {
            predict(left, above, diagonal, true).wrapping_add(delta)
        } else {
            // sum - median(left, above, diagonal) is the median edge
            // predictor. Clamp left between the two previous-row samples
            // so the bounds do not depend on the previous iteration.
            let (l, a, d) = (i32::from(left), i32::from(above), i32::from(diagonal));
            let median = l.clamp(a.min(d), a.max(d));
            (l + a + i32::from(delta) - median) as u16
        };
        [out[2 * i], out[2 * i + 1]] = sample.to_le_bytes();
        (left, diagonal) = (sample, above);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_place_predictor_matches_encoder_across_strides_and_tails() {
        let mut seed = 71u32;
        let bytes: Vec<_> = (0..2 * MIN_WORDS + 1)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        for raw in [&bytes[..bytes.len() - 1], bytes.as_slice()] {
            for stride in [8, 9, 13, 31, 512, 1900, MAX_STRIDE] {
                for mean in [false, true] {
                    for scratch in [Vec::new(), vec![0xaa; raw.len()]] {
                        let mut planes = transform(raw, stride, mean);
                        restore(&mut planes, stride, mean, scratch);
                        assert_eq!(planes, raw);
                    }
                }
            }
        }
    }

    #[test]
    fn predicts_arbitrary_width_and_respects_limit() -> io::Result<()> {
        let raw: Vec<_> = (0..60_000u32)
            .flat_map(|i| ((i % 371 * 31 + i / 371) as u16).to_le_bytes())
            .collect();
        let data = encode(&raw, raw.len())?.unwrap();
        assert_eq!(u16::from_le_bytes([data[0], data[1]]), 371);
        assert_eq!(decode(data.clone(), raw.len())?, raw);
        assert!(encode(&raw, data.len() - 1)?.is_none());
        assert!(encode(&raw[..1024], 1024)?.is_none());
        Ok(())
    }

    #[test]
    fn both_modes_preserve_wraps_and_odd_tail_and_reject_malformed_streams() -> io::Result<()> {
        let mut raw = [0u16, 65535, 32768, 0, 65535, 1, 32767]
            .map(u16::to_le_bytes)
            .concat()
            .repeat(3000);
        raw.push(0xa7);
        for mean in [false, true] {
            let mut data = vec![16, 0, u8::from(mean)];
            data.extend(zstd::bulk::compress(&transform(&raw, 16, mean), 3)?);
            assert_eq!(decode(data.clone(), raw.len())?, raw);
            assert!(decode(data.clone(), raw.len() + 1).is_err());
            assert!(decode(data[..data.len() - 1].to_vec(), raw.len()).is_err());
            data.push(0);
            assert!(decode(data.clone(), raw.len()).is_err());
            data.pop();
            data[2] = 2;
            assert!(decode(data.clone(), raw.len()).is_err());
            data[2] = 0;
            data[0] = 0;
            assert!(decode(data, raw.len()).is_err());
        }
        Ok(())
    }
}
