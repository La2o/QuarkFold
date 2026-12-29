//! Detect fixed-width binary records from repeated bytes at a common distance.
//! Transpose their fields before compression, retaining any incomplete record.
use std::io;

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
    // One repeated exponent byte per 64-bit value gives only about
    // 120 matches in 960 bytes. Check separated samples so a weak period
    // at the midpoint alone cannot trigger a full shuffle trial.
    if best.1 == 0 && raw.len() >= 1 << 20 && adjacent < 32 {
        let mut votes = 0;
        for i in [1, 3, 5, 7] {
            let pos = (raw.len() - 1024) * i / 8;
            let sample = &raw[pos..pos + 1024];
            let matches = |stride| {
                sample[..1016]
                    .iter()
                    .zip(&sample[stride..])
                    .filter(|(x, y)| x == y)
                    .count()
            };
            if matches(8) >= 112 && matches(4) < 32 && matches(1) < 32 {
                votes += 1;
                if votes == 3 {
                    return Some(8);
                }
            }
        }
    }
    (best.1 != 0).then_some(best.1)
}

const PAGE: usize = 4096;

// Gather short pages from all over a frame, more of them from a longer one.
// Each holds whole groups, so every lane continues across the pages.
fn gather(raw: &[u8], stride: usize, pages: &mut Vec<u8>) {
    let count = (raw.len() >> 16).clamp(8, 32);
    let len = PAGE / stride * stride;
    pages.clear();
    for i in 0..count {
        let pos = (raw.len() - len) * (2 * i + 1) / (2 * count) / stride * stride;
        pages.extend_from_slice(&raw[pos..pos + len]);
    }
}

// Packed or encrypted bytes spread evenly over each page, and no grouping
// changes that. Drifting numbers do so over a whole frame, but not here.
fn even(pages: &[[u8; PAGE]]) -> bool {
    let squares = |page: &[u8; PAGE]| -> usize {
        let mut counts = [0usize; 256];
        for &byte in page {
            counts[usize::from(byte)] += 1;
        }
        counts.iter().map(|n| n * n).sum()
    };
    // Random pages average 69,616.
    pages.iter().map(squares).sum::<usize>() < 74_000 * pages.len()
}

/// Packed or encrypted bytes, which no model can predict.
pub(super) fn random(raw: &[u8]) -> bool {
    even(sample(raw, 1).as_chunks().0)
}

/// The pages that `compare` looks at, grouped.
pub(super) fn sample(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut pages = Vec::new();
    gather(raw, stride, &mut pages);
    forward(&pages, stride)
}

// Find a record length by counting the bytes that repeat at each distance.
// About a sixth of them have to. Multiples of the length match about as
// often, and zeros match at any distance, so a longer distance has to be
// clearly better than the best shorter one.
fn period(pages: &[[u8; PAGE]]) -> Option<usize> {
    let mut best = (pages.len() * PAGE / 8, 0);
    for stride in 2..=64 {
        let matches = |page: &[u8; PAGE]| {
            let pairs = page[..PAGE - 64].iter().zip(&page[stride..]);
            pairs.filter(|(a, b)| a == b).count()
        };
        let found = pages.iter().map(matches).sum();
        if found * 4 > best.0 * 5 {
            best = (found, stride);
        }
    }
    (best.1 != 0).then_some(best.1)
}

/// Compare groupings on short pages from all over a frame of 256 KiB or
/// more. `detect` needs bytes that repeat at one distance, and audio, glyph
/// outlines and many arrays have none. Return the best stride other than the
/// present one, and its packed size in thousandths of the present order's.
/// Return nothing for text and for bytes that no grouping can change.
pub(super) fn compare(raw: &[u8], present: Option<usize>) -> io::Result<Option<(usize, usize)>> {
    let mut pages = Vec::new();
    gather(raw, 1, &mut pages);
    // Text has searches of its own.
    let binary = pages.iter().filter(|&&b| b == 0 || !b.is_ascii()).count();
    if present.is_none() && (binary * 100 < pages.len() || even(pages.as_chunks().0)) {
        return Ok(None);
    }
    let powers = [2, 4, 8, 16];
    let record = period(pages.as_chunks().0).filter(|n| !powers.contains(n));
    let mut coder = zstd::bulk::Compressor::new(1)?;
    let mut lanes = Vec::with_capacity(pages.len());
    let mut packed = Vec::with_capacity(zstd::zstd_safe::compress_bound(pages.len()));
    let mut size = |stride: usize| -> io::Result<usize> {
        gather(raw, stride, &mut pages);
        forward_into(&pages, stride, &mut lanes);
        // In a whole frame every lane is long enough for entropy tables of
        // its own. Give these short ones the same by packing them apart.
        let mut total = 0;
        for lane in lanes.chunks(pages.len() / stride) {
            packed.clear();
            total += coder.compress_to_buffer(lane, &mut packed)?;
        }
        // Pages of whole groups can be a few bytes short.
        Ok(total * PAGE / (PAGE / stride * stride))
    };
    let current = size(present.unwrap_or(1))?;
    let mut best = (0, usize::MAX);
    // Few lanes restore faster, so try them first. Later strides have to save
    // a little more.
    for stride in powers.into_iter().chain(record) {
        if Some(stride) != present {
            let n = size(stride)?;
            if best.0 == 0 || n * 100 < best.1 * 98 {
                best = (stride, n);
            }
        }
    }
    Ok(Some((best.0, best.1 * 1000 / current)))
}

