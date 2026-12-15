//! Dictionaries read from the exact verified base, limited to a single frame.
use super::{HashMap, KIB, MAX, Record, read_range};
use anyhow::{Result, ensure};
use fastcdc::v2020::FastCDC;
use std::fs::File;
use zstd::bulk::{Compressor, Decompressor};

pub(super) const TAG: u8 = 9;
const MAX_ANCHORS: usize = 262144;
const HEADER: usize = 12;
// Zstandard auto-detects a formatted dictionary by this magic. Skip such
// prefixes, since we only want raw dictionary bytes.
const FORMATTED: &[u8] = &[0x37, 0xa4, 0x30, 0xec];

fn anchors(bytes: &[u8]) -> impl Iterator<Item = (u64, usize)> + '_ {
    FastCDC::new(bytes, 1024, 4096, 16384)
        .filter(|c| c.length >= 1024)
        .map(|c| (c.hash, c.offset + c.length))
}

#[derive(Default)]
pub(super) struct Map {
    offsets: HashMap<u64, u64>,
    size: u64,
}
impl Map {
    pub fn add(&mut self, data: &[u8], pos: u64) {
        self.size = pos + data.len() as u64;
        for (key, end) in anchors(data) {
            if self.offsets.len() == MAX_ANCHORS {
                break;
            }
            self.offsets.entry(key).or_insert(pos + end as u64);
        }
    }

    pub fn attempt(&self, base: &mut File, bytes: &[u8], limit: usize) -> Result<Option<Record>> {
        if limit <= HEADER || self.size == 0 {
            return Ok(None);
        }
        // Matching cut points estimate alignment after insertions. This is
        // only a search hint. A collision cannot substitute original bytes.
        let mut estimates = anchors(bytes)
            .filter_map(|(key, end)| {
                self.offsets
                    .get(&key)
                    .map(|off| off.saturating_sub(end as u64))
            })
            .collect::<Vec<_>>();
        if estimates.is_empty() {
            return Ok(None);
        }
        let middle = estimates.len() / 2;
        let center = *estimates.select_nth_unstable(middle).1;
        let len = (bytes.len() + 32 * KIB).min(self.size.min(MAX as u64) as usize);
        let offset = center
            .saturating_sub((len.saturating_sub(bytes.len()) / 2) as u64)
            .min(self.size - len as u64);
        let dict = read_range(base, offset, len, self.size)?;
        if dict.starts_with(FORMATTED) {
            return Ok(None);
        }
        let compressed = Compressor::with_dictionary(3, &dict)?.compress(bytes)?;
        if compressed.len() + HEADER >= limit {
            return Ok(None);
        }
        let mut payload = Vec::with_capacity(HEADER + compressed.len());
        payload.extend_from_slice(&offset.to_le_bytes());
        payload.extend_from_slice(&(len as u32).to_le_bytes());
        payload.extend_from_slice(&compressed);
        Ok(Some(Record { kind: TAG, payload }))
    }
}

pub(super) fn restore(
    base: &mut (impl std::io::Read + std::io::Seek),
    size: u64,
    payload: &[u8],
    len: usize,
) -> Result<Vec<u8>> {
    let (offset, dict_len) = span(payload, len)?;
    let dict = read_range(base, offset, dict_len, size)?;
    apply(&dict, payload, len)
}

pub(super) fn span(payload: &[u8], len: usize) -> Result<(u64, usize)> {
    ensure!(
        payload.len() > HEADER && payload.len() < len,
        "Invalid patch size"
    );
    let offset = u64::from_le_bytes(payload[..8].try_into()?);
    let dict_len = u32::from_le_bytes(payload[8..HEADER].try_into()?) as usize;
    ensure!(
        (1..=MAX).contains(&dict_len),
        "Invalid base dictionary length"
    );
    Ok((offset, dict_len))
}

pub(super) fn apply(dict: &[u8], payload: &[u8], len: usize) -> Result<Vec<u8>> {
    ensure!(!dict.starts_with(FORMATTED), "Expected raw base dictionary");
    let raw = Decompressor::with_dictionary(dict)?.decompress(&payload[HEADER..], len)?;
    ensure!(raw.len() == len, "Incorrect patch output length");
    Ok(raw)
}
