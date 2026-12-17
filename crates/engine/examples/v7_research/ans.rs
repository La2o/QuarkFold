//! Order-zero byte rANS for bounded v7 lab frames. The outer frame supplies
//! the original length and checksum. All words and states are little-endian.
use anyhow::{Context, Result, ensure};

const MAX_FRAME: usize = 4 << 20;
const BITS: u32 = 12;
const SCALE: u32 = 1 << BITS;
const LOW: u32 = 1 << 16;
const LANES: usize = 4;

fn frequencies(input: &[u8]) -> ([u32; 256], usize) {
    // Break the dependency between increments on runs of equal bytes.
    let mut hist = [[0u32; 256]; LANES];
    let (groups, tail) = input.as_chunks::<LANES>();
    for group in groups {
        for (h, &byte) in hist.iter_mut().zip(group) {
            h[byte as usize] += 1;
        }
    }
    let mut counts = std::array::from_fn(|i| hist.iter().map(|h| h[i]).sum::<u32>());
    for &byte in tail {
        counts[byte as usize] += 1;
    }
    // Allocate rare symbols first. Each gets at least one slot and the
    // largest symbol absorbs the remaining rounding error.
    let mut order = std::array::from_fn::<_, 256, _>(|i| i);
    order.sort_unstable_by_key(|&i| (counts[i], i));
    let mut remaining = input.len() as u64;
    let mut slots = SCALE;
    let mut half_bits = 0;
    for i in order {
        let count = counts[i];
        if count != 0 {
            let share = (count as u64 * slots as u64 + remaining / 2) / remaining;
            counts[i] = (share as u32).max(1);
            slots -= counts[i];
            remaining -= count as u64;

            // Let B = 65536 on a flush, 1 otherwise. For frequency f,
            // q = floor(x / (B*f)) >= 16, so the next state is at least
            // 4096*q >= (x/B) * 65536/(17*f). It is also >= x/B since
            // replacing f by 4096 in q*f + remainder adds at least 16
            // for a nonconstant alphabet. Round down in half-bit units.
            let squared = (1u64 << 32) / (17 * u64::from(counts[i])).pow(2);
            half_bits += count * squared.checked_ilog2().unwrap_or(0);
        }
    }
    debug_assert_eq!(slots, 0);
    (counts, half_bits as usize)
}

#[cfg(test)]
pub(crate) fn encode(input: &[u8]) -> Vec<u8> {
    encode_with_limit(input, usize::MAX).expect("Expected a bounded frame")
}

/// Reject only when the exact payload cannot fit the inclusive budget.
pub(crate) fn encode_with_limit(input: &[u8], limit: usize) -> Option<Vec<u8>> {
    if input.len() > MAX_FRAME {
        return None;
    }
    if input.is_empty() {
        return Some(Vec::new());
    }
    if limit < 2 {
        return None;
    }
    let (freq, half_bits) = frequencies(input);
    let mut symbols = 0;
    let mut header = 0;
    let mut previous = 0;
    for &f in &freq {
        if f != 0 {
            symbols += 1;
            // Each symbol adds its byte and the preceding count. For
            // the first symbol, count the alphabet size instead.
            header += 2 + usize::from(previous >= 128);
            previous = f;
        }
    }
    if symbols == 1 {
        return Some(vec![0, input[0]]);
    }
    // Each lane starts at 2^16 and ends below 2^32. It can therefore
    // absorb less than 16 bits of growth without emitting a 16-bit word.
    // The final states themselves occupy four bytes each.
    let words = (half_bits / 32).saturating_sub(LANES - 1);
    if header + 4 * LANES + 2 * words > limit {
        return None;
    }
    let mut out = Vec::with_capacity(limit.min(input.len() + 560));
    out.push((symbols - 1) as u8);
    // Increasing symbols, unsigned one- or two-byte counts, last count implicit.
    let mut start = [0u32; 256];
    let mut sum = 0;
    for (i, &f) in freq.iter().enumerate() {
        if f == 0 {
            continue;
        }
        out.push(i as u8);
        start[i] = sum;
        sum += f;
        if sum < SCALE {
            if f < 128 {
                out.push(f as u8);
            } else {
                out.extend_from_slice(&[f as u8 | 128, (f >> 7) as u8]);
            }
        }
    }
    debug_assert_eq!(header, out.len());
    let body_limit = limit - 4 * LANES;
    let mut states = [LOW; LANES];
    for (i, &byte) in input.iter().enumerate().rev() {
        let x = &mut states[i % LANES];
        let f = freq[byte as usize];
        // f < 4096. The quotient must fit in 20 bits before shifting.
        if *x >= f << (32 - BITS) {
            if out.len() + 2 > body_limit {
                return None;
            }
            out.extend_from_slice(&(*x as u16).to_be_bytes());
            *x >>= 16;
        }
        *x = ((*x / f) << BITS) + *x % f + start[byte as usize];
    }
    for state in states.iter().rev() {
        out.extend_from_slice(&state.to_be_bytes());
    }
    out[header..].reverse();
    Some(out)
}

