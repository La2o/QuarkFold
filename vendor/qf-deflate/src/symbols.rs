//! The alphabet of Deflate (RFC 1951, 3.2.5) and the symbols of a block.

/// Matches reach back at most this many bytes.
pub const WINDOW: usize = 32 << 10;
/// The longest match.
pub const LONGEST: usize = 258;
/// Bytes, the end of the block and 29 length codes. The last two never occur.
pub const LITERALS: usize = 288;
/// 30 offset codes. The last two never occur.
pub const OFFSETS: usize = 32;
/// The symbol after the last one of a block.
pub const END: usize = 256;
/// Order in which a block header stores the lengths of its first code.
pub const HEADER_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

const fn length_codes() -> ([u8; 259], [u16; 29], [u8; 29]) {
    let (mut slot, mut base, mut extra) = ([0; 259], [0; 29], [0; 29]);
    let (mut s, mut first) = (0, 3);
    while s < 28 {
        let bits = if s < 8 { 0 } else { (s - 4) / 4 };
        base[s] = first as u16;
        extra[s] = bits as u8;
        let mut i = 0;
        while i < 1 << bits && first + i < 259 {
            slot[first + i] = s as u8;
            i += 1;
        }
        first += 1 << bits;
        s += 1;
    }
    // The longest match has a code of its own, without extra bits.
    base[28] = 258;
    slot[258] = 28;
    (slot, base, extra)
}

const fn offset_codes() -> ([u16; 30], [u8; 30]) {
    let (mut base, mut extra) = ([0; 30], [0; 30]);
    let (mut s, mut first) = (0, 1);
    while s < 30 {
        let bits = if s < 4 { 0 } else { (s - 2) / 2 };
        base[s] = first as u16;
        extra[s] = bits as u8;
        first += 1u32 << bits;
        s += 1;
    }
    (base, extra)
}

/// The code of each match length, without the 257 before it.
pub static LENGTH_SLOT: [u8; 259] = length_codes().0;
pub static LENGTH_BASE: [u16; 29] = length_codes().1;
pub static LENGTH_EXTRA: [u8; 29] = length_codes().2;
pub static OFFSET_BASE: [u16; 30] = offset_codes().0;
pub static OFFSET_EXTRA: [u8; 30] = offset_codes().1;

/// The code of each kind of symbol, see `Symbol::kind`.
static CODE_OF_KIND: [u16; 512] = {
    let mut codes = [0; 512];
    let mut i = 0;
    while i < 256 {
        codes[i] = 257 + LENGTH_SLOT[i + 3] as u16;
        codes[256 + i] = i as u16;
        i += 1;
    }
    codes
};

/// The code of an offset from 1 to 32768.
#[inline(always)]
pub fn offset_slot(offset: u32) -> usize {
    let o = offset as usize - 1;
    // Codes from 16 on stand for 128 offsets or more.
    OFFSET_SLOT[if o < 256 { o } else { 256 + (o >> 7 & 255) }] as usize
}

/// The codes of the offsets up to 256, then one for every 128 offsets.
static OFFSET_SLOT: [u8; 512] = {
    let mut slots = [0; 512];
    let mut s = 0;
    while s < 30 {
        let (first, size) = (OFFSET_BASE[s] as usize - 1, 1 << OFFSET_EXTRA[s]);
        let mut o = first;
        while o < first + size {
            slots[if o < 256 { o } else { 256 + (o >> 7) }] = s as u8;
            o += if o < 256 { 1 } else { 128 };
        }
        s += 1;
    }
    slots
};

/// A byte, or a match with its length and offset. From the lowest bit: 15 bits
/// offset - 1, 9 bits length - 3, 5 bits offset code. The highest bit marks a
/// match. A byte has 256 more than itself in place of the length and the last
/// offset code, so that the same tables give the cost of both.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Symbol(u32);

impl Symbol {
    #[inline(always)]
    pub fn literal(byte: u8) -> Self {
        Self(31 << 25 | (256 + byte as u32) << 16)
    }

    #[inline(always)]
    pub fn matched(length: usize, offset: usize) -> Self {
        debug_assert!((3..=LONGEST).contains(&length) && (1..=WINDOW).contains(&offset));
        Self(
            1 << 31
                | (offset_slot(offset as u32) as u32) << 25
                | (length as u32 - 3) << 16
                | (offset as u32 - 1),
        )
    }

