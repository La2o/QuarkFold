//! Independent Zarr chunks using QFold v2 blocks without TAR framing.
use crate::{Preset, qf};
use anyhow::{Context, Result, ensure};
use std::io::Read;

const MAGIC: &[u8; 8] = b"QFZC\r\n\x1a\x01";

/// Maximum uncompressed chunk size, in bytes.
pub const MAX_BYTES: usize = 256 << 20;

/// Compress one byte buffer. Callers may process separate chunks in parallel.
pub fn encode(data: &[u8], preset: Preset) -> Result<Vec<u8>> {
    ensure!(data.len() <= MAX_BYTES, "Chunk exceeds 256 MiB");
    let mut encoded = Vec::new();
    let level = crate::Format::Qf.compression_level(preset).unwrap() as i32;
    qf::encode(&mut encoded, level, 1, data.len() as u64, 2, |out| {
        use std::io::Write;
        out.write_all(data)?;
        Ok(())
    })?;
    encoded[..MAGIC.len()].copy_from_slice(MAGIC);
    Ok(encoded)
}

const GRID: &[u8; 8] = b"QFZC\r\n\x1a\x02";

// Median edge predictor. On the top and left edges the sole preceding
// neighbor is the predictor. All arithmetic here fits in i32.
fn predict(left: u16, up: u16, diagonal: u16) -> u16 {
    let (l, u) = (i32::from(left), i32::from(up));
    (l + u - i32::from(diagonal)).clamp(l.min(u), l.max(u)) as u16
}

fn grid_crc(width: u32, data: &[u8]) -> u32 {
    let mut crc = crc32fast::Hasher::new();
    crc.update(&width.to_le_bytes());
    crc.update(data);
    crc.finalize()
}

/// Use a row width hint (in little-endian 16-bit words) for numeric grids.
/// The chosen representation is self-describing. Zero disables prediction.
pub fn encode_grid(data: &[u8], preset: Preset, width: usize) -> Result<Vec<u8>> {
    ensure!(data.len() <= MAX_BYTES, "Chunk exceeds 256 MiB");
    let (words, tail) = data.as_chunks::<2>();
    if width < 2
        || !tail.is_empty()
        || words.len() < 4096
        || width > words.len() / 2
        || !words.len().is_multiple_of(width)
    {
        return encode(data, preset);
    }
    // A bounded probe avoids spending an extra pass on decorrelated noise.
    let step = (words.len() - 1) / 512;
    let smooth = (0..512)
        .filter(|i| {
            let at = i * step;
            let a = u16::from_le_bytes(words[at]);
            let b = u16::from_le_bytes(words[at + 1]);
            a.wrapping_sub(b).cast_signed().unsigned_abs() < 1024
        })
        .count();
    if smooth < 320 {
        return encode(data, preset);
    }

    let mut planes = vec![0; data.len()];
    let (lo, hi) = planes.split_at_mut(words.len());
    for (y, row) in words.chunks_exact(width).enumerate() {
        let mut left = 0;
        let mut diag = 0;
        for (x, &word) in row.iter().enumerate() {
            let i = y * width + x;
            let up = if y == 0 {
                left
            } else {
                u16::from_le_bytes(words[i - width])
            };
            let guess = if x == 0 { up } else { predict(left, up, diag) };
            let value = u16::from_le_bytes(word);
            let d = value.wrapping_sub(guess) as i16;
            [lo[i], hi[i]] = (((d << 1) ^ (d >> 15)) as u16).to_le_bytes();
            left = value;
            diag = up;
        }
    }
    let mut encoded = encode(&planes, preset)?;
    drop(planes);
    let width = width as u32;
    encoded[..8].copy_from_slice(GRID);
    let params = [width.to_le_bytes(), grid_crc(width, data).to_le_bytes()].concat();
    encoded.splice(8..8, params);
    Ok(encoded)
}

fn inverse_grid(planes: &[u8], width: usize) -> Result<Vec<u8>> {
    let n = planes.len() / 2;
    ensure!(
        planes.len().is_multiple_of(2) && width >= 2 && width <= n / 2 && n.is_multiple_of(width),
        "Invalid grid size"
    );
    let (lo, hi) = planes.split_at(n);
    let mut data = vec![0; planes.len()];
    let (words, _) = data.as_chunks_mut::<2>();
    for y in 0..n / width {
        let mut left = 0;
        let mut diag = 0;
        for x in 0..width {
            let i = y * width + x;
            let up = if y == 0 {
                left
            } else {
                u16::from_le_bytes(words[i - width])
            };
            let guess = if x == 0 { up } else { predict(left, up, diag) };
            let code = u16::from_le_bytes([lo[i], hi[i]]);
            let delta = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
            left = guess.wrapping_add(delta);
            words[i] = left.to_le_bytes();
            diag = up;
        }
    }
    Ok(data)
}

