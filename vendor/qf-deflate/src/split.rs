//! Decides where one block ends and the next begins.
use crate::{
    huffman::{Codes, Header},
    symbols::*,
};

/// Input is cut into at most this many parts.
const PARTS: usize = 1000;
/// Bits that a block may lose by an estimate before its size is measured.
const SLACK: i32 = 100;

/// Symbols that stay together, and what was joined with them.
struct Part {
    counts: Counts,
    symbols: usize,
    bytes: usize,
    bits: f32,
    before: usize,
    next: usize,
}

#[derive(Default)]
pub struct Splitter {
    parts: Vec<Part>,
    /// Bits saved by joining a part with the next one, times 16.
    gains: Vec<i32>,
}

type Size = fn(&Counts, &Counts, usize) -> f32;

impl Splitter {
    /// Cut the symbols, at least one, into blocks. At first each part has
    /// `step` symbols. Then the two neighbors that gain most are joined, until
    /// none gains: first by a fast estimate, then by the exact size, which
    /// finds the borders between text and data that was compressed before.
    pub fn split(&mut self, symbols: &[Symbol], step: usize) {
        self.parts.clear();
        for (i, part) in symbols
            .chunks(step.max(symbols.len().div_ceil(PARTS)))
            .enumerate()
        {
            let bytes = part.iter().map(|s| s.bytes()).sum();
            let (before, next) = (i.wrapping_sub(1), i + 1);
            self.parts.push(Part {
                counts: Counts::of(part),
                symbols: part.len(),
                bytes,
                bits: 0.0,
                before,
                next,
            });
        }
        self.join(estimate, -16 * SLACK);
        self.join(measure, 0);
    }

    /// The symbols, bytes and counts of each block.
    pub fn blocks(&self) -> impl Iterator<Item = (usize, usize, &Counts)> {
        let mut i = 0;
        std::iter::from_fn(move || {
            let part = self.parts.get(i)?;
            i = part.next;
            Some((part.symbols, part.bytes, &part.counts))
        })
    }

    fn join(&mut self, size: Size, least: i32) {
        self.gains.clear();
        self.gains.resize(self.parts.len(), i32::MIN);
        let mut i = 0;
        while let Some(part) = self.parts.get_mut(i) {
            part.bits = size(&part.counts, &NOTHING, part.bytes);
            i = part.next;
        }
        i = 0;
        while i < self.parts.len() {
            self.gains[i] = self.gain(i, size);
            i = self.parts[i].next;
        }
        loop {
            let most = self.gains.iter().fold(i32::MIN, |a, &b| a.max(b));
            if most <= least {
                break;
            }
            let i = self.gains.iter().position(|&g| g == most).unwrap();
            let next = self.parts[i].next;
            let (left, right) = self.parts.split_at_mut(next);
            let (part, other) = (&mut left[i], &right[0]);
            for (a, b) in part.counts.0.iter_mut().zip(&other.counts.0) {
                *a += b;
            }
            part.symbols += other.symbols;
            part.bytes += other.bytes;
            part.bits += other.bits - most as f32 / 16.0;
            part.next = other.next;
            let (before, after) = (part.before, part.next);
            if let Some(after) = self.parts.get_mut(after) {
                after.before = i;
            }
            self.gains[next] = i32::MIN;
            self.gains[i] = self.gain(i, size);
            if before < i {
                self.gains[before] = self.gain(before, size);
            }
        }
    }

    fn gain(&self, i: usize, size: Size) -> i32 {
        let a = &self.parts[i];
        let Some(b) = self.parts.get(a.next) else {
            return i32::MIN;
        };
        ((a.bits + b.bits - size(&a.counts, &b.counts, a.bytes + b.bytes)) * 16.0) as i32
    }
}

static NOTHING: Counts = Counts([0; LITERALS + OFFSETS]);

/// Bits of the bytes without compression, with the header of their block.
fn stored(bytes: usize) -> f32 {
    bytes as f32 * 8.0 + 40.0
}

/// Bits of a block with the symbols of both.
fn measure(a: &Counts, b: &Counts, bytes: usize) -> f32 {
    let mut counts = *a;
    for (a, b) in counts.0.iter_mut().zip(&b.0) {
        *a += b;
    }
    counts.0[END] = 1;
    let codes = Codes::new(&counts);
    ((Header::new(&codes).bits + codes.bits(&counts)) as f32).min(stored(bytes))
}

