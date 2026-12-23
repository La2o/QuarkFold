//! Numeric rows: share literal fragments and pack columns as unsigned values,
//! residuals from a linear trend, or residuals from a neighboring column's trend.
use super::{invalid, take};
use std::io;

const MAX_ROWS: usize = 8192;
const MAX_COLUMNS: usize = 32;
const MAX_LINE: usize = 4096;
const MIN_ROWS: usize = 4;

#[derive(Default)]
struct Row<'a> {
    literals: Vec<&'a [u8]>,
    widths: Vec<u8>,
    values: Vec<u64>,
}

impl<'a> Row<'a> {
    fn parse(&mut self, line: &'a [u8]) -> bool {
        self.literals.clear();
        self.widths.clear();
        self.values.clear();
        if line.len() > MAX_LINE || !line.ends_with(b"\n") {
            return false;
        }
        let mut pos = 0;
        let mut literal = 0;
        while pos < line.len() {
            if !line[pos].is_ascii_digit() {
                pos += 1;
                continue;
            }
            if self.values.len() == MAX_COLUMNS {
                return false;
            }
            self.literals.push(&line[literal..pos]);
            let start = pos;
            let mut value = 0u64;
            while pos < line.len() && line[pos].is_ascii_digit() {
                if pos - start == 18 {
                    return false;
                }
                value = value * 10 + u64::from(line[pos] - b'0');
                pos += 1;
            }
            let width = pos - start;
            self.widths.push(if width > 1 && line[start] == b'0' {
                width as u8
            } else {
                0
            });
            self.values.push(value);
            literal = pos;
        }
        self.literals.push(&line[literal..]);
        !self.values.is_empty()
    }
}

// A fixed-width field may alternate between e.g. "0042" and "1234".
// Infer padding only when it reproduces every earlier field byte-for-byte.
fn compatible(widths: &[u8], columns: &[Vec<u64>], next: &Row<'_>) -> bool {
    widths.iter().copied().enumerate().all(|(i, width)| {
        let incoming = next.widths[i];
        match (width, incoming) {
            (a, b) if a == b => true,
            (0, b) => {
                let lower = 10u64.pow(u32::from(b) - 1);
                columns[i].iter().all(|&v| v >= lower)
            }
            (a, 0) => next.values[i] >= 10u64.pow(u32::from(a) - 1),
            _ => false,
        }
    })
}

// Look for a repeated numeric layout before scanning the entire block.
pub(super) fn promising(data: &[u8], best: usize) -> bool {
    if data.len() < 32768 {
        return true;
    }
    let mut first = Row::default();
    let mut next = Row::default();
    for part in data.chunks(data.len().div_ceil(3)) {
        let s = &part[..part.len().min(8192)];
        if s.iter().filter(|b| b.is_ascii_digit()).count() < s.len() / 12 {
            continue;
        }
        let mut run = 0;
        for line in s.split_inclusive(|&b| b == b'\n').take(32) {
            if !next.parse(line) {
                run = 0;
                continue;
            }
            if run > 0 && first.literals == next.literals {
                run += 1;
                if run >= MIN_ROWS {
                    // Repeating punctuation alone is not enough. Skip a full
                    // row pass if the probe cannot approach the existing ratio.
                    if let Some(sample) = encode(s)
                        && sample.len() as u64 * (data.len() as u64)
                            < best as u64 * s.len() as u64 * 2
                    {
                        return true;
                    }
                    break;
                }
            } else {
                run = 1;
                std::mem::swap(&mut first, &mut next);
            }
        }
    }
    false
}