pub(super) fn forward(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    forward_into(raw, stride, &mut out);
    out
}

pub(super) fn forward_into(raw: &[u8], stride: usize, out: &mut Vec<u8>) {
    match stride {
        2 => return deinterleave::<2>(raw, out),
        3 => return deinterleave::<3>(raw, out),
        4 => return deinterleave::<4>(raw, out),
        6 => return deinterleave::<6>(raw, out),
        7 => return deinterleave::<7>(raw, out),
        8 => return deinterleave::<8>(raw, out),
        10 => return deinterleave::<10>(raw, out),
        12 => return deinterleave::<12>(raw, out),
        16 => return deinterleave::<16>(raw, out),
        _ => {}
    }
    out.clear();
    for i in 0..stride {
        out.extend(raw[i..].iter().step_by(stride).copied());
    }
}

/// The bytes of `forward` from `start` on, as many as fit in `out`.
pub(super) fn forward_piece(raw: &[u8], stride: usize, mut start: usize, mut out: &mut [u8]) {
    for field in 0..stride {
        // The first lanes have one more byte if the last record is partial.
        let len = raw.len() / stride + usize::from(field < raw.len() % stride);
        if start >= len {
            start -= len;
            continue;
        }
        let n = out.len().min(len - start);
        let (lane, rest) = out.split_at_mut(n);
        for (byte, &value) in lane
            .iter_mut()
            .zip(raw[start * stride + field..].iter().step_by(stride))
        {
            *byte = value;
        }
        if rest.is_empty() {
            return;
        }
        out = rest;
        start = 0;
    }
}

