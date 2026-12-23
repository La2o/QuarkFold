//! Byte-pair reduction for text-heavy PPMd frames. All model and
//! expansion limits are fixed. No recursive substitution during restore.
use ppmd_turbo::{Params, SevenZDecoder, SevenZEncoder, SevenZStatus};
use std::io;

const FIRST: u8 = 129;
const ESC: u8 = 127;
const HEADER: usize = 5 + 2 * (256 - FIRST as usize);
const MAX_WORD: usize = 4096;
const MODEL: u32 = 8 << 20;

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn index(a: u8, b: u8) -> usize {
    usize::from(u16::from_le_bytes([a, b]))
}

fn histogram(tokens: &[u8]) -> Vec<u32> {
    let mut counts = vec![0u32; 65536];
    for w in tokens.windows(2) {
        counts[index(w[0], w[1])] += 1;
    }
    counts
}

// Replace non-overlapping matches left to right, preserving the original
// tie order. Only the matched pair and its two neighbors change counts.
fn substitute(tokens: &mut Vec<u8>, counts: &mut [u32], pair: [u8; 2], code: u8) {
    let [a, b] = pair;
    let finder = memchr::memmem::Finder::new(&pair);
    let (mut read, mut written) = (0, 0);
    while let Some(gap) = finder.find(&tokens[read..]) {
        let at = read + gap;
        if gap != 0 && read != written {
            tokens.copy_within(read..at, written);
        }
        written += gap;
        counts[index(a, b)] -= 1;
        // For adjacent matches the previous byte is already a new code.
        if written > 0 {
            let prev = tokens[written - 1];
            counts[index(prev, a)] -= 1;
            counts[index(prev, code)] += 1;
        }
        if let Some(&next) = tokens.get(at + 2) {
            counts[index(b, next)] -= 1;
            counts[index(code, next)] += 1;
        }
        tokens[written] = code;
        written += 1;
        read = at + 2;
    }
    if read < tokens.len() {
        tokens.copy_within(read.., written);
    }
    tokens.truncate(written + tokens.len() - read);
}

pub(super) fn encode(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    if !(4096..=super::FRAME).contains(&raw.len()) || limit <= HEADER || limit > raw.len() {
        return Ok(None);
    }
    let escapes = raw.iter().filter(|&&x| x >= ESC).count();
    if escapes > raw.len() / 20 {
        return Ok(None);
    }
    // Literal 127 and non-ASCII bytes use three seven-bit symbols.
    // This frees codes 129..255 for pairs. Code 128 is reserved.
    let mut tokens = Vec::with_capacity(raw.len() + 2 * escapes);
    for &b in raw {
        if b < ESC {
            tokens.push(b)
        } else {
            tokens.extend([ESC, b & 127, b >> 7]);
        }
    }
    let mut counts = histogram(&tokens);
    let mut lens = [1usize; 256];
    let mut header = vec![0; 5];
    for code in (FIRST..=255).rev() {
        let mut best = 0;
        for i in 1..counts.len() {
            if counts[i] > counts[best] {
                best = i;
            }
        }
        if counts[best] < 3 {
            return Ok(None);
        }
        let [a, b] = (best as u16).to_le_bytes();
        lens[code as usize] = lens[a as usize] + lens[b as usize];
        if lens[code as usize] > MAX_WORD {
            return Ok(None);
        }
        header.extend([a, b]);
        substitute(&mut tokens, &mut counts, [a, b], code);
    }
    drop(counts);
    if tokens.len() >= raw.len() {
        return Ok(None);
    }
    header[1..5].copy_from_slice(&(tokens.len() as u32).to_le_bytes());
    // Escaped binary fragments benefit from longer contexts.
    let order = if escapes > raw.len() / 1024 { 7 } else { 5 };
    header[0] = order as u8;
    let params = Params::new(order, MODEL).map_err(io::Error::other)?;
    let mut coder = SevenZEncoder::new(params).map_err(io::Error::other)?;
    // Keep the single-byte over-budget sentinel without allocating a second
    // payload-sized buffer to append the compressed data to the header.
    // A zeroed allocation lets the OS defer committing untouched pages.
    let mut payload = vec![0; limit + 1];
    payload[..HEADER].copy_from_slice(&header);
    let bytes = &mut payload[HEADER..];
    let step = coder.encode(&tokens, bytes).map_err(io::Error::other)?;
    if step.consumed != tokens.len() || step.produced >= bytes.len() {
        return Ok(None);
    }
    let end = coder
        .finish(&mut bytes[step.produced..], false)
        .map_err(io::Error::other)?;
    let size = step.produced + end.produced;
    if !end.done || size >= bytes.len() {
        return Ok(None);
    }
    payload.truncate(HEADER + size);
    payload.shrink_to_fit();
    Ok(Some(payload))
}

