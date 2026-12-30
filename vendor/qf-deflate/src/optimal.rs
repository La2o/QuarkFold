//! Chooses the symbols with the fewest bits: the cheapest path from the first
//! byte to the last one, when each symbol costs what the codes will take.
use crate::{
    huffman::Codes,
    matches::*,
    split::{Splitter, log2},
    symbols::*,
};

/// Costs are in 1/16 bit.
const BIT: u32 = 16;
/// The cost of a code that did not occur.
const UNKNOWN: u32 = 13 * BIT;
/// Input that is cut into blocks in one go.
const REGION: usize = 300_000;
/// Matches that are kept at once. Data with very many ends its region early.
const FULL: usize = 4 << 20;

#[derive(Clone, Copy)]
pub struct Params {
    /// Nodes of a tree to visit for each position.
    pub depth: usize,
    /// After a match of this length the search goes on behind it.
    pub nice: usize,
    /// Symbols that are not divided when blocks are cut.
    pub step: usize,
    /// How often the symbols of a block are chosen again with the costs of the
    /// choice before. Without, only the first choice is made.
    pub passes: usize,
    /// Every choice looks at the shorter forms of each match, not only the last.
    pub thorough: bool,
}

/// What each symbol costs.
struct Costs {
    literal: [u32; 256],
    length: [u32; LONGEST + 1],
    offset: [u32; OFFSETS],
}

impl Default for Costs {
    fn default() -> Self {
        Self {
            literal: [0; 256],
            length: [0; LONGEST + 1],
            offset: [0; OFFSETS],
        }
    }
}

/// log2(total / n) in 1/16 bit.
fn information(total: u32, n: u32) -> u32 {
    (log2(total as f32 / n as f32) * BIT as f32).max(0.0) as u32
}

impl Costs {
    /// A first guess: bytes by how often they occur, matches from experience.
    fn guess(&mut self, data: &[u8]) {
        let mut counts = [0u32; 256];
        for &b in data {
            counts[b as usize] += 1;
        }
        for (cost, &n) in self.literal.iter_mut().zip(&counts) {
            *cost = if n == 0 {
                UNKNOWN
            } else {
                information(data.len() as u32, n) + 14
            };
        }
        for length in 3..=LONGEST {
            let s = LENGTH_SLOT[length] as usize;
            self.length[length] = 5 * BIT + 3 * s as u32 + LENGTH_EXTRA[s] as u32 * BIT;
        }
        for (cost, &extra) in self.offset.iter_mut().zip(&OFFSET_EXTRA) {
            *cost = 4 * BIT + 8 + extra as u32 * BIT;
        }
    }

    /// Between the length of a code and its information, which is closer to
    /// what the next choice of symbols will need.
    fn learn(&mut self, counts: &Counts) {
        let codes = Codes::new(counts);
        let cost = |n: u32, total: u32, length: u8| {
            if n == 0 {
                UNKNOWN
            } else {
                ((information(total, n) + length as u32 * BIT) / 2).max(BIT / 2)
            }
        };
        let literals = counts.literals();
        let total = literals.iter().sum();
        for (b, slot) in self.literal.iter_mut().enumerate() {
            *slot = cost(literals[b], total, codes.literals[b]);
        }
        for length in 3..=LONGEST {
            let s = LENGTH_SLOT[length] as usize;
            let code = cost(literals[257 + s], total, codes.literals[257 + s]);
            self.length[length] = code + LENGTH_EXTRA[s] as u32 * BIT;
        }
        let offsets = counts.offsets();
        let total = offsets.iter().sum();
        for (s, &n) in offsets.iter().enumerate() {
            self.offset[s] = cost(n, total, codes.offsets[s]) + OFFSET_EXTRA[s] as u32 * BIT;
        }
    }
}

#[derive(Default)]
pub struct Optimal {
    tree: Tree,
    /// The byte of each position and then its matches, one position after
    /// another, and how many symbols each has.
    found: Vec<Symbol>,
    many: Vec<u8>,
    /// Entries of `found` that are in use.
    count: usize,
    skip: Skip,
    costs: Costs,
    /// The first symbol of the best way from each position to the end.
    ways: Vec<Symbol>,
    splitter: Splitter,
}

/// A piece of the input and its part of `found`.
#[derive(Clone, Copy)]
struct Part<'a> {
    data: &'a [u8],
    found: &'a [Symbol],
}

/// Where a long match makes a search needless.
#[derive(Clone, Copy, Default)]
struct Skip {
    /// No search before this position.
    until: usize,
    /// Positions of this chunk that long matches cover.
    covered: usize,
    /// Whether they covered most of the chunk before. In such data, like
    /// pictures with few colors, the best place to start the next match is
    /// often inside a long one.
    dense: bool,
}

/// Positions after which `Skip::dense` is decided anew.
const CHUNK: usize = 1024;
/// A long match, for this decision.
const LONG: usize = 32;

/// Whether a match is so long that another longest one can follow it.
fn goes_on(data: &[u8], at: usize, offset: usize) -> bool {
    let next = data.get(at..at + 2 * LONGEST);
    next.is_some_and(|next| *next == data[at - offset..][..2 * LONGEST])
}