fn byte(input: &mut &[u8]) -> Result<u8> {
    let (&b, next) = input.split_first().context("Short rANS header")?;
    *input = next;
    Ok(b)
}

// One 16 KiB table. Each slot holds an 8-bit symbol, a 12-bit frequency
// and a 12-bit index within this symbol's interval.
fn table(input: &mut &[u8], symbols: usize) -> Result<[u32; SCALE as usize]> {
    let mut slots = [0; SCALE as usize];
    let mut start = 0;
    let mut previous = None;
    for i in 0..symbols {
        let symbol = byte(input)?;
        ensure!(previous.is_none_or(|p| p < symbol), "Invalid rANS alphabet");
        previous = Some(symbol);
        let f = if i + 1 == symbols {
            SCALE - start
        } else {
            let lo = byte(input)? as u32;
            let f = if lo >= 128 {
                let hi = byte(input)? as u32;
                ensure!(hi > 0, "Nonminimal rANS count");
                (hi << 7) | (lo & 127)
            } else {
                lo
            };
            ensure!(f > 0 && start + f < SCALE, "Invalid rANS count");
            f
        };
        for j in 0..f {
            slots[(start + j) as usize] = ((symbol as u32) << 24) | (f << BITS) | j;
        }
        start += f;
    }
    Ok(slots)
}

#[inline(always)]
fn step(state: &mut u32, slots: &[u32; SCALE as usize]) -> u8 {
    let entry = slots[(*state % SCALE) as usize];
    let freq = (entry >> BITS) % SCALE;
    *state = (*state >> BITS) * freq + (entry % SCALE);
    (entry >> 24) as u8
}

