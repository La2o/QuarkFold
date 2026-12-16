//! Each four-byte field of a fixed-width record has its own Zstd stream.
//! Keep whole words when they repeat, otherwise try separating the four
//! byte positions. A partial last record is stored as a short literal tail.
use super::{FRAME, invalid};
use std::io;

pub(super) fn encode(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    if !(8192..=FRAME).contains(&raw.len()) || limit < 3 {
        return Ok(None);
    }
    let Some(stride) = super::super::shuffle::detect(raw) else {
        return Ok(None);
    };
    if !(8..=64).contains(&stride) || stride % 4 != 0 {
        return Ok(None);
    }
    encode_stride(raw, stride, limit)
}

fn encode_stride(raw: &[u8], stride: usize, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let rows = raw.len() / stride;
    let (records, tail) = raw.split_at(rows * stride);
    let mut data = vec![stride as u8, 0, 0];
    let mut mask = 0u16;
    let mut field = vec![0; 4 * rows];
    let mut compressor = zstd::bulk::Compressor::new(3)?;
    for column in 0..stride / 4 {
        let pos = 4 * column;
        for (row, dst) in records
            .chunks_exact(stride)
            .zip(field.as_chunks_mut::<4>().0)
        {
            dst.copy_from_slice(&row[pos..pos + 4]);
        }
        let words = compressor.compress(&field)?;
        for (byte, plane) in field.chunks_exact_mut(rows).enumerate() {
            for (row, dest) in records.chunks_exact(stride).zip(plane) {
                *dest = row[pos + byte];
            }
        }
        let planes = compressor.compress(&field)?;
        let block = if planes.len() < words.len() {
            mask |= 1 << column;
            planes
        } else {
            words
        };
        if data.len() + block.len() + tail.len() > limit {
            return Ok(None);
        }
        data.extend_from_slice(&block);
    }
    data[1..3].copy_from_slice(&mask.to_le_bytes());
    data.extend_from_slice(tail);
    Ok(Some(data))
}

pub(super) fn decode(data: &[u8], n: usize) -> io::Result<Vec<u8>> {
    let [stride, lo, hi, body @ ..] = data else {
        return Err(invalid());
    };
    let stride = usize::from(*stride);
    let mask = u16::from_le_bytes([*lo, *hi]);
    if !(8192..=FRAME).contains(&n)
        || !(8..=64).contains(&stride)
        || !stride.is_multiple_of(4)
        || u32::from(mask) >> (stride / 4) != 0
    {
        return Err(invalid());
    }
    let rows = n / stride;
    let mut output = vec![0; n];
    let (records, tail) = output.split_at_mut(rows * stride);
    let mut field = vec![0; 4 * rows];
    let mut zstd = zstd::bulk::Decompressor::new()?;
    let mut rest = body;
    for column in 0..stride / 4 {
        let size = zstd::zstd_safe::find_frame_compressed_size(rest).map_err(|_| invalid())?;
        let (stream, next) = rest.split_at_checked(size).ok_or_else(invalid)?;
        if zstd.decompress_to_buffer(stream, field.as_mut_slice())? != field.len() {
            return Err(invalid());
        }
        rest = next;
        let pos = column * 4;
        if mask & (1 << column) == 0 {
            for (row, word) in records
                .chunks_exact_mut(stride)
                .zip(field.as_chunks::<4>().0)
            {
                row[pos..pos + 4].copy_from_slice(word);
            }
        } else {
            let (low, high) = field.split_at(rows * 2);
            let (a, b) = low.split_at(rows);
            let (c, d) = high.split_at(rows);
            for (i, row) in records.chunks_exact_mut(stride).enumerate() {
                row[pos..pos + 4].copy_from_slice(&[a[i], b[i], c[i], d[i]]);
            }
        }
    }
    if rest.len() != tail.len() {
        return Err(invalid());
    }
    tail.copy_from_slice(rest);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_fields_round_trip_and_enforce_budget() -> io::Result<()> {
        let mut bytes = Vec::new();
        for i in 0..10_001u32 {
            bytes.extend_from_slice(&i.to_le_bytes());
            bytes.extend_from_slice(&(i % 3).to_le_bytes());
            bytes.extend_from_slice(&i.wrapping_mul(235033).to_le_bytes());
        }
        bytes.extend_from_slice(b"tail!");
        let mut data = encode_stride(&bytes, 12, bytes.len())?.unwrap();
        assert_eq!(decode(&data, bytes.len())?, bytes);
        assert!(encode_stride(&bytes, 12, data.len() - 1)?.is_none());
        assert!(decode(&data, bytes.len() + 1).is_err());
        assert!(decode(&data[..data.len() / 2], bytes.len()).is_err());
        data.push(0);
        assert!(decode(&data, bytes.len()).is_err());
        data.pop();
        for header in [[0, 0, 0], [9, 0, 0], [12, 8, 0], [68, 0, 0]] {
            data[..3].copy_from_slice(&header);
            assert!(decode(&data, bytes.len()).is_err());
        }
        Ok(())
    }
}