pub(super) fn encode(data: &[u8]) -> Option<Vec<u8>> {
    // Cheap rejection for binary files and data without substantial records.
    let probe = &data[..data.len().min(8192)];
    if probe.contains(&0) && probe.iter().filter(|c| c.is_ascii_digit()).count() < probe.len() / 10
    {
        return None;
    }
    if !data.contains(&b'\n') {
        return None;
    }
    let mut result = Vec::new();
    // Only complete lines can form a row. An unterminated tail is included
    // in the final literal along with any unmatched lines.
    let mut lines = memchr::memchr_iter(b'\n', data)
        .scan(0, |start, end| {
            let line = &data[*start..=end];
            *start = end + 1;
            Some(line)
        })
        .peekable();
    let mut start = 0;
    let mut raw = 0;
    let mut first = Row::default();
    let mut next = Row::default();
    let mut columns: Vec<Vec<u64>> = (0..MAX_COLUMNS).map(|_| Vec::new()).collect();
    while let Some(line) = lines.next() {
        let begin = start;
        start += line.len();
        if !first.parse(line) {
            continue;
        }
        let fields = first.values.len();
        for (col, &v) in columns.iter_mut().zip(&first.values) {
            col.clear();
            col.push(v);
        }
        while columns[0].len() < MAX_ROWS {
            let Some(&candidate) = lines.peek() else {
                break;
            };
            if !next.parse(candidate)
                || next.literals != first.literals
                || !compatible(&first.widths, &columns, &next)
            {
                break;
            }
            lines.next();
            start += candidate.len();
            for (pad, &incoming) in first.widths.iter_mut().zip(&next.widths) {
                *pad = incoming.max(*pad);
            }
            for (col, &v) in columns.iter_mut().zip(&next.values) {
                col.push(v);
            }
        }
        if columns[0].len() < MIN_ROWS {
            continue;
        }
        let before = result.len();
        literal(&mut result, &data[raw..begin]);
        result.push(fields as u8);
        result.extend_from_slice(&(columns[0].len() as u16).to_le_bytes());
        for frag in &first.literals {
            result.extend_from_slice(&(frag.len() as u16).to_le_bytes());
            result.extend_from_slice(frag);
        }
        for (i, &width) in first.widths.iter().enumerate() {
            result.push(width);
            let left = i.checked_sub(1).map(|k| columns[k].as_slice());
            pack(&columns[i], left, &mut result);
        }
        if result.len() - before < start - raw {
            raw = start;
        } else {
            result.truncate(before);
        }
    }
    if raw == 0 {
        return None;
    }
    literal(&mut result, &data[raw..]);
    Some(result)
}

// If the rows barely shrank, wrapping a uniform table often repeats
// the same work as the text search. Look for changes in digit density
// that suggest headers, prose or unrelated records between tables.
pub(super) fn worth_wrapping(data: &[u8], encoded: usize) -> bool {
    if encoded * 4 <= data.len() * 3 {
        return true;
    }
    if data.len() < 4096 {
        return false;
    }
    let mut low = 1024;
    let mut high = 0;
    for i in [1, 3, 5, 7] {
        let pos = (data.len() - 1024) * i / 8;
        let digits = data[pos..pos + 1024]
            .iter()
            .filter(|b| b.is_ascii_digit())
            .count();
        low = low.min(digits);
        high = high.max(digits);
    }
    high - low >= 256
}

/// Try compressing a row stream, counting its decoded-length prefix.
pub(super) fn pack_smaller(data: &[u8], best: usize) -> io::Result<Option<Vec<u8>>> {
    let mut packed = Vec::with_capacity(zstd::zstd_safe::compress_bound(data.len()) + 4);
    zstd::bulk::Compressor::new(1)?.compress_to_buffer(data, &mut packed)?;
    if packed.len() + 4 >= best {
        return Ok(None);
    }
    packed.splice(..0, (data.len() as u32).to_le_bytes());
    Ok(Some(packed))
}

fn literal(out: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        out.push(0);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }
}

// The highest bit set anywhere is the highest bit of the largest value.
// OR reduces without branching and lets us score predictors without allocating.
fn bits(values: impl Iterator<Item = u64>) -> u8 {
    (64 - values.fold(0u64, |all, v| all | v).leading_zeros()) as u8
}

fn residuals<'a>(
    values: &'a [u64],
    left: Option<&'a [u64]>,
    (base, step): (u64, u64),
) -> impl Iterator<Item = u64> + 'a {
    values.iter().enumerate().map(move |(i, &value)| {
        let prediction = base.wrapping_add(step.wrapping_mul(i as u64));
        let relative = value.wrapping_sub(left.map_or(0, |column| column[i]));
        let delta = relative.wrapping_sub(prediction) as i64;
        ((delta << 1) ^ (delta >> 63)) as u64
    })
}

