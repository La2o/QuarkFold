//! Writes symbols as blocks of Deflate (RFC 1951).
use crate::{bits::BitWriter, huffman::*, symbols::*};

/// The most bytes of a block without compression.
const STORED: usize = 65535;

pub struct Blocks<'a> {
    bits: BitWriter,
    out: &'a mut Vec<u8>,
}

impl<'a> Blocks<'a> {
    /// Append blocks to `out`.
    pub fn new(out: &'a mut Vec<u8>) -> Self {
        Self {
            bits: BitWriter::default(),
            out,
        }
    }

    /// Fill the last byte.
    pub fn finish(mut self) {
        self.bits.align(self.out);
    }

    /// Go on at the start of a byte by an empty block without compression.
    pub fn finish_piece(mut self) {
        self.stored(&[], false);
    }

    fn stored(&mut self, raw: &[u8], last: bool) {
        let mut rest = raw;
        loop {
            let (now, later) = rest.split_at(rest.len().min(STORED));
            self.bits.put(u64::from(last && later.is_empty()), 3);
            self.bits.align(self.out);
            let size = now.len() as u16;
            self.out.extend_from_slice(&size.to_le_bytes());
            self.out.extend_from_slice(&(!size).to_le_bytes());
            self.out.extend_from_slice(now);
            if later.is_empty() {
                break;
            }
            rest = later;
        }
    }

    /// Append one block for these symbols, which have these counts and stand for
    /// the bytes `raw`, in the smallest of the three forms.
    pub fn add(&mut self, symbols: &[Symbol], counts: &Counts, raw: &[u8], last: bool) {
        let mut counts = *counts;
        counts.0[END] = 1;
        let sized = |codes: Codes| {
            let header = Header::new(&codes);
            (header.bits + codes.bits(&counts), codes, header)
        };
        let mut best = sized(Codes::new(&counts));
        for tolerance in [1, 3] {
            let other = sized(Codes::new(&smooth(&counts, tolerance)));
            if other.0 < best.0 {
                best = other;
            }
        }
        let (size, mut codes, header) = best;
        let fixed = Codes::fixed();
        let fixed_size = 3 + fixed.bits(&counts);
        let stored_size = 8 * raw.len() as u64 + 40 * raw.len().div_ceil(STORED).max(1) as u64;
        if stored_size <= size.min(fixed_size) {
            return self.stored(raw, last);
        }
        let mut at = self.out.len();
        self.out
            .resize(at + (size.min(fixed_size) / 8) as usize + 16, 0);
        let mut put = |value: u64, count: u32| {
            self.bits.put(value, count);
            self.bits.flush(self.out, &mut at);
        };
        if fixed_size <= size {
            put(u64::from(last) | 1 << 1, 3);
            codes = fixed;
        } else {
            put(u64::from(last) | 2 << 1, 3);
            header.write(&mut put);
        }
        self.symbols(symbols, &codes, &mut at);
        self.out.truncate(at);
    }

    fn symbols(&mut self, symbols: &[Symbol], codes: &Codes, at: &mut usize) {
        // Each entry has the bits to write and their number. For a length the
        // extra bits are in it.
        let mut words_of = [0u16; LITERALS];
        words(&codes.literals, &mut words_of);
        let mut bytes = [(0u32, 0u32); 256];
        for (entry, (&word, &bits)) in bytes.iter_mut().zip(words_of.iter().zip(&codes.literals)) {
            *entry = (word as u32, bits as u32);
        }
        let mut lengths = [(0u32, 0u32); 512];
        for length in 3..=LONGEST {
            let s = LENGTH_SLOT[length] as usize;
            let bits = codes.literals[257 + s] as u32;
            let extra = (length - LENGTH_BASE[s] as usize) as u32;
            lengths[length] = (
                words_of[257 + s] as u32 | extra << bits,
                bits + LENGTH_EXTRA[s] as u32,
            );
        }
        let end = (words_of[END] as u64, codes.literals[END] as u32);
        let mut offsets = [0u16; OFFSETS];
        words(&codes.offsets, &mut offsets);

        let mut i = 0;
        while let Some(&s) = symbols.get(i) {
            i += 1;
            if s.is_literal() {
                let (word, bits) = bytes[s.byte()];
                self.bits.put(word as u64, bits);
                // Three codes of 15 bits fit between two flushes.
                for _ in 0..2 {
                    if let Some(s) = symbols.get(i).filter(|s| s.is_literal()) {
                        let (word, bits) = bytes[s.byte()];
                        self.bits.put(word as u64, bits);
                        i += 1;
                    }
                }
            } else {
                // At most 20 and 28 bits.
                let (word, bits) = lengths[s.length()];
                self.bits.put(word as u64, bits);
                let slot = s.slot();
                let bits = codes.offsets[slot] as u32;
                let extra = s.offset() - OFFSET_BASE[slot] as u32;
                self.bits.put(
                    offsets[slot] as u64 | (extra as u64) << bits,
                    bits + OFFSET_EXTRA[slot] as u32,
                );
            }
            self.bits.flush(self.out, at);
        }
        self.bits.put(end.0, end.1);
        self.bits.flush(self.out, at);
    }
}
