//! Independent, size-capped records for the optional v7 single-file lab.
//! None of the additional record types are accepted by the stable v6 reader.
use super::{LARGE, RAW, ZSTD, branch, decoder, dense, invalid};
use lzma_turbo::{FinishMode, LzmaDecoder, LzmaProps, Status};
use ppmd_turbo::{Params, SevenZDecoder, SevenZStatus};
use std::io;

#[path = "v7_predict.rs"]
mod predict;

#[path = "v7_pairs.rs"]
mod pairs;
pub const PAIRS: u8 = 19;

pub fn pairs_frame(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    pairs::encode(raw, limit)
}

#[path = "v7_lanes.rs"]
mod lanes;
pub const LANES: u8 = 20;

pub fn lanes_frame(raw: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    lanes::encode(raw, limit)
}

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

/// Keep one workspace between consecutive records of the same codec.
/// Only the allocation survives. Frames never share model state.
#[derive(Default)]
pub struct Decoder {
    lzma: Option<LzmaDecoder>,
    ppm: Option<SevenZDecoder>,
}

impl Decoder {
    fn start_lzma(&mut self, data: &[u8], len: usize) -> io::Result<&mut LzmaDecoder> {
        self.ppm = None;
        if !(1..=FRAME).contains(&len) || data.is_empty() || data.len() >= len {
            return Err(invalid());
        }
        let props = LzmaProps::new(3, 0, 2, len.max(4096) as u32).map_err(|_| invalid())?;
        match &mut self.lzma {
            Some(current) if current.props() == props => {
                current.reset();
            }
            slot => {
                *slot = None;
                *slot = Some(LzmaDecoder::new(props).map_err(|_| invalid())?);
            }
        };
        Ok(self.lzma.as_mut().unwrap())
    }

    /// Stream a plain PPMd record into private staging space. Never publish
    /// partial output, even if only the final frame or archive checksum fails.
    pub fn stream_ppmd(
        &mut self,
        mut data: &[u8],
        len: usize,
        crc: u32,
        mut write: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        self.lzma = None;
        let cached = self.ppm.take();
        if !(1..=FRAME).contains(&len) || data.is_empty() || data.len() >= len {
            return Err(invalid());
        }
        let params = Params::new(dense::ORDER, dense::MODEL).map_err(|_| invalid())?;
        let size = Some(len as u64);
        let mut coder = match cached {
            Some(mut reader) => {
                reader.reset(params, size).map_err(|_| invalid())?;
                reader
            }
            None => SevenZDecoder::new(params, size).map_err(|_| invalid())?,
        };
        coder.set_finish_stream(true);
        let mut chunk = vec![0; len.min(128 << 10)];
        let mut left = len;
        let mut checksum = crc32fast::Hasher::new();
        while left > 0 {
            let n = left.min(chunk.len());
            let out = &mut chunk[..n];
            // Each call has all remaining input, even when output is chunked.
            let step = coder.decode(data, true, out).map_err(|_| invalid())?;
            data = &data[step.consumed..];
            left -= n;
            let complete = if left == 0 {
                step.status == SevenZStatus::ReachedSize && data.is_empty()
            } else {
                step.status == SevenZStatus::OutputFull
            };
            if step.produced != n || !complete {
                return Err(invalid());
            }
            checksum.update(out);
            write(out)?;
        }
        if checksum.finalize() != crc {
            return Err(invalid());
        }
        self.ppm = Some(coder);
        Ok(())
    }

    /// Stream a plain LZMA record into a private staging file. On any error
    /// discard all staged bytes, including those written before CRC validation.
    pub fn stream_lzma(
        &mut self,
        mut data: &[u8],
        len: usize,
        crc: u32,
        mut write: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        let reader = self.start_lzma(data, len)?;
        let mut chunk = vec![0; len.min(256 << 10)];
        let mut left = len;
        let mut checksum = crc32fast::Hasher::new();
        while left != 0 {
            let count = left.min(chunk.len());
            let mode = if count == left {
                FinishMode::End
            } else {
                FinishMode::Any
            };
            let step = reader
                .decode(data, &mut chunk[..count], mode)
                .map_err(|_| invalid())?;
            if step.written != count {
                return Err(invalid());
            }
            data = &data[step.read..];
            left -= count;
            if left == 0 && (!data.is_empty() || step.status != Status::MaybeFinishedWithoutMark) {
                return Err(invalid());
            }
            checksum.update(&chunk[..count]);
            write(&chunk[..count])?;
        }
        if checksum.finalize() != crc {
            return Err(invalid());
        }
        Ok(())
    }

