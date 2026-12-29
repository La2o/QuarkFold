//! Fast RAR 5 symbol decoding: 64-bit bit loads, lookup tables that give up to three literals or
//! a whole length or distance class at once, and wide copies.
//!
//! The format rules (code lengths to codes, length and distance classes, repeat cache, filters)
//! are those of the ported decoder in this module's parent. The code is new.
//!
//! Two outputs share one decoding loop: [`Ring`] writes straight into the window, [`Tokens`]
//! records literals and matches, so that blocks can be decoded on other threads and copied later.

use super::{HUFF_BC, HUFF_DC, HUFF_LDC, HUFF_NC, HUFF_RC, HUFF_TABLE_SIZE};

/// Bits of the main lookup, and of the distance, length and low distance lookups.
const MB: u32 = 10;
const DB: u32 = 8;
const RB: u32 = 8;
const LB: u32 = 8;

/// The longest match: length code 43 with 9 extra bits, plus 3 for a far distance.
pub(crate) const MAX_MATCH: usize = 2 + (7 << 9) + 511 + 3;
/// Bytes that must be readable after a block's data.
pub(crate) const IN_PAD: usize = 32;
/// The longest run of literals in one entry of [`Tokens`].
const RUN_CAP: usize = 4096;
/// Bytes that must be writable after the last position where a symbol may start: a run of
/// literals, a longest match and what wide copies write past it.
pub(crate) const OUT_PAD: usize = RUN_CAP + MAX_MATCH + 128;
/// How far before the end of a block the loop stops to look up several symbols at once. More
/// than one round can use (48 bits of literals, then 24 + 15 + 26 + 15 bits of a match).
const TAIL: usize = 160;

// Main entry: bits 0..4 code length (0: longer than the table), 4..6 number of literals. With
// literals, 8..32 are their bytes. Otherwise 6..8 is the kind, 8..12 the extra bits, 16..32 the
// length base (new match) or the number of the repeated distance.
const NEW: u32 = 0;
const REPEAT: u32 = 1 << 6;
const LAST: u32 = 2 << 6;
const FILTER: u32 = 3 << 6;

/// Base and extra bits of a length class.
const fn length_class(code: u32) -> (u32, u32) {
    if code < 8 {
        (2 + code, 0)
    } else {
        let bits = code / 4 - 1;
        (2 + ((4 | (code & 3)) << bits), bits)
    }
}

/// What a main symbol means, without its code length.
const fn main_symbol(symbol: u32) -> u32 {
    match symbol {
        0..=255 => 1 << 4 | symbol << 8,
        256 => FILTER,
        257 => LAST,
        258..=261 => REPEAT | (symbol - 258) << 16,
        _ => {
            let (base, bits) = length_class(symbol - 262);
            NEW | bits << 8 | base << 16
        }
    }
}

const MAIN: [u32; HUFF_NC] = {
    let mut t = [0; HUFF_NC];
    let mut i = 0;
    while i < HUFF_NC {
        t[i] = main_symbol(i as u32);
        i += 1;
    }
    t
};

// Distance entry: bits 0..4 code length, 4..9 extra bits, 9..11 what a far distance adds to the
// length, 32..64 the smallest distance of the class.
const DIST: [u64; HUFF_DC] = {
    let mut t = [0; HUFF_DC];
    let mut s = 0;
    while s < HUFF_DC as u64 {
        let (base, bits) = if s < 4 {
            (1 + s, 0)
        } else {
            let bits = s / 2 - 1;
            (1 + ((2 | (s & 1)) << bits), bits)
        };
        let far = (base > 0x100) as u64 + (base > 0x2000) as u64 + (base > 0x40000) as u64;
        // Class 63 begins at 3 GiB. Larger windows than 2 GiB use the other decoder.
        t[s as usize] = bits << 4 | far << 9 | base << 32;
        s += 1;
    }
    t
};

/// Codes of up to 15 bits in canonical order, for the ones that a lookup does not hold.
#[derive(Clone)]
struct Canonical {
    limit: [u32; 16],
    first: [i32; 16],
    order: [u16; HUFF_NC],
    used: u32,
}

