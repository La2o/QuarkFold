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

pub(super) fn decode(data: &[u8], n: usize) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let [lo, hi, mode, compressed @ ..] = data else {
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
    let planes = zstd::bulk::decompress(compressed, n)?;
    if planes.len() != n {
        return Err(invalid());
    }
    let mut out = vec![0; n];
    let pairs = n / 2;
    let (mut left, mut diagonal) = (0, 0);
    for i in 0..pairs {
        let above = if i >= stride {
            word(&out, i - stride)
        } else {
            0
        };
        let code = u16::from_le_bytes([planes[i], planes[i + pairs]]);
        let delta = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        let sample = predict(left, above, diagonal, *mode == 1).wrapping_add(delta);
        [out[2 * i], out[2 * i + 1]] = sample.to_le_bytes();
        (left, diagonal) = (sample, above);
    }
    if !n.is_multiple_of(2) {
        out[n - 1] = planes[n - 1];
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicts_arbitrary_width_and_respects_limit() -> io::Result<()> {
        let raw: Vec<_> = (0..60_000u32)
            .flat_map(|i| ((i % 371 * 31 + i / 371) as u16).to_le_bytes())
            .collect();
        let data = encode(&raw, raw.len())?.unwrap();
        assert_eq!(u16::from_le_bytes([data[0], data[1]]), 371);
        assert_eq!(decode(&data, raw.len())?, raw);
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
            assert_eq!(decode(&data, raw.len())?, raw);
            assert!(decode(&data, raw.len() + 1).is_err());
            assert!(decode(&data[..data.len() - 1], raw.len()).is_err());
            data.push(0);
            assert!(decode(&data, raw.len()).is_err());
            data.pop();
            data[2] = 2;
            assert!(decode(&data, raw.len()).is_err());
            data[2] = 0;
            data[0] = 0;
            assert!(decode(&data, raw.len()).is_err());
        }
        Ok(())
    }
}
