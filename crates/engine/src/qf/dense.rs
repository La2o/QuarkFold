//! Small preset, independent bounded models per frame. No model settings
//! or allocation sizes are accepted from the input.
use super::{RAW, branch, delta, invalid, shuffle};
use lzma_rust2::{LzmaOptions, LzmaReader, LzmaWriter};
use ppmd_rust::{Ppmd7Decoder, Ppmd7Encoder};
use std::io::{self, Read, Write};

pub(super) const LZMA: u8 = 9;
pub(super) const PPMD: u8 = 10;
const ADDRESS: u8 = 11;
const DELTA: u8 = 12;
pub(super) const SHUFFLED: u8 = 13;
const ORDER: u32 = 8;
pub(super) const MODEL: u32 = 16 << 20;

fn dictionary(n: usize) -> u32 {
    (n as u32).clamp(4096, super::LARGE as u32)
}

fn lz(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut opts = LzmaOptions::with_preset(6);
    opts.dict_size = dictionary(data.len());
    opts.nice_len = 96;
    let mut stream = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
    stream.write_all(data)?;
    stream.finish()
}

fn ppm(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut stream = Ppmd7Encoder::new(Vec::new(), ORDER, MODEL).map_err(io::Error::other)?;
    stream.write_all(data)?;
    stream.finish(false)
}

pub(super) fn encode(raw: &[u8], out: &mut Vec<u8>) -> io::Result<u8> {
    // Avoid an expensive search on uniformly incompressible data.
    if raw.len() >= 65536
        && raw
            .chunks(65536)
            .all(|s| s.len() < 1024 || super::hybrid::diverse(&s[..1024]))
        && zstd::bulk::compress(raw, 1)?.len() >= raw.len()
    {
        return Ok(RAW);
    }
    let mut best = lz(raw)?;
    let mut kind = LZMA;
    if raw.len() >= 4096 {
        let model = ppm(raw)?;
        if model.len() < best.len() {
            best = model;
            kind = PPMD;
        }
    }
    let extra = if branch::promising(raw) {
        let mut data = raw.to_vec();
        branch::transform(&mut data, false);
        Some((ADDRESS, lz(&data)?))
    } else if delta::promising(raw) {
        Some((DELTA, lz(&delta::forward(raw))?))
    } else if let Some(stride) = shuffle::detect(raw) {
        let mut packed = lz(&shuffle::forward(raw, stride))?;
        packed.insert(0, stride as u8);
        Some((SHUFFLED, packed))
    } else {
        None
    };
    if let Some((tag, data)) = extra
        && data.len() < best.len()
    {
        kind = tag;
        best = data;
    }
    // Reuse the existing numeric and four-symbol formats. Compare complete
    // payloads, including metadata, against the best general-purpose model.
    if raw.len() >= 32768
        && super::rows::promising(raw, raw.len() / 2)
        && let Some(rows) = super::rows::encode(raw)
        && rows.len() <= raw.len()
    {
        let packed = zstd::bulk::compress(&rows, 3)?;
        if packed.len() + 4 < rows.len().min(best.len()) {
            best.clear();
            best.extend_from_slice(&(rows.len() as u32).to_le_bytes());
            best.extend_from_slice(&packed);
            kind = super::hybrid::PACKED_ROWS;
        } else if rows.len() < best.len() {
            best = rows;
            kind = super::ROWS;
        }
    }
    if best.len() > raw.len() / 8 {
        let mut four = Vec::new();
        if super::four::encode(raw, &mut four)? && four.len() < best.len() {
            best = four;
            kind = super::hybrid::FOUR;
        }
    }
    if best.len() >= raw.len() {
        return Ok(RAW);
    }
    *out = best;
    Ok(kind)
}

pub(super) fn decode(kind: u8, mut data: &[u8], n: usize, out: &mut Vec<u8>) -> io::Result<()> {
    if !(1..=super::LARGE).contains(&n) {
        return Err(invalid());
    }
    if out.capacity() < n {
        *out = Vec::with_capacity(n.next_multiple_of(64 << 10));
    }
    out.resize(n, 0);
    if kind == PPMD {
        let mut reader = Ppmd7Decoder::new(data, ORDER, MODEL).map_err(|_| invalid())?;
        reader.read_exact(out)?;
        if !reader.is_finished_ok() || !reader.into_inner().is_empty() {
            return Err(invalid());
        }
        return Ok(());
    }
    let mut stride = 0;
    if kind == SHUFFLED {
        let (&s, rest) = data.split_first().ok_or_else(invalid)?;
        stride = s as usize;
        if !(2..=64).contains(&stride) || stride > n {
            return Err(invalid());
        }
        data = rest;
    }
    let mut reader = LzmaReader::new_with_props(data, n as u64, 93, dictionary(n), None)?;
    reader.set_relaxed_end_condition(false);
    reader.read_exact(out)?;
    if reader.read(&mut [0])? != 0 {
        return Err(invalid());
    }
    let (tail, buffered) = reader.into_parts();
    if !tail.is_empty() || !buffered.is_empty() {
        return Err(invalid());
    }
    match kind {
        LZMA => (),
        ADDRESS => branch::transform(out, true),
        DELTA => *out = delta::inverse(out),
        SHUFFLED => *out = shuffle::inverse(out, stride),
        _ => return Err(invalid()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_candidate_beats_both_models_and_restores() -> io::Result<()> {
        let data = (0..12000u64)
            .map(|i| format!("time={:010},sensor={:08}\n", i + 1000000, i * 37))
            .collect::<String>();
        let raw = data.as_bytes();
        let mut out = vec![];
        let kind = encode(raw, &mut out)?;
        let restored = match kind {
            super::super::hybrid::PACKED_ROWS => {
                super::super::hybrid::decode_rows(&out, raw.len())?
            }
            super::super::ROWS => super::super::rows::decode(&out, raw.len())?,
            _ => panic!("expected a numeric encoding"),
        };
        assert!(out.len() < lz(raw)?.len().min(ppm(raw)?.len()));
        assert_eq!(raw, restored);
        Ok(())
    }

    #[test]
    fn dense_payloads_have_a_strict_end_and_bounded_output() -> io::Result<()> {
        let original = b"One file may span several independent frames.\n".repeat(500);
        let mut address = original.clone();
        address[16..21].copy_from_slice(&[0xe8, 1, 0, 0, 0]);
        let mut converted = address.clone();
        branch::transform(&mut converted, false);
        let mut records = vec![6];
        records.extend(lz(&shuffle::forward(&original, 6))?);
        let mut out = vec![];
        for (kind, mut packed, expected) in [
            (LZMA, lz(&original)?, &original),
            (PPMD, ppm(&original)?, &original),
            (ADDRESS, lz(&converted)?, &address),
            (DELTA, lz(&delta::forward(&original))?, &original),
            (SHUFFLED, records, &original),
        ] {
            decode(kind, &packed, expected.len(), &mut out)?;
            assert_eq!(out, *expected);
            assert!(decode(kind, &packed[..packed.len() - 1], expected.len(), &mut out).is_err());
            packed.push(0);
            assert!(decode(kind, &packed, expected.len(), &mut out).is_err());
        }
        for bad in [0, 1, 65, 255] {
            assert!(decode(SHUFFLED, &[bad], 512, &mut out).is_err());
        }
        assert!(decode(PPMD, &[], super::super::LARGE + 1, &mut out).is_err());
        Ok(())
    }
}