impl Canonical {
    fn new() -> Self {
        Self {
            limit: [0; 16],
            first: [0; 16],
            order: [0; HUFF_NC],
            used: 0,
        }
    }

    /// `false` when the lengths ask for more codes than there are.
    fn set(&mut self, lengths: &[u8]) -> bool {
        let mut count = [0u32; 16];
        for &l in lengths {
            count[usize::from(l & 15)] += 1;
        }
        count[0] = 0;
        let (mut code, mut index) = (0u32, 0u32);
        let mut next = [0u32; 16];
        for l in 1..16 {
            next[l] = index;
            self.first[l] = index as i32 - code as i32;
            code += count[l];
            index += count[l];
            if code > 1 << l {
                return false;
            }
            self.limit[l] = code << (15 - l);
            code <<= 1;
        }
        self.used = index;
        for (s, &l) in lengths.iter().enumerate() {
            let l = usize::from(l & 15);
            if l > 0 {
                self.order[next[l] as usize] = s as u16;
                next[l] += 1;
            }
        }
        true
    }

    /// The symbol and length of the code at the top of `bits`. `None` for an unused code.
    #[cold]
    #[inline(never)]
    fn find(&self, bits: u64) -> Option<(usize, u32)> {
        let top = (bits >> 49) as u32;
        let l = (1..16).find(|&l| top < self.limit[l])?;
        let i = (top >> (15 - l)) as i32 + self.first[l];
        Some((usize::from(*self.order.get(i as usize)?), l as u32))
    }

    /// Calls `put(first index, one past the last, symbol, length)` for each code of at most
    /// `bits` bits in a lookup of that many bits, in order. Returns where the longer codes begin.
    fn fill(&self, bits: u32, lengths: &[u8], mut put: impl FnMut(usize, usize, usize, u32)) {
        let mut at = 0;
        for &s in &self.order[..self.used as usize] {
            let s = usize::from(s);
            let l = u32::from(lengths[s] & 15);
            if l > bits {
                break;
            }
            let end = at + (1 << (bits - l));
            put(at, end, s, l);
            at = end;
        }
    }
}

/// The four codes of a block, ready for decoding.
#[derive(Clone)]
pub(crate) struct Tables {
    main: [u32; 1 << MB],
    dist: [u64; 1 << DB],
    rep: [u32; 1 << RB],
    low: [u8; 1 << LB],
    canon: [Canonical; 4],
    ready: bool,
}

impl Tables {
    pub(crate) fn new() -> Box<Self> {
        Box::new(Self {
            main: [0; 1 << MB],
            dist: [0; 1 << DB],
            rep: [0; 1 << RB],
            low: [0; 1 << LB],
            canon: std::array::from_fn(|_| Canonical::new()),
            ready: false,
        })
    }