// Read each short fixed-width record once. The first few lanes may have one
// extra byte from an incomplete final record, handled outside the hot loop.
fn deinterleave<const N: usize>(raw: &[u8], buffer: &mut Vec<u8>) {
    buffer.resize(raw.len(), 0);
    let mut out = buffer.as_mut_slice();
    let (records, tail) = raw.as_chunks::<N>();
    let rows = records.len();
    let lanes: [&mut [u8]; N] = std::array::from_fn(|field| {
        let len = rows + usize::from(field < tail.len());
        let (lane, rest) = std::mem::take(&mut out).split_at_mut(len);
        out = rest;
        if let Some(&byte) = tail.get(field) {
            lane[rows] = byte;
        }
        &mut lane[..rows]
    });
    for (i, record) in records.iter().enumerate() {
        for field in 0..N {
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
fn interleave<const N: usize, const GROUP: usize>(raw: &[u8], out: &mut [u8]) {
    let (records, tail) = out.as_chunks_mut::<N>();
    let rows = records.len();
    let lanes: [&[u8]; N] = std::array::from_fn(|i| {
        let offset = i * rows + i.min(tail.len());
        if i < tail.len() {
            tail[i] = raw[offset + rows];
        }
        &raw[offset..offset + rows]
    });
    // Grouping a few consecutive records exposes contiguous source loads
    // even when a row is not a power of two. Keep the existing scalar
    // loop for narrow records and the final incomplete group.
    let (start, remaining) = if GROUP > 1 {
        let (groups, remaining) = records.as_chunks_mut::<GROUP>();
        let blocks = lanes.map(|lane| lane.as_chunks::<GROUP>().0);
        for (i, group) in groups.iter_mut().enumerate() {
            for (field, lane) in blocks.iter().enumerate() {
                let chunk = &lane[i];
                for j in 0..GROUP {
                    group[j][field] = chunk[j];
                }
            }
        }
        (groups.len() * GROUP, remaining)
    } else {
        (0, records)
    };
    for (i, record) in remaining.iter_mut().enumerate() {
        *record = std::array::from_fn(|field| lanes[field][start + i]);
    }
}

pub(super) fn inverse_into(raw: &[u8], stride: usize, out: &mut [u8]) {
    debug_assert_eq!(out.len(), raw.len());
    match stride {
        2 => return interleave::<2, 1>(raw, out),
        3 => return interleave::<3, 16>(raw, out),
        4 => return interleave::<4, 1>(raw, out),
        6 => return interleave::<6, 8>(raw, out),
        8 => return interleave::<8, 1>(raw, out),
        12 => return interleave::<12, 8>(raw, out),
        28 => return interleave::<28, 32>(raw, out),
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
fn pieces_join_to_the_full_transform() {
    let input: Vec<_> = (0..40_000u32)
        .map(|i| (i.wrapping_mul(0x9e37_79b9) >> (i % 23)) as u8)
        .collect();
    let edges = (16_380..16_390).chain([32_767, 32_768, 32_769, input.len()]);
    for stride in 2..=64 {
        for len in (0..300).chain(edges.clone()) {
            let raw = &input[..len];
            let full: Vec<_> = (0..stride)
                .flat_map(|field| raw.iter().skip(field).step_by(stride).copied())
                .collect();
            if len >= stride {
                assert!(forward(raw, stride) == full);
            }
            for size in [13, 16 << 10] {
                let mut joined = vec![0; len];
                for (i, piece) in joined.chunks_mut(size).enumerate() {
                    forward_piece(raw, stride, i * size, piece);
                }
                assert!(
                    joined == full,
                    "{len} bytes, {stride} lanes, pieces of {size}"
                );
            }
        }
    }
}

#[test]
fn repeated_byte_in_eight_lanes_needs_several_samples() {
    let mut seed = 1u64;
    let mut input: Vec<_> = (0..1 << 20)
        .map(|_| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 56) as u8
        })
        .collect();
    assert_eq!(detect(&input), None);
    for i in [1, 3, 5] {
        let pos = (input.len() - 1024) * i / 8;
        for byte in input[pos..pos + 1024].iter_mut().step_by(8) {
            *byte = 0x40;
        }
        assert_eq!(detect(&input), (i == 5).then_some(8));
    }
    let lanes = forward(&input, 8);
    assert_eq!(inverse(&lanes, 8), input);
}

#[test]
fn page_samples_find_groupings_without_a_repeating_byte() -> io::Result<()> {
    let mut seed = 5u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 40) as u32
    };
    // Loud 16-bit sound. High bytes near the middle are more common.
    let audio: Vec<_> = (0..1 << 19)
        .flat_map(|_| [random(), random() % 60 + random() % 60])
        .map(|byte| byte as u8)
        .collect();
    assert_eq!(detect(&audio), None);
    let (stride, share) = compare(&audio, None)?.unwrap();
    assert_eq!(stride, 2);
    assert!(share < 985);
    // The present grouping is only the yardstick, never the answer.
    assert_ne!(compare(&audio, Some(2))?.unwrap().0, 2);

    // Counters and measurements in records of 20 bytes.
    let records: Vec<_> = (0..50_000u32)
        .flat_map(|i| [i, 0x4170_0000 + random() % 90_000, 7, random() % 50, 20])
        .flat_map(u32::to_le_bytes)
        .collect();
    let (stride, share) = compare(&records, None)?.unwrap();
    assert_eq!(stride, 20);
    assert!(share < 900);

    let noise: Vec<_> = (0..1 << 20).map(|_| random() as u8).collect();
    assert_eq!(compare(&noise, None)?, None);
    let text = b"Letters and digits pack best in their own order: 1, 2, 3.\n".repeat(20_000);
    assert_eq!(compare(&text, None)?, None);
    Ok(())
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
fn specialized_lanes_match_the_scalar_layout_with_every_tail() {
    let input: Vec<_> = (0..8192usize).map(|i| (i ^ (i >> 8)) as u8).collect();
    let mut out = vec![0xff; input.len()];
    for stride in [2, 3, 4, 6, 7, 8, 10, 12, 16] {
        for rows in [0, 1, 7, 16, 511] {
            for tail in 0..stride {
                let raw = &input[..rows * stride + tail];
                let expected: Vec<_> = (0..stride)
                    .flat_map(|i| raw.iter().skip(i).step_by(stride).copied())
                    .collect();
                forward_into(raw, stride, &mut out);
                assert_eq!(out, expected);
                assert_eq!(inverse(&out, stride), raw);
            }
        }
    }
}

#[test]
fn interleaved_groups_match_scalar_layout_at_every_tail() {
    for width in [3, 6, 12, 28] {
        for rows in [0, 1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 127] {
            for tail in 0..width {
                let raw: Vec<_> = (0..rows * width + tail)
                    .map(|i| (i * 31 + i / width) as u8)
                    .collect();
                let lanes: Vec<_> = (0..width)
                    .flat_map(|field| raw.iter().skip(field).step_by(width).copied())
                    .collect();
                let mut actual = vec![0xff; raw.len()];
                inverse_into(&lanes, width, &mut actual);
                assert_eq!(actual, raw);
            }
        }
    }
}
