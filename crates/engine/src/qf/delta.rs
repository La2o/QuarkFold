//! Split small signed differences between consecutive 16-bit samples into
//! low and high byte streams. Odd final bytes pass through unchanged.
pub(super) fn promising(input: &[u8]) -> bool {
    if input.len() < 8192 {
        return false;
    }
    let mut small = 0;
    let mut changes = 0;
    for part in input.chunks(input.len().div_ceil(4).next_multiple_of(2)) {
        let mut prev = 0;
        for &pair in part.as_chunks::<2>().0.iter().take(256) {
            let v = u16::from_le_bytes(pair);
            let d = v.wrapping_sub(prev) as i16;
            changes += usize::from(d != 0);
            small += usize::from(d.unsigned_abs() < 128);
            prev = v;
        }
    }
    small > 750 && changes > 180
}

pub(super) fn forward(input: &[u8]) -> Vec<u8> {
    let mut out = vec![0; input.len()];
    let (lo, hi) = out.split_at_mut(input.len() / 2);
    let mut prev = 0;
    for (i, &pair) in input.as_chunks::<2>().0.iter().enumerate() {
        let v = u16::from_le_bytes(pair);
        let delta = v.wrapping_sub(prev) as i16;
        let code = ((delta << 1) ^ (delta >> 15)) as u16;
        [lo[i], hi[i]] = code.to_le_bytes();
        prev = v;
    }
    if input.len() % 2 == 1 {
        out[input.len() - 1] = input[input.len() - 1];
    }
    out
}

pub(super) fn inverse(data: &mut [u8]) {
    // Preserve just the low plane. For i < pairs, 2*i+1 <= pairs+i,
    // so a write cannot destroy a future high byte or the odd final byte.
    let pairs = data.len() / 2;
    let low = data[..pairs].to_vec();
    let mut prev = 0u16;
    for (i, l) in low.into_iter().enumerate() {
        let code = u16::from_le_bytes([l, data[pairs + i]]);
        let delta = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        prev = prev.wrapping_add(delta);
        [data[2 * i], data[2 * i + 1]] = prev.to_le_bytes();
    }
}