    /// Reads the code lengths at the start of a block of `size` bytes, with [`IN_PAD`] more
    /// bytes in `block`. Returns the bit position after them.
    pub(crate) fn read(&mut self, block: &[u8], size: usize) -> Result<usize, &'static str> {
        self.ready = false;
        let (lengths, bit) = read_lengths(block, size)?;
        let (main, rest) = lengths.split_at(HUFF_NC);
        let (dist, rest) = rest.split_at(HUFF_DC);
        let (low, rep) = rest.split_at(HUFF_LDC);
        debug_assert_eq!(rep.len(), HUFF_RC);
        for (c, l) in self.canon.iter_mut().zip([main, dist, low, rep]) {
            if !c.set(l) {
                return Err("invalid huffman tables");
            }
        }
        let t = &mut self.main;
        t.fill(0);
        self.canon[0].fill(MB, main, |a, b, s, l| t[a..b].fill(MAIN[s] | l));
        // Join literals whose codes fit into one lookup together. A short block would not win
        // back the time that takes.
        let joined = if size >= 4 << 10 { 1 << MB } else { 0 };
        let single = self.main;
        for (i, e) in self.main[..joined].iter_mut().enumerate() {
            let mut n = *e & 15;
            if *e & 0x30 == 0 || n >= MB {
                continue;
            }
            for k in 1..3 {
                let f = single[i << n & ((1 << MB) - 1)];
                if f & 0x30 == 0 || n + (f & 15) > MB {
                    break;
                }
                n += f & 15;
                *e = (*e & !0x3f) | n | (k + 1) << 4 | (f >> 8 & 0xff) << (8 + 8 * k);
            }
        }
        let t = &mut self.dist;
        t.fill(0);
        self.canon[1].fill(DB, dist, |a, b, s, l| t[a..b].fill(DIST[s] | u64::from(l)));
        let t = &mut self.low;
        t.fill(0);
        self.canon[2].fill(LB, low, |a, b, s, l| t[a..b].fill((s as u8) << 4 | l as u8));
        let t = &mut self.rep;
        t.fill(0);
        self.canon[3].fill(RB, rep, |a, b, s, l| {
            let (base, bits) = length_class(s as u32);
            t[a..b].fill(bits << 8 | base << 16 | l);
        });
        self.ready = true;
        Ok(bit)
    }

    /// The next stream has to bring its own.
    pub(crate) fn forget(&mut self) {
        self.ready = false;
    }

    pub(crate) fn ready(&self) -> bool {
        self.ready
    }

    #[cold]
    fn long_main(&self, bits: u64) -> Option<u32> {
        let (s, l) = self.canon[0].find(bits)?;
        Some(MAIN[s] | l)
    }
    #[cold]
    fn long_dist(&self, bits: u64) -> Option<u64> {
        let (s, l) = self.canon[1].find(bits)?;
        Some(DIST[s] | u64::from(l))
    }
    #[cold]
    fn long_low(&self, bits: u64) -> Option<(u32, u32)> {
        let (s, l) = self.canon[2].find(bits)?;
        Some((s as u32, l))
    }
    #[cold]
    fn long_rep(&self, bits: u64) -> Option<u32> {
        let (s, l) = self.canon[3].find(bits)?;
        let (base, extra) = length_class(s as u32);
        Some(extra << 8 | base << 16 | l)
    }
}

/// The code lengths of all four codes, run-length coded with a small code of their own.
fn read_lengths(block: &[u8], size: usize) -> Result<([u8; HUFF_TABLE_SIZE], usize), &'static str> {
    const SHORT: &str = "truncated data in huffman tables";
    assert!(size + IN_PAD <= block.len());
    let p = block.as_ptr();
    let end = size * 8;
    // SAFETY of the loads: `bit` is at most `end` before each, and IN_PAD bytes follow.
    let mut bit = 0;
    let mut small = [0u8; HUFF_BC];
    let mut i = 0;
    while i < HUFF_BC {
        if bit >= end {
            return Err(SHORT);
        }
        let b = unsafe { load(p, bit) };
        let n = top(b, 4) as u8;
        bit += 4;
        if n == 15 {
            let zeros = top(b << 4, 4) as usize;
            bit += 4;
            if zeros > 0 {
                i += zeros + 2;
                continue;
            }
        }
        small[i] = n;
        i += 1;
    }
    let mut code = Canonical::new();
    if !code.set(&small) {
        return Err("invalid huffman tables");
    }
    let mut quick = [0u8; 128];
    let mut quick_len = [0u8; 128];
    code.fill(7, &small, |a, b, s, l| {
        quick[a..b].fill(s as u8);
        quick_len[a..b].fill(l as u8);
    });
    let mut out = [0u8; HUFF_TABLE_SIZE];
    let mut i = 0;
    while i < HUFF_TABLE_SIZE {
        if bit >= end {
            return Err(SHORT);
        }
        let mut b = unsafe { load(p, bit) };
        let at = (b >> 57) as usize;
        let (s, n) = match quick_len[at] {
            0 => code.find(b).ok_or("invalid huffman tables")?,
            n => (usize::from(quick[at]), u32::from(n)),
        };
        b <<= n;
        bit += n as usize;
        if s < 16 {
            out[i] = s as u8;
            i += 1;
            continue;
        }
        let bits = if s & 1 == 0 { 3 } else { 7 };
        let count = top(b, bits) as usize + if bits == 3 { 3 } else { 11 };
        bit += bits as usize;
        let value = match (s, i) {
            (18.., _) => 0,
            (_, 0) => return Err("invalid huffman tables"),
            _ => out[i - 1],
        };
        let to = (i + count).min(HUFF_TABLE_SIZE);
        out[i..to].fill(value);
        i = to;
    }
    if bit > end {
        return Err(SHORT);
    }
    Ok((out, bit))
}

