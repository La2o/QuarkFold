//! Finds earlier copies of the bytes at a position.
//!
//! Both finders keep positions as 16-bit distances from a base that moves
//! every 32 KiB, so their tables are small. libdeflate has this idea.
use crate::symbols::*;

/// A position that is out of reach.
const NONE: i16 = i16::MIN;
const FOUR_BITS: u32 = 16;
const THREE_BITS: u32 = 15;
/// Bytes that must follow a position to put it into a table.
pub const AHEAD: usize = 8;
/// Room for the matches of one position. A search takes fewer steps.
pub const MOST: usize = 128;

fn table<T: Clone, const N: usize>(value: T) -> Box<[T; N]> {
    vec![value; N].try_into().unwrap_or_else(|_| unreachable!())
}

#[inline(always)]
fn load(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(data[at..at + 8].try_into().unwrap())
}

/// The same near the end, with zeros after it.
#[inline(always)]
fn load_end(data: &[u8], at: usize) -> u64 {
    #[cold]
    fn part(data: &[u8], at: usize) -> u64 {
        let mut bytes = [0; 8];
        let rest = &data[at.min(data.len())..];
        bytes[..rest.len()].copy_from_slice(rest);
        u64::from_le_bytes(bytes)
    }
    match data.get(at..at + 8) {
        Some(bytes) => u64::from_le_bytes(bytes.try_into().unwrap()),
        None => part(data, at),
    }
}

/// Slots for the first four and the first three bytes.
#[inline(always)]
fn hashes(bytes: u64) -> (usize, usize) {
    let hash = |v: u32, bits: u32| (v.wrapping_mul(0x9E37_79B1) >> (32 - bits)) as usize;
    (
        hash(bytes as u32, FOUR_BITS),
        hash((bytes as u32) << 8, THREE_BITS),
    )
}

/// Bytes that a and b have in common, up to `most`. The first `have` are equal.
#[inline(always)]
fn extend(data: &[u8], a: usize, b: usize, mut have: usize, most: usize) -> usize {
    while have + 8 <= most {
        let differs = load(data, a + have) ^ load(data, b + have);
        if differs != 0 {
            return have + (differs.trailing_zeros() / 8) as usize;
        }
        have += 8;
    }
    while have < most && data[a + have] == data[b + have] {
        have += 1;
    }
    have
}

/// Ask for an entry that is needed soon.
#[inline(always)]
fn prefetch<T>(items: &[T], at: usize) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: a prefetch reads and writes nothing the program can see and
    // ignores addresses that do not exist, so any `at` is fine.
    unsafe {
        use std::arch::x86_64::*;
        _mm_prefetch(items.as_ptr().wrapping_add(at).cast(), _MM_HINT_T0);
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = (items, at);
}

/// Move all positions one window back. Those that fall out become `NONE`.
fn slide<'a>(positions: impl Iterator<Item = &'a mut i16>) {
    positions.for_each(|p| *p = p.saturating_add(NONE));
}

/// Finds the nearest match of every length. Positions with the same four bytes
/// are in a binary tree, sorted by what follows, with the latest at the root.
pub struct Tree {
    base: usize,
    /// The root for each hash of four bytes.
    roots: Box<[i16; 1 << FOUR_BITS]>,
    /// The two latest positions for each hash of three bytes.
    three: Box<[[i16; 2]; 1 << THREE_BITS]>,
    /// The smaller and the greater child of each position in the window.
    children: Box<[i16; 2 * WINDOW]>,
}

impl Default for Tree {
    fn default() -> Self {
        Self {
            base: 0,
            roots: table(NONE),
            three: table([NONE; 2]),
            children: table(NONE),
        }
    }
}

impl Tree {
    /// Forget all positions. Old children cannot be reached without a root.
    pub fn clear(&mut self) {
        self.base = 0;
        self.roots.fill(NONE);
        self.three.fill([NONE; 2]);
    }