fn pack(values: &[u64], left: Option<&[u64]>, out: &mut Vec<u8>) {
    let mut width = bits(values.iter().copied());
    let mut mode = 0;
    let mut model = (0u64, 0u64);
    let mut cost = (values.len() * width as usize).div_ceil(8);
    // Fit either the column itself or its distance from the column on the left.
    for kind in 1..=2 {
        if cost <= 16 || (kind == 2 && left.is_none()) {
            break;
        }
        let neighbor = if kind == 2 { left } else { None };
        let relative = |i: usize| values[i].wrapping_sub(neighbor.map_or(0, |column| column[i]));
        let base = relative(0);
        let step = relative(1).wrapping_sub(base);
        let b = bits(residuals(values, neighbor, (base, step)));
        let size = 16 + (values.len() * b as usize).div_ceil(8);
        if size < cost {
            cost = size;
            width = b;
            model = (base, step);
            mode = kind;
        }
    }
    out.extend_from_slice(&[mode, width]);
    if mode != 0 {
        out.extend_from_slice(&model.0.to_le_bytes());
        out.extend_from_slice(&model.1.to_le_bytes());
    }
    if width == 0 {
        return;
    }
    out.reserve(cost - if mode == 0 { 0 } else { 16 });
    if mode == 0 {
        append_bits(values.iter().copied(), width, out);
    } else {
        let neighbor = if mode == 2 { left } else { None };
        append_bits(residuals(values, neighbor, model), width, out);
    }
}

fn append_bits(values: impl Iterator<Item = u64>, width: u8, out: &mut Vec<u8>) {
    let mut acc = 0u128;
    let mut used = 0;
    for v in values {
        acc |= (v as u128) << used;
        used += width;
        while used >= 8 {
            out.push(acc as u8);
            acc >>= 8;
            used -= 8;
        }
    }
    if used != 0 {
        out.push(acc as u8);
    }
}

fn bytes<'a>(input: &mut &'a [u8], n: usize) -> io::Result<&'a [u8]> {
    input.split_off(..n).ok_or_else(invalid)
}

fn unpack(input: &mut &[u8], count: usize, left: Option<&[u64]>) -> io::Result<Vec<u64>> {
    let [mode, width] = take(input)?;
    if mode > 2 || width > 64 || (mode == 2 && left.is_none()) {
        return Err(invalid());
    }
    let (base, step) = if mode != 0 {
        (
            u64::from_le_bytes(take(input)?),
            u64::from_le_bytes(take(input)?),
        )
    } else {
        (0, 0)
    };
    let mut values = Vec::with_capacity(count);
    let bits = usize::from(width) * count;
    let data = bytes(input, bits.div_ceil(8))?;
    if !bits.is_multiple_of(8) && data[data.len() - 1] >> (bits % 8) != 0 {
        return Err(invalid());
    }
    // A field can straddle at most nine bytes. Read a complete word for
    // common widths and handle the last short read without crossing columns.
    let mask = ((1u128 << width) - 1) as u64;
    for i in 0..count {
        let bit = i * usize::from(width);
        let shift = bit % 8;
        let rest = &data[bit / 8..];
        let v = if width == 0 {
            0
        } else if width <= 57
            && let Some(word) = rest.first_chunk::<8>()
        {
            (u64::from_le_bytes(*word) >> shift) & mask
        } else {
            let mut word = [0; 16];
            let n = rest.len().min(9);
            word[..n].copy_from_slice(&rest[..n]);
            (u128::from_le_bytes(word) >> shift) as u64 & mask
        };
        let value = if mode == 0 {
            v
        } else {
            let delta = (v >> 1) ^ 0u64.wrapping_sub(v & 1);
            base.wrapping_add(step.wrapping_mul(i as u64))
                .wrapping_add(delta)
                .wrapping_add(if mode == 2 { left.unwrap()[i] } else { 0 })
        };
        if value >= 1_000_000_000_000_000_000 {
            return Err(invalid());
        }
        values.push(value);
    }
    Ok(values)
}

const DIGITS: [[u8; 2]; 100] = {
    let mut table = [[0; 2]; 100];
    let mut i = 0;
    while i < 100 {
        table[i] = [b'0' + i as u8 / 10, b'0' + i as u8 % 10];
        i += 1;
    }
    table
};

// unpack limits values and padding to 18 digits. Take four digits per
// division on long values, then use the same digit pairs for the leading group.
fn decimal(out: &mut Vec<u8>, mut v: u64, pad: usize) {
    if v < 100 && pad <= 2 {
        if v < 10 && pad < 2 {
            out.push(b'0' + v as u8);
        } else {
            out.extend_from_slice(&DIGITS[v as usize]);
        }
        return;
    }
    let mut buf = [b'0'; 18];
    let mut p = 18;
    while v >= 10_000 {
        p -= 4;
        let group = (v % 10_000) as usize;
        v /= 10_000;
        buf[p..p + 2].copy_from_slice(&DIGITS[group / 100]);
        buf[p + 2..p + 4].copy_from_slice(&DIGITS[group % 100]);
    }
    if v >= 100 {
        p -= 2;
        buf[p..p + 2].copy_from_slice(&DIGITS[(v % 100) as usize]);
        v /= 100;
    }
    p -= 2;
    buf[p..p + 2].copy_from_slice(&DIGITS[v as usize]);
    p += usize::from(v < 10);
    out.extend_from_slice(&buf[p.min(18 - pad)..]);
}

