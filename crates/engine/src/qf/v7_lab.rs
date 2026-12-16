//! Independent, size-capped records for the optional v7 single-file lab.
//! None of the additional record types are accepted by the stable v6 reader.
use super::{LARGE, RAW, ZSTD, branch, decoder, dense, invalid};
use std::io;

#[path = "v7_predict.rs"]
mod predict;

pub const PREDICT: u8 = 16;

pub fn predict_frame(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    if raw.len() > FRAME {
        return Err(invalid());
    }
    predict::encode(raw, limit)
}

const BROTLI: u8 = 14;
const BRANCH_BROTLI: u8 = 15;
pub const FRAME: usize = LARGE;

pub fn encode(raw: &[u8]) -> io::Result<(u8, Vec<u8>)> {
    if !(1..=FRAME).contains(&raw.len()) {
        return Err(invalid());
    }
    let mut best = Vec::new();
    let kind = dense::encode(raw, &mut best, 0)?;
    if kind == RAW {
        return Ok((RAW, raw.to_vec()));
    }
    if kind < dense::LZMA || raw.len() < 4096 {
        return Ok((kind, best));
    }

    // Prefer a low-cost decoder only inside the exact v6 Small payload.
    use zstd::zstd_safe::CParameter::*;
    let mut fast = zstd::bulk::Compressor::new(19)?;
    for param in [
        WindowLog(22),
        HashLog(22),
        ChainLog(22),
        ContentSizeFlag(false),
    ] {
        fast.set_parameter(param)?;
    }
    let trial = fast.compress(raw)?;
    if trial.len() <= best.len() {
        return Ok((ZSTD, trial));
    }
    drop(fast);
    drop(trial);

    let mut normalized;
    let (tag, source) = if branch::promising(raw) {
        normalized = raw.to_vec();
        branch::transform(&mut normalized, false);
        (BRANCH_BROTLI, normalized.as_slice())
    } else {
        (BROTLI, raw)
    };
    let candidate = brotli_frame(source)?;
    if candidate.len() <= best.len() {
        return Ok((tag, candidate));
    }
    Ok((kind, best))
}

fn brotli_frame(mut raw: &[u8]) -> io::Result<Vec<u8>> {
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 22,
        size_hint: raw.len(),
        ..Default::default()
    };
    let mut data = Vec::new();
    brotli::BrotliCompress(&mut raw, &mut data, &params)?;
    Ok(data)
}

pub fn decode(tag: u8, data: Vec<u8>, len: usize, crc: u32) -> io::Result<Vec<u8>> {
    if !(1..=FRAME).contains(&len) || data.is_empty() || data.len() > len {
        return Err(invalid());
    }
    let raw = match tag {
        RAW if data.len() == len => data,
        PREDICT => predict::decode(&data, len)?,
        BROTLI | BRANCH_BROTLI => {
            let mut reader = brotli::BrotliState::new_strict(
                brotli::HeapAlloc::default(),
                brotli::HeapAlloc::default(),
                brotli::HeapAlloc::default(),
            );
            let mut bytes = vec![0; len];
            let (mut left, mut consumed, mut space, mut produced, mut total) =
                (data.len(), 0, len, 0, 0);
            let result = brotli::BrotliDecompressStream(
                &mut left,
                &mut consumed,
                &data,
                &mut space,
                &mut produced,
                &mut bytes,
                &mut total,
                &mut reader,
            );
            if !matches!(result, brotli::BrotliResult::ResultSuccess)
                || consumed != data.len()
                || produced != len
            {
                return Err(invalid());
            }
            if tag == BRANCH_BROTLI {
                branch::transform(&mut bytes, true);
            }
            bytes
        }
        _ => return decoder::decode_cached(tag, &data, len, crc),
    };
    if crc32fast::hash(&raw) != crc {
        return Err(invalid());
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brotli_requires_exact_stream_size_and_checksum() -> io::Result<()> {
        let raw = b"some text and instructions: \xe8\x01\x00\x00\x00".repeat(1024);
        let crc = crc32fast::hash(&raw);
        for tag in [BROTLI, BRANCH_BROTLI] {
            let mut input = raw.clone();
            if tag == BRANCH_BROTLI {
                branch::transform(&mut input, false);
            }
            let payload = brotli_frame(&input)?;
            let n = raw.len();
            assert_eq!(decode(tag, payload.clone(), n, crc)?, raw);
            for (len, check) in [(n - 1, crc), (n + 1, crc), (n, crc ^ 1), (FRAME + 1, crc)] {
                assert!(decode(tag, payload.clone(), len, check).is_err());
            }
            let mut extra = payload.clone();
            extra.push(0);
            assert!(decode(tag, extra, n, crc).is_err());
            assert!(decode(tag, payload[..payload.len() - 1].to_vec(), n, crc).is_err());
        }
        Ok(())
    }

    #[test]
    fn never_spend_more_than_small() -> io::Result<()> {
        for raw in [
            b"alpha beta gamma\n".repeat(4000),
            (0..=255u8).collect::<Vec<_>>(),
            b"Q".to_vec(),
        ] {
            let mut baseline = Vec::new();
            let method = dense::encode(&raw, &mut baseline, 0)?;
            let (tag, bytes) = encode(&raw)?;
            let limit = if method == RAW {
                raw.len()
            } else {
                baseline.len()
            };
            assert!(bytes.len() <= limit);
            assert_eq!(decode(tag, bytes, raw.len(), crc32fast::hash(&raw))?, raw);
        }
        assert!(encode(&[]).is_err());
        assert!(decode(255, vec![0], 1, 0).is_err());
        Ok(())
    }
}
