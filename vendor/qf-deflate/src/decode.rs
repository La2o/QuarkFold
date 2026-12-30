//! Decodes Deflate (RFC 1951) in steps, with any split of input and output.
use crate::symbols::*;

/// Bits of the first table for literals and lengths, and for offsets. Longer
/// codes go on in a second table.
const LITERAL_BITS: u32 = 11;
const OFFSET_BITS: u32 = 8;
/// Room for all tables. zlib's `enough` finds at most 2342 and 402 entries for
/// 288 and 32 codes. A power of two spares the check of each access.
const LITERAL_ROOM: usize = 4096;
const OFFSET_ROOM: usize = 512;
/// The fast loop needs this much input for one round, and output for three
/// bytes, a match and what a copy may write behind it.
const FAST_INPUT: usize = 16;
const FAST_OUTPUT: usize = 3 + LONGEST + COPY;
/// Bytes that are copied at once.
const COPY: usize = 16;

/// The data is not valid Deflate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid;

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid Deflate data")
    }
}

impl std::error::Error for Invalid {}

/// Why a step of the decoder ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// All input is used, and the data goes on. At the end of the input this
    /// means that the data is cut off.
    NeedsInput,
    /// The next symbol does not fit into the output.
    NeedsOutput,
    /// The last block has ended.
    Done,
}

/// An entry of a table. From the lowest bit: 8 bits for the number of bits to
/// drop, 4 bits for how many of them are the code itself, then the value. An
/// entry that leads to a second table has the bits of that table instead of
/// the code and its start as the value.
type Entry = u32;
const LITERAL: Entry = 1 << 31;
const SECOND: Entry = 1 << 30;
const BLOCK_END: Entry = 1 << 29;
const BAD: Entry = 1 << 28;

#[inline(always)]
fn drop_bits(e: Entry) -> u32 {
    e & 0xff
}

#[inline(always)]
fn value(e: Entry) -> usize {
    (e >> 12 & 0xffff) as usize
}

/// The value plus the extra bits after the code.
#[inline(always)]
fn with_extra(e: Entry, bits: u64) -> usize {
    let extra = (bits & ((1 << drop_bits(e)) - 1)) >> (e >> 8 & 15);
    value(e) + extra as usize
}

/// The place in a second table for the bits after the first ones.
#[inline(always)]
fn second(e: Entry, bits: u64, first: u32) -> usize {
    value(e) + ((bits >> first) & ((1 << (e >> 8 & 15)) - 1)) as usize
}

fn literal_entry(symbol: usize) -> Entry {
    match symbol {
        0..256 => LITERAL | (symbol as u32) << 12,
        END => BLOCK_END,
        257..286 => (LENGTH_BASE[symbol - 257] as u32) << 12 | LENGTH_EXTRA[symbol - 257] as u32,
        _ => BAD,
    }
}

fn offset_entry(symbol: usize) -> Entry {
    match symbol {
        0..30 => (OFFSET_BASE[symbol] as u32) << 12 | OFFSET_EXTRA[symbol] as u32,
        _ => BAD,
    }
}

