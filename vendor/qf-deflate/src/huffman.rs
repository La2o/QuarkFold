//! Prefix codes: their lengths, their code words and the description of both
//! codes in the header of a block.
use crate::symbols::*;

/// Lengths of the best prefix code for these counts, at most `limit` bits.
/// Symbols that do not occur get no code, but at least two are described.
pub fn lengths(counts: &[u32], limit: usize, lengths: &mut [u8]) {
    lengths.fill(0);
    // Count and symbol in one number. Counts are below 2^23.
    let mut leaves = [0u32; LITERALS];
    let mut n = 0;
    for (i, &count) in counts.iter().enumerate() {
        if count > 0 {
            leaves[n] = count << 9 | i as u32;
            n += 1;
        }
    }
    if n < 2 {
        // The reader in Windows Explorer silently leaves out a file if a block
        // describes no distance code. Two codes of one bit are always valid.
        let used = if n == 1 { leaves[0] as usize & 511 } else { 0 };
        lengths[used] = 1;
        lengths[usize::from(used == 0)] = 1;
        return;
    }
    leaves[..n].sort_unstable();

    // Join the two lightest nodes until one is left. Joined nodes come out in
    // order of weight, so the lightest is at the front of one of two queues.
    let mut weight = [0u32; LITERALS];
    let mut parent = [0u16; 2 * LITERALS];
    let (mut leaf, mut joined) = (0, 0);
    for new in 0..n - 1 {
        let mut sum = 0;
        for _ in 0..2 {
            let node = if joined == new || leaf < n && leaves[leaf] >> 9 <= weight[joined] {
                sum += leaves[leaf] >> 9;
                leaf += 1;
                leaf - 1
            } else {
                sum += weight[joined];
                joined += 1;
                n + joined - 1
            };
            parent[node] = (n + new) as u16;
        }
        weight[new] = sum;
    }
    // Parents have higher numbers than their children.
    let mut depth = [0u8; 2 * LITERALS];
    let mut of_length = [0u32; 65];
    for node in (0..2 * n - 2).rev() {
        depth[node] = (depth[parent[node] as usize] + 1).min(64);
        if node < n {
            of_length[(depth[node] as usize).min(limit)] += 1;
        }
    }
    // Codes cut to the limit take too much of the code space. Give some back:
    // one code becomes a bit longer and shares its place with a cut one.
    let mut space: u64 = (1..=limit)
        .map(|l| (of_length[l] as u64) << (limit - l))
        .sum();
    while space > 1 << limit {
        let short = (1..limit).rev().find(|&l| of_length[l] > 0).unwrap();
        of_length[short] -= 1;
        of_length[short + 1] += 2;
        of_length[limit] -= 1;
        space -= 1;
    }
    let mut next = 0;
    for length in (1..=limit).rev() {
        for _ in 0..of_length[length] {
            lengths[leaves[next] as usize & 511] = length as u8;
            next += 1;
        }
    }
}

/// The code words for these lengths, with their first bit lowest.
pub fn words(lengths: &[u8], words: &mut [u16]) {
    let mut of_length = [0u32; 16];
    for &l in lengths {
        of_length[l as usize] += 1;
    }
    of_length[0] = 0;
    let mut next = [0u32; 16];
    for l in 1..16 {
        next[l] = (next[l - 1] + of_length[l - 1]) << 1;
    }
    for (word, &l) in words.iter_mut().zip(lengths) {
        *word = if l == 0 {
            0
        } else {
            (next[l as usize] as u16).reverse_bits() >> (16 - l)
        };
        next[l as usize] += 1;
    }
}

/// The two codes of a block.
#[derive(Clone)]
pub struct Codes {
    pub literals: [u8; LITERALS],
    pub offsets: [u8; OFFSETS],
}

impl Codes {
    /// The best codes for counts that include the end of the block.
    pub fn new(counts: &Counts) -> Self {
        let mut codes = Self {
            literals: [0; LITERALS],
            offsets: [0; OFFSETS],
        };
        lengths(counts.literals(), 15, &mut codes.literals);
        lengths(counts.offsets(), 15, &mut codes.offsets[..30]);
        codes
    }

    /// The codes of a block without a description.
    pub fn fixed() -> Self {
        let mut literals = [8; LITERALS];
        literals[144..256].fill(9);
        literals[256..280].fill(7);
        Self {
            literals,
            offsets: [5; OFFSETS],
        }
    }

    /// Bits of all symbols with these counts.
    pub fn bits(&self, counts: &Counts) -> u64 {
        let codes = self.literals.iter().chain(&self.offsets);
        let bits: u64 = counts
            .0
            .iter()
            .zip(codes)
            .map(|(&n, &l)| n as u64 * l as u64)
            .sum();
        bits + counts.extra_bits()
    }
}

/// The description of both codes: their lengths with repeats.
pub struct Header {
    /// The symbol in the low five bits, the number of repeats above.
    items: [u16; LITERALS + OFFSETS],
    count: usize,
    lengths: [u8; 19],
    literals: usize,
    offsets: usize,
    stored: usize,
    /// Size in bits with the three bits of the block type.
    pub bits: u64,
}