pub(crate) fn decode(mut input: &[u8], size: usize) -> Result<Vec<u8>> {
    ensure!(size <= MAX_FRAME, "Oversized rANS frame");
    if size == 0 {
        ensure!(input.is_empty(), "Unexpected empty-frame payload");
        return Ok(Vec::new());
    }
    let symbols = byte(&mut input)? as usize + 1;
    ensure!(symbols <= size, "Too many rANS symbols");
    if symbols == 1 {
        let value = byte(&mut input)?;
        ensure!(input.is_empty(), "Trailing rANS run data");
        return Ok(vec![value; size]);
    }
    let slots = table(&mut input, symbols)?;
    let mut states = [0u32; LANES];
    for x in &mut states {
        let (word, rest) = input
            .split_first_chunk::<4>()
            .context("Short rANS states")?;
        *x = u32::from_le_bytes(*word);
        ensure!(*x >= LOW, "Invalid rANS state");
        input = rest;
    }
    let (words, odd) = input.as_chunks::<2>();
    ensure!(
        odd.is_empty() && words.len() <= size,
        "Invalid rANS payload length"
    );
    let mut output = vec![0; size];
    let mut pos = 0;
    let mut done = 0;
    for group in output.as_chunks_mut::<LANES>().0 {
        let Some(next) = words[pos..].first_chunk::<LANES>() else {
            break;
        };
        // Each lane can consume at most one word. Peek unconditionally
        // in the checked window, advancing only when a refill was needed.
        for (dst, state) in group.iter_mut().zip(&mut states) {
            *dst = step(state, &slots);
        }
        let mut used = 0;
        for state in &mut states {
            let word = u16::from_le_bytes(next[used]) as u32;
            let refill = *state < LOW;
            *state = if refill {
                (*state << 16) | word
            } else {
                *state
            };
            used += usize::from(refill);
        }
        pos += used;
        done += LANES;
    }
    // No padding allowed. Finish short groups with individual checks.
    for (i, dst) in output[done..].iter_mut().enumerate() {
        let state = &mut states[i % LANES];
        *dst = step(state, &slots);
        if *state < LOW {
            let word = words.get(pos).context("Short rANS payload")?;
            *state = (*state << 16) | u16::from_le_bytes(*word) as u32;
            pos += 1;
        }
    }
    ensure!(
        pos == words.len() && states == [LOW; LANES],
        "Invalid rANS termination"
    );
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_limits(raw: &[u8]) {
        let full = encode(raw);
        let size = full.len();
        for limit in [0, 1, 2, size / 2, size.saturating_sub(1), size, size + 1] {
            let expected = (size <= limit).then_some(full.as_slice());
            assert_eq!(encode_with_limit(raw, limit).as_deref(), expected);
        }
    }

    #[test]
    fn bounded_encoder_keeps_exact_fits() {
        check_limits(&[]);
        check_limits(&[19; 513]);
        let mut seed = 0x7665_7279u32;
        for size in [2, 3, 4, 5, 31, 64, 129, 257, 4095, 8193] {
            for alphabet in [2, 3, 16, 31, 32, 33, 255, 256] {
                let mut raw: Vec<u8> = (0..size)
                    .map(|_| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        ((seed >> 16) % alphabet) as u8
                    })
                    .collect();
                check_limits(&raw);
                raw.sort_unstable();
                check_limits(&raw);
                raw[..size - 1].fill(0);
                check_limits(&raw);
            }
        }
        assert!(encode_with_limit(&vec![0; MAX_FRAME + 1], usize::MAX).is_none());
    }

    #[test]
    fn round_trip() -> Result<()> {
        let mut seed = 37u32;
        for n in [0, 1, 2, 3, 4, 5, 15, 16, 17, 255, 256, 1023, 65539] {
            for alphabet in [1, 2, 11, 128, 255, 256] {
                let data: Vec<u8> = (0..n)
                    .map(|_| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        ((seed >> 16) % alphabet) as u8
                    })
                    .collect();
                assert_eq!(decode(&encode(&data), n)?, data);
            }
        }
        let mut skew = vec![0; MAX_FRAME];
        for (i, b) in skew[..256].iter_mut().enumerate() {
            *b = i as u8;
        }
        assert_eq!(decode(&encode(&skew), skew.len())?, skew);
        Ok(())
    }

    #[test]
    fn known_two_symbol_stream() -> Result<()> {
        // Two equal probabilities map the initial states into slots 0 and 2048.
        let bytes = [
            1, 0, 128, 16, 1, // alphabet
            0, 0, 2, 0, 0, 8, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, // four states
        ];
        assert_eq!(decode(&bytes, 2)?, [0, 1]);
        assert_eq!(encode(&[0, 1]), bytes);
        Ok(())
    }

    #[test]
    fn reject_bad_model_or_state() {
        let raw: Vec<u8> = (0..300).map(|i| (i % 5) as u8).collect();
        let mut encoded = encode(&raw);
        for cut in 0..encoded.len() {
            assert!(decode(&encoded[..cut], raw.len()).is_err());
        }
        encoded.extend([0, 0]);
        assert!(decode(&encoded, raw.len()).is_err());
        for data in [
            &[1u8, 3, 0, 5][..],
            &[1, 3, 1, 3],
            &[1, 1, 128, 32, 2],
            &[1, 3, 129, 0, 4],
            &[0, 1, 2],
        ] {
            assert!(decode(data, 12).is_err());
        }
        assert!(decode(&[0, 1], MAX_FRAME + 1).is_err());
        assert!(decode(&[0, 1], 0).is_err());
        let mut zero_states = vec![1, 0, 1, 1];
        zero_states.extend([0; 16]);
        assert!(decode(&zero_states, 2).is_err());
    }
}
