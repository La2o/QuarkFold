//! Bijective transforms for arbitrary blocks, including incomplete trailing words.
use anyhow::{Result, bail};

pub const RAW: u8 = 0;
pub const PLAIN: u8 = 1;
pub const SHARED: u8 = 2;
pub const REPEAT: u8 = 3;
pub const PAGE: u8 = 4;
pub const BRANCH: u8 = 5;
pub const DELTA: u8 = 6; // + alignment, 0..1
pub const XOR: u8 = 8; // + alignment, 0..3
pub const LAST: u8 = XOR + 3;
const STRIDE: usize = 4096;

// Cheap tests only choose candidates. Every winner must actually save bytes.
pub fn candidates(sample: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    if sample.len() < 512 {
        return result;
    }
    if sample.len() >= 2 * STRIDE
        && sample
            .iter()
            .zip(&sample[STRIDE..])
            .filter(|(a, b)| a == b)
            .count()
            * 4
            > sample.len() - STRIDE
    {
        result.push(PAGE);
    }
    if sample
        .windows(5)
        .filter(|p| matches!(p[0], 0xe8 | 0xe9) && matches!(p[4], 0 | 255))
        .count()
        * 512
        > sample.len()
    {
        result.push(BRANCH);
    }
    for offset in 0..2 {
        let words = sample[offset..].as_chunks::<2>().0;
        let smooth = words
            .windows(2)
            .filter(|p| {
                let a = u16::from_le_bytes(p[0]);
                let b = u16::from_le_bytes(p[1]);
                a.abs_diff(b) < 1024
            })
            .count();
        if smooth * 2 > words.len() {
            result.push(DELTA + offset as u8);
        }
    }
    for offset in 0..4 {
        let words = sample[offset..].as_chunks::<4>().0;
        let related = words.windows(2).filter(|p| p[0][3] == p[1][3]).count();
        if related * 2 > words.len() {
            result.push(XOR + offset as u8);
        }
    }
    result
}

pub fn apply(kind: u8, bytes: &mut [u8], inverse: bool) -> Result<()> {
    match kind {
        PAGE => {
            if inverse {
                for i in STRIDE..bytes.len() {
                    bytes[i] = bytes[i].wrapping_add(bytes[i - STRIDE]);
                }
            } else {
                for i in (STRIDE..bytes.len()).rev() {
                    bytes[i] = bytes[i].wrapping_sub(bytes[i - STRIDE]);
                }
            }
        }
        BRANCH => {
            // The decoder sees the same opcodes since both sides skip the operand.
            let mut i = 0;
            while i + 5 <= bytes.len() {
                if matches!(bytes[i], 0xe8 | 0xe9) {
                    let pos = (i + 5) as u32;
                    let word = &mut bytes[i + 1..i + 5];
                    let value = u32::from_le_bytes(word[..].try_into()?);
                    let next = if inverse {
                        value.wrapping_sub(pos)
                    } else {
                        value.wrapping_add(pos)
                    };
                    word.copy_from_slice(&next.to_le_bytes());
                    i += 5;
                } else {
                    i += 1;
                }
            }
        }
        DELTA..=LAST => {
            let (width, offset) = if kind < XOR {
                (2, kind - DELTA)
            } else {
                (4, kind - XOR)
            };
            let Some(body) = bytes.get_mut(offset as usize..) else {
                bail!("Missing word prefix")
            };
            let count = body.len() / width;
            let input = body.to_vec();
            let mut prev = 0u32;
            for i in 0..count {
                let mut word = [0; 4];
                if inverse {
                    for lane in 0..width {
                        word[lane] = input[lane * count + i];
                    }
                } else {
                    word[..width].copy_from_slice(&input[i * width..(i + 1) * width]);
                }
                let value = u32::from_le_bytes(word);
                let next = if width == 4 {
                    value ^ prev
                } else if inverse {
                    value.wrapping_add(prev) & 0xffff
                } else {
                    value.wrapping_sub(prev) & 0xffff
                };
                prev = if inverse { next } else { value };
                let out = next.to_le_bytes();
                if inverse {
                    body[i * width..(i + 1) * width].copy_from_slice(&out[..width]);
                } else {
                    for lane in 0..width {
                        body[lane * count + i] = out[lane];
                    }
                }
            }
        }
        _ => bail!("Invalid transform"),
    }
    Ok(())
}