/// A filter as the block states it, `start` counted from the position where it was read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RawFilter {
    pub start: u32,
    pub length: u32,
    pub kind: u8,
    pub channels: u8,
}

/// The repeat cache. In a block decoded ahead of the ones before it, values from [`UNKNOWN`] on
/// stand for what the cache held at the start of the block.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Repeats {
    pub dist: [u32; 4],
    pub len: u32,
}

pub(crate) const UNKNOWN: u32 = 0xffff_fff0;
pub(crate) const UNKNOWN_LEN: u32 = 0x1fff;

/// Where decoded symbols go. `lits` may write four bytes and advance by `n`.
pub(crate) trait Out {
    fn full(&mut self) -> bool;
    /// # Safety
    /// `full` returned `false` before this round of the loop.
    unsafe fn lits(&mut self, bytes: u32, n: usize);
    /// # Safety
    /// As `lits`. `len` is at most [`MAX_MATCH`].
    unsafe fn copy(&mut self, len: u32, dist: u32) -> bool;
    fn filter(&mut self, f: RawFilter) -> bool;
}

/// Why the loop stopped.
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub(crate) enum Stop {
    /// The output has to be emptied first.
    Full,
    /// All symbols of the block were read.
    End,
    /// A filter was read. Direct output handles it before going on.
    Filter,
}

/// # Safety
/// `bit / 8 + 8` bytes of `p` are readable.
#[inline(always)]
unsafe fn load(p: *const u8, bit: usize) -> u64 {
    // SAFETY: the caller's promise.
    u64::from_be(unsafe { p.add(bit >> 3).cast::<u64>().read_unaligned() }) << (bit & 7)
}

/// The top `n` bits, `n` from 0 to 63.
#[inline(always)]
fn top(bits: u64, n: u32) -> u32 {
    (bits >> 1 >> (63 - n)) as u32
}

/// Decodes symbols from `*bit` up to `end` (in bits) or until `out` is full. `data` must have
/// [`IN_PAD`] more bytes after the one that holds `end`.
pub(crate) fn run<O: Out>(
    t: &Tables,
    data: &[u8],
    bit: &mut usize,
    end: usize,
    rep: &mut Repeats,
    out: &mut O,
) -> Result<Stop, &'static str> {
    assert!(end.div_ceil(8) + IN_PAD <= data.len() && t.ready);
    let many = end.saturating_sub(TAIL);
    if *bit < many {
        let stop = symbols::<O, true>(t, data, bit, many, rep, out)?;
        if stop != Stop::End {
            return Ok(stop);
        }
    }
    let stop = symbols::<O, false>(t, data, bit, end, rep, out)?;
    // What follows a block differs, so no symbol may need it.
    if stop == Stop::End && *bit > end {
        return Err("premature end of stream during extraction of data");
    }
    Ok(stop)
}

