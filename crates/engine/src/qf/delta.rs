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
    let low = data[..data.len() / 2].to_vec();
    restore(data, &low);
}

pub(super) fn inverse_with_scratch(data: &mut [u8], scratch: &mut Vec<u8>) {
    // Preserve just the low plane. For i < pairs, 2*i+1 <= pairs+i,
    // so a write cannot destroy a future high byte or the odd final byte.
    let pairs = data.len() / 2;
    if scratch.capacity() < pairs {
        *scratch = Vec::with_capacity(pairs);
    }
    scratch.clear();
    scratch.extend_from_slice(&data[..pairs]);
    restore(data, scratch);
}

#[inline(always)]
fn restore(data: &mut [u8], low_plane: &[u8]) {
    let pairs = low_plane.len();

    // Eight independent zigzag decodes and a three-step prefix sum let LLVM
    // vectorize this loop. Only the last sample carries across groups.
    const N: usize = 8;
    let mut prev = 0u16;
    let groups = low_plane.as_chunks::<N>().0;
    for (i, low) in groups.iter().enumerate() {
        let high = &data[pairs + i * N..][..N];
        let mut sums = [0u16; N];
        for j in 0..N {
            let code = u16::from_le_bytes([low[j], high[j]]);
            sums[j] = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        }
        let mut gap = 1;
        while gap < N {
            for j in (gap..N).rev() {
                sums[j] = sums[j].wrapping_add(sums[j - gap]);
            }
            gap *= 2;
        }
        let dst = &mut data[2 * i * N..][..2 * N];
        for j in 0..N {
            sums[j] = sums[j].wrapping_add(prev);
            [dst[2 * j], dst[2 * j + 1]] = sums[j].to_le_bytes();
        }
        prev = sums[N - 1];
    }
    for i in pairs / N * N..pairs {
        let code = u16::from_le_bytes([low_plane[i], data[pairs + i]]);
        let delta = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        prev = prev.wrapping_add(delta);
        [data[2 * i], data[2 * i + 1]] = prev.to_le_bytes();
    }
}

#[test]
fn reused_scratch_across_prefix_groups_and_odd_tails() {
    let mut scratch = vec![0xcc; 10];
    for len in [0, 1, 15, 16, 17, 31, 32, 33, 65537, 65536, 65535, 3] {
        let input: Vec<_> = (0..len)
            .map(|i| [0xff, 0xff, 1, 0, 0, 0x80, 0x55][i % 7])
            .collect();
        let mut encoded = forward(&input);
        inverse_with_scratch(&mut encoded, &mut scratch);
        assert_eq!(encoded, input);
        assert_eq!(scratch.len(), len / 2);
    }
}
