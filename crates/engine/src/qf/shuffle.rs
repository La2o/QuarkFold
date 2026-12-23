//! Detect fixed-width binary records from repeated bytes at a common distance.
//! Transpose their fields before compression, retaining any incomplete record.
pub(super) fn detect(raw: &[u8]) -> Option<usize> {
    if raw.len() < 8192 {
        return None;
    }
    let start = raw.len() / 2;
    let sample = &raw[start..start + 1024];
    let adjacent = sample.windows(2).filter(|s| s[0] == s[1]).count();
    if adjacent >= 100 || sample.iter().filter(|b| b.is_ascii()).count() > 990 {
        return None;
    }
    let mut best = (150.max(4 * adjacent), 0);
    for stride in 2..=64 {
        let matches = sample[..960]
            .iter()
            .zip(&sample[stride..])
            .filter(|(a, b)| a == b)
            .count();
        // Prefer the shortest period when its multiples are almost as strong.
        if matches > best.0 + best.0 / 10 {
            best = (matches, stride);
        }
    }
    (best.1 != 0).then_some(best.1)
}

pub(super) fn forward(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    forward_into(raw, stride, &mut out);
    out
}

pub(super) fn forward_into(raw: &[u8], stride: usize, out: &mut Vec<u8>) {
    if stride == 8 {
        out.resize(raw.len(), 0);
        deinterleave8(raw, out);
        return;
    }
    out.clear();
    for i in 0..stride {
        out.extend(raw[i..].iter().step_by(stride).copied());
    }
}

// Read each eight-byte record once. The first few lanes may have one
// extra byte from an incomplete final record, handled outside the hot loop.
fn deinterleave8(raw: &[u8], mut out: &mut [u8]) {
    let (records, tail) = raw.as_chunks::<8>();
    let rows = records.len();
    let lanes: [&mut [u8]; 8] = std::array::from_fn(|field| {
        let len = rows + usize::from(field < tail.len());
        let (lane, rest) = std::mem::take(&mut out).split_at_mut(len);
        out = rest;
        if let Some(&byte) = tail.get(field) {
            lane[rows] = byte;
        }
        &mut lane[..rows]
    });
    for (i, record) in records.iter().enumerate() {
        for field in 0..8 {
            lanes[field][i] = record[field];
        }
    }
}

pub(super) fn inverse(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = vec![0; raw.len()];
    inverse_into(raw, stride, &mut out);
    out
}

// Fixed-width destination records give the compiler contiguous stores and
// independent input lanes. Handle an incomplete last record outside the loop.
fn interleave<const N: usize>(raw: &[u8], out: &mut [u8]) {
    let (records, tail) = out.as_chunks_mut::<N>();
    let rows = records.len();
    let lanes: [&[u8]; N] = std::array::from_fn(|i| {
        let offset = i * rows + i.min(tail.len());
        if i < tail.len() {
            tail[i] = raw[offset + rows];
        }
        &raw[offset..offset + rows]
    });
    for (i, record) in records.iter_mut().enumerate() {
        *record = std::array::from_fn(|field| lanes[field][i]);
    }
}

pub(super) fn inverse_into(raw: &[u8], stride: usize, out: &mut [u8]) {
    debug_assert_eq!(out.len(), raw.len());
    match stride {
        2 => return interleave::<2>(raw, out),
        3 => return interleave::<3>(raw, out),
        4 => return interleave::<4>(raw, out),
        8 => return interleave::<8>(raw, out),
        _ => {}
    }
    let rows = raw.len() / stride;
    let tail = raw.len() % stride;
    // The first 'tail' fields have one extra byte from the partial record.
    let offset = |i: usize| i * rows + i.min(tail);
    // Keep the destination tile in L1 and combine four adjacent fields
    // into one write instead of revisiting the entire output per field.
    let tile = (16 << 10) / stride;
    for start in (0..rows).step_by(tile) {
        let end = (start + tile).min(rows);
        let slice = &mut out[start * stride..end * stride];
        let src = |i| &raw[offset(i) + start..offset(i) + end];
        let stop = stride / 4 * 4;
        for i in (0..stop).step_by(4) {
            let iter = src(i)
                .iter()
                .zip(src(i + 1))
                .zip(src(i + 2).iter().zip(src(i + 3)));
            for (slot, ((&a, &b), (&c, &d))) in slice[i..].chunks_mut(stride).zip(iter) {
                slot[..4].copy_from_slice(&[a, b, c, d]);
            }
        }
        for i in stop..stride {
            for (slot, &val) in slice[i..].iter_mut().step_by(stride).zip(src(i)) {
                *slot = val;
            }
        }
    }
    for i in 0..tail {
        out[rows * stride + i] = raw[offset(i) + rows];
    }
}

#[test]
fn unshuffle_across_tile_and_record_boundaries() {
    let input: Vec<_> = (0..33000usize).map(|i| (i ^ (i >> 8)) as u8).collect();
    for stride in 2..=64 {
        let boundary = (16384 / stride) * stride;
        for len in [
            boundary - 1,
            boundary,
            boundary + 1,
            2 * boundary + stride - 1,
        ] {
            let data = &input[..len];
            assert_eq!(inverse(&forward(data, stride), stride), data);
        }
    }
}

#[test]
fn eight_byte_lanes_match_the_scalar_layout_with_every_tail() {
    let input: Vec<_> = (0..4104usize).map(|i| (i ^ (i >> 8)) as u8).collect();
    let mut out = vec![0xff; input.len()];
    for rows in [0, 1, 7, 16, 511] {
        for tail in 0..8 {
            let raw = &input[..rows * 8 + tail];
            let expected: Vec<_> = (0..8)
                .flat_map(|i| raw.iter().skip(i).step_by(8).copied())
                .collect();
            forward_into(raw, 8, &mut out);
            assert_eq!(out, expected);
            assert_eq!(inverse(&out, 8), raw);
        }
    }
}