#[inline(never)]
fn symbols<O: Out, const MANY: bool>(
    t: &Tables,
    data: &[u8],
    position: &mut usize,
    end: usize,
    repeats: &mut Repeats,
    out: &mut O,
) -> Result<Stop, &'static str> {
    const BAD: &str = "invalid code in the compressed data";
    let p = data.as_ptr();
    let mut bit = *position;
    let mut rep = *repeats;
    let index = |b: u64| (b >> (64 - MB)) as usize;
    // SAFETY of the loads and calls below: a round starts at `bit < end` and uses at most TAIL
    // bits, so it reads fewer than IN_PAD bytes past the block, which `run` checked. `out` was
    // not full at the start of the round, so OUT_PAD bytes are free, and a round writes at most
    // 16 bytes of literals and one match. Table indexes have as many bits as the tables.
    let stop = loop {
        if out.full() {
            break Stop::Full;
        }
        if bit >= end {
            break Stop::End;
        }
        debug_assert!((bit + TAIL) / 8 + 8 <= data.len());
        let mut b = unsafe { load(p, bit) };
        let mut e;
        if MANY {
            e = t.main[index(b)];
            if e & 0x30 != 0 {
                // Four lookups of up to 11 bits fit into the 57 bits that are there.
                unsafe { out.lits(e >> 8, (e >> 4 & 3) as usize) };
                b <<= e & 15;
                bit += (e & 15) as usize;
                e = t.main[index(b)];
                if e & 0x30 != 0 {
                    unsafe { out.lits(e >> 8, (e >> 4 & 3) as usize) };
                    b <<= e & 15;
                    bit += (e & 15) as usize;
                    e = t.main[index(b)];
                    if e & 0x30 != 0 {
                        unsafe { out.lits(e >> 8, (e >> 4 & 3) as usize) };
                        b <<= e & 15;
                        bit += (e & 15) as usize;
                        e = t.main[index(b)];
                        if e & 0x30 != 0 {
                            unsafe { out.lits(e >> 8, (e >> 4 & 3) as usize) };
                            bit += (e & 15) as usize;
                            continue;
                        }
                    }
                }
                b = unsafe { load(p, bit) };
            }
            if e & 15 == 0 {
                e = t.long_main(b).ok_or(BAD)?;
            }
        } else {
            e = t.long_main(b).ok_or(BAD)?;
        }
        b <<= e & 15;
        bit += (e & 15) as usize;
        if e & 0x30 != 0 {
            unsafe { out.lits(e >> 8, 1) };
            continue;
        }
        let kind = e & 0xc0;
        if kind == NEW {
            let extra = e >> 8 & 15;
            let mut len = (e >> 16) + top(b, extra);
            b <<= extra;
            bit += extra as usize;
            let mut d = t.dist[(b >> (64 - DB)) as usize];
            if d & 15 == 0 {
                d = t.long_dist(b).ok_or(BAD)?;
            }
            let n = (d & 15) as u32;
            bit += n as usize;
            let bits = (d >> 4 & 31) as u32;
            let mut dist = d >> 32;
            if bits < 4 {
                dist += u64::from(top(b << n, bits));
                bit += bits as usize;
            } else {
                b = unsafe { load(p, bit) };
                dist += u64::from(top(b, bits - 4)) << 4;
                b <<= bits - 4;
                let l = t.low[(b >> (64 - LB)) as usize];
                let (low, n) = if l & 15 != 0 {
                    (u32::from(l >> 4), u32::from(l & 15))
                } else {
                    t.long_low(b).ok_or(BAD)?
                };
                dist += u64::from(low);
                bit += (bits - 4 + n) as usize;
            }
            len += (d >> 9 & 3) as u32;
            if dist >= u64::from(UNKNOWN) {
                return Err("distance larger than the window");
            }
            let dist = dist as u32;
            rep.dist = [dist, rep.dist[0], rep.dist[1], rep.dist[2]];
            rep.len = len;
            if !unsafe { out.copy(len, dist) } {
                return Err("distance larger than the data before it");
            }
        } else if kind == REPEAT {
            let k = (e >> 16 & 3) as usize;
            let dist = rep.dist[k];
            let mut r = t.rep[(b >> (64 - RB)) as usize];
            if r & 15 == 0 {
                r = t.long_rep(b).ok_or(BAD)?;
            }
            b <<= r & 15;
            let extra = r >> 8 & 15;
            let len = (r >> 16) + top(b, extra);
            bit += ((r & 15) + extra) as usize;
            for i in (1..=k).rev() {
                rep.dist[i] = rep.dist[i - 1];
            }
            rep.dist[0] = dist;
            rep.len = len;
            if !unsafe { out.copy(len, dist) } {
                return Err("distance larger than the data before it");
            }
        } else if kind == LAST {
            if rep.len != 0 && !unsafe { out.copy(rep.len, rep.dist[0]) } {
                return Err("distance larger than the data before it");
            }
        } else {
            let mut number = || {
                let b = unsafe { load(p, bit) };
                let bytes = top(b, 2) + 1;
                bit += 2 + 8 * bytes as usize;
                top(b << 2, 8 * bytes).swap_bytes() >> (32 - 8 * bytes)
            };
            let (start, length) = (number(), number());
            let b = unsafe { load(p, bit) };
            let kind = top(b, 3) as u8;
            bit += 3;
            let mut channels = 0;
            if kind == 0 {
                channels = top(b << 3, 5) as u8 + 1;
                bit += 5;
            }
            let f = RawFilter {
                start,
                length,
                kind,
                channels,
            };
            if !out.filter(f) {
                break Stop::Filter;
            }
        }
    };
    *position = bit;
    *repeats = rep;
    Ok(stop)
}