// CSV, TSV and decimal separators usually need a single byte.
fn fragment(out: &mut Vec<u8>, bytes: &[u8]) {
    match bytes {
        [] => (),
        &[byte] => out.push(byte),
        _ => out.extend_from_slice(bytes),
    }
}

#[cfg(test)]
pub(super) fn decode(input: &[u8], len: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    decode_into(input, len, &mut out)?;
    Ok(out)
}

pub(super) fn decode_into(mut input: &[u8], len: usize, out: &mut Vec<u8>) -> io::Result<()> {
    out.clear();
    out.reserve_exact(len);
    while !input.is_empty() {
        let [tag] = take(&mut input)?;
        let fields = tag as usize;
        let remaining = len - out.len();
        if fields == 0 {
            let n = u32::from_le_bytes(take(&mut input)?) as usize;
            if n == 0 || n > remaining {
                return Err(invalid());
            }
            out.extend_from_slice(bytes(&mut input, n)?);
            continue;
        }
        let count = u16::from_le_bytes(take(&mut input)?) as usize;
        if fields > MAX_COLUMNS
            || !(MIN_ROWS..=MAX_ROWS).contains(&count)
            || fields * count > remaining
        {
            return Err(invalid());
        }
        let mut fragments = Vec::new();
        let mut fixed = 0;
        for _ in 0..=fields {
            let n = u16::from_le_bytes(take(&mut input)?) as usize;
            fixed += n;
            if fixed > MAX_LINE || fixed + fields > remaining / count {
                return Err(invalid());
            }
            fragments.push(bytes(&mut input, n)?);
        }
        let mut cols: Vec<(usize, Vec<u64>)> = Vec::new();
        for _ in 0..fields {
            let [pad] = take(&mut input)?;
            if pad > 18 {
                return Err(invalid());
            }
            let left = cols.last().map(|(_, v)| v.as_slice());
            cols.push((pad as usize, unpack(&mut input, count, left)?));
        }
        for row in 0..count {
            for (i, (pad, col)) in cols.iter().enumerate() {
                fragment(out, fragments[i]);
                decimal(out, col[row], *pad);
            }
            fragment(out, fragments[fields]);
            if out.len() > len {
                return Err(invalid());
            }
        }
    }
    if out.len() != len {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapping_probe_keeps_mixed_tables_and_partial_tails() -> io::Result<()> {
        let mut raw = b"123,1234\n".repeat(2048);
        assert!(!worth_wrapping(&raw, raw.len()));
        assert!(worth_wrapping(&raw, raw.len() / 2));
        raw[..4096].fill(b'a');
        raw.extend_from_slice(b"incomplete,123");
        assert!(worth_wrapping(&raw, raw.len()));
        let data = encode(&raw).unwrap();
        assert_eq!(decode(&data, raw.len())?, raw);
        Ok(())
    }

    #[test]
    fn recycled_rows_replace_the_previous_output() -> io::Result<()> {
        let raw = b"sensor,00123\n".repeat(128);
        let rows = encode(&raw).unwrap();
        let mut out = vec![0xff; raw.len() * 2];
        let ptr = out.as_ptr();
        decode_into(&rows, raw.len(), &mut out)?;
        assert_eq!(out.as_ptr(), ptr);
        assert_eq!(out, raw);
        assert!(decode_into(&rows, raw.len() - 1, &mut out).is_err());
        decode_into(&rows, raw.len(), &mut out)?;
        assert_eq!(out, raw);
        Ok(())
    }

    #[test]
    fn decimal_groups_and_separators_round_trip() {
        let mut raw = String::new();
        for n in 0..200 {
            // Exercise one-byte separators, an empty prefix, internal zero
            // groups and all short values with and without padding.
            let wide = 100_000_000_000_000_000u64 + n * 100_000_001;
            raw.push_str(&format!("{n},{n:02}\t{wide} :: {n:018}\r\n"));
        }
        let encoded = encode(raw.as_bytes()).unwrap();
        assert_eq!(decode(&encoded, raw.len()).unwrap(), raw.as_bytes());
    }

    #[test]
    fn decimal_boundaries_and_padding() {
        for width in 0..=18 {
            for digits in 0..18 {
                let power = 10u64.pow(digits);
                for v in [power - 1, power, power + 1, power * 10 - 1] {
                    let mut out = Vec::new();
                    decimal(&mut out, v, width);
                    assert_eq!(out, format!("{v:0width$}").as_bytes());
                }
            }
        }
    }

    #[test]
    fn unpack_every_width_checks_padding_and_column_boundaries() {
        for width in 0..=64u8 {
            let count = 19;
            let bits = count * usize::from(width);
            let mut wire = vec![0, width];
            wire.resize(2 + bits.div_ceil(8), 0);
            let mut expected = Vec::new();
            for i in 0..count {
                let v = (123456789012345678u64 ^ i as u64) & ((1u128 << width) - 1) as u64;
                expected.push(v);
                for k in 0..usize::from(width) {
                    let bit = i * usize::from(width) + k;
                    wire[2 + bit / 8] |= ((v >> k) as u8 & 1) << (bit % 8);
                }
            }
            assert!(unpack(&mut &wire[..wire.len() - 1], count, None).is_err());
            wire.push(0xff);
            let mut input = wire.as_slice();
            assert_eq!(unpack(&mut input, count, None).unwrap(), expected);
            assert_eq!(input, [0xff]);
            if !bits.is_multiple_of(8) {
                wire[1 + bits.div_ceil(8)] |= 0x80;
                assert!(unpack(&mut wire.as_slice(), count, None).is_err());
            }
        }
    }

    #[test]
    fn mixed_padding_is_lossless() {
        let mut raw = Vec::new();
        for i in 0..100 {
            let value = if i % 2 == 0 { 1234 } else { i };
            raw.extend_from_slice(format!("sequence={i} id={value:04}\n").as_bytes());
        }
        raw.extend_from_slice(b"sequence=100 id=5\nsequence=101 id=00005\n");
        let encoded = encode(&raw).unwrap();
        assert_eq!(u16::from_le_bytes([encoded[1], encoded[2]]), 100);
        assert_eq!(decode(&encoded, raw.len()).unwrap(), raw);
    }
    #[test]
    fn relative_residuals_preserve_the_v6_layout() {
        let left = [0, 9_999_999, 0, 9_999_999, 0, 9_999_999, 0, 9_999_999];
        // The differences follow 1,000,000 - i, except +1 then -1 at i=2,3.
        let values = [
            1_000_000, 10_999_998, 999_999, 10_999_995, 999_996, 10_999_994, 999_994, 10_999_992,
        ];
        let mut packed = Vec::new();
        pack(&values, Some(&left), &mut packed);
        let mut expected = vec![2, 2];
        expected.extend_from_slice(&1_000_000u64.to_le_bytes());
        expected.extend_from_slice(&(-1i64).to_le_bytes());
        expected.extend_from_slice(&[0b0110_0000, 0]);
        assert_eq!(packed, expected);
    }

    #[test]
    fn predictor_modes_and_bit_boundaries() {
        let left: Vec<u64> = (0..513).map(|i| i * i * 7).collect();
        for (values, mode) in [
            (left.iter().map(|v| v + 100).collect::<Vec<_>>(), 2),
            ((0..513).map(|i| 999_999 - i * 9).collect(), 1),
            (vec![0; 513], 0),
            ((0..513).map(|i| [2, 1, 3][i % 3]).collect(), 0),
            (
                (0..513)
                    .map(|i| [0, 999_999_999_999_999_999, 6][i % 3])
                    .collect(),
                0,
            ),
        ] {
            let mut out = Vec::new();
            pack(&values, Some(&left), &mut out);
            assert_eq!(out[0], mode);
            let mut input = out.as_slice();
            assert_eq!(
                unpack(&mut input, values.len(), Some(&left)).unwrap(),
                values
            );
            assert!(input.is_empty());
        }
    }

    #[test]
    fn fragments_boundaries_and_truncation() {
        let mut raw = Vec::new();
        for group in 0..3 {
            raw.extend_from_slice(b"invalid line 12345678901234567890\n");
            for i in 0..70 {
                raw.extend_from_slice(format!("r{group} v={i:05} id={} a=000\n", i * i).as_bytes());
            }
        }
        raw.extend_from_slice(b"partial");
        let encoded = encode(&raw).unwrap();
        assert_eq!(decode(&encoded, raw.len()).unwrap(), raw);
        for n in 0..encoded.len() {
            assert!(decode(&encoded[..n], raw.len()).is_err());
        }
        for i in 0..encoded.len() {
            let mut corrupt = encoded.clone();
            corrupt[i] ^= 255;
            if let Ok(decoded) = decode(&corrupt, raw.len()) {
                assert_eq!(decoded.len(), raw.len());
            }
        }
    }
}
