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

#[inline]
fn marker(data: &[u8]) -> usize {
    // Most printable text only contains a few control bytes. Find CR,
    // LF and the wrap exception together. Fall back to an exact search
    // at other controls, e.g. a tab in a table.
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
    let pos = 0;
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    let pos = {
        let mut pos = 0;
        while let Some(block) = data[pos..].first_chunk::<32>() {
            use std::arch::x86_64::*;
            // SAFETY: SSE2 is enabled for this target. The checked 32-byte
            // block contains two complete, possibly unaligned vectors.
            let mask = unsafe {
                let a = _mm_loadu_si128(block.as_ptr().cast());
                let b = _mm_loadu_si128(block.as_ptr().add(16).cast());
                let control =
                    |x| _mm_cmpeq_epi8(_mm_subs_epu8(x, _mm_set1_epi8(13)), _mm_setzero_si128());
                _mm_movemask_epi8(control(a)) | (_mm_movemask_epi8(control(b)) << 16)
            };
            if mask != 0 {
                pos += mask.trailing_zeros() as usize;
                if matches!(data[pos], EXCEPTION | b'\r' | b'\n') {
                    return pos;
                }
                break;
            }
            pos += 32;
        }
        pos
    };
    pos + memchr::memchr3(b'\r', b'\n', EXCEPTION, &data[pos..]).unwrap_or(data.len() - pos)
}

pub(super) fn decode_owned(mut data: Vec<u8>, width: u8, n: usize) -> Option<Vec<u8>> {
    if width < 32 || n > LIMIT || data.len() >= n || 2 * data.len() < n {
        return None;
    }
    let width = usize::from(width);
    // The native decoder reserves the expanded length. Move the encoded
    // bytes to the end once. Each soft break consumes exactly one byte
    // of the gap between written output and unread input.
    let gap = n - data.len();
    data.resize(n, 0);
    data.copy_within(..n - gap, gap);
    let mut edge = gap + width;
    let mut begin = gap;
    // Hard breaks and corrected exceptions can be copied together.
    // Move the pending span only when inserting a soft line break.
    let mut pending = gap;
    let mut out = 0;
    loop {
        let end = begin + marker(&data[begin..]);
        // Only the final space on or before the edge can soft-wrap.
        // For an overlong word, take its first following space instead.
        while end > edge {
            let middle = (edge + 1).max(begin);
            let split = if let Some(i) = memchr::memrchr(b' ', &data[begin..middle]) {
                begin + i
            } else if let Some(i) = memchr::memchr(b' ', &data[middle..end]) {
                middle + i
            } else {
                break;
            };
            if out >= pending {
                return None;
            }
            data.copy_within(pending..split, out);
            out += split - pending;
            data[out..out + 2].copy_from_slice(b"\r\n");
            out += 2;
            begin = split + 1;
            pending = begin;
            edge = begin + width;
        }
        if end == n {
            // Once the gap has closed, the literal tail is already in place.
            if out != pending {
                return None;
            }
            return Some(data);
        }

        let crlf = data[end..].starts_with(b"\r\n");
        let mut after = end + 1 + usize::from(crlf);
        if data[end] == EXCEPTION {
            if end + 1 + word(&data[end + 1..]) <= edge {
                return None;
            }
            data[end] = b' ';
        } else if crlf {
            // Hard paragraph breaks often form runs of CRLF pairs.
            // A lone CR or LF terminates a word without resetting the edge.
            while data[after..].starts_with(b"\r\n") {
                after += 2;
            }
            edge = after + width;
        }
        begin = after;
    }
}

#[cfg(test)]
mod wrap_tests {
    use super::*;

    fn decode(data: &[u8], width: u8, n: usize) -> Option<Vec<u8>> {
        decode_owned(data.to_vec(), width, n)
    }

    #[test]
    fn markers_match_exact_search_at_all_vector_offsets() {
        for byte in 0..=255u8 {
            for offset in 0..=66 {
                let mut data = [b'x'; 97];
                data[offset] = byte;
                data[90] = EXCEPTION;
                for end in [offset + 1, 97] {
                    let bytes = &data[..end];
                    assert_eq!(
                        marker(bytes),
                        memchr::memchr3(b'\r', b'\n', EXCEPTION, bytes).unwrap_or(end)
                    );
                }
            }
        }
    }

    #[test]
    fn in_place_expansion_checks_gap_and_preserves_literal_tail() {
        let mut encoded = Vec::with_capacity(128);
        encoded.extend_from_slice(&[b'a'; 32]);
        encoded.extend_from_slice(b" b\r\n\r\n\r\nx");
        let mut expected = vec![b'a'; 32];
        expected.extend_from_slice(b"\r\nb\r\n\r\n\r\nx");
        let ptr = encoded.as_ptr();
        let restored = decode_owned(encoded, 32, expected.len()).unwrap();
        assert_eq!(restored.as_ptr(), ptr);
        assert_eq!(restored, expected);
        let many = b"one two three four five six seven eight nine ten ".repeat(5);
        assert!(decode(&many, 32, many.len() + 1).is_none());
        assert!(decode(&many, 32, many.len() * 2).is_none());
    }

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
