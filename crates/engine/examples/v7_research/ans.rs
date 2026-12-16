//! Order-zero byte rANS for bounded v7 lab frames. The outer frame supplies
//! the original length and checksum. All words and states are little-endian.
use anyhow::{Context, Result, ensure};

const MAX_FRAME: usize = 4 << 20;
const BITS: u32 = 12;
const SCALE: u32 = 1 << BITS;
const LOW: u32 = 1 << 16;
const LANES: usize = 4;

fn frequencies(input: &[u8]) -> [u32; 256] {
    let mut counts = [0u32; 256];
    for &byte in input {
        counts[byte as usize] += 1;
    }
    // Allocate rare symbols first. Each gets at least one slot and the
    // largest symbol absorbs the remaining rounding error.
    let mut order = std::array::from_fn::<_, 256, _>(|i| i);
    order.sort_unstable_by_key(|&i| (counts[i], i));
    let mut remaining = input.len() as u64;
    let mut slots = SCALE;
    for i in order {
        let count = counts[i] as u64;
        if count != 0 {
            let share = (count * slots as u64 + remaining / 2) / remaining;
            counts[i] = (share as u32).max(1);
            slots -= counts[i];
            remaining -= count;
        }
    }
    debug_assert_eq!(slots, 0);
    counts
}

/// Input comes from the bounded frame writer.
pub(crate) fn encode(input: &[u8]) -> Vec<u8> {
    assert!(input.len() <= MAX_FRAME);
    if input.is_empty() {
        return Vec::new();
    }
    let freq = frequencies(input);
    let symbols = freq.iter().filter(|&&f| f != 0).count();
    // Avoid growing to two frames when a nearly uniform source expands
    // by the model header. Constant runs only need a two-byte payload.
    let mut out = Vec::with_capacity(if symbols == 1 { 2 } else { input.len() + 560 });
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
    if symbols == 1 {
        return out;
    }
    let header = out.len();
    let mut states = [LOW; LANES];
    for (i, &byte) in input.iter().enumerate().rev() {
        let x = &mut states[i % LANES];
        let f = freq[byte as usize];
        // f < 4096. The quotient must fit in 20 bits before shifting.
        if *x >= f << (32 - BITS) {
            out.extend_from_slice(&(*x as u16).to_be_bytes());
            *x >>= 16;
        }
        *x = ((*x / f) << BITS) + *x % f + start[byte as usize];
    }
    for state in states.iter().rev() {
        out.extend_from_slice(&state.to_be_bytes());
    }
    out[header..].reverse();
    out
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
