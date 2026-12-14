//! Dense four-symbol runs. Prefix and suffix share one compressed stream.
//! The dictionary is data-driven, so this also handles non-text byte alphabets.
use super::{invalid, take};
use std::io;

const SAMPLE: usize = 8192;

pub(super) fn encode(raw: &[u8], out: &mut Vec<u8>) -> io::Result<bool> {
    if raw.len() < 65536 {
        return Ok(false);
    }
    let start = (raw.len() - SAMPLE) / 2;
    let sample = &raw[start..start + SAMPLE];
    let mut rank = [255u8; 256];
    let mut alphabet = [0u8; 4];
    let mut used = 0;
    for &byte in sample {
        if rank[byte as usize] == 255 {
            if used == 4 {
                return Ok(false);
            }
            rank[byte as usize] = used as u8;
            alphabet[used] = byte;
            used += 1;
        }
    }
    if used != 4 || zstd::bulk::compress(sample, 1)?.len() <= SAMPLE / 4 {
        return Ok(false);
    }
    let mut lo = start;
    let mut hi = start + SAMPLE;
    while lo > 0 && rank[raw[lo - 1] as usize] != 255 {
        lo -= 1;
    }
    while hi < raw.len() && rank[raw[hi] as usize] != 255 {
        hi += 1;
    }
    hi -= (hi - lo) % 4;
    if hi - lo < raw.len() / 2 {
        return Ok(false);
    }
    let rest = [&raw[..lo], &raw[hi..]].concat();
    out.extend_from_slice(&alphabet);
    out.extend_from_slice(&(lo as u32).to_le_bytes());
    out.extend_from_slice(&((hi - lo) as u32).to_le_bytes());
    out.extend(raw[lo..hi].as_chunks::<4>().0.iter().map(|&[a, b, c, d]| {
        rank[a as usize]
            | (rank[b as usize] << 2)
            | (rank[c as usize] << 4)
            | (rank[d as usize] << 6)
    }));
    if !rest.is_empty() {
        out.extend_from_slice(&zstd::bulk::compress(&rest, 3)?);
    }
    Ok(true)
}

pub(super) fn decode(mut payload: &[u8], len: usize) -> io::Result<Vec<u8>> {
    let alphabet = take::<4>(&mut payload)?;
    let lo = u32::from_le_bytes(take(&mut payload)?) as usize;
    let n = u32::from_le_bytes(take(&mut payload)?) as usize;
    if n == 0 || !n.is_multiple_of(4) || lo > len || n > len - lo || payload.len() < n / 4 {
        return Err(invalid());
    }
    let (body, other) = payload.split_at(n / 4);
    if (n == len) != other.is_empty() {
        return Err(invalid());
    }
    let rest = if other.is_empty() {
        Vec::new()
    } else {
        zstd::bulk::decompress(other, len - n)?
    };
    if rest.len() != len - n {
        return Err(invalid());
    }
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&rest[..lo]);
    for &b in body {
        out.extend_from_slice(&[0, 2, 4, 6].map(|shift| alphabet[(b as usize >> shift) & 3]));
    }
    out.extend_from_slice(&rest[lo..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_edges_and_bad_offsets() -> io::Result<()> {
        let mut state = 121u32;
        let run: Vec<_> = (0..131072)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                [19, 23, 44, 250][(state >> 30) as usize]
            })
            .collect();
        for extra in 0..8 {
            let mut raw = vec![21; extra];
            raw.extend_from_slice(&run[..run.len() - extra]);
            raw.extend_from_slice(&[18; 3]);
            let mut packed = Vec::new();
            assert!(encode(&raw, &mut packed)?);
            assert_eq!(decode(&packed, raw.len())?, raw);
            assert!(decode(&packed[..packed.len() - 1], raw.len()).is_err());
            packed[7] = 255;
            assert!(decode(&packed, raw.len()).is_err());
        }
        assert!(!encode(&[0; 65536], &mut Vec::new())?);
        Ok(())
    }
}