/// Fill the tables for codes of these lengths. As in zlib, all codes must be
/// used, except that a lone code of one bit is fine if `lone` says so.
fn build(
    lengths: &[u8],
    first: u32,
    table: &mut [Entry],
    lone: bool,
    entry: fn(usize) -> Entry,
) -> Result<(), Invalid> {
    let mut of_length = [0u32; 16];
    for &l in lengths {
        of_length[l as usize] += 1;
    }
    let used = lengths.len() as u32 - of_length[0];
    of_length[0] = 0;
    let space: u32 = (1..16).map(|l| of_length[l] << (15 - l)).sum();
    if space > 1 << 15
        || space < 1 << 15 && !(lone && (used == 0 || used == 1 && of_length[1] == 1))
    {
        return Err(Invalid);
    }
    let full = 1 << first;
    if space < 1 << 15 {
        table[..full].fill(BAD);
    }
    // Symbols in order of their codes.
    let mut place = [0u32; 17];
    for l in 1..16 {
        place[l + 1] = place[l] + of_length[l];
    }
    let mut sorted = [0u16; LITERALS + OFFSETS];
    for (symbol, &l) in lengths.iter().enumerate().filter(|(_, l)| **l > 0) {
        sorted[place[l as usize] as usize] = symbol as u16;
        place[l as usize] += 1;
    }
    // The code word starts with its highest bit, which is the lowest here.
    let mut word = 0u32;
    let mut end = full;
    let (mut start, mut prefix) = (0, u32::MAX);
    for &symbol in &sorted[..used as usize] {
        let length = lengths[symbol as usize] as u32;
        let e = entry(symbol as usize);
        let e = |bits: u32| e + (bits << 8 | bits);
        if length <= first {
            for slot in table[..full][word as usize..]
                .iter_mut()
                .step_by(1 << length)
            {
                *slot = e(length);
            }
        } else {
            if word % full as u32 != prefix {
                prefix = word % full as u32;
                // Enough bits for all codes that start like this one: those of
                // the next lengths until the space is used up.
                let mut second_bits = length - first;
                let mut left = 1i64 << second_bits;
                loop {
                    left -= of_length[(first + second_bits) as usize] as i64;
                    if left <= 0 || first + second_bits == 15 {
                        break;
                    }
                    second_bits += 1;
                    left <<= 1;
                }
                start = end;
                end += 1 << second_bits;
                if end > table.len() {
                    return Err(Invalid);
                }
                table[prefix as usize] = SECOND | (start as u32) << 12 | second_bits << 8 | first;
            }
            for slot in table[start..end][(word >> first) as usize..]
                .iter_mut()
                .step_by(1 << (length - first))
            {
                *slot = e(length - first);
            }
        }
        of_length[length as usize] -= 1;
        // Add one to the word from its lowest bit, which is the highest here.
        let mut bit = 1 << (length - 1);
        while word & bit != 0 {
            word ^= bit;
            bit >>= 1;
        }
        word |= bit;
    }
    Ok(())
}

/// What comes next in the input.
#[derive(Clone, Copy)]
enum State {
    Block,
    /// The size of a block without compression.
    Size,
    /// That many bytes without compression.
    Raw(usize),
    /// The numbers of codes in the header of a block.
    Counts,
    /// The lengths for the code of the lengths, from this one on.
    First(usize),
    /// The lengths of the codes, from this one on.
    Lengths(usize),
    Symbols,
    Done,
}

/// Decodes one Deflate stream, step by step.
///
/// The output is a slice that the caller owns. Its written part is the history
/// for matches, so the caller keeps at least the last [`WINDOW`] bytes: for a
/// large stream in a small buffer, move them to the front when it is full. Or
/// decode everything at once into one slice of the right size.
pub struct Decoder {
    literals: Box<[Entry; LITERAL_ROOM]>,
    offsets: Box<[Entry; OFFSET_ROOM]>,
    /// Bits that were read ahead, the next one lowest. Those above are zero.
    bits: u64,
    count: u32,
    state: State,
    /// This is the last block.
    last: bool,
    /// The tables are those of the fixed codes.
    fixed: bool,
    /// The lengths of the codes in a header, and how many there are.
    lengths: [u8; LITERALS + OFFSETS],
    literal_count: usize,
    offset_count: usize,
    first_count: usize,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    /// A decoder at the start of a stream.
    pub fn new() -> Self {
        Self {
            literals: Box::new([0; LITERAL_ROOM]),
            offsets: Box::new([0; OFFSET_ROOM]),
            bits: 0,
            count: 0,
            state: State::Block,
            last: false,
            fixed: false,
            lengths: [0; LITERALS + OFFSETS],
            literal_count: 0,
            offset_count: 0,
            first_count: 0,
        }
    }

    /// Start with a new stream.
    pub fn reset(&mut self) {
        (self.bits, self.count, self.last) = (0, 0, false);
        self.state = State::Block;
    }