    /// The symbol as a number, for places that keep it with something else.
    #[inline(always)]
    pub fn bits(self) -> u32 {
        self.0
    }

    #[inline(always)]
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub fn is_literal(self) -> bool {
        self.0 >> 31 == 0
    }

    #[inline(always)]
    pub fn byte(self) -> usize {
        (self.0 >> 16) as usize & 255
    }

    #[inline(always)]
    pub fn length(self) -> usize {
        self.kind() + 3
    }

    /// The length of a match from 0 on, or 256 and the byte.
    #[inline(always)]
    pub fn kind(self) -> usize {
        (self.0 >> 16 & 0x1ff) as usize
    }

    #[inline(always)]
    pub fn offset(self) -> u32 {
        (self.0 & 0x7fff) + 1
    }

    /// The code of the offset.
    #[inline(always)]
    pub fn slot(self) -> usize {
        (self.0 >> 25 & 31) as usize
    }

    /// The same offset with another length.
    #[inline(always)]
    pub fn with_length(self, length: usize) -> Self {
        Self(self.0 & !(0x1ff << 16) | (length as u32 - 3) << 16)
    }

    /// How many bytes it stands for.
    #[inline(always)]
    pub fn bytes(self) -> usize {
        if self.is_literal() { 1 } else { self.length() }
    }
}

/// How often each code occurs: literals and lengths first, then offsets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Counts(pub [u32; LITERALS + OFFSETS]);

impl Default for Counts {
    fn default() -> Self {
        Self([0; LITERALS + OFFSETS])
    }
}

impl Counts {
    /// Without a branch that depends on the data: a byte also counts for the
    /// last offset code, which never occurs. Four symbols take turns with four
    /// tables of offsets, or each byte would wait for the one before.
    pub fn of(symbols: &[Symbol]) -> Self {
        let mut counts = Self::default();
        let mut offsets = [[0u32; OFFSETS]; 4];
        for four in symbols.chunks(4) {
            for (offsets, s) in offsets.iter_mut().zip(four) {
                counts.0[CODE_OF_KIND[s.kind()] as usize] += 1;
                offsets[s.slot()] += 1;
            }
        }
        for (i, n) in counts.0[LITERALS..LITERALS + 30].iter_mut().enumerate() {
            *n = offsets.iter().map(|o| o[i]).sum();
        }
        counts
    }

    /// The same with the end of the block.
    pub fn of_block(symbols: &[Symbol]) -> Self {
        let mut counts = Self::of(symbols);
        counts.0[END] = 1;
        counts
    }

    pub fn literals(&self) -> &[u32] {
        &self.0[..LITERALS]
    }

    pub fn offsets(&self) -> &[u32] {
        &self.0[LITERALS..LITERALS + 30]
    }

    /// The bits after the codes that say which length or offset is meant.
    pub fn extra_bits(&self) -> u64 {
        let lengths = self.0[257..286].iter().zip(&LENGTH_EXTRA);
        let offsets = self.offsets().iter().zip(&OFFSET_EXTRA);
        lengths
            .chain(offsets)
            .map(|(&n, &b)| n as u64 * b as u64)
            .sum()
    }
}

#[test]
fn every_length_and_offset_has_the_code_of_the_standard() {
    for (length, &s) in LENGTH_SLOT.iter().enumerate().skip(3) {
        let s = s as usize;
        let rest = length - LENGTH_BASE[s] as usize;
        assert!(rest < 1 << LENGTH_EXTRA[s], "{length}");
    }
    // Rows of the table in RFC 1951.
    for (length, code) in [
        (3, 257),
        (10, 264),
        (11, 265),
        (12, 265),
        (130, 280),
        (257, 284),
        (258, 285),
    ] {
        assert_eq!(257 + LENGTH_SLOT[length] as usize, code);
    }
    for offset in 1..=WINDOW as u32 {
        let s = offset_slot(offset);
        assert!(
            offset - (OFFSET_BASE[s] as u32) < 1 << OFFSET_EXTRA[s],
            "{offset}"
        );
        assert_eq!(Symbol::matched(3, offset as usize).offset(), offset);
    }
    for (offset, code) in [(1, 0), (5, 4), (7, 5), (24577, 29), (32768, 29)] {
        assert_eq!(offset_slot(offset), code);
    }
}
