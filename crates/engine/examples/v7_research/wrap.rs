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

pub(super) fn decode(mut data: &[u8], width: u8, n: usize) -> Option<Vec<u8>> {
    if width < 32 || n > LIMIT || data.len() >= n || 2 * data.len() < n {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    let mut col = 0;
    while let Some((&x, tail)) = data.split_first() {
        if out.len() >= n {
            return None;
        }
        if matches!(x, b' ' | EXCEPTION) {
            let predict = col + 1 + word(tail) > usize::from(width);
            if x == EXCEPTION && !predict {
                return None;
            }
            if predict && x == b' ' {
                if out.len() + 2 > n {
                    return None;
                }
                out.extend_from_slice(b"\r\n");
                col = 0;
            } else {
                out.push(b' ');
                col += 1;
            }
        } else if x == b'\r' && tail.first() == Some(&b'\n') {
            if out.len() + 2 > n {
                return None;
            }
            out.extend_from_slice(b"\r\n");
            data = &tail[1..];
            col = 0;
            continue;
        } else {
            out.push(x);
            col += 1;
        }
        data = tail;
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
}