    /// Decode from input[*used..] to out[*filled..] and move both numbers.
    /// Matches may reach back to out[0]. Bytes behind the new `filled` may
    /// change, too.
    ///
    /// Call it again with more input or output until it returns
    /// [`Status::Done`]. Then `used` is the end of the stream. After an error
    /// only [`Decoder::reset`] helps.
    ///
    /// # Panics
    ///
    /// If `used` or `filled` is greater than the length of its slice.
    pub fn decode(
        &mut self,
        input: &[u8],
        used: &mut usize,
        out: &mut [u8],
        filled: &mut usize,
    ) -> Result<Status, Invalid> {
        assert!(*used <= input.len() && *filled <= out.len());
        let first = *used;
        let status = self.steps(input, used, out, filled)?;
        if status != Status::NeedsInput {
            // Give back whole bytes that were read ahead. Bytes from an
            // earlier call are never among them: they were too few for a step.
            let back = (self.count as usize / 8).min(*used - first);
            *used -= back;
            self.count -= 8 * back as u32;
            self.bits &= (1 << self.count) - 1;
        }
        Ok(status)
    }

    fn steps(
        &mut self,
        input: &[u8],
        used: &mut usize,
        out: &mut [u8],
        filled: &mut usize,
    ) -> Result<Status, Invalid> {
        // A step takes the bits it needs, or none if there are too few.
        macro_rules! take {
            ($count:expr) => {
                match self.take(input, used, $count) {
                    Some(bits) => bits as usize,
                    None => return Ok(Status::NeedsInput),
                }
            };
        }
        loop {
            match self.state {
                State::Done => return Ok(Status::Done),
                State::Block if self.last => {
                    // Ready for the next stream.
                    self.last = false;
                    self.state = State::Done;
                }
                State::Block => {
                    let bits = take!(3);
                    self.last = bits & 1 == 1;
                    self.state = match bits >> 1 {
                        0 => State::Size,
                        1 => {
                            self.use_fixed()?;
                            State::Symbols
                        }
                        2 => State::Counts,
                        _ => return Err(Invalid),
                    };
                }
                State::Size => {
                    let padding = self.count % 8;
                    let bits = take!(padding + 32) >> padding;
                    if bits & 0xffff != !(bits >> 16) & 0xffff {
                        return Err(Invalid);
                    }
                    self.state = State::Raw(bits & 0xffff);
                }
                State::Raw(0) => self.state = State::Block,
                State::Raw(rest) => {
                    if *filled == out.len() {
                        return Ok(Status::NeedsOutput);
                    }
                    // First what was read ahead, then all at once.
                    if self.count > 0 {
                        out[*filled] = take!(8) as u8;
                        *filled += 1;
                        self.state = State::Raw(rest - 1);
                        continue;
                    }
                    let size = rest.min(out.len() - *filled).min(input.len() - *used);
                    if size == 0 {
                        return Ok(Status::NeedsInput);
                    }
                    out[*filled..*filled + size].copy_from_slice(&input[*used..*used + size]);
                    *filled += size;
                    *used += size;
                    self.state = State::Raw(rest - size);
                }
                State::Counts => {
                    let bits = take!(14);
                    self.literal_count = (bits & 31) + 257;
                    self.offset_count = (bits >> 5 & 31) + 1;
                    self.first_count = (bits >> 10) + 4;
                    if self.literal_count > 286 || self.offset_count > 30 {
                        return Err(Invalid);
                    }
                    self.lengths[..19].fill(0);
                    self.state = State::First(0);
                }
                State::First(i) if i < self.first_count => {
                    self.lengths[HEADER_ORDER[i]] = take!(3) as u8;
                    self.state = State::First(i + 1);
                }
                State::First(_) => {
                    // The table for offsets has room for this code until its
                    // own turn comes.
                    self.fixed = false;
                    let entry = |symbol| (symbol as u32) << 12;
                    build(&self.lengths[..19], 7, &mut self.offsets[..], false, entry)?;
                    self.state = State::Lengths(0);
                }
                State::Lengths(i) if i < self.literal_count + self.offset_count => {
                    self.refill(input, used);
                    let e = self.offsets[self.bits as usize & 127];
                    let symbol = value(e);
                    let extra = [2, 3, 7].get(symbol.wrapping_sub(16)).copied().unwrap_or(0);
                    let code = e & 15;
                    let bits = take!(code + extra) >> code;
                    let (length, repeats) = match symbol {
                        16 if i == 0 => return Err(Invalid),
                        16 => (self.lengths[i - 1], 3 + bits),
                        17 => (0, 3 + bits),
                        18 => (0, 11 + bits),
                        _ => (symbol as u8, 1),
                    };
                    if i + repeats > self.literal_count + self.offset_count {
                        return Err(Invalid);
                    }
                    self.lengths[i..i + repeats].fill(length);
                    self.state = State::Lengths(i + repeats);
                }
                State::Lengths(_) => {
                    let (literals, rest) = self.lengths.split_at(self.literal_count);
                    // A block must be able to end.
                    if literals[END] == 0 {
                        return Err(Invalid);
                    }
                    build(
                        literals,
                        LITERAL_BITS,
                        &mut self.literals[..],
                        true,
                        literal_entry,
                    )?;
                    build(
                        &rest[..self.offset_count],
                        OFFSET_BITS,
                        &mut self.offsets[..],
                        true,
                        offset_entry,
                    )?;
                    self.state = State::Symbols;
                }
                State::Symbols => {
                    if self.fast(input, used, out, filled)? {
                        self.state = State::Block;
                        continue;
                    }
                    match self.one(input, used, out, filled)? {
                        None => {}
                        Some(Status::Done) => self.state = State::Block,
                        Some(status) => return Ok(status),
                    }
                }
            }
        }
    }