pub(super) fn decode(payload: &[u8], n: usize) -> io::Result<Vec<u8>> {
    if !(4096..=super::FRAME).contains(&n)
        || payload.len() <= HEADER
        || payload.len() > n
        || !matches!(payload[0], 5 | 7)
    {
        return Err(invalid());
    }
    let length = u32::from_le_bytes(payload[1..5].try_into().unwrap()) as usize;
    if !(1..n).contains(&length) {
        return Err(invalid());
    }
    // Pair definitions arrive in descending code order. Only literals
    // and previously expanded words may occur in a definition.
    // Store the 127 expansions together. Indices stay valid when the backing
    // allocation grows, and long words share the same storage during decode.
    const WIDTH: usize = 8;
    let mut words = Vec::with_capacity((256 - FIRST as usize) * WIDTH);
    let mut table = [(0, 0); 256];
    for (code, pair) in (FIRST..=255)
        .rev()
        .zip(payload[5..HEADER].as_chunks::<2>().0)
    {
        let start = words.len();
        for &b in pair {
            if b < 128 {
                words.push(b)
            } else if b > code {
                let (lo, hi) = table[b as usize];
                words.extend_from_within(lo..hi);
            } else {
                return Err(invalid());
            }
        }
        if words.len() - start > MAX_WORD {
            return Err(invalid());
        }
        table[code as usize] = (start, words.len());
    }
    let data = &payload[HEADER..];
    let params = Params::new(payload[0] as u32, MODEL).map_err(|_| invalid())?;
    let mut coder = SevenZDecoder::new(params, Some(length as u64)).map_err(|_| invalid())?;
    coder.set_finish_stream(true);
    // At most 5% of raw bytes can expand from one byte to three.
    // Keep the tokens in the same allocation as the output. Eight bytes
    // of slack let us issue a fixed-width store for common short words.
    // Reserve once but only touch the token prefix while the PPMd
    // model is live. Grow into the slack after releasing the model.
    let bound = n + n / 10 + WIDTH;
    let mut out = Vec::with_capacity(bound);
    out.resize(length, 0);
    let step = coder.decode(data, true, &mut out).map_err(|_| invalid())?;
    if step.consumed != data.len()
        || step.produced != length
        || step.status != SevenZStatus::ReachedSize
    {
        return Err(invalid());
    }
    drop(coder);
    let mut short = [([0; WIDTH], 0); 256];
    for (code, (bytes, len)) in short.iter_mut().enumerate() {
        if code < 128 {
            bytes[WIDTH - 1] = code as u8;
            *len = 1;
        } else {
            let (lo, hi) = table[code];
            let word = &words[lo..hi];
            *len = word.len();
            if *len <= WIDTH {
                bytes[WIDTH - *len..].copy_from_slice(word);
            }
        }
    }
    out.resize(bound, 0);
    let mut start = bound;
    for pos in (0..length).rev() {
        let code = usize::from(out[pos]);
        let (bytes, len) = short[code];
        // Expand backwards. Each unread token needs at least one byte.
        // Leave those bytes and the fixed-width store padding intact.
        if len == 0 || pos + len + WIDTH > start {
            return Err(invalid());
        }
        if len <= WIDTH {
            out[start - WIDTH..start].copy_from_slice(&bytes);
        } else {
            let (lo, hi) = table[code];
            out[start - len..start].copy_from_slice(&words[lo..hi]);
        }
        start -= len;
    }
    // Close the remaining gap as part of the existing unescape pass.
    let mut i = start;
    let mut j = 0;
    while let Some(k) = memchr::memchr(ESC, &out[i..]) {
        if i + k + 2 >= out.len() || out[i + k + 2] > 1 {
            return Err(invalid());
        }
        out.copy_within(i..i + k, j);
        let x = out[i + k + 1] | (out[i + k + 2] << 7);
        if x < ESC {
            return Err(invalid());
        }
        out[j + k] = x;
        i += k + 3;
        j += k + 1;
    }
    if j + out.len() - i != n {
        return Err(invalid());
    }
    out.copy_within(i.., j);
    out.truncate(n);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        (0..500)
            .flat_map(|i| format!("<key>{i}</key> value {} {i} text\n", i * 33).into_bytes())
            .collect()
    }

    #[test]
    fn incremental_pairs_match_fresh_counts_and_greedy_substitution() {
        for mut tokens in [
            b"aaaaaaabaaaaaaa".to_vec(),
            b"ababababaababab".to_vec(),
            vec![0, 0, ESC, 0, 1, ESC, ESC, 0, 1, ESC, ESC, 0, 1],
            sample(),
        ] {
            let mut counts = histogram(&tokens);
            for code in (FIRST..=255).rev() {
                let mut best = 0;
                for i in 1..counts.len() {
                    if counts[i] > counts[best] {
                        best = i;
                    }
                }
                if counts[best] == 0 {
                    break;
                }
                let pair = (best as u16).to_le_bytes();
                // Simple byte-at-a-time reference including overlapping runs.
                let mut expected = Vec::new();
                let mut remaining = tokens.as_slice();
                while !remaining.is_empty() {
                    if let Some(tail) = remaining.strip_prefix(&pair) {
                        expected.push(code);
                        remaining = tail;
                    } else {
                        expected.push(remaining[0]);
                        remaining = &remaining[1..];
                    }
                }
                substitute(&mut tokens, &mut counts, pair, code);
                assert_eq!(tokens, expected);
                assert!(
                    counts == histogram(&tokens),
                    "count mismatch at code {code}"
                );
            }
        }
    }

    #[test]
    fn pairs_respect_budget_and_preserve_binary_escapes() -> io::Result<()> {
        let mut raw = sample();
        for order in [5, 7] {
            let data = encode(&raw, raw.len())?.unwrap();
            assert_eq!(data[0], order);
            assert_eq!(decode(&data, raw.len())?, raw);
            assert_eq!(encode(&raw, data.len())?.unwrap(), data);
            assert!(encode(&raw, data.len() - 1)?.is_none());
            raw.extend(0..=255);
        }
        assert!(encode(&raw, HEADER)?.is_none());
        assert!(encode(&[255; 8192], 8192)?.is_none());
        Ok(())
    }

    #[test]
    fn expand_up_to_escape_limit_without_overwriting_unread_tokens() -> io::Result<()> {
        // Build a record with exactly 5% escapes followed by 9,500 ASCII
        // bytes. Long words consume the initial gap, leaving only the
        // fixed-width store padding between read and write positions.
        let mut header = vec![b'a'; HEADER];
        header[0] = 5;
        for (i, code) in [255, 254, 253].into_iter().enumerate() {
            header[7 + i * 2..9 + i * 2].fill(code);
        }
        let mut tokens = [ESC, 0, 1].repeat(500);
        tokens.extend([253, 254]);
        tokens.extend([252; 593]);
        header[1..5].copy_from_slice(&(tokens.len() as u32).to_le_bytes());
        let params = Params::new(5, MODEL).map_err(io::Error::other)?;
        let mut encoder = SevenZEncoder::new(params).map_err(io::Error::other)?;
        let mut bytes = vec![0; tokens.len()];
        let step = encoder
            .encode(&tokens, &mut bytes)
            .map_err(io::Error::other)?;
        assert_eq!(step.consumed, tokens.len());
        let end = encoder
            .finish(&mut bytes[step.produced..], false)
            .map_err(io::Error::other)?;
        assert!(end.done);
        header.extend_from_slice(&bytes[..step.produced + end.produced]);
        let mut expected = vec![128; 500];
        expected.resize(10_000, b'a');
        assert_eq!(decode(&header, expected.len())?, expected);
        assert!(decode(&header, expected.len() - 1).is_err());
        Ok(())
    }

    #[test]
    fn reject_invalid_pairs_orders_and_lengths() -> io::Result<()> {
        let raw = sample();
        let n = raw.len();
        let data = encode(&raw, n)?.unwrap();
        for (at, value) in [(0, 4), (4, 255), (5, 255), (6, 128)] {
            let mut bad = data.clone();
            bad[at] = value;
            assert!(decode(&bad, n).is_err());
        }
        let mut bad = data.clone();
        for i in 0..14 {
            let v = if i == 0 { 0 } else { (256 - i) as u8 };
            bad[5 + i * 2..7 + i * 2].fill(v);
        }
        assert!(decode(&bad, n).is_err());
        assert!(decode(&data, n - 1).is_err());
        assert!(decode(&data, n + 1).is_err());
        assert!(decode(&data[..data.len() - 1], n).is_err());
        assert!(decode(&data[..HEADER], n).is_err());
        bad = data;
        bad.push(0);
        assert!(decode(&bad, n).is_err());
        Ok(())
    }
}