/// About the same from the information of the codes, their extra bits and a
/// guess for the header.
fn estimate(a: &Counts, b: &Counts, bytes: usize) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        #[target_feature(enable = "avx2")]
        fn wide(a: &Counts, b: &Counts, bytes: usize) -> f32 {
            estimate_in(a, b, bytes)
        }
        if is_x86_feature_detected!("avx2") {
            // SAFETY: the processor has AVX2.
            return unsafe { wide(a, b, bytes) };
        }
    }
    estimate_in(a, b, bytes)
}

#[inline(always)]
fn estimate_in(a: &Counts, b: &Counts, bytes: usize) -> f32 {
    let (literals, offsets) = (sums::<0, 36>(a, b), sums::<36, 4>(a, b));
    let information = |s: &Sums| s.total as f32 * log2(s.total.max(1) as f32) - s.weighted;
    let bits = (information(&literals) + information(&offsets)) * 1.012
        + (literals.extra + offsets.extra) as f32
        + 220.0
        + 2.1 * literals.used as f32
        + 6.7 * offsets.used as f32;
    bits.min(stored(bytes))
}

/// The logarithm from the exponent and a polynomial, within 0.001. Unlike the
/// one of the system it is the same on every machine, and so are the blocks.
#[inline(always)]
pub fn log2(x: f32) -> f32 {
    let bits = x.to_bits();
    // From 1 to 2, where the result is exact at both ends.
    let m = f32::from_bits(bits & 0x7f_ffff | 0x3f80_0000);
    let part = (m - 1.0) * (1.0 + (m - 2.0) * (0.159_220_1 * m - 0.582_085_4));
    (bits >> 23) as i32 as f32 - 127.0 + part
}

struct Sums {
    /// The sum of n * log2(n) over the counts n.
    weighted: f32,
    total: u32,
    /// How many counts are not zero.
    used: u32,
    extra: u32,
}

/// Extra bits of each code.
static EXTRA: Counts = {
    let mut extra = [0; LITERALS + OFFSETS];
    let mut i = 0;
    while i < 30 {
        if i < 29 {
            extra[257 + i] = LENGTH_EXTRA[i] as u32;
        }
        extra[LITERALS + i] = OFFSET_EXTRA[i] as u32;
        i += 1;
    }
    Counts(extra)
};

/// Eight sums side by side, so that the compiler can use vectors and every
/// machine adds in the same order.
#[inline(always)]
fn sums<const FIRST: usize, const MANY: usize>(a: &Counts, b: &Counts) -> Sums {
    let (mut weighted, mut total) = ([0f32; 8], [0u32; 8]);
    let (mut used, mut extra) = ([0u32; 8], [0u32; 8]);
    for k in FIRST..FIRST + MANY {
        for j in 0..8 {
            let i = 8 * k + j;
            let n = a.0[i] + b.0[i];
            let x = n.max(1) as i32 as f32;
            weighted[j] += x * log2(x);
            total[j] += n;
            used[j] += u32::from(n != 0);
            extra[j] += n * EXTRA.0[i];
        }
    }
    Sums {
        weighted: weighted.iter().sum(),
        total: total.iter().sum(),
        used: used.iter().sum(),
        extra: extra.iter().sum(),
    }
}

#[test]
fn both_ways_to_estimate_give_the_same_bits() {
    let mut n = 1u32;
    for round in 0..500 {
        let mut next = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // Many zeros, few and very many.
            if n >> 30 == 0 {
                0
            } else {
                (n >> 8) % (1 << (round % 21))
            }
        };
        let a = Counts(std::array::from_fn(|_| next()));
        let b = Counts(std::array::from_fn(|_| next()));
        let (fast, plain) = (
            estimate(&a, &b, usize::MAX),
            estimate_in(&a, &b, usize::MAX),
        );
        assert_eq!(fast.to_bits(), plain.to_bits());
    }
}

#[test]
fn the_logarithm_is_close() {
    for i in 1..100_000 {
        let x = i as f32 * 0.37;
        assert!(
            (log2(x) - x.log2()).abs() < 0.001,
            "{x} {} {}",
            log2(x),
            x.log2()
        );
    }
}