    fn use_fixed(&mut self) -> Result<(), Invalid> {
        if !self.fixed {
            let codes = crate::huffman::Codes::fixed();
            build(
                &codes.literals,
                LITERAL_BITS,
                &mut self.literals[..],
                false,
                literal_entry,
            )?;
            build(
                &codes.offsets,
                OFFSET_BITS,
                &mut self.offsets[..],
                false,
                offset_entry,
            )?;
            self.fixed = true;
        }
        Ok(())
    }

    /// The numbers of literal and offset codes of the current block, if it has
    /// described its own.
    #[cfg(test)]
    pub(crate) fn described(&self) -> Option<(usize, usize)> {
        let used = |lengths: &[u8]| lengths.iter().filter(|&&l| l > 0).count();
        let (literals, rest) = self.lengths.split_at(self.literal_count);
        (matches!(self.state, State::Symbols) && !self.fixed)
            .then(|| (used(literals), used(&rest[..self.offset_count])))
    }

    /// Read ahead at least 56 bits, or to the end of the input.
    #[inline(always)]
    fn refill(&mut self, input: &[u8], used: &mut usize) {
        while self.count < 56 {
            let Some(&byte) = input.get(*used) else { break };
            self.bits |= (byte as u64) << self.count;
            self.count += 8;
            *used += 1;
        }
    }

    #[inline(always)]
    fn take(&mut self, input: &[u8], used: &mut usize, count: u32) -> Option<u64> {
        if self.count < count {
            self.refill(input, used);
            if self.count < count {
                return None;
            }
        }
        let bits = self.bits & ((1 << count) - 1);
        self.bits >>= count;
        self.count -= count;
        Some(bits)
    }

    /// Decode one symbol with all checks. `None` means that it is done. The end
    /// of the block is `Status::Done`. In other cases nothing has changed.
    fn one(
        &mut self,
        input: &[u8],
        used: &mut usize,
        out: &mut [u8],
        filled: &mut usize,
    ) -> Result<Option<Status>, Invalid> {
        self.refill(input, used);
        // A whole symbol has at most 48 bits.
        let mut bits = self.bits;
        let mut taken = 0;
        let mut look_up = |table: &[Entry], first: u32| {
            let mut e = table[(bits & ((1 << first) - 1)) as usize];
            if e & SECOND != 0 {
                e = table[second(e, bits, first)];
                bits >>= first;
                taken += first;
            }
            let value = with_extra(e, bits);
            bits >>= drop_bits(e);
            taken += drop_bits(e);
            (e, value, taken)
        };
        let (e, length, needed) = look_up(&self.literals[..], LITERAL_BITS);
        // Unread bits look like zeros. If a code reaches into them, it is
        // unknown, valid or not.
        let short = Ok(Some(Status::NeedsInput));
        if needed > self.count {
            return short;
        }
        if e & BAD != 0 {
            return if self.count == 0 { short } else { Err(Invalid) };
        }
        if e & BLOCK_END != 0 {
            self.bits >>= needed;
            self.count -= needed;
            return Ok(Some(Status::Done));
        }
        let room = out.len() - *filled;
        if e & LITERAL != 0 {
            if room == 0 {
                return Ok(Some(Status::NeedsOutput));
            }
            out[*filled] = length as u8;
            *filled += 1;
        } else {
            if room < length {
                return Ok(Some(Status::NeedsOutput));
            }
            let before = needed;
            let (e, offset, needed) = look_up(&self.offsets[..], OFFSET_BITS);
            if needed > self.count {
                return short;
            }
            if e & BAD != 0 {
                return if self.count == before {
                    short
                } else {
                    Err(Invalid)
                };
            }
            if offset > *filled {
                return Err(Invalid);
            }
            for i in *filled..*filled + length {
                out[i] = out[i - offset];
            }
            *filled += length;
        }
        self.bits >>= taken;
        self.count -= taken;
        Ok(None)
    }

