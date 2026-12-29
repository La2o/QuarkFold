//! Builds RAR 5 archives that RAR itself would not write. Their files are runs of the letter A.

/// What [`Block::run`] and each [`Block::again`] add.
pub const MATCH: usize = 2 + (7 << 9) + 511;

/// Symbols that have a code: "the last match again", a literal, a filter and the longest match.
const MAIN: [(usize, u8); 4] = [(257, 1), (b'A' as usize, 2), (256, 3), (262 + 43, 3)];

/// A block of compressed data.
#[derive(Default)]
pub struct Block {
    data: Vec<u8>,
    bits: usize,
    tables: bool,
}

impl Block {
    /// The first block of a stream, which has to state the codes.
    pub fn first() -> Self {
        let mut b = Self {
            tables: true,
            ..Self::default()
        };
        // Codes of three bits for the lengths 0 to 3 and for two kinds of runs of zeros.
        for i in 0..20 {
            b.put(if matches!(i, 0..=3 | 18 | 19) { 3 } else { 0 }, 4);
        }
        let mut lengths = [0; 306 + 64 + 16 + 44];
        MAIN.iter().for_each(|&(s, n)| lengths[s] = n);
        // The first distance, low distance and length.
        [306, 370, 386].iter().for_each(|&i| lengths[i] = 1);
        let mut i = 0;
        while i < lengths.len() {
            let zeros = lengths[i..].iter().take_while(|&&n| n == 0).count();
            i += match zeros {
                11.. => {
                    let n = zeros.min(138);
                    b.put(5, 3);
                    b.put(n - 11, 7);
                    n
                }
                3.. => {
                    b.put(4, 3);
                    b.put(zeros - 3, 3);
                    zeros
                }
                _ => {
                    b.put(lengths[i].into(), 3);
                    1
                }
            };
        }
        b
    }

    fn put(&mut self, value: usize, bits: usize) {
        for i in (0..bits).rev() {
            if self.bits.is_multiple_of(8) {
                self.data.push(0);
            }
            let bit = (value >> i & 1) as u8;
            *self.data.last_mut().unwrap() |= bit << (7 - self.bits % 8);
            self.bits += 1;
        }
    }

    pub fn literal(&mut self) {
        self.put(0b10, 2);
    }

    /// The letter before, [`MATCH`] times.
    pub fn run(&mut self) {
        self.put(0b111, 3);
        self.put(511, 9);
        self.put(0, 1);
    }

    /// The match before, `n` times.
    pub fn again(&mut self, n: usize) {
        (0..n).for_each(|_| self.put(0, 1));
    }

    /// A filter for the next `length` bytes, which must be less than 256.
    pub fn filter(&mut self, length: usize) {
        self.put(0b110, 3);
        self.put(0, 2 + 8);
        self.put(length, 2 + 8);
        self.put(3, 3);
    }

    /// A literal without its last bit.
    pub fn half_literal(&mut self) {
        self.put(1, 1);
    }

    pub fn end(self, last: bool) -> Vec<u8> {
        let used = ((self.bits + 7) % 8) as u8;
        let flags = u8::from(self.tables) << 7 | u8::from(last) << 6 | 2 << 3 | used;
        let size = &self.data.len().to_le_bytes()[..3];
        let sum = size.iter().fold(0x5a ^ flags, |a, b| a ^ b);
        [&[flags, sum], size, &self.data[..]].concat()
    }
}

#[derive(Clone)]
pub struct Entry {
    pub name: &'static str,
    pub size: usize,
    pub data: Vec<u8>,
    pub method: u8,
    pub solid: bool,
    /// Has the attribute of a folder, but is stated as a file.
    pub folder: bool,
}

impl Entry {
    pub fn new(name: &'static str, size: usize, data: Vec<u8>) -> Self {
        Self {
            name,
            size,
            data,
            method: 3,
            solid: false,
            folder: false,
        }
    }

    /// Unpacks to one letter and `matches` matches.
    pub fn long(name: &'static str, matches: usize) -> Self {
        let mut b = Block::first();
        b.literal();
        b.run();
        b.again(matches - 1);
        Self::new(name, 1 + matches * MATCH, b.end(true))
    }
}

fn vint(out: &mut Vec<u8>, mut n: usize) {
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn header(out: &mut Vec<u8>, fields: &[usize], name: &str) {
    let mut body = Vec::new();
    fields.iter().for_each(|&f| vint(&mut body, f));
    body.extend(name.as_bytes());
    let mut sized = Vec::new();
    vint(&mut sized, body.len());
    sized.extend(body);
    out.extend(crc32fast::hash(&sized).to_le_bytes());
    out.extend(sized);
}

pub fn archive(solid: bool, entries: &[Entry]) -> Vec<u8> {
    let mut out = b"Rar!\x1a\x07\x01\0".to_vec();
    header(&mut out, &[1, 0, usize::from(solid) << 2], "");
    for e in entries {
        let attributes = if e.folder { 0x10 } else { 0x20 };
        let compression = usize::from(e.solid) << 6 | usize::from(e.method) << 7;
        let (packed, name) = (e.data.len(), e.name.len());
        let fields = [2, 2, packed, 0, e.size, attributes, compression, 0, name];
        header(&mut out, &fields, e.name);
        out.extend(&e.data);
    }
    header(&mut out, &[5, 0, 0], "");
    out
}