    #[cold]
    fn slide(&mut self) {
        self.base += WINDOW;
        slide(self.roots.iter_mut());
        slide(self.three.as_flattened_mut().iter_mut());
        slide(self.children.iter_mut());
    }

    /// Add the position `at`, which must follow the one before. With `LIST`,
    /// write its matches to `found`, each longer and farther away than the
    /// one before, and return their number and the greatest length.
    #[inline(always)]
    pub fn add<const LIST: bool>(
        &mut self,
        data: &[u8],
        at: usize,
        nice: usize,
        mut depth: usize,
        found: &mut [Symbol; MOST],
    ) -> (usize, usize) {
        let most = (data.len() - at).min(LONGEST);
        if most < AHEAD {
            return if LIST {
                self.near_end(data, at, most, found)
            } else {
                (0, 0)
            };
        }
        if at - self.base >= WINDOW {
            self.slide();
        }
        let base = self.base;
        let here = (at - base) as i16;
        let floor = (at - base) as i32 - WINDOW as i32;
        let nice = nice.min(most);
        // Without a list it does not matter how much longer a match is.
        let most = if LIST { most } else { nice };
        let bytes = load(data, at);
        let (four, three) = hashes(bytes);
        let (mut count, mut best) = (0, 3);

        let latest = self.three[three];
        self.three[three] = [here, latest[0]];
        if LIST {
            // Both are compared in any case, as no branch could guess the result.
            let fits = |p: i16| {
                let near = p as i32 > floor;
                let m = if near {
                    base.wrapping_add_signed(p as isize)
                } else {
                    0
                };
                near & ((load(data, m) ^ bytes) << 40 == 0)
            };
            let (a, b) = (fits(latest[0]), fits(latest[1]));
            if a | b {
                let p = if a { latest[0] } else { latest[1] };
                found[0] = Symbol::matched(3, at - base.wrapping_add_signed(p as isize));
                count = 1;
            }
        }
        let mut p = std::mem::replace(&mut self.roots[four], here);

        // The next two positions wait for memory most of the time otherwise.
        let (four, three) = hashes(bytes >> 16);
        prefetch(&self.roots[..], four);
        prefetch(&self.three[..], three);
        let (four, three) = hashes(bytes >> 8);
        prefetch(&self.three[..], three);
        let root = base.wrapping_add_signed(self.roots[four] as isize);
        prefetch(&self.children[..], root % WINDOW * 2);
        prefetch(data, root);

        // Walk down and hang every node below the new root on its side. Which
        // side is as good as random, so nothing here branches on it: a side is
        // a number, 0 for the smaller nodes and 1 for the greater ones. Each
        // has one open place, and shares some bytes with its last node.
        let children = &mut *self.children;
        let mut open = [at % WINDOW * 2, at % WINDOW * 2 + 1];
        let (mut shared, mut len) = ([0; 2], 0);
        loop {
            if p as i32 <= floor || depth == 0 {
                children[open[0]] = NONE;
                children[open[1]] = NONE;
                return (count, best);
            }
            depth -= 1;
            let m = base.wrapping_add_signed(p as isize);
            let node = m % WINDOW * 2;
            let (smaller, greater) = (children[node], children[node + 1]);
            // All nodes between the two last ones share `len` bytes.
            let (mut a, mut b) = (load_end(data, at + len), load_end(data, m + len));
            while a == b && len < most {
                len += 8;
                (a, b) = (load_end(data, at + len), load_end(data, m + len));
            }
            len = (len + ((a ^ b).trailing_zeros() / 8) as usize).min(most);
            if LIST {
                found[count] = Symbol::matched(len.max(3), at - m);
                count += usize::from(len > best);
                best = best.max(len);
            }
            if len >= nice {
                // The new position takes the place of the old one.
                children[open[0]] = smaller;
                children[open[1]] = greater;
                return (count, best);
            }
            // The first byte that differs decides.
            let side = usize::from(b.swap_bytes() > a.swap_bytes());
            children[open[side]] = p;
            open[side] = node + (side ^ 1);
            p = if side == 0 { greater } else { smaller };
            shared[side] = len;
            len = shared[0].min(shared[1]);
        }
    }

