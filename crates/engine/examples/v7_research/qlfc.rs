//! Bounded Rust decoder for one independent libbsc fast QLFC block.
//! Adapted from libbsc 3.4.1 qlfc.cpp, qlfc_model.cpp, predictor.h and
//! rangecoder.h, Copyright (c) 2009-2026 Ilya Grebnov <ilya.grebnov@gmail.com>.
//! SPDX-License-Identifier: Apache-2.0
//! Licensed under the Apache License, Version 2.0 (https://www.apache.org/licenses/LICENSE-2.0).
//! See benchmarks/v7-bsc/BUILD.md for the pinned revision and notices.
//! QuarkFold changes include checked input, compact tables, explicit
//! output limits, and validation of the encoder's final range state.

const MAX: usize = 4 << 20;

struct Range<'a> {
    words: &'a [[u8; 2]],
    code: u32,
    span: u32,
}

impl Range<'_> {
    #[inline(always)]
    fn normalize(&mut self) -> Option<()> {
        if self.span < 65536 {
            let (head, tail) = self.words.split_first()?;
            self.words = tail;
            self.span <<= 16;
            self.code = (self.code << 16) | u32::from(u16::from_le_bytes(*head));
        }
        Some(())
    }

    #[inline(always)]
    fn bit<const PREC: u32>(&mut self, p: i16) -> Option<usize> {
        self.normalize()?;
        let split = (self.span >> PREC) * (p as u32);
        let one = self.code >= split;
        self.code = if one { self.code - split } else { self.code };
        self.span = if one { self.span - split } else { split };
        Some(one as usize)
    }

    #[inline(always)]
    fn next<const PREC: u32, const RATE: u32>(
        &mut self,
        p: &mut i16,
        zero: i16,
        one: i16,
    ) -> Option<usize> {
        let old = *p;
        let b = self.bit::<PREC>(old)?;
        let goal = if b != 0 { one } else { zero };
        *p = old - ((old - goal) >> RATE);
        Some(b)
    }

    // The exponent is unary, capped at seven. Each mantissa tree lives
    // at offset 2^k with its root at index 1, so the trees are disjoint.
    #[inline(always)]
    fn rank(&mut self, row: &mut [i16; 264]) -> Option<usize> {
        if self.next::<13, 4>(&mut row[0], 8016, 83)? == 0 {
            return Some(1);
        }
        let mut k = 1;
        while k < 7 && self.next::<13, 4>(&mut row[k], 8114, 122)? != 0 {
            k += 1;
        }
        let base = 8 + (1 << k);
        let mut r = 1;
        for _ in 0..k {
            let bit = self.next::<13, 7>(&mut row[base + r], 7999, 235)?;
            r = r * 2 + bit;
        }
        Some(r)
    }

    #[inline(always)]
    fn run(&mut self, row: &mut [i16; 32 + 64 + 17 * 24]) -> Option<usize> {
        if self.next::<11, 5>(&mut row[0], 2025, 42)? == 0 {
            return Some(1);
        }
        let mut k = 1;
        while self.next::<11, 4>(&mut row[k], 1962, 142)? != 0 {
            k += 1;
            if k > 22 {
                return None;
            }
        }
        let mut n = 1;
        // Long runs use one predictor per bit position rather than a
        // binary tree. Up to 22 bits suffice for the 4 MiB frame limit.
        if k <= 5 {
            let base = 32 + (1 << k);
            for _ in 0..k {
                let bit = self.next::<11, 6>(&mut row[base + n], 1951, 147)?;
                n = n * 2 + bit;
            }
        } else {
            let base = 96 + (k - 6) * 24;
            for p in &mut row[base..base + k] {
                n = n * 2 + self.next::<11, 5>(p, 1987, 46)?;
            }
        }
        Some(n)
    }

    // The alphabet is sent without replacement. Repeating the previous
    // symbol terminates it, so that one candidate stays available.
    fn alphabet(&mut self, table: &mut [u8; 256]) -> Option<usize> {
        let mut free = [true; 256];
        let mut prev = None;
        for (rank, slot) in table.iter_mut().enumerate() {
            let mut c = 0;
            for bit in (0..8).rev() {
                let mid = c + (1 << bit);
                let end = mid + (1 << bit);
                let low = free[c..mid].contains(&true);
                let high = free[mid..end].contains(&true);
                if !low || (high && self.bit::<1>(1)? != 0) {
                    c = mid;
                }
            }
            if prev == Some(c) {
                return Some(rank);
            }
            if let Some(i) = prev {
                free[i] = false;
            }
            *slot = c as u8;
            prev = Some(c);
        }
        Some(256)
    }
}

/// Decode a single compressed block into the provided capacity. The size
/// comes from the range stream and may be smaller when LZP follows.
pub(super) fn decode(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    let (all, odd) = src.as_chunks::<2>();
    let [zero, hi, lo, words @ ..] = all else {
        return None;
    };
    if !odd.is_empty() || *zero != [0; 2] || src.len() > MAX {
        return None;
    }
    let mut coder = Range {
        words,
        code: (u32::from(u16::from_le_bytes(*hi)) << 16) | u32::from(u16::from_le_bytes(*lo)),
        span: u32::MAX,
    };
    if coder.code == u32::MAX {
        return None;
    }
    let mut size = 0;
    for _ in 0..32 {
        size = size * 2 + coder.bit::<12>(2048)?;
    }
    if size == 0 || size > MAX {
        return None;
    }
    let mut out = dst.get_mut(..size)?;
    let mut table = [0u8; 256];
    let alphabet = coder.alphabet(&mut table)?;
    let mut rank_model = vec![[4096i16; 264]; 256];
    let mut run_model = vec![[1024i16; 32 + 64 + 17 * 24]; 256];
    // Cache ranks 0..7 in one word, with the next symbol in the low
    // byte. Each run removes the first symbol and reinserts it at rank.
    let mut front = u64::from_le_bytes(table[..8].try_into().ok()?);
    while !out.is_empty() {
        let c = front as u8;
        let rank = coder.rank(&mut rank_model[c as usize])?;
        if rank >= alphabet && rank != 1 {
            return None;
        }
        if rank == 1 {
            front = (front & !0xffff) | u64::from((front as u16).swap_bytes());
        } else if rank < 8 {
            // Shift only the prefix and preserve bytes above the new rank.
            let shift = rank * 8;
            let mask = 1u64 << shift;
            front = (front >> 8) & (mask - 1)
                | (u64::from(c) << shift)
                | (front & (mask.wrapping_neg() << 8));
        } else {
            front = (front >> 8) | (u64::from(table[8]) << 56);
            table.copy_within(9..rank + 1, 8);
            table[rank] = c;
        }
        let n = coder.run(&mut run_model[c as usize])?;
        if n == 1 {
            out[0] = c;
            out = &mut out[1..];
        } else if n <= 16 && out.len() >= 16 {
            out[..16].fill(c);
            out = &mut out[n..];
        } else {
            let (fill, rest) = out.split_at_mut_checked(n)?;
            fill.fill(c);
            out = rest;
        }
        // The encoder always closes with rank one, even when there
        // is only one symbol. No second run is possible in that case.
        if out.is_empty() {
            if rank != 1 {
                return None;
            }
        } else if alphabet == 1 {
            return None;
        }
    }
    // FinishEncoder emits one extra word for a narrow last interval.
    coder.normalize()?;
    (coder.code == 0 && coder.words.is_empty()).then_some(size)
}