impl Optimal {
    /// List the matches from `at` to `stop` after those of data[from..at].
    /// Ends early if there are too many. Returns the end.
    // Runs faster as a function of its own, with few values at hand.
    #[inline(never)]
    fn search(&mut self, data: &[u8], from: usize, mut at: usize, stop: usize, p: Params) -> usize {
        let (tree, found) = (&mut self.tree, &mut self.found);
        let (mut count, mut skip) = (self.count, self.skip);
        if self.many.len() < stop - from {
            self.many.resize(stop - from, 0);
        }
        let many = &mut self.many[..stop - from];
        while at < stop && count < FULL {
            if found.len() < count + MOST + 1 {
                found.resize(count + count / 2 + REGION, Symbol::default());
            }
            let room: &mut [_; MOST + 1] = found[count..].first_chunk_mut().unwrap();
            room[0] = Symbol::literal(data[at]);
            let room = room.last_chunk_mut().unwrap();
            let mut n = 0;
            if at < skip.until {
                tree.add::<false>(data, at, p.nice, p.depth, room);
            } else {
                let longest;
                (n, longest) = tree.add::<true>(data, at, p.nice, p.depth, room);
                skip.covered += usize::from(longest >= LONG);
                if longest >= p.nice
                    && (!skip.dense || goes_on(data, at, found[count + n].offset() as usize))
                {
                    skip.until = at + longest;
                    skip.covered += longest - 1;
                }
            }
            count += n + 1;
            many[at - from] = n as u8 + 1;
            at += 1;
            if at.is_multiple_of(CHUNK) {
                skip.dense = skip.covered > CHUNK / 4 * 3;
                skip.covered = 0;
            }
        }
        (self.count, self.skip) = (count, skip);
        at
    }

    /// Give the symbols of data[start..] to `block`, one block after another
    /// with their counts, its bytes and whether it is the last. Ends with false
    /// as soon as `go_on` says so.
    pub fn run(
        &mut self,
        data: &[u8],
        start: usize,
        p: Params,
        go_on: &mut dyn FnMut() -> bool,
        mut block: impl FnMut(&[Symbol], &Counts, &[u8], bool),
    ) -> bool {
        self.tree.clear();
        for at in 0..start {
            self.tree
                .add::<false>(data, at, p.nice, p.depth, &mut [Symbol::default(); MOST]);
        }
        self.costs
            .guess(&data[start..data.len().min(start + REGION)]);
        let (mut whole, mut better, mut spare) = (Vec::new(), Vec::new(), Vec::new());
        // Matches of data[from..at] are known.
        let (mut from, mut at) = (start, start);
        (self.count, self.skip) = (0, Skip::default());
        while from < data.len() {
            if !go_on() {
                return false;
            }
            let rest = data.len() - from;
            let stop = if rest < REGION + REGION / 4 {
                data.len()
            } else {
                from + REGION
            };
            at = self.search(data, from, at, stop, p);
            let all = Part {
                data: &data[from..at],
                found: &self.found[..self.count],
            };
            path(p.thorough, &self.costs, all, &mut self.ways, &mut whole);
            self.splitter.split(&whole, p.step);
            let blocks = self.splitter.blocks().count();
            // The last block may go on in the next region.
            let last = at == data.len();
            let ready = if last { blocks } else { (blocks - 1).max(1) };
            let (mut symbols, mut bytes, mut matches) = (0, 0, 0);
            for (i, (s, b, counts)) in self.splitter.blocks().take(ready).enumerate() {
                if !go_on() {
                    return false;
                }
                let m: usize = self.many[bytes..bytes + b]
                    .iter()
                    .map(|&n| n as usize)
                    .sum();
                let part = Part {
                    data: &all.data[bytes..bytes + b],
                    found: &all.found[matches..matches + m],
                };
                better.clear();
                better.extend_from_slice(&whole[symbols..symbols + s]);
                let counts = refine(
                    &mut self.costs,
                    part,
                    &mut self.ways,
                    &mut better,
                    &mut spare,
                    p,
                    *counts,
                );
                block(&better, &counts, part.data, last && i + 1 == ready);
                symbols += s;
                bytes += b;
                matches += m;
            }
            from += bytes;
            self.many.copy_within(bytes..bytes + at - from, 0);
            self.found.copy_within(matches..self.count, 0);
            self.count -= matches;
        }
        true
    }
}

/// Learn the costs from the symbols and choose again, until that gains little.
/// Takes and returns how often each code occurs.
fn refine(
    costs: &mut Costs,
    part: Part,
    ways: &mut Vec<Symbol>,
    symbols: &mut Vec<Symbol>,
    spare: &mut Vec<Symbol>,
    p: Params,
    mut counts: Counts,
) -> Counts {
    counts.0[END] = 1;
    let mut size = Codes::new(&counts).bits(&counts);
    costs.learn(&counts);
    let mut pass = 0;
    while pass < p.passes {
        pass += 1;
        let last = pass == p.passes;
        path(p.thorough || last, costs, part, ways, spare);
        let new_counts = Counts::of_block(spare);
        let new = Codes::new(&new_counts).bits(&new_counts);
        let gain = size.saturating_sub(new);
        if gain > 0 {
            std::mem::swap(symbols, spare);
            (counts, size) = (new_counts, new);
        }
        costs.learn(&counts);
        if gain < 48 && !last {
            pass = p.passes - 1;
        }
    }
    counts
}