/// Verify and decompress one chunk, limiting output to the smaller of
/// `max_bytes` and [`MAX_BYTES`].
pub fn decode(data: &[u8], max_bytes: usize) -> Result<Vec<u8>> {
    let (stream, grid) = if let Some(rest) = data.strip_prefix(GRID) {
        let (header, body) = rest
            .split_at_checked(8)
            .context("Missing grid parameters")?;
        let width = u32::from_le_bytes(header[..4].try_into()?);
        let crc = u32::from_le_bytes(header[4..].try_into()?);
        (body, Some((width, crc)))
    } else {
        (
            data.strip_prefix(MAGIC)
                .context("Invalid chunk signature")?,
            None,
        )
    };
    let footer = stream.last_chunk::<13>().context("Truncated chunk")?;
    ensure!(footer[0] == qf::END, "Missing chunk footer");
    let size = u64::from_le_bytes(footer[1..9].try_into()?);
    ensure!(
        size <= max_bytes.min(MAX_BYTES) as u64,
        "Chunk exceeds decoded size limit"
    );

    // Substitute the v2 signature without copying the compressed payload.
    let mut reader = qf::Decoder::with_threads(qf::MAGIC.as_slice().chain(stream), 1)?;
    let mut output = Vec::with_capacity((size as usize).min(2 << 20));
    reader.by_ref().take(size).read_to_end(&mut output)?;
    // Read through EOF even at the exact limit so the decoder validates the
    // stream CRC, byte count and absence of trailing data.
    ensure!(
        reader.read(&mut [0])? == 0 && output.len() as u64 == size,
        "Incorrect chunk length"
    );
    if let Some((width, crc)) = grid {
        let raw = inverse_grid(&output, width as usize)?;
        ensure!(grid_crc(width, &raw) == crc, "Grid checksum failed");
        return Ok(raw);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_round_trip_edges_wraparound_and_corruption() {
        let mut data = Vec::new();
        for v in 0..=u16::MAX {
            data.extend_from_slice(&v.wrapping_mul(7).to_le_bytes());
        }
        data[100..104].copy_from_slice(&[0, 128, 255, 255]);
        for width in [2, 64, 256, 32768] {
            let mut buf = encode_grid(&data, Preset::Fast, width).unwrap();
            assert!(buf.starts_with(GRID));
            assert_eq!(decode(&buf, data.len()).unwrap(), data);
            assert!(decode(&buf, data.len() - 1).is_err());
            for i in 8..16 {
                buf[i] ^= 4;
                assert!(decode(&buf, data.len()).is_err());
                buf[i] ^= 4;
            }
        }
        for width in [0, 1, 7, usize::MAX] {
            assert!(
                encode_grid(&data, Preset::Fast, width)
                    .unwrap()
                    .starts_with(MAGIC)
            );
        }
    }

    #[test]
    fn empty_chunk_is_only_signature_and_footer() {
        let encoded = encode(&[], Preset::Balanced).unwrap();
        assert_eq!(&encoded[..8], b"QFZC\r\n\x1a\x01");
        assert_eq!(&encoded[8..], &[255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(decode(&encoded, 0).unwrap().is_empty());
    }

    #[test]
    fn multiple_blocks_round_trip_at_exact_limit() {
        let data: Vec<u8> = (0..(2 << 20) + 17).map(|i| (i >> 4) as u8).collect();
        for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
            let encoded = encode(&data, preset).unwrap();
            assert_eq!(
                &encoded[encoded.len() - 4..],
                &crc32fast::hash(&data).to_le_bytes()
            );
            assert!(decode(&encoded, data.len() - 1).is_err());
            assert!(decode(&encoded, data.len()).unwrap() == data);
        }
    }

    #[test]
    fn rejects_forged_lengths() {
        let mut encoded = encode(b"abc", Preset::Fast).unwrap();
        let offset = encoded.len() - 12;
        for size in [0, 2, 4, MAX_BYTES as u64 + 1, u64::MAX] {
            encoded[offset..offset + 8].copy_from_slice(&size.to_le_bytes());
            assert!(decode(&encoded, usize::MAX).is_err());
        }
    }

    #[test]
    fn rejects_damaged_or_concatenated_streams_and_archive_signatures() {
        let mut encoded = encode(b"abc", Preset::Fast).unwrap();
        assert_eq!(decode(&encoded, 3).unwrap(), b"abc");
        assert!(qf::Decoder::new(encoded.as_slice()).is_err());
        for i in 0..encoded.len() {
            assert!(decode(&encoded[..i], 3).is_err());
            encoded[i] ^= 1;
            assert!(decode(&encoded, 3).is_err(), "corrupt byte {i}");
            encoded[i] ^= 1;
        }
        assert!(decode(&encoded.repeat(2), 3).is_err());
        encoded[..8].copy_from_slice(qf::MAGIC);
        assert!(decode(&encoded, 3).is_err());
    }
}
