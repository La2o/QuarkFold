//! The fast way to choose symbols: take the longest match, unless one of the
//! next positions has a better one.
use crate::{matches::*, split::Splitter, symbols::*};

/// Input that is cut into blocks in one go.
const REGION: usize = 300_000;

#[derive(Clone, Copy)]
pub struct Params {
    /// Earlier positions to compare with.
    pub depth: usize,
    /// A match of this length is taken at once.
    pub nice: usize,
    /// Following positions that may have a better match.
    pub ahead: usize,
}

#[derive(Default)]
pub struct Lazy {
    chains: Chains,
    symbols: Vec<Symbol>,
    splitter: Splitter,
}

impl Lazy {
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
        // Later positions have too few bytes for the tables.
        let end = (data.len() + 1).saturating_sub(AHEAD);
        self.chains.clear();
        for at in 0..start.min(end) {
            self.chains.add(data, at);
        }
        self.symbols.clear();
        // The symbols are those of data[from..at].
        let (mut from, mut at) = (start, start);
        while from < data.len() {
            if !go_on() {
                return false;
            }
            let rest = data.len() - at;
            let stop = if rest < REGION + REGION / 4 {
                data.len()
            } else {
                at + REGION
            };
            let least = least_length(&data[at..stop.min(at + 4096)]);
            while at < stop {
                at = self.next(data, at, end, least, p);
            }
            self.splitter.split(&self.symbols, 600);
            let blocks = self.splitter.blocks().count();
            // The last block may go on in the next region.
            let last = at == data.len();
            let ready = if last { blocks } else { (blocks - 1).max(1) };
            let mut done = 0;
            for (i, (symbols, bytes, counts)) in self.splitter.blocks().take(ready).enumerate() {
                block(
                    &self.symbols[done..done + symbols],
                    counts,
                    &data[from..from + bytes],
                    last && i + 1 == ready,
                );
                done += symbols;
                from += bytes;
            }
            self.symbols.drain(..done);
        }
        true
    }

    /// Add the symbols from `at` on up to the end of the next match, or one
    /// byte. Returns the position after them.
    #[inline(always)]
    fn next(&mut self, data: &[u8], mut at: usize, end: usize, least: usize, p: Params) -> usize {
        let (mut length, mut offset) = (0, 0);
        if at < end {
            (length, offset) = self.chains.find(data, at, least - 1, p.nice, p.depth);
        }
        // Three bytes cost less than the code of a large offset.
        if offset == 0 || length == 3 && offset > 4096 {
            self.symbols.push(Symbol::literal(data[at]));
            return at + 1;
        }
        // Positions from `at` that are in the tables.
        let mut known = 1;
        while length < p.nice && known <= p.ahead && at + known < end {
            let (l, o) = self
                .chains
                .find(data, at + known, length - 1, p.nice, p.depth >> known);
            known += 1;
            let bits = |offset: usize| offset.ilog2() as i32;
            // A byte before the match must be worth it.
            let least_gain = if known == 2 { 2 } else { 6 };
            if o > 0 && 4 * (l as i32 - length as i32) + bits(offset) - bits(o) > least_gain {
                for &byte in &data[at..at + known - 1] {
                    self.symbols.push(Symbol::literal(byte));
                }
                at += known - 1;
                (length, offset, known) = (l, o, 1);
            }
        }
        self.symbols.push(Symbol::matched(length, offset));
        for i in at + known..(at + length).min(end) {
            self.chains.add(data, i);
        }
        at + length
    }
}

/// The least length that is worth a match. Data with few different bytes has
/// short codes for them. libdeflate has this idea.
fn least_length(data: &[u8]) -> usize {
    let mut used = [false; 256];
    for &b in data {
        used[b as usize] = true;
    }
    match used.iter().filter(|&&u| u).count() {
        0..=5 => 9,
        6 => 8,
        7 => 7,
        8..=9 => 6,
        10..=15 => 5,
        16..=79 => 4,
        _ => 3,
    }
}
