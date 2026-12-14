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
    let mut lines = data.split_inclusive(|&b| b == b'\n').peekable();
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

fn literal(out: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        out.push(0);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }
}

fn bits(values: &[u64]) -> u8 {
    (64 - values.iter().copied().max().unwrap_or(0).leading_zeros()) as u8
}

fn pack(values: &[u64], left: Option<&[u64]>, out: &mut Vec<u8>) {
    let mut width = bits(values);
    let mut mode = 0;
    let mut model = (0u64, 0u64);
    let mut best = Vec::new();
    let mut cost = (values.len() * width as usize).div_ceil(8);
    // Fit either the column itself or its distance from the column on the left.
    for kind in 1..=2 {
        if cost <= 16 || (kind == 2 && left.is_none()) {
            break;
        }
        let relative =
            |i: usize| values[i].wrapping_sub(if kind == 2 { left.unwrap()[i] } else { 0 });
        let base = relative(0);
        let step = relative(1).wrapping_sub(base);
        let residuals: Vec<u64> = (0..values.len())
            .map(|i| {
                let prediction = base.wrapping_add(step.wrapping_mul(i as u64));
                let delta = relative(i).wrapping_sub(prediction) as i64;
                ((delta << 1) ^ (delta >> 63)) as u64
            })
            .collect();
        let b = bits(&residuals);
        let size = 16 + (values.len() * b as usize).div_ceil(8);
        if size < cost {
            cost = size;
            width = b;
            best = residuals;
            model = (base, step);
            mode = kind;
        }
    }
    out.extend_from_slice(&[mode, width]);
    if mode != 0 {
        out.extend_from_slice(&model.0.to_le_bytes());
        out.extend_from_slice(&model.1.to_le_bytes());
    }
    let mut acc = 0u128;
    let mut used = 0;
    for &v in if mode == 0 { values } else { &best } {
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
    let mut acc = 0u128;
    let mut used = 0;
    let mask = (1u128 << width) - 1;
    for i in 0..count {
        while used < width {
            let [b] = take(input)?;
            acc |= (b as u128) << used;
            used += 8;
        }
        let v = (acc & mask) as u64;
        acc >>= width;
        used -= width;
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
    if acc != 0 {
        return Err(invalid());
    }
    Ok(values)
}

pub(super) fn decode(mut input: &[u8], len: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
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
                out.extend_from_slice(fragments[i]);
                let mut v = col[row];
                let mut buf = [b'0'; 18];
                let mut p = 18;
                loop {
                    p -= 1;
                    buf[p] += (v % 10) as u8;
                    v /= 10;
                    if v == 0 {
                        break;
                    }
                }
                out.extend_from_slice(&buf[p.min(18 - pad)..]);
            }
            out.extend_from_slice(fragments[fields]);
            if out.len() > len {
                return Err(invalid());
            }
        }
    }
    if out.len() != len {
        return Err(invalid());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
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