/// Copies `len` bytes to `d` from `dist` bytes before it, as if one byte after the other. May
/// write up to 32 bytes more.
///
/// # Safety
/// `dist` bytes before `d` are readable and `len + 32` bytes from `d` on are writable.
#[inline(always)]
pub(crate) unsafe fn copy_match(d: *mut u8, dist: usize, len: usize) {
    // SAFETY: with the caller's promise, all accesses are inside. Sources of 16-byte steps lie at
    // least 16 bytes back, those of 8-byte steps at least 8, so no step reads what it writes.
    unsafe {
        let s = d.sub(dist).cast_const();
        if dist >= 16 {
            let step = |i: usize| {
                let v = s.add(i).cast::<[u8; 16]>().read_unaligned();
                d.add(i).cast::<[u8; 16]>().write_unaligned(v);
            };
            step(0);
            if len > 16 {
                step(16);
                let mut i = 32;
                while i < len {
                    step(i);
                    step(i + 16);
                    i += 32;
                }
            }
        } else if dist == 1 {
            d.write_bytes(*s, len);
        } else {
            for i in 0..16 {
                *d.add(i) = *s.add(i);
            }
            // The largest multiple of the distance up to 16.
            let back = 16 - 16 % dist;
            let mut i = 16;
            while i < len {
                let v = d.add(i - back).cast::<u64>().read_unaligned();
                d.add(i).cast::<u64>().write_unaligned(v);
                i += 8;
            }
        }
    }
}

/// The window as direct output. `size` positions are used in turn, and [`OUT_PAD`] more bytes
/// follow them for what a round writes past the end.
pub(crate) struct Ring<'a> {
    pub buf: &'a mut [u8],
    pub size: usize,
    /// The farthest a match may reach back. Bytes before that can be overwritten.
    pub dictionary: usize,
    /// Next position, less than `size` except right after a round.
    pub at: usize,
    /// Stop here, at most `size`.
    pub stop: usize,
    /// All positions hold data.
    pub wrapped: bool,
    pub filter: Option<RawFilter>,
}

impl Ring<'_> {
    pub(crate) fn check(&self) {
        assert!(self.stop <= self.size && self.buf.len() >= self.size + OUT_PAD);
        debug_assert!(!self.wrapped || self.dictionary < self.size);
    }

    /// Bytes past the end of the window belong to its beginning.
    pub(crate) fn wrap(&mut self) {
        if self.at >= self.size {
            let over = self.at - self.size;
            self.buf.copy_within(self.size..self.size + over, 0);
            self.at = over;
            self.wrapped = true;
        }
    }

    /// A match whose source is before the start of the buffer, or invalid.
    #[cold]
    #[inline(never)]
    fn around(&mut self, len: usize, dist: usize) -> bool {
        if !self.wrapped || dist > self.dictionary {
            return false;
        }
        let mut from = self.at + self.size - dist;
        for _ in 0..len {
            self.buf[self.at] = self.buf[from];
            self.at += 1;
            from += 1;
            if from == self.size {
                from = 0;
            }
        }
        true
    }
}

