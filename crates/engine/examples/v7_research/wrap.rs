//! Predict soft CRLF wraps from the next word and the dominant line width.
const EXCEPTION: u8 = 1;
const LIMIT: usize = 4 << 20;
fn word(s: &[u8]) -> usize {
    s.iter()
        .position(|&x| matches!(x, EXCEPTION | b' ' | b'\r' | b'\n'))
        .unwrap_or(s.len())
}

pub(super) fn encode(raw: &[u8]) -> Option<(u8, Vec<u8>)> {
    if raw.len() > LIMIT || raw.len() < 256 || raw.contains(&EXCEPTION) {
        return None;
    }
    let mut hist = [0usize; 257];
    let mut prev = 0;
    let mut count = 0;
    for (i, &x) in raw.iter().enumerate() {
        if x == b'\n' && i > 0 && raw[i - 1] == b'\r' {
            let len = i - prev - 1;
            if len < 256 {
                hist[len] += 1;
            }
            count += 1;
            prev = i + 1;
        }
    }
    if count < raw.len().div_ceil(160) {
        return None;
    }
    // A hard cutoff in the line-length histogram identifies the wrapping column.
    let width = (32..=255).max_by_key(|&i| hist[i].saturating_sub(hist[i + 1]))?;
    if hist[width] * 32 < count {
        return None;
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut col = 0;
    let mut data = raw;
    while let Some((&x, tail)) = data.split_first() {
        let crlf = data.starts_with(b"\r\n");
        if crlf && data.starts_with(b"\r\n\r\n") {
            while data.starts_with(b"\r\n") {
                out.extend_from_slice(b"\r\n");
                data = &data[2..];
            }
            col = 0;
            continue;
        }
        if crlf || x == b' ' {
            data = if crlf { &tail[1..] } else { tail };
            let predict = col + 1 + word(data) > width;
            if crlf && !predict {
                out.extend_from_slice(b"\r\n");
            } else {
                out.push(if predict && !crlf { EXCEPTION } else { b' ' });
            }
            col = if crlf { 0 } else { col + 1 };
        } else {
            out.push(x);
            data = tail;
            col += 1;
        }
    }
    (out.len() < raw.len()).then_some((width as u8, out))
}

pub(super) fn decode(data: &[u8], width: u8, n: usize) -> Option<Vec<u8>> {
    if width < 32 || n > LIMIT || data.len() >= n || 2 * data.len() < n {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    let width = usize::from(width);
    let mut edge = width;
    let mut begin = 0usize;
    // Every soft wrap expands exactly one space to two bytes. Check the
    // expansion count before each copy to keep the output within n.
    let mut remaining_wraps = n - data.len();
    // Jump between control bytes, copying whole runs of literal words.
    // Lone CR and LF terminate a word but only CRLF resets the column.
    let splits =
        memchr::memchr3_iter(b'\r', b'\n', EXCEPTION, data).chain(std::iter::once(data.len()));
    for end in splits {
        // The encoder predicts a break when the following word ends past
        // the right edge. Only the last space at or before that column
        // qualifies, or the first space after a single overlong word.
        while end > edge {
            let middle = (edge + 1).max(begin);
            let split = if let Some(i) = data[begin..middle].iter().rposition(|&x| x == b' ') {
                begin + i
            } else if let Some(i) = data[middle..end].iter().position(|&x| x == b' ') {
                middle + i
            } else {
                break;
            };
            remaining_wraps = remaining_wraps.checked_sub(1)?;
            out.extend_from_slice(&data[begin..split]);
            out.extend_from_slice(b"\r\n");
            begin = split + 1;
            edge = begin + width;
        }
        out.extend_from_slice(&data[begin..end]);
        if end == data.len() {
            break;
        }
        begin = end + 1;
        if data[end] == EXCEPTION {
            if begin + word(&data[begin..]) <= edge {
                return None;
            }
            out.push(b' ');
        } else {
            if data[end] == b'\n' && end > 0 && data[end - 1] == b'\r' {
                edge = begin + width;
            }
            out.push(data[end]);
        }
    }
    (out.len() == n).then_some(out)
}

#[cfg(test)]
mod wrap_tests {
    use super::*;
    #[test]
    fn wraps_and_exceptions() {
        let mut text = b"abcdefghijklmnopqrstuvwxyz0123456789\r\n".repeat(40);
        text.extend_from_slice(b"short line\r\n\r\nthis is deliberately longer than the normal width to force exceptions\r\n\r\nlast\r");
        let (width, payload) = encode(&text).unwrap();
        assert_eq!(width, 36);
        assert!(payload.contains(&EXCEPTION));
        assert_eq!(decode(&payload, width, text.len()).unwrap(), text);
        assert!(decode(&payload, width, text.len() - 1).is_none());
        assert!(decode(&payload, width, text.len() + 1).is_none());
        assert!(decode(&payload, 0, text.len()).is_none());
        assert!(decode(&[EXCEPTION, b'a'], 36, 3).is_none());
        text.push(EXCEPTION);
        assert!(encode(&text).is_none());
        assert!(encode(&[b'a'; 512]).is_none());
    }

    #[test]
    fn soft_wraps_at_boundaries_and_after_long_words() {
        // Force a stable 36-column histogram, then try short and long
        // words at each side of the edge, stray CR/LF and hard breaks.
        let mut text = b"abcdefghijklmnopqrstuvwxyz0123456789\r\n".repeat(512);
        for len in [0, 1, 34, 35, 36, 37, 128] {
            for sep in [b" ".as_slice(), b"  ", b"\r", b"\n", b"\r\n", b"\r\n\r\n"] {
                text.extend_from_slice(b"start ");
                text.extend(std::iter::repeat_n(b'w', len));
                text.extend_from_slice(sep);
                text.extend_from_slice(b"end\r\n\r\n");
            }
        }
        text.extend_from_slice(b"last  incomplete  line");
        let (width, data) = encode(&text).unwrap();
        assert_eq!(width, 36);
        assert_eq!(decode(&data, width, text.len()).unwrap(), text);
    }
}