/// The cheapest symbols for a part. With `all`, also with shorter forms of the
/// matches.
fn path(all: bool, costs: &Costs, part: Part, first: &mut Vec<Symbol>, symbols: &mut Vec<Symbol>) {
    if all {
        path_in::<true>(costs, part, first, symbols)
    } else {
        path_in::<false>(costs, part, first, symbols)
    }
}

/// Goes from the end to the start, and then along the first symbols.
fn path_in<const ALL: bool>(
    costs: &Costs,
    part: Part,
    first: &mut Vec<Symbol>,
    symbols: &mut Vec<Symbol>,
) {
    /// More than any way costs, but far from the greatest number.
    const FAR: u32 = 1 << 30;
    const RING: usize = 512;
    let kind_cost: [u32; 512] = std::array::from_fn(|k| {
        if k < 256 {
            costs.length[k + 3]
        } else {
            costs.literal[k - 256]
        }
    });
    // The same for lengths that are shorter by one and two.
    let shorter = |by: usize| -> [u32; 512] {
        std::array::from_fn(|k| {
            if (by..256).contains(&k) {
                kind_cost[k - by]
            } else {
                FAR
            }
        })
    };
    let shorter = [shorter(1), shorter(2)];
    let mut offset_cost = costs.offset;
    offset_cost[31] = 0;
    let size = part.data.len();
    if first.len() < size {
        first.resize(size, Symbol::default());
    }
    let first = &mut first[..size];
    // The cost from each of the next positions to the end. No match may end
    // behind it.
    let mut ways = [FAR; RING];
    ways[size % RING] = 0;
    let runs = part.found.len() < 2 * size;
    let mut least = u64::MAX;
    let mut i = size;
    let mut rest = part.found;
    while let [before @ .., s] = rest {
        // Bytes without any match need no choice. One after another would wait
        // for the cost of the one before.
        if runs
            && let Some((before, four)) = rest.split_last_chunk::<4>()
            && all_literals(four) & (least == u64::MAX)
        {
            let mut cost = ways[i % RING];
            for &s in four.iter().rev() {
                i -= 1;
                cost += kind_cost[s.kind()];
                ways[i % RING] = cost;
            }
            first[i..i + 4].copy_from_slice(four);
            rest = before;
            continue;
        }
        rest = before;
        // i is the position after that of the symbol.
        let end = i - 1 + s.bytes();
        let offset = offset_cost[s.slot()];
        let cost = offset + kind_cost[s.kind()] + ways[end % RING];
        least = least.min((cost as u64) << 32 | s.bits() as u64);
        if ALL {
            for (by, kind_cost) in (1..).zip(&shorter) {
                let cost = offset + kind_cost[s.kind()] + ways[end.wrapping_sub(by) % RING];
                let bits = s.bits().wrapping_sub((by as u32) << 16);
                least = least.min((cost as u64) << 32 | bits as u64);
            }
            // From 11 on a code stands for several lengths, and the longest one
            // of each costs no more. The match before has the shorter ones.
            if (11 - 3..256).contains(&s.kind()) {
                let before = rest.last().map_or(2, |s| s.bytes().max(2));
                let mut slot = LENGTH_SLOT[s.length()] as usize;
                while slot > 0 {
                    slot -= 1;
                    let l = LENGTH_BASE[slot + 1] as usize - 1;
                    if l <= before {
                        break;
                    }
                    let cost = offset + kind_cost[l - 3] + ways[(i - 1 + l) % RING];
                    least = least.min((cost as u64) << 32 | s.with_length(l).bits() as u64);
                }
            }
        }
        ways[(i - 1) % RING] = (least >> 32) as u32;
        first[i - 1] = Symbol::from_bits(least as u32);
        // The byte is the last choice.
        let done = s.is_literal();
        least = if done { u64::MAX } else { least };
        i -= usize::from(done);
    }
    if symbols.len() < size {
        symbols.resize(size, Symbol::default());
    }
    let (mut i, mut n) = (0, 0);
    while let Some(&s) = first.get(i) {
        if runs
            && let Some(four) = first[i..].first_chunk::<4>()
            && all_literals(four)
        {
            symbols[n..n + 4].copy_from_slice(four);
            (i, n) = (i + 4, n + 4);
            continue;
        }
        symbols[n] = s;
        n += 1;
        i += s.bytes();
    }
    symbols.truncate(n);
}

#[inline(always)]
fn all_literals(symbols: &[Symbol; 4]) -> bool {
    symbols.iter().fold(0, |all, s| all | s.bits()) >> 31 == 0
}