impl Out for Ring<'_> {
    #[inline(always)]
    fn full(&mut self) -> bool {
        self.at >= self.stop
    }
    #[inline(always)]
    unsafe fn lits(&mut self, bytes: u32, n: usize) {
        debug_assert!(self.at + 4 <= self.buf.len());
        // SAFETY: `at` was below `stop` at the start of the round and OUT_PAD bytes follow.
        unsafe {
            let d = self.buf.as_mut_ptr().add(self.at);
            d.cast::<u32>().write_unaligned(bytes.to_le());
        }
        self.at += n;
    }
    #[inline(always)]
    unsafe fn copy(&mut self, len: u32, dist: u32) -> bool {
        let (len, dist) = (len as usize, dist as usize);
        debug_assert!(self.at + len + 32 <= self.buf.len());
        // This is also true for a distance of zero.
        if dist.wrapping_sub(1) >= self.at.min(self.dictionary) {
            return dist != 0 && self.around(len, dist);
        }
        // SAFETY: the source begins inside the buffer, and OUT_PAD covers the longest match.
        unsafe { copy_match(self.buf.as_mut_ptr().add(self.at), dist, len) };
        self.at += len;
        true
    }
    fn filter(&mut self, f: RawFilter) -> bool {
        self.filter = Some(f);
        false
    }
}

/// Blocks decoded ahead: literals, and for each match how many of them go before it.
#[derive(Default)]
pub(crate) struct Tokens {
    lits: Vec<u8>,
    n_lits: usize,
    /// Distance in the upper half, then 19 bits of literal count, then 13 of match length.
    seqs: Vec<u64>,
    n_seqs: usize,
    run: usize,
    /// Filters, each with the number of `seqs` before it.
    pub filters: Vec<(usize, RawFilter)>,
    /// Bytes that all of this may take. Blocks that make more are decoded again without it.
    room: usize,
}

const RUN_MAX: usize = (1 << 19) - 1;

impl Tokens {
    /// Gets ready for blocks of `packed` bytes. They usually make 1 to 6 times as much.
    pub(crate) fn clear(&mut self, packed: usize) {
        self.room = (packed * 8 + (256 << 10)).min(24 << 20);
        if self.lits.len() + self.seqs.len() * 8 > self.room {
            (self.lits, self.seqs) = Default::default();
        }
        (self.n_lits, self.n_seqs, self.run) = (0, 0, 0);
        self.filters.clear();
    }

    pub(crate) fn seqs(&self) -> &[u64] {
        &self.seqs[..self.n_seqs]
    }
    /// All literals, with at least 32 more readable bytes.
    pub(crate) fn lits(&self) -> (&[u8], usize) {
        (&self.lits, self.n_lits)
    }

    /// Ends the last run of literals. `false` when there is no more room.
    pub(crate) fn end_run(&mut self) -> bool {
        if self.run > 0 {
            if self.n_seqs == self.seqs.len() {
                return false;
            }
            let run = std::mem::take(&mut self.run);
            self.seqs[self.n_seqs] = (run as u64) << 13;
            self.n_seqs += 1;
        }
        true
    }

    #[cold]
    #[inline(never)]
    fn grow(&mut self) -> bool {
        if self.run + 64 > RUN_CAP {
            self.end_run();
        }
        let (mut lits, mut seqs) = (self.lits.len(), self.seqs.len());
        if self.n_lits + 64 > lits {
            lits = (lits * 2).max(128 << 10);
        }
        if self.n_seqs + 8 > seqs {
            seqs = (seqs * 2).max(16 << 10);
        }
        if lits + seqs * 8 > self.room {
            return true;
        }
        self.lits.resize(lits, 0);
        self.seqs.resize(seqs, 0);
        false
    }
}