    /// The matches of a position with too few bytes left for the tables.
    #[cold]
    fn near_end(
        &self,
        data: &[u8],
        at: usize,
        most: usize,
        found: &mut [Symbol; MOST],
    ) -> (usize, usize) {
        let (mut count, mut best) = (0, 2);
        let mut bytes = [0; 8];
        bytes[..most].copy_from_slice(&data[at..]);
        let (four, three) = hashes(u64::from_le_bytes(bytes));
        let floor = (at - self.base) as i32 - WINDOW as i32;
        for p in [self.three[three][0], self.three[three][1], self.roots[four]] {
            if p as i32 > floor {
                let m = self.base.wrapping_add_signed(p as isize);
                let len = extend(data, at, m, 0, most);
                if len > best {
                    best = len;
                    found[count] = Symbol::matched(len, at - m);
                    count += 1;
                }
            }
        }
        (count, best)
    }
}

/// Finds one long match fast. Each position knows the one before it with the
/// same four bytes.
pub struct Chains {
    base: usize,
    four: Box<[i16; 1 << FOUR_BITS]>,
    three: Box<[i16; 1 << THREE_BITS]>,
    before: Box<[i16; WINDOW]>,
}

impl Default for Chains {
    fn default() -> Self {
        Self {
            base: 0,
            four: table(NONE),
            three: table(NONE),
            before: table(NONE),
        }
    }
}

impl Chains {
    /// Forget all positions. Old links cannot be reached without a table.
    pub fn clear(&mut self) {
        self.base = 0;
        self.four.fill(NONE);
        self.three.fill(NONE);
    }

    #[cold]
    fn slide(&mut self) {
        self.base += WINDOW;
        slide(self.four.iter_mut());
        slide(self.three.iter_mut());
        slide(self.before.iter_mut());
    }

    /// Add the position `at`, which must follow the one before and have
    /// `AHEAD` bytes. Returns the latest positions with the same bytes.
    #[inline(always)]
    pub fn add(&mut self, data: &[u8], at: usize) -> (i16, i16) {
        if at - self.base >= WINDOW {
            self.slide();
        }
        let (four, three) = hashes(load(data, at));
        let here = (at - self.base) as i16;
        let four = std::mem::replace(&mut self.four[four], here);
        let three = std::mem::replace(&mut self.three[three], here);
        self.before[at % WINDOW] = four;
        (four, three)
    }

    /// Add the position and look for a match longer than `best`. Returns its
    /// length and offset, or `best` and 0.
    #[inline(always)]
    pub fn find(
        &mut self,
        data: &[u8],
        at: usize,
        mut best: usize,
        nice: usize,
        mut depth: usize,
    ) -> (usize, usize) {
        let (mut p, three) = self.add(data, at);
        let most = (data.len() - at).min(LONGEST);
        let mut offset = 0;
        if best >= most {
            return (best, offset);
        }
        let bytes = load(data, at);
        let floor = (at - self.base) as i32 - WINDOW as i32;
        if best < 3 && three as i32 > floor {
            let m = self.base.wrapping_add_signed(three as isize);
            if (load(data, m) ^ bytes) << 40 == 0 {
                (best, offset) = (3, at - m);
            }
        }
        while p as i32 > floor && depth > 0 {
            depth -= 1;
            let m = self.base.wrapping_add_signed(p as isize);
            // A longer match has equal bytes where the best one ends.
            let q = best.saturating_sub(3);
            if data[m + q..m + q + 4] == data[at + q..at + q + 4] {
                let len = extend(data, at, m, 0, most);
                if len > best {
                    (best, offset) = (len, at - m);
                    if len >= nice.min(most) {
                        break;
                    }
                }
            }
            p = self.before[m % WINDOW];
        }
        (best, offset)
    }
}