    pub fn decode(&mut self, tag: u8, data: Vec<u8>, len: usize, crc: u32) -> io::Result<Vec<u8>> {
        let mut ppm = self.ppm.take();
        if !(1..=FRAME).contains(&len) || data.is_empty() || data.len() > len {
            return Err(invalid());
        }
        if tag == dense::PPMD {
            self.lzma = None;
            if data.len() >= len {
                return Err(invalid());
            }
            let mut bytes = Vec::new();
            dense::decode(tag, &data, len, &mut bytes, &mut ppm, &mut None)?;
            if crc32fast::hash(&bytes) != crc {
                return Err(invalid());
            }
            self.ppm = ppm;
            return Ok(bytes);
        }
        drop(ppm);
        if tag != dense::LZMA {
            self.lzma = None;
            return decode_other(tag, data, len, crc);
        }
        let decoder = self.start_lzma(&data, len)?;
        let mut out = vec![0; len];
        let step = decoder
            .decode(&data, &mut out, FinishMode::End)
            .map_err(|_| invalid())?;
        if step.read != data.len()
            || step.written != len
            || step.status != Status::MaybeFinishedWithoutMark
            || crc32fast::hash(&out) != crc
        {
            return Err(invalid());
        }
        Ok(out)
    }
}

pub fn decode(tag: u8, data: Vec<u8>, len: usize, crc: u32) -> io::Result<Vec<u8>> {
    Decoder::default().decode(tag, data, len, crc)
}

// A lab frame normally fits a single Brotli window. Ask for decoder-owned
// output first. Only transfer ownership once the decoder confirms the end
// of the stream. Smaller windows can wrap and need a separate destination.
fn decode_brotli(data: &[u8], len: usize) -> io::Result<Vec<u8>> {
    use brotli::{BrotliDecompressStream, BrotliResult, BrotliState, HeapAlloc};
    use brotli_decompressor::BrotliDecoderTakeOutput;
    let mut reader = BrotliState::new_strict(
        HeapAlloc::default(),
        HeapAlloc::default(),
        HeapAlloc::default(),
    );
    let (mut left, mut consumed, mut total) = (data.len(), 0, 0);
    let result = BrotliDecompressStream(
        &mut left,
        &mut consumed,
        data,
        &mut 0,
        &mut 0,
        &mut [],
        &mut total,
        &mut reader,
    );
    if !matches!(result, BrotliResult::NeedsMoreOutput) {
        return Err(invalid());
    }
    let first = BrotliDecoderTakeOutput(&mut reader, &mut (len + 1));
    if first.is_empty() || first.len() > len {
        return Err(invalid());
    }
    let first_ptr = first.as_ptr();
    let produced = first.len();
    let mut space = len - produced;
    let mut output = if space == 0 {
        Vec::new()
    } else {
        let mut out = vec![0; len];
        out[..produced].copy_from_slice(first);
        out
    };
    let mut offset = if output.is_empty() { 0 } else { produced };
    let result = BrotliDecompressStream(
        &mut left,
        &mut consumed,
        data,
        &mut space,
        &mut offset,
        &mut output,
        &mut total,
        &mut reader,
    );
    if !matches!(result, BrotliResult::ResultSuccess) || consumed != data.len() || space != 0 {
        return Err(invalid());
    }
    if output.is_empty() {
        let ring: Box<[u8]> = std::mem::take(&mut reader.ringbuffer).into();
        if ring.as_ptr() != first_ptr || ring.len() < len {
            return Err(invalid());
        }
        output = ring.into_vec();
        output.truncate(len);
    }
    Ok(output)
}

