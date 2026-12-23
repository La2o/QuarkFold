//! Compile the production Rust codecs directly, without the native lab.
#![forbid(unsafe_code)]
use std::io::{self, Read};

#[allow(dead_code)]
#[path = "../../crates/engine/src/qf/delta.rs"]
mod delta;
#[allow(dead_code)]
#[path = "../../crates/engine/src/qf/rows.rs"]
mod rows;
#[allow(dead_code)]
#[path = "../../crates/engine/src/qf/shuffle.rs"]
mod shuffle;

// The private rows module expects these two helpers in its parent.
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn take<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub fn check_rows(data: &[u8]) {
    const LIMIT: usize = 8192;
    if data.len() > LIMIT {
        return;
    }
    // Exercise both arbitrary payloads and successful records produced
    // from arbitrary text. The first two bytes select a bounded output size.
    let mut decoded = Vec::new();
    let mut roundtrip = Vec::new();
    if let Some((size, body)) = data.split_first_chunk::<2>() {
        let n = usize::from(u16::from_le_bytes(*size)) % (LIMIT + 1);
        if rows::decode_into(body, n, &mut decoded).is_ok() {
            assert_eq!(decoded.len(), n);
            if let Some(encoded) = rows::encode(&decoded) {
                rows::decode_into(&encoded, n, &mut roundtrip).unwrap();
                assert_eq!(roundtrip, decoded);
            }
        }
    }
    if let Some(encoded) = rows::encode(data) {
        rows::decode_into(&encoded, data.len(), &mut roundtrip).unwrap();
        assert_eq!(roundtrip, data);
    }
}

pub fn check_filters(data: &[u8]) {
    if data.len() > 32768 {
        return;
    }
    // An independent scalar inverse checks grouping, wraparound and odd tails.
    let pairs = data.len() / 2;
    let mut scratch = vec![0x55; data.len() / 3];
    let mut output = data.to_vec();
    delta::inverse_with_scratch(&mut output, &mut scratch);
    let mut value = 0u16;
    for i in 0..pairs {
        let code = u16::from_le_bytes([data[i], data[pairs + i]]);
        let d = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        value = value.wrapping_add(d);
        assert_eq!(output[2 * i..2 * i + 2], value.to_le_bytes());
    }
    assert_eq!(delta::forward(&output), data);
    if data.len() >= 2 {
        let stride = 2 + usize::from(data[0]) % (data.len().min(64) - 1);
        let raw = shuffle::inverse(data, stride);
        assert_eq!(shuffle::forward(&raw, stride), data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_inputs() {
        let input = b"row 0001\nrow 0002\nrow 0003\nrow 0004\n";
        let packed = b"\x01\x04\0\x04\0row \x01\0\n\x04\0\x04\x21\x43";
        assert_eq!(rows::decode(packed, 36).unwrap(), input);
        let mut encoded = (input.len() as u16).to_le_bytes().to_vec();
        encoded.extend(rows::encode(input).unwrap());
        for i in 0..=encoded.len() {
            check_rows(&encoded[..i]);
        }
        for len in [0, 1, 2, 15, 16, 17, 16383, 16384, 16385, 32768] {
            let bytes: Vec<_> = (0..len).map(|i| (i * 137) as u8).collect();
            check_filters(&bytes);
        }
    }
}