/// Extra bits of the symbols 16, 17 and 18.
const REPEAT_BITS: [u8; 3] = [2, 3, 7];

impl Header {
    pub fn new(codes: &Codes) -> Self {
        let used = |lengths: &[u8], least: usize| {
            lengths
                .iter()
                .rposition(|&l| l > 0)
                .map_or(least, |i| least.max(i + 1))
        };
        let literals = used(&codes.literals, 257);
        let offsets = used(&codes.offsets, 1);
        let mut all = [0u8; LITERALS + OFFSETS];
        all[..literals].copy_from_slice(&codes.literals[..literals]);
        all[literals..literals + offsets].copy_from_slice(&codes.offsets[..offsets]);
        let mut header = Self {
            items: [0; LITERALS + OFFSETS],
            count: 0,
            lengths: [0; 19],
            literals,
            offsets,
            stored: 0,
            bits: u64::MAX,
        };
        // Repeats are worth it only if their own code is short enough. The
        // second round knows how long the codes are.
        let mut cost = [4u8; 19];
        for _ in 0..2 {
            let next = header.with_costs(&all[..literals + offsets], &cost);
            cost = next.lengths.map(|l| if l == 0 { 7 } else { l });
            if next.bits < header.bits {
                header = next;
            }
        }
        header
    }

    fn with_costs(&self, all: &[u8], cost: &[u8; 19]) -> Self {
        let mut header = Self { count: 0, ..*self };
        let mut counts = [0u32; 19];
        let mut push = |symbol: u8, repeats: usize| {
            header.items[header.count] = symbol as u16 | (repeats as u16) << 5;
            header.count += 1;
            counts[symbol as usize] += 1;
        };
        let worth = |length: u8, n: usize, symbol: usize| {
            n * cost[length as usize] as usize >= (cost[symbol] + REPEAT_BITS[symbol - 16]) as usize
        };
        for run in all.chunk_by(|a, b| a == b) {
            let (length, mut n) = (run[0], run.len());
            if length == 0 {
                while n >= 11 {
                    let k = n.min(138);
                    push(18, k - 11);
                    n -= k;
                }
                if n >= 3 && worth(0, n, 17) {
                    push(17, n - 3);
                    n = 0;
                }
            } else {
                push(length, 0);
                n -= 1;
                while n >= 3 && worth(length, n.min(6), 16) {
                    // Three are left for another repeat instead of one or two.
                    let k = if n == 7 || n == 8 { n - 3 } else { n.min(6) };
                    push(16, k - 3);
                    n -= k;
                }
            }
            for _ in 0..n {
                push(length, 0);
            }
        }
        lengths(&counts, 7, &mut header.lengths);
        header.stored = 1 + HEADER_ORDER
            .iter()
            .rposition(|&i| header.lengths[i] > 0)
            .unwrap()
            .max(3);
        let bits = |i: usize| header.lengths[i] + if i < 16 { 0 } else { REPEAT_BITS[i - 16] };
        header.bits = 17
            + 3 * header.stored as u64
            + (0..19)
                .map(|i| counts[i] as u64 * bits(i) as u64)
                .sum::<u64>();
        header
    }

    /// Give every field after the block type to `put` as value and bit count.
    pub fn write(&self, mut put: impl FnMut(u64, u32)) {
        put((self.literals - 257) as u64, 5);
        put((self.offsets - 1) as u64, 5);
        put((self.stored - 4) as u64, 4);
        for &i in &HEADER_ORDER[..self.stored] {
            put(self.lengths[i] as u64, 3);
        }
        let mut code = [0; 19];
        words(&self.lengths, &mut code);
        for &item in &self.items[..self.count] {
            let symbol = item as usize & 31;
            put(code[symbol] as u64, self.lengths[symbol] as u32);
            if symbol >= 16 {
                put(item as u64 >> 5, REPEAT_BITS[symbol - 16] as u32);
            }
        }
    }
}

/// Counts changed a little so that neighbors get equal lengths, which repeats
/// describe in fewer bits. Zopfli has the idea. Its rules differ.
pub fn smooth(counts: &Counts, tolerance: u32) -> Counts {
    let mut smooth = *counts;
    let (literals, offsets) = smooth.0.split_at_mut(LITERALS);
    for part in [literals, offsets] {
        let mut start = 0;
        while start < part.len() {
            let (mut low, mut high, mut sum) = (part[start], part[start], 0u64);
            let mut end = start;
            while end < part.len() {
                let (l, h) = (low.min(part[end]), high.max(part[end]));
                if (l == 0) != (h == 0) || h - l > 1 + l / 16 * tolerance {
                    break;
                }
                (low, high) = (l, h);
                sum += part[end] as u64;
                end += 1;
            }
            let n = end - start;
            if n >= 4 && low > 0 {
                part[start..end].fill((sum as usize).div_ceil(n) as u32);
            }
            start = end;
        }
    }
    smooth.0[END] = counts.0[END];
    smooth
}