fn decode_other(tag: u8, data: Vec<u8>, len: usize, crc: u32) -> io::Result<Vec<u8>> {
    let raw = match tag {
        RAW if data.len() == len => data,
        PAIRS => pairs::decode(&data, len)?,
        LANES => lanes::decode(&data, len)?,
        PREDICT => predict::decode(data, len)?,
        BROTLI | BRANCH_BROTLI => {
            let mut bytes = decode_brotli(&data, len)?;
            if tag == BRANCH_BROTLI {
                branch::transform(&mut bytes, true);
            }
            bytes
        }
        _ => return decoder::decode_independent(tag, data.into(), len, crc),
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
    fn owned_payloads_check_lengths_and_crc_before_returning_bytes() -> io::Result<()> {
        let raw = b"standalone sample".repeat(4096);
        let packed = zstd::bulk::compress(&raw, 1)?;
        let crc = crc32fast::hash(&raw);
        let n = raw.len();
        assert_eq!(decode(ZSTD, packed.clone(), n, crc)?, raw);
        for (len, checksum) in [(n - 1, crc), (n + 1, crc), (n, crc ^ 1)] {
            assert!(decode(ZSTD, packed.clone(), len, checksum).is_err());
        }
        assert!(decode(ZSTD, packed[..packed.len() - 1].to_vec(), n, crc).is_err());
        assert!(decode(super::super::hybrid::PATCH, packed, n, crc).is_err());
        Ok(())
    }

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
    fn brotli_handles_full_frames_and_wrapping_windows() -> io::Result<()> {
        let raw = b"abcd0123".repeat(FRAME / 8);
        for lgwin in [16, 22] {
            let params = brotli::enc::BrotliEncoderParams {
                quality: 4,
                lgwin,
                size_hint: raw.len(),
                ..Default::default()
            };
            let mut data = Vec::new();
            brotli::BrotliCompress(&mut raw.as_slice(), &mut data, &params)?;
            assert_eq!(decode_brotli(&data, FRAME)?, raw);
            assert!(decode_brotli(&data, FRAME - 1).is_err());
            data.push(0);
            assert!(decode_brotli(&data, FRAME).is_err());
        }
        Ok(())
    }

    #[test]
    fn lzma_frames_are_independent_after_reuse_and_failure() -> io::Result<()> {
        use lzma_rust2::{LzmaOptions, LzmaWriter};
        use std::io::Write;
        let mut decoder = Decoder::default();
        for (value, n) in [(17, 65536), (35, 65536), (47, 8192)] {
            let raw = vec![value; n];
            let mut opts = LzmaOptions::with_preset(6);
            opts.dict_size = n as u32;
            let mut enc = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
            enc.write_all(&raw)?;
            let data = enc.finish()?;
            let crc = crc32fast::hash(&raw);
            assert_eq!(decoder.decode(dense::LZMA, data.clone(), n, crc)?, raw);
            assert!(
                decoder
                    .decode(dense::LZMA, data.clone(), n, crc ^ 1)
                    .is_err()
            );
            let mut extra = data.clone();
            extra.push(0);
            assert!(decoder.decode(dense::LZMA, extra, n, crc).is_err());
            assert!(
                decoder
                    .decode(dense::LZMA, data[..data.len() - 1].to_vec(), n, crc)
                    .is_err()
            );
            assert_eq!(decoder.decode(dense::LZMA, data, n, crc)?, raw);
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
    #[test]
    fn ppmd_resets_between_frames_and_rejects_partial_or_extra_input() -> io::Result<()> {
        use ppmd_rust::Ppmd7Encoder;
        use std::io::Write;
        let mut reader = Decoder::default();
        for n in [131_071, 131_072, 131_073, 278_129] {
            let raw: Vec<_> = (0..n).map(|i| ((i * 7 + n) % 251) as u8).collect();
            let mut writer = Ppmd7Encoder::new(Vec::new(), dense::ORDER, dense::MODEL)
                .map_err(io::Error::other)?;
            writer.write_all(&raw)?;
            let data = writer.finish(false)?;
            let crc = crc32fast::hash(&raw);
            let mut extra = data.clone();
            extra.push(0);
            for (src, len, check) in [
                (&data[..], n, crc ^ 1),
                (&extra[..], n, crc),
                (&data[..data.len() - 1], n, crc),
                (&data[..], n + 1, crc),
                (&data[..], n - 1, crc),
                (&data[..], data.len(), crc),
            ] {
                assert!(reader.stream_ppmd(src, len, check, |_| Ok(())).is_err());
                assert!(reader.ppm.is_none());
                assert!(
                    reader
                        .decode(dense::PPMD, src.to_vec(), len, check)
                        .is_err()
                );
                assert!(reader.ppm.is_none());
            }
            let err = reader.stream_ppmd(&data, n, crc, |_| Err(io::Error::other("write failed")));
            assert_eq!(err.unwrap_err().to_string(), "write failed");
            assert!(reader.ppm.is_none());
            for _ in 0..2 {
                let mut restored = Vec::new();
                reader.stream_ppmd(&data, n, crc, |bytes| {
                    assert!(bytes.len() <= 128 << 10);
                    restored.write_all(bytes)
                })?;
                assert_eq!(restored, raw);
                assert!(reader.ppm.is_some());
                assert_eq!(reader.decode(dense::PPMD, data.clone(), n, crc)?, raw);
            }
        }
        let raw = vec![0; 16];
        reader.decode(RAW, raw.clone(), raw.len(), crc32fast::hash(&raw))?;
        assert!(reader.ppm.is_none());
        Ok(())
    }

    #[test]
    fn stream_lzma_stages_chunks_with_exact_length_and_final_crc() -> io::Result<()> {
        use lzma_rust2::{LzmaOptions, LzmaWriter};
        use std::io::Write;
        let raw = b"shared dictionary, separate records\n".repeat(16000);
        let n = raw.len();
        let mut opts = LzmaOptions::with_preset(6);
        opts.dict_size = n as u32;
        let mut encoder = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
        encoder.write_all(&raw)?;
        let data = encoder.finish()?;
        let crc = crc32fast::hash(&raw);
        let mut reader = Decoder::default();
        let mut extra = data.clone();
        extra.push(0);
        for (src, len, check) in [
            (&data[..], n, crc ^ 1),
            (&extra[..], n, crc),
            (&data[..data.len() - 1], n, crc),
            (&data[..], n + 1, crc),
            (&data[..], n - 1, crc),
        ] {
            assert!(reader.stream_lzma(src, len, check, |_| Ok(())).is_err());
        }
        let result = reader.stream_lzma(&data, n, crc, |_| Err(io::Error::other("write failed")));
        assert_eq!(result.unwrap_err().to_string(), "write failed");
        let mut restored = Vec::new();
        reader.stream_lzma(&data, n, crc, |bytes| {
            assert!(bytes.len() <= 256 << 10);
            restored.write_all(bytes)
        })?;
        assert_eq!(restored, raw);
        Ok(())
    }
}