    /// Decode symbols while there is plenty of input and output. True at the
    /// end of the block.
    fn fast(
        &mut self,
        input: &[u8],
        used: &mut usize,
        out: &mut [u8],
        filled: &mut usize,
    ) -> Result<bool, Invalid> {
        let (mut bits, mut count, mut from, mut to) = (self.bits, self.count, *used, *filled);
        let (literals, offsets) = (&*self.literals, &*self.offsets);
        let mut ended = false;
        // Bits above `count` may be set already, to what follows in the input.
        macro_rules! refill {
            () => {
                bits |= u64::from_le_bytes(input[from..from + 8].try_into().unwrap()) << count;
                from += (63 - count) as usize / 8;
                count |= 56;
            };
        }
        macro_rules! drop {
            ($count:expr) => {
                bits >>= $count;
                count -= $count;
            };
        }
        while from + FAST_INPUT <= input.len() && to + FAST_OUTPUT <= out.len() {
            refill!();
            let mut e = literals[bits as usize % (1 << LITERAL_BITS)];
            // Up to three bytes with codes of at most 11 bits.
            let mut room = 3;
            while e & LITERAL != 0 && room > 0 {
                drop!(drop_bits(e));
                out[to] = value(e) as u8;
                to += 1;
                room -= 1;
                e = literals[bits as usize % (1 << LITERAL_BITS)];
            }
            if room == 0 {
                continue;
            }
            // At least 34 bits are left, a length needs at most 20.
            if e & (SECOND | BLOCK_END | BAD) != 0 {
                if e & SECOND != 0 {
                    e = literals[second(e, bits, LITERAL_BITS) % LITERAL_ROOM];
                    drop!(LITERAL_BITS);
                    if e & LITERAL != 0 {
                        drop!(drop_bits(e));
                        out[to] = value(e) as u8;
                        to += 1;
                        continue;
                    }
                }
                if e & BLOCK_END != 0 {
                    drop!(drop_bits(e));
                    ended = true;
                    break;
                }
                if e & BAD != 0 {
                    return Err(Invalid);
                }
            }
            let length = with_extra(e, bits);
            drop!(drop_bits(e));
            if count < 28 {
                refill!();
            }
            let mut e = offsets[bits as usize % (1 << OFFSET_BITS)];
            if e & (SECOND | BAD) != 0 {
                if e & SECOND != 0 {
                    e = offsets[second(e, bits, OFFSET_BITS) % OFFSET_ROOM];
                    drop!(OFFSET_BITS);
                }
                if e & BAD != 0 {
                    return Err(Invalid);
                }
            }
            let offset = with_extra(e, bits);
            drop!(drop_bits(e));
            if offset > to {
                return Err(Invalid);
            }
            copy(out, to, offset, length);
            to += length;
        }
        self.bits = bits & (u64::MAX >> 1 >> (63 - count));
        (self.count, *used, *filled) = (count, from, to);
        Ok(ended)
    }
}

/// Copy a match. May write up to `COPY` bytes more than its length.
#[inline(always)]
fn copy(out: &mut [u8], to: usize, offset: usize, length: usize) {
    let end = to + length;
    if offset >= COPY {
        let mut to = to;
        while to < end {
            let chunk: [u8; COPY] = out[to - offset..to - offset + COPY].try_into().unwrap();
            out[to..to + COPY].copy_from_slice(&chunk);
            to += COPY;
        }
    } else if offset == 1 {
        let byte = out[to - 1];
        out[to..end].fill(byte);
    } else {
        for i in to..end {
            out[i] = out[i - offset];
        }
    }
}