impl Out for Tokens {
    #[inline(always)]
    fn full(&mut self) -> bool {
        if self.n_lits + 64 > self.lits.len()
            || self.n_seqs + 8 > self.seqs.len()
            || self.run + 64 > RUN_CAP
        {
            return self.grow();
        }
        false
    }
    #[inline(always)]
    unsafe fn lits(&mut self, bytes: u32, n: usize) {
        debug_assert!(self.n_lits + 4 <= self.lits.len());
        // SAFETY: `full` left 64 bytes and a round adds at most 12.
        unsafe {
            let d = self.lits.as_mut_ptr().add(self.n_lits);
            d.cast::<u32>().write_unaligned(bytes.to_le());
        }
        self.n_lits += n;
        self.run += n;
    }
    #[inline(always)]
    unsafe fn copy(&mut self, len: u32, dist: u32) -> bool {
        debug_assert!(self.n_seqs < self.seqs.len() && len < 1 << 13);
        // SAFETY: `full` left room for 8 entries and a round adds one.
        unsafe {
            *self.seqs.get_unchecked_mut(self.n_seqs) =
                u64::from(dist) << 32 | (self.run as u64) << 13 | u64::from(len);
        }
        self.n_seqs += 1;
        self.run = 0;
        dist != 0
    }
    fn filter(&mut self, f: RawFilter) -> bool {
        self.filters
            .push((self.n_seqs + usize::from(self.run > 0), f));
        self.end_run() && self.filters.len() < 8192
    }
}

/// Performs `t.seqs()[*seq..to]`, whose next literal is `*lit`, until `ring` is full. `false` for
/// an invalid distance.
#[inline(never)]
pub(crate) fn replay(
    t: &Tokens,
    to: usize,
    seq: &mut usize,
    lit: &mut usize,
    rep: &Repeats,
    ring: &mut Ring<'_>,
) -> bool {
    ring.check();
    let (lits, n) = t.lits();
    let mut at = *lit;
    let seqs = &t.seqs()[..to];
    let mut i = *seq;
    let ok = loop {
        if i >= to || ring.at >= ring.stop {
            break true;
        }
        let s = seqs[i];
        let (mut len, mut dist) = (s as u32 & 0x1fff, (s >> 32) as u32);
        let run = (s >> 13) as usize & RUN_MAX;
        assert!(at + run <= n && n + 32 <= lits.len());
        if run <= 16 {
            // SAFETY: 32 bytes follow the literals, and OUT_PAD bytes the stop position.
            unsafe {
                let v = lits.as_ptr().add(at).cast::<[u8; 16]>().read_unaligned();
                let d = ring.buf.as_mut_ptr().add(ring.at);
                d.cast::<[u8; 16]>().write_unaligned(v);
            }
        } else {
            ring.buf[ring.at..ring.at + run].copy_from_slice(&lits[at..at + run]);
        }
        at += run;
        ring.at += run;
        i += 1;
        if len == 0 {
            continue;
        }
        if dist >= UNKNOWN {
            dist = rep.dist[(dist - UNKNOWN) as usize & 3];
        }
        if len == UNKNOWN_LEN {
            len = rep.len;
        }
        // SAFETY: `at` was below `stop`, and the literals left room for a longest match.
        if len > 0 && !unsafe { ring.copy(len, dist) } {
            break false;
        }
    };
    (*seq, *lit) = (i, at);
    ok
}

/// A block can hold eight matches in a byte. Many tasks at once must not keep them all.
#[test]
fn tokens_of_dense_blocks_are_limited() {
    let mut t = Tokens::default();
    for packed in [3 << 20, 24 << 10, 0] {
        t.clear(packed);
        while !t.full() {
            // SAFETY: there is room.
            unsafe { t.copy(2, 1) };
        }
        assert!(t.lits.len() + t.seqs.len() * 8 <= packed * 8 + (256 << 10));
        assert!(t.seqs().len() * 8 >= packed * 3);
    }
}
