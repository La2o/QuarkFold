use super::{
    KIB, MAX,
    filters::{self, Profile, RASTER, SQLITE, X86},
};
use anyhow::{Result, bail, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};
use zstd::bulk::{Compressor, Decompressor};

const RAW: u8 = 0;
const ZSTD: u8 = 1;
pub(super) const DELTA: u8 = 2;
const TRAINED: u8 = 3;
pub(super) const DICT_LIMIT: usize = 16 * KIB;
const LEVEL: i32 = 3;

pub(super) struct Record {
    pub kind: u8,
    pub payload: Vec<u8>,
}

pub(super) fn train(f: &mut File, size: u64) -> Result<Vec<u8>> {
    if size < (2 * MAX) as u64 {
        return Ok(Vec::new());
    }
    // Uniformly spaced 2 KiB samples from this target only.
    const SAMPLES: u64 = 256;
    const CHUNK: usize = 2048;
    let mut samples = Vec::with_capacity(SAMPLES as usize);
    for i in 0..SAMPLES {
        f.seek(SeekFrom::Start(i * (size - CHUNK as u64) / (SAMPLES - 1)))?;
        let mut bytes = vec![0; CHUNK];
        f.read_exact(&mut bytes)?;
        samples.push(bytes);
    }
    Ok(zstd::dict::from_samples(&samples, DICT_LIMIT)?)
}

// A short probe looks for smoothly varying 16-bit fields. A missed
// prediction can waste CPU or space but cannot change the restored bytes.
fn smooth(input: &[u8]) -> bool {
    let probe = &input[..input.len().min(4 * KIB)];
    if probe.len() < 128 {
        return false;
    }
    let mut prev = 0u16;
    let mut close = 0;
    for &pair in probe.as_chunks::<2>().0 {
        let value = u16::from_le_bytes(pair);
        if (value.wrapping_sub(prev) as i16).unsigned_abs() <= 255 {
            close += 1;
        }
        prev = value;
    }
    close * 4 >= probe.len()
}

// Split modulo-65536 differences into low and high byte planes.
// An unpaired final byte is copied unchanged.
fn transform(input: &[u8], reverse: bool) -> Vec<u8> {
    let mut out = input.to_vec();
    let n = input.len() / 2;
    let mut last = 0u16;
    for i in 0..n {
        if reverse {
            last = last.wrapping_add(u16::from_le_bytes([input[i], input[n + i]]));
            out[2 * i..2 * i + 2].copy_from_slice(&last.to_le_bytes());
        } else {
            let word = u16::from_le_bytes([input[2 * i], input[2 * i + 1]]);
            [out[i], out[i + n]] = word.wrapping_sub(last).to_le_bytes();
            last = word;
        }
    }
    out
}

pub(super) struct Codec {
    plain: Compressor<'static>,
    trained: Option<Compressor<'static>>,
}
impl Codec {
    pub fn new(dict: &[u8]) -> Result<Self> {
        let trained = if dict.is_empty() {
            None
        } else {
            Some(Compressor::with_dictionary(LEVEL, dict)?)
        };
        Ok(Self {
            plain: Compressor::new(LEVEL)?,
            trained,
        })
    }
    pub fn encode(
        &mut self,
        input: &[u8],
        profile: Option<Profile>,
        offset: u64,
    ) -> Result<Record> {
        let mut payload = self.plain.compress(input)?;
        let mut kind = ZSTD;
        if smooth(input) {
            let transformed = self.plain.compress(&transform(input, false))?;
            if transformed.len() < payload.len() {
                payload = transformed;
                kind = DELTA;
            }
        }
        let phase = (offset & 1) as u8;
        let selection = match profile {
            Some(Profile::X86) if input.len() >= 256 => Some((X86, 0)),
            Some(Profile::Sqlite(bits)) if input.len() > (1usize << bits) => Some((SQLITE, bits)),
            Some(Profile::Other) if input.len() >= 256 && smooth(&input[phase as usize..]) => {
                Some((RASTER, phase))
            }
            _ => None,
        };
        if let Some((tag, param)) = selection {
            let mut filtered = input.to_vec();
            filters::apply(tag, param, &mut filtered, false)?;
            let mut trial = self.plain.compress(&filtered)?;
            let overhead = usize::from(tag != X86);
            if trial.len() + overhead < payload.len().min(input.len()) {
                if overhead != 0 {
                    trial.insert(0, param);
                }
                payload = trial;
                kind = tag;
            }
        }
        if payload.len() >= input.len() {
            payload = input.to_vec();
            kind = RAW;
        }
        Ok(Record { kind, payload })
    }
    pub fn trained(&mut self, input: &[u8], limit: usize) -> Result<Option<Record>> {
        let Some(encoder) = &mut self.trained else {
            return Ok(None);
        };
        let payload = encoder.compress(input)?;
        Ok((payload.len() < limit).then_some(Record {
            kind: TRAINED,
            payload,
        }))
    }
}

pub(super) struct Decoder {
    plain: Decompressor<'static>,
    trained: Option<Decompressor<'static>>,
}
impl Decoder {
    pub fn new(dict: &[u8]) -> Result<Self> {
        let trained = if dict.is_empty() {
            None
        } else {
            Some(Decompressor::with_dictionary(dict)?)
        };
        Ok(Self {
            plain: Decompressor::new()?,
            trained,
        })
    }
    pub fn decode(&mut self, kind: u8, data: Vec<u8>, len: usize) -> Result<Vec<u8>> {
        let raw = match kind {
            RAW => data,
            ZSTD | DELTA => self.plain.decompress(&data, len)?,
            X86 | SQLITE | RASTER => {
                ensure!(
                    data.len() < len && !data.is_empty(),
                    "Invalid filter record size"
                );
                let (param, compressed) = if kind == X86 {
                    (0, &data[..])
                } else {
                    (data[0], &data[1..])
                };
                let mut bytes = self.plain.decompress(compressed, len)?;
                ensure!(bytes.len() == len, "Incorrect filtered size");
                filters::apply(kind, param, &mut bytes, true)?;
                bytes
            }
            TRAINED => match self.trained.as_mut() {
                Some(codec) => codec.decompress(&data, len)?,
                None => bail!("Missing dictionary"),
            },
            _ => bail!("Unknown record type"),
        };
        ensure!(raw.len() == len, "Incorrect decoded size");
        Ok(if kind == DELTA {
            transform(&raw, true)
        } else {
            raw
        })
    }
}

#[test]
fn delta_wraps_and_preserves_odd_tails() {
    let input: Vec<_> = (0..=u16::MAX).rev().flat_map(u16::to_le_bytes).collect();
    for n in [0, 1, 2, 3, 127, 8191, input.len() - 1, input.len()] {
        let data = &input[..n];
        assert_eq!(transform(&transform(data, false), true), data);
    }
}
