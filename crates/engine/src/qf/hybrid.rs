//! QFold v6 transforms and rolling frame references.
use super::{RAW, ROWS, invalid, rows, take};
use fastcdc::v2020::FastCDC;
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Read},
    sync::{Arc, OnceLock},
};
use zstd::bulk::Compressor;
pub(crate) const RETAIN: u8 = 128;
pub(super) const PATCH: u8 = 5;
pub(super) const PACKED_ROWS: u8 = 6;
pub(super) const FOUR: u8 = 7;
pub(super) const BRANCH: u8 = 8;
pub(super) const WINDOW: usize = 8;
const MIN: usize = 4096;
const MAX_MATCHES: usize = super::LARGE / MIN;
const SOURCE_BUDGET: usize = 12 << 20;

struct Piece {
    bytes: Arc<Vec<u8>>,
    source: bool,
    anchors: OnceLock<Vec<(u64, usize)>>,
    markers: OnceLock<Markers>,
}
struct Markers {
    ordered: Vec<(u64, usize)>,
    slots: Vec<u16>,
    overflow: HashMap<u64, usize>,
}

impl Markers {
    // Most occupied buckets contain exactly one key. Its high bit
    // records whether a failed comparison needs the overflow map.
    const COLLISION: u16 = 1 << 15;
    const INDEX: u16 = Self::COLLISION - 1;

    // Mix once per anchor, then reuse the result for each prior frame.
    // The low byte often contains the fixed marker, so mix in the high bits.
    fn hash(key: u64) -> usize {
        (key ^ (key >> 32))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_right(32) as usize
    }

    fn new(ordered: Vec<(u64, usize)>) -> Self {
        let size = (ordered.len() * 4).next_power_of_two();
        let mut slots = vec![u16::MAX; size];
        let mut overflow = HashMap::new();
        for (index, &(key, pos)) in ordered.iter().enumerate() {
            let slot = &mut slots[Self::hash(key) & (size - 1)];
            if *slot == u16::MAX && index < Self::INDEX as usize {
                *slot = index as u16;
            } else if *slot == u16::MAX || ordered[(*slot & Self::INDEX) as usize].0 != key {
                *slot |= Self::COLLISION;
                overflow.entry(key).or_insert(pos);
            }
        }
        Self {
            ordered,
            slots,
            overflow,
        }
    }

    fn lookup(&self, key: u64, hash: usize) -> Option<usize> {
        let index = self.slots[hash & (self.slots.len() - 1)];
        if index != u16::MAX {
            let (word, pos) = self.ordered[(index & Self::INDEX) as usize];
            if word == key {
                return Some(pos);
            }
            if index & Self::COLLISION == 0 {
                return None;
            }
        } else if self.ordered.len() <= Self::INDEX as usize {
            return None;
        }
        self.overflow.get(&key).copied()
    }
}

impl Piece {
    fn anchors(&self) -> &[(u64, usize)] {
        self.anchors.get_or_init(|| self.cuts(MIN * 4))
    }

    fn cuts(&self, avg: usize) -> Vec<(u64, usize)> {
        let mut a = Vec::new();
        for p in FastCDC::new(&self.bytes, avg / 4, avg, avg * 4) {
            let end = p.offset + p.length;
            if p.length >= 8 {
                a.push((
                    u64::from_le_bytes(self.bytes[end - 8..end].try_into().unwrap()),
                    end - 8,
                ));
            }
        }
        a
    }

    // Reuse one index for the lifetime of a source. The word
    // selects a candidate only. extend checks every byte before copying.
    fn markers(&self) -> &Markers {
        self.markers.get_or_init(|| {
            let bytes = self.bytes.as_slice();
            let end = bytes.len() - 8; // History only admits frames >= 2 * MIN.
            let mut ordered = Vec::with_capacity(bytes.len() / (MIN / 8) + 2);
            let mut from = 0;
            while from < end {
                let Some(offset) = memchr::memchr(0xd3, &bytes[from..end]) else {
                    break;
                };
                let pos = from + offset;
                let key = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                ordered.push((key, pos));
                // Bound work and space even for a run of the marker byte.
                from = pos + MIN / 8;
            }
            if ordered.is_empty() {
                // Binary alphabets without this marker still need shifted matches.
                ordered = self.cuts(MIN);
            } else {
                ordered.push((u64::from_le_bytes(bytes[end..].try_into().unwrap()), end));
            }
            Markers::new(ordered)
        })
    }
}

#[derive(Default)]
pub(super) struct History {
    slots: VecDeque<Option<Arc<Piece>>>,
    binary_peak: usize,
}
pub(super) struct Task {
    present: Option<Arc<Piece>>,
    prior: Vec<(u8, Arc<Piece>)>,
    level: i32,
}

pub(crate) fn use_window(sizes: impl Iterator<Item = u64>) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut total = 0;
    for n in sizes {
        if !(2 << 20..=((WINDOW - 2) * super::BLOCK) as u64).contains(&n) || !seen.insert(n) {
            return false;
        }
        total += n;
    }
    total >= 16 << 20
}

pub(crate) fn diverse(sample: &[u8]) -> bool {
    // Plain text rarely has many high bytes. Avoid populating a frequency
    // table unless the sample could have at least 237 distinct symbols.
    if sample.iter().filter(|v| !v.is_ascii()).count() < 109 {
        return false;
    }
    let mut seen = [false; 256];
    let mut n = 0;
    for &b in sample {
        n += usize::from(!seen[b as usize]);
        seen[b as usize] = true;
    }
    n >= 237
}

// Keep ordinary prose, logs and numeric tables out of the rolling window.
// Require statement terminators and calls in several separated samples.
fn source_frame(raw: &[u8]) -> bool {
    if raw.len() < 512 << 10 || raw.len() > SOURCE_BUDGET {
        return false;
    }
    (0..8)
        .filter(|i| {
            let pos = (raw.len() - 1024) * (2 * i + 1) / 16;
            let s = &raw[pos..pos + 1024];
            !s.contains(&0)
                && memchr::memchr_iter(b';', s).nth(5).is_some()
                && memchr::memchr_iter(b'(', s).nth(2).is_some()
                && memchr::memchr_iter(b'\n', s).nth(3).is_some()
        })
        .nth(1)
        .is_some()
}

impl History {
    pub(super) fn searching_source(&self) -> bool {
        self.slots
            .back()
            .is_some_and(|slot| slot.as_ref().is_some_and(|p| p.source))
    }

    #[cfg(test)]
    fn prepare(&mut self, raw: &[u8], level: i32) -> Task {
        self.prepare_shared(&Arc::new(raw.to_vec()), level)
    }

    pub(super) fn prepare_shared(&mut self, raw: &Arc<Vec<u8>>, level: i32) -> Task {
        // Sparse sampling keeps the CDC search off ordinary text and numeric data.
        let candidate = raw.len() >= 2 * MIN
            && [1, 3, 5, 7].iter().any(|i| {
                let p = (raw.len() - 1024) * i / 8;
                diverse(&raw[p..p + 1024])
            });
        // Borrow history space only after a binary run established a large
        // working set. Source-only jobs keep their independent text path.
        let source = !candidate
            && self.binary_peak >= SOURCE_BUDGET + super::LARGE
            && matches!(level, 3..=5 | 12)
            && source_frame(raw);
        let present = (candidate || source).then(|| {
            Arc::new(Piece {
                bytes: Arc::clone(raw),
                source,
                anchors: OnceLock::new(),
                markers: OnceLock::new(),
            })
        });
        let prior = if present.is_some() {
            self.slots
                .iter()
                .rev()
                .enumerate()
                .filter_map(|(i, b)| {
                    let piece = b.as_ref()?;
                    (piece.source == source).then(|| ((i + 1) as u8, piece.clone()))
                })
                .collect()
        } else {
            Vec::new()
        };
        if self.slots.len() == WINDOW {
            self.slots.pop_front();
        }
        self.slots.push_back(present.clone());
        let binary_bytes: usize = self
            .slots
            .iter()
            .flatten()
            .filter(|piece| !piece.source)
            .map(|piece| piece.bytes.len())
            .sum();
        self.binary_peak = self.binary_peak.max(binary_bytes);
        if self.binary_peak >= SOURCE_BUDGET + super::LARGE {
            // Never displace binary references. Preserve distances when an
            // incoming binary frame reclaims space from the text search.
            let mut remaining = SOURCE_BUDGET.min(self.binary_peak - binary_bytes);
            for slot in self.slots.iter_mut().rev() {
                if let Some(piece) = slot
                    && piece.source
                {
                    if piece.bytes.len() > remaining {
                        *slot = None;
                    } else {
                        remaining -= piece.bytes.len();
                    }
                }
            }
        }
        Task {
            present,
            prior,
            level,
        }
    }
}
struct Match {
    start: usize,
    source: usize,
    len: usize,
    back: u8,
}

fn extend(a: &[u8], b: &[u8], mut x: usize, mut y: usize, lower: usize, back: u8) -> Option<Match> {
    let mut n = 0;
    let end = (a.len() - x).min(b.len() - y);
    while n + 128 <= end && a[x + n..x + n + 128] == b[y + n..y + n + 128] {
        n += 128;
    }
    while n < end && a[x + n] == b[y + n] {
        n += 1;
    }
    while x >= lower + 128 && y >= 128 && a[x - 128..x] == b[y - 128..y] {
        x -= 128;
        y -= 128;
        n += 128;
    }
    while x > lower && y > 0 && a[x - 1] == b[y - 1] {
        x -= 1;
        y -= 1;
        n += 1;
    }
    (n >= MIN).then_some(Match {
        start: x,
        source: y,
        len: n,
        back,
    })
}

// Cap the trial ahead of the original patch. Allow for the stride
// byte and require meaningful savings to cover the extra inverse pass.
fn prefer_lanes(raw: &[u8], patch: &mut Vec<u8>) -> io::Result<bool> {
    let cap = patch.len() - patch.len().div_ceil(50);
    let mut coder = Compressor::new(3)?;
    let lanes = super::shuffle::forward(raw, 8);
    let mut bytes = vec![0; cap];
    let Ok(n) = coder.compress_to_buffer(&lanes, &mut bytes[1..]) else {
        return Ok(false);
    };
    bytes[0] = 8;
    bytes.truncate(n + 1);
    *patch = bytes;
    Ok(true)
}

// MPEG-4 Part 2 video object planes contain short repeated bit patterns.
// Check the start codes in separated regions so one header in an otherwise
// unrelated block cannot select the video path. No media parsing is needed.
pub(super) fn video_packets(raw: &[u8]) -> bool {
    if raw.len() < 1 << 20 {
        return false;
    }
    let marker = memchr::memmem::Finder::new(&[0, 0, 1, 0xb6]);
    [1, 3, 5, 7].iter().all(|i| {
        let pos = (raw.len() - 128 * 1024) * i / 8;
        marker
            .find_iter(&raw[pos..pos + 128 * 1024])
            .nth(1)
            .is_some()
    })
}

impl Task {
    // History admission depends only on the bytes. Small can compare a
    // Balanced encoding without advancing the rolling window a second time.
    pub(super) fn into_balanced(mut self) -> Self {
        self.level = 3;
        self
    }

    pub(super) fn retain(&self) -> bool {
        self.present.is_some()
    }

    // Small has already tried its independent models. Unlike a fast preset,
    // it can accept even a short match when the complete patch is smaller.
    // Include the command table and all residual metadata in the comparison.
    pub(super) fn smaller_patch(&self, limit: usize) -> io::Result<Option<Vec<u8>>> {
        let Some(here) = &self.present else {
            return Ok(None);
        };
        if self.prior.is_empty() {
            return Ok(None);
        }
        let hits = self.matches(here);
        if hits.is_empty() || 3 + COPY_BYTES * hits.len() >= limit {
            return Ok(None);
        }
        let mut patch = Vec::new();
        self.patch(&here.bytes, &hits, &mut patch)?;
        Ok((patch.len() < limit).then_some(patch))
    }

    fn matches(&self, here: &Piece) -> Vec<Match> {
        let mut found = Vec::new();
        let mut lower = 0;
        // Index our own frame before accessing earlier workers' indexes.
        // A failed match in one source need not mask a later exact match.
        if self.level == 3 || here.source {
            let anchors = &here.markers().ordered;
            let sources: Vec<_> = self
                .prior
                .iter()
                .map(|(back, p)| (*back, &p.bytes, p.markers()))
                .collect();
            for &(key, x) in anchors {
                if x < lower {
                    continue;
                }
                let hash = Markers::hash(key);
                for &(back, src, index) in &sources {
                    if let Some(y) = index.lookup(key, hash)
                        && let Some(m) = extend(&here.bytes, src, x, y, lower, back)
                    {
                        lower = m.start + m.len;
                        found.push(m);
                        break;
                    }
                }
            }
            return found;
        }
        // A recent edit can shadow an exact older frame at every anchor.
        // Small can represent the entire original with one copy command.
        if self.level == 12
            && let Some((back, _)) = self.prior.iter().find(|(_, src)| src.bytes == here.bytes)
        {
            return vec![Match {
                back: *back,
                start: 0,
                source: 0,
                len: here.bytes.len(),
            }];
        }
        let anchors = here.anchors();
        let capacity = self.prior.iter().map(|(_, p)| p.anchors().len()).sum();
        let mut index = HashMap::with_capacity(capacity);
        for (i, (_, src)) in self.prior.iter().enumerate() {
            for &(key, y) in src.anchors() {
                index.entry(key).or_insert((i as u8, y as u32));
            }
        }
        for &(key, x) in anchors {
            if x < lower {
                continue;
            }
            let Some(&(i, y)) = index.get(&key) else {
                continue;
            };
            let (back, src) = &self.prior[i as usize];
            if let Some(m) = extend(&here.bytes, &src.bytes, x, y as usize, lower, *back) {
                lower = m.start + m.len;
                found.push(m);
            }
        }
        found
    }

    fn raw_patch(raw: &[u8], hits: &[Match], out: &mut Vec<u8>) -> usize {
        out.extend_from_slice(&(hits.len() as u16).to_le_bytes());
        for m in hits {
            out.push(m.back);
            for v in [m.start, m.source, m.len] {
                out.extend_from_slice(&(v as u32).to_le_bytes());
            }
        }
        // Gather literals directly into the worker's existing output slot.
        // Incompressible residuals already occupy their final positions.
        let tag = out.len();
        out.push(0);
        let mut next = 0;
        for m in hits {
            out.extend_from_slice(&raw[next..m.start]);
            next = m.start + m.len;
        }
        out.extend_from_slice(&raw[next..]);
        tag
    }

    fn patch(&self, raw: &[u8], hits: &[Match], out: &mut Vec<u8>) -> io::Result<()> {
        let tag = Self::raw_patch(raw, hits, out);
        let literals = &out[tag + 1..];
        if literals.len() < 512 {
            return Ok(());
        }
        // Only pay for a shared dictionary on compressible residuals.
        // Select the tail from the largest confirmed match, not the last block.
        let mut payload = zstd::bulk::compress(literals, 3)?;
        if payload.len() >= literals.len() {
            return Ok(());
        }
        let mut kind = 1;
        if literals.len() >= 8192
            && payload.len() * 10 < literals.len() * 9
            && let Some(best) = hits.iter().max_by_key(|m| m.len)
            && let Some((_, piece)) = self.prior.iter().find(|(b, _)| *b == best.back)
            && let Some(dict) = dictionary(&piece.bytes)
        {
            let sample = &literals[..8192];
            let mut coder = Compressor::with_dictionary(3, dict)?;
            if coder.compress(sample)?.len() * 10 < zstd::bulk::compress(sample, 3)?.len() * 9 {
                let shared = coder.compress(literals)?;
                if shared.len() < payload.len() {
                    kind = 1 + best.back;
                    payload = shared;
                }
            }
        }
        if self.level == 3 && refine(literals, &mut payload)? {
            kind = 1;
        }
        out[tag] = kind;
        out.truncate(tag + 1);
        out.extend_from_slice(&payload);
        Ok(())
    }

    pub(super) fn encode(
        &self,
        raw: &[u8],
        encoder: &mut Compressor<'_>,
        out: &mut Vec<u8>,
        backup: &mut Option<Vec<u8>>,
        serial: bool,
    ) -> io::Result<Option<u8>> {
        if let Some(here) = &self.present {
            if here.source {
                if self.prior.is_empty() {
                    return self.independent(raw, encoder, out);
                }
                // Even a long exact copy can be cheaper as independent text.
                // Use the slot for the residual, then compare both full payloads.
                let hits = self.matches(here);
                if hits.iter().map(|m| m.len).sum::<usize>() < raw.len() / 4 {
                    return self.independent(raw, encoder, out);
                }
                self.patch(raw, &hits, out)?;
                let patch = out.clone();
                out.clear();
                let choice = self.independent(raw, encoder, out)?;
                if choice.is_none() {
                    *backup = Some(patch);
                } else if patch.len() < out.len() {
                    out.clear();
                    out.extend_from_slice(&patch);
                    return Ok(Some(PATCH));
                }
                return Ok(choice);
            }
            let hits = self.matches(here);
            if hits.iter().map(|m| m.len).sum::<usize>() >= raw.len() / 16 {
                self.patch(raw, &hits, out)?;
                // A short region copied from history can mask regular 64-bit
                // fields in the remaining literals. Compare the whole field
                // stream against the complete patch, including all commands.
                if self.level == 3
                    && raw.len() >= 1 << 20
                    && out.len() * 5 >= raw.len() * 4
                    && super::shuffle::detect(raw) == Some(8)
                    && prefer_lanes(raw, out)?
                {
                    return Ok(Some(super::SHUFFLE));
                }
                return Ok(Some(PATCH));
            }
            // Sparse matches can still save tens of KiB in binary data.
            // Keep the ordinary Balanced choice unless the complete patch
            // beats it, including any transforms tried later in the slot.
            if self.level == 3 && !hits.is_empty() {
                let choice = self.independent(raw, encoder, out)?;
                if choice == Some(RAW) {
                    // Every match saves at least MIN bytes for a 13-byte
                    // command. The full frame already failed the Zstd probe.
                    Self::raw_patch(raw, &hits, out);
                    return Ok(Some(PATCH));
                }
                // Multiple large, concurrent residual encodes can pin a full
                // extra frame per worker. Compare the literal-only patch
                // directly when the independent choice is already known.
                if !serial {
                    let saved = hits.iter().map(|m| m.len - COPY_BYTES).sum::<usize>();
                    if choice.is_some() && raw.len() - saved + 3 < out.len() {
                        out.clear();
                        Self::raw_patch(raw, &hits, out);
                        return Ok(Some(PATCH));
                    }
                    return Ok(choice);
                }
                let mut patch = Vec::with_capacity(raw.len());
                self.patch(raw, &hits, &mut patch)?;
                if choice.is_none() {
                    *backup = Some(patch);
                } else if patch.len() < out.len() {
                    *out = patch;
                    return Ok(Some(PATCH));
                }
                return Ok(choice);
            }
        }
        self.independent(raw, encoder, out)
    }

    fn independent(
        &self,
        raw: &[u8],
        encoder: &mut Compressor<'_>,
        out: &mut Vec<u8>,
    ) -> io::Result<Option<u8>> {
        if self.present.as_ref().is_some_and(|piece| !piece.source) {
            if self.level == 3 && video_packets(raw) {
                // Take the full-window search directly. These streams already
                // have distributed video markers and would otherwise run a
                // redundant fast pass before reaching the same search.
                out.reserve_exact(zstd::zstd_safe::compress_bound(raw.len()));
                packet_encoder()?.compress_to_buffer(raw, out)?;
                if out.len() * 100 < raw.len() * 99 {
                    return Ok(Some(super::ZSTD));
                }
                out.clear();
            }
            // A broad alphabet alone cannot rule out local repetition.
            // Use a fast full-block pass before deciding to store raw bytes.
            if raw.len() >= 65536
                && diverse(&raw[raw.len() - 1024..])
                && raw
                    .chunks(65536)
                    .all(|s| s.len() < 1024 || diverse(&s[..1024]))
            {
                out.reserve_exact(zstd::zstd_safe::compress_bound(raw.len()));
                Compressor::new(1)?.compress_to_buffer(raw, out)?;
                if out.len() >= raw.len() {
                    out.clear();
                    return Ok(Some(RAW));
                }
                if out.len() * 100 > raw.len() * 99 {
                    return Ok(Some(super::ZSTD));
                }
                out.clear();
            }
        }
        if super::four::encode(raw, out)? {
            return Ok(Some(FOUR));
        }
        if self.level == 3 {
            super::branch::select_matches(raw, encoder)?;
        }
        let mut try_text = false;
        // Use a small paired probe to avoid a redundant full plain pass on
        // 16-bit data and fixed-width records. Keep the ordinary path for uncertain samples.
        if raw.len() >= 256 << 10 {
            let delta = super::delta::promising(raw);
            let stride = if delta {
                None
            } else {
                super::shuffle::detect(raw)
            };
            try_text = self.level == 3
                && self.present.as_ref().is_none_or(|piece| piece.source)
                && !delta
                && stride.is_none();
            if delta || stride.is_some() {
                // Keep record alignment identical across the four sample slices.
                let align = stride.unwrap_or(2);
                let len = 8192 / align * align;
                let transform = |bytes: &[u8]| match stride {
                    Some(n) => super::shuffle::forward(bytes, n),
                    None => super::delta::forward(bytes),
                };
                let mut probe = Vec::with_capacity(32768);
                for i in [1, 3, 5, 7] {
                    let pos = (raw.len() - len) * i / 8 / align * align;
                    probe.extend_from_slice(&raw[pos..pos + len]);
                }
                let transformed = transform(&probe);
                if zstd::bulk::compress(&transformed, 1)?.len() * 100
                    < zstd::bulk::compress(&probe, 1)?.len() * if delta { 90 } else { 96 }
                {
                    let data = transform(raw);
                    // Reset sticky match parameters from a previous frame in the slot.
                    if matches!(self.level, 3 | 5) {
                        use zstd::zstd_safe::CParameter::*;
                        encoder.set_parameter(WindowLog(0))?;
                        encoder.set_parameter(MinMatch(0))?;
                        encoder.set_parameter(ChainLog(0))?;
                        encoder.set_parameter(HashLog(0))?;
                    }
                    encoder.compress_to_buffer(&data, out)?;
                    if out.len() + 1 < raw.len() {
                        if let Some(n) = stride {
                            out.insert(0, n as u8);
                            return Ok(Some(super::SHUFFLE));
                        }
                        return Ok(Some(super::DELTA16));
                    }
                    out.clear();
                }
            }
        }
        if matches!(self.level, 3 | 5) {
            use zstd::zstd_safe::CParameter::{ChainLog, HashLog, MinMatch, WindowLog};
            let mut m = 0;
            let mut window = 0;
            let mut chain = 0;
            let mut hash = 0;
            if raw.len() >= 8192 {
                let s = &raw[raw.len() / 2..raw.len() / 2 + 4096];
                let zero = s.iter().filter(|b| **b == 0).count();
                let spaces = s.iter().filter(|b| **b == b' ').count();
                if raw.len() > 3 << 20 && self.level == 3 && zero == 0 && spaces >= 160 {
                    // Sustained text streams can trade a shorter chain for
                    // a longer frame without growing the match hash table.
                    m = 5;
                    window = 21;
                    // Markup and denser tokens benefit from a wider table.
                    // Ordinary prose can use a smaller, cache-friendly one.
                    let dense = spaces < 480
                        || s.iter()
                            .filter(|&&b| matches!(b, b'[' | b'<' | b'|' | b'{'))
                            .count()
                            >= 160;
                    (hash, chain) = if dense { (18, 14) } else { (17, 15) };
                } else if (480..=1200).contains(&spaces) && zero == 0 {
                    if !s.iter().any(|&b| matches!(b, b'[' | b'<' | b'|' | b'{'))
                        && raw.len() >= 512 << 10
                    {
                        m = 6;
                    }
                    if self.level == 3
                        && m == 0
                        && s.iter()
                            .filter(|&&b| matches!(b, b'[' | b'<' | b'|' | b'{'))
                            .count()
                            >= 128
                    {
                        // A larger short-match table and shorter chain are a
                        // better tradeoff for densely marked-up text.
                        m = 5;
                        chain = 14;
                        hash = 18;
                    }
                } else if self.level == 3 && zero > 512 {
                    m = 4;
                    if raw.len() > 2 << 20 {
                        // Short binary matches are common in zero-padded
                        // records. Keep the search in a nearby working set.
                        chain = 15;
                        hash = 17;
                        window = 19;
                    }
                }
            }
            // Short tails use a size-dependent default. Explicitly reset
            // parameters when reusing a compressor across unrelated frames.
            if raw.len() < 128 << 10 {
                m = 0;
                hash = 0;
                chain = 0;
            }
            encoder.set_parameter(WindowLog(window))?;
            encoder.set_parameter(MinMatch(m))?;
            encoder.set_parameter(ChainLog(chain))?;
            encoder.set_parameter(HashLog(hash))?;
        }
        if try_text && direct_text(raw, out, encoder)? {
            return Ok(Some(super::ZSTD));
        }
        // Very dense numeric records can go straight to the row codec.
        // Space-padded tables often compress well with the ordinary path.
        if raw.len() >= 32768
            && raw[..512].iter().filter(|b| b.is_ascii_digit()).count() > 320
            && rows::promising(raw, raw.len() / 4)
            && let Some(data) = rows::encode(raw)
            && data.len() * 6 < raw.len()
        {
            if let Some(packed) = rows::pack_smaller(&data, data.len())? {
                *out = packed;
                return Ok(Some(PACKED_ROWS));
            }
            out.extend_from_slice(&data);
            return Ok(Some(ROWS));
        }
        Ok(None)
    }
}

#[derive(Clone, Copy)]
enum TextSearch {
    Decimal,
    Prose,
}

fn text_search(raw: &[u8], mut numeric: bool) -> Option<TextSearch> {
    if raw.len() < 1 << 20 {
        return None;
    }
    let mut prose = true;
    for i in [1, 3, 5, 7] {
        let pos = (raw.len() - 1024) * i / 8;
        let sample = &raw[pos..pos + 1024];
        numeric = numeric && sample.iter().filter(|b| b.is_ascii_digit()).count() >= 614;
        prose = prose && sample.iter().filter(|b| b.is_ascii_whitespace()).count() >= 32;
        if sample.contains(&0) || (!numeric && !prose) {
            return None;
        }
    }
    Some(if numeric {
        TextSearch::Decimal
    } else {
        TextSearch::Prose
    })
}

fn text_encoder(search: TextSearch) -> io::Result<Compressor<'static>> {
    use zstd::zstd_safe::CParameter::{ChainLog, ContentSizeFlag, HashLog, MinMatch, WindowLog};
    let numeric = matches!(search, TextSearch::Decimal);
    // Decimal tables produce many short accidental matches. Spend a smaller
    // hash table on longer substrings, leaving more digits to entropy coding.
    // A separate context keeps all parameters on the pooled encoder intact.
    let mut text = Compressor::new(if numeric { 1 } else { 5 })?;
    text.set_parameter(ContentSizeFlag(false))?;
    text.set_parameter(WindowLog(if numeric { 21 } else { 22 }))?;
    text.set_parameter(HashLog(if numeric { 16 } else { 18 }))?;
    text.set_parameter(ChainLog(if numeric { 16 } else { 17 }))?;
    text.set_parameter(MinMatch(if numeric { 7 } else { 6 }))?;
    Ok(text)
}

// Fixed-width decimal measurements often have the same leading digits
// and punctuation, while the low digits change independently. Grouping
// each byte position uses the ordinary v6 shuffle, even mid-record.
// True denotes a new shuffle payload. False keeps the Zstd tag, including
// when a smaller plain Zstd stream won on a mixed table.
pub(super) fn refine_numeric(raw: &[u8], packed: &mut Vec<u8>) -> io::Result<bool> {
    let best = packed.len();
    if raw.len() < 1 << 20 || best < raw.len() / 32 || best > raw.len() / 2 {
        return Ok(false);
    }
    let mut votes = [0; 17];
    let mut decimal = 0;
    for i in [1, 3, 5, 7] {
        let start = (raw.len() - 1024) * i / 8;
        let sample = &raw[start..start + 1024];
        if sample.contains(&0) {
            continue;
        }
        let digits = sample.iter().filter(|b| b.is_ascii_digit()).count();
        if digits < 600 {
            continue;
        }
        let mut dots = memchr::memchr_iter(b'.', sample);
        let Some((first, second)) = dots.next().zip(dots.next()) else {
            continue;
        };
        decimal += 1;
        let stride = second - first;
        if (5..votes.len()).contains(&stride) {
            let pairs = sample
                .iter()
                .zip(&sample[stride..])
                .filter(|&(x, y)| *x == b'.' && *y == b'.')
                .count();
            if pairs * stride >= 896 {
                votes[stride] += 1;
            }
        }
    }
    let Some(stride) = votes.iter().position(|&v| v >= 3) else {
        // Mixed tables can narrowly miss the all-text detector.
        if decimal >= 3 && best * 3 <= raw.len() && best * 2 <= packed.capacity() {
            let mut text = text_encoder(TextSearch::Decimal)?;
            text.set_parameter(zstd::zstd_safe::CParameter::HashLog(12))?;
            compare_text(raw, packed, text)?;
        }
        return Ok(false);
    };
    // Keep the actual winner, including the deeper searches on short
    // parallel jobs. Reuse the worker slot for the transposition. Scratch
    // holds only the incumbent plus a bounded candidate, including its tag.
    let limit = best.min(raw.len() / 5);
    let mut scratch = Vec::with_capacity(best + limit);
    scratch.extend_from_slice(packed);
    scratch.resize(best + limit, 0);
    let mut decimal = short_decimal_encoder()?;
    super::shuffle::forward_into(raw, stride, packed);
    let candidate = decimal.compress_to_buffer(packed, &mut scratch[best + 1..]);
    packed.clear();
    if let Ok(n) = candidate
        && n + 1 < best
    {
        scratch[best] = stride as u8;
        packed.extend_from_slice(&scratch[best..best + 1 + n]);
        return Ok(true);
    }
    packed.extend_from_slice(&scratch[..best]);
    Ok(false)
}

fn direct_text(raw: &[u8], packed: &mut Vec<u8>, encoder: &mut Compressor<'_>) -> io::Result<bool> {
    let Some(search) = text_search(raw, true) else {
        return Ok(false);
    };
    if super::branch::promising(raw) {
        return Ok(false);
    }
    packed.reserve_exact(zstd::zstd_safe::compress_bound(raw.len()));
    let n = text_encoder(search)?.compress_to_buffer(raw, packed)?;
    // Dense rows can be much smaller with a predictor. Highly repetitive
    // text and mixed binary frames also need the full comparison.
    if n < raw.len() / 32 || n * 2 > raw.len() || rows::promising(raw, n) {
        packed.clear();
        return Ok(false);
    }
    if matches!(search, TextSearch::Decimal) {
        if n * 3 <= raw.len() {
            // The ordinary search could still select rows. Leave those
            // frames untouched. Otherwise keep the complete decimal result
            // while checking the ordinary encoder in the same slot.
            if rows::promising(raw, raw.len()) {
                packed.clear();
                return Ok(false);
            }
            let threshold = raw.len() / 3;
            packed.resize(n + threshold + (128 << 10), 0);
            if let Ok(plain) = encoder.compress_to_buffer(raw, &mut packed[n..])
                && plain <= threshold
            {
                // A plain result in this range tries the prose model, not
                // the decimal model. Preserve that comparison as well.
                packed.copy_within(n..n + plain, 0);
                packed.truncate(plain);
                refine_text(raw, packed)?;
                return Ok(true);
            }
            // A larger plain result would repeat the same decimal trial.
            packed.truncate(n);
        }
        refine_decimal(raw, packed)?;
    }
    Ok(true)
}

// In streams of long decimal fields most distant digit matches are
// accidental. Keep the chains close and look further ahead instead.
fn long_decimals(raw: &[u8]) -> bool {
    raw.len() >= 1 << 20
        && [1, 3, 5, 7].iter().all(|i| {
            let pos = (raw.len() - 1024) * i / 8;
            let sample = &raw[pos..pos + 1024];
            sample.iter().filter(|b| b.is_ascii_digit()).count() >= 850
                && memchr::memchr_iter(b'.', sample).nth(30).is_some()
        })
}

// Prose and marked-up text repeat whole words and longer phrases. Skip
// short matches there, and spend the saved work looking further ahead.
// Require consistent samples to avoid switching mixed or binary frames.
fn word_text(raw: &[u8]) -> bool {
    raw.len() >= 2 << 20
        && [1, 3, 5, 7].iter().all(|i| {
            let pos = (raw.len() - 1024) * i / 8;
            let mut letters = 0;
            let mut delimiters = 0;
            let mut syntax = 0;
            for &byte in &raw[pos..pos + 1024] {
                match byte {
                    b'a'..=b'z' | b'A'..=b'Z' => letters += 1,
                    b'<' | b'>' | b'(' | b')' => delimiters += 1,
                    b'{' | b'}' | b'_' | b';' => syntax += 1,
                    _ if byte.is_ascii_graphic() || byte.is_ascii_whitespace() => {}
                    _ => return false,
                }
            }
            syntax < 48 && (letters * 3 >= 2048 || (letters >= 192 && delimiters >= 96))
        })
}

// Source and markup repeat long constructs interspersed with short names.
// Keep five-byte matches, and use a smaller hash table for a deeper search.
fn structured_text(raw: &[u8]) -> bool {
    raw.len() >= 1 << 20
        && [1, 3, 5, 7].iter().all(|i| {
            let start = (raw.len() - 1024) * i / 8;
            let mut letters = 0;
            let mut syntax = 0;
            let mut other = 0;
            for &byte in &raw[start..start + 1024] {
                match byte {
                    0 => return false,
                    b'a'..=b'z' | b'A'..=b'Z' => letters += 1,
                    b'{' | b'}' | b';' | b'(' | b')' | b'[' | b']' | b':' | b'#' | b'=' | b'>'
                    | b'<' | b'_' => syntax += 1,
                    _ if byte.is_ascii_graphic() || byte.is_ascii_whitespace() => {}
                    _ => other += 1,
                }
            }
            letters >= 256 && syntax >= 12 && other <= 32
        })
}

fn deep_candidate(n: usize, best: usize) -> bool {
    n >= 256 << 10 && best * 100 > n && best * 10 <= n * 7
}

fn lazy_encoder(
    hash: u32,
    search: u32,
    min_match: u32,
    target: u32,
) -> io::Result<Compressor<'static>> {
    use zstd::zstd_safe::{CParameter::*, Strategy as Mode};
    let mut coder = Compressor::new(5)?;
    for p in [
        ContentSizeFlag(false),
        WindowLog(22),
        HashLog(hash),
        ChainLog(18),
        SearchLog(search),
        MinMatch(min_match),
        TargetLength(target),
        Strategy(Mode::ZSTD_lazy2),
    ] {
        coder.set_parameter(p)?;
    }
    Ok(coder)
}

fn packet_encoder() -> io::Result<Compressor<'static>> {
    lazy_encoder(20, 2, 4, 32)
}

// Some binary frames contain distant short repeats. Give these a
// full-frame window, with a short lazy search and a small savings floor.
// Keep the original stream if the alternative misses or does not fit.
pub(super) fn binary_trial(raw: &[u8], packed: &mut Vec<u8>, parallel: bool) -> io::Result<()> {
    let best = packed.len();
    let coder = packet_encoder()?;
    let recycle = parallel
        && raw.len() == super::LARGE
        && packed.capacity() >= zstd::zstd_safe::compress_bound(raw.len());
    bounded_trial(coder, raw, packed, 0, best - best.div_ceil(256), recycle);
    Ok(())
}

/// One more search for a finished Balanced frame. It never changes the
/// frame's kind, and never replaces a payload with a longer one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Search {
    /// Optimal parsing, for bytes that already compress well.
    Deep,
    /// A short lazy search, for bytes that barely compress.
    Packet,
    /// Lanes of grouped bytes. Records that pack well get optimal parsing,
    /// the rest and 16-bit differences a lazy search.
    Lanes,
    /// A lazy search in a stream of packed number columns.
    Rows,
}

impl Search {
    pub(super) fn choose(kind: u8, level: i32, raw: &[u8], best: usize) -> Option<Self> {
        let n = raw.len();
        if n < 64 << 10 || best * 100 <= n {
            return None;
        }
        match kind {
            super::ZSTD if deep_candidate(n, best) => Some(Self::Deep),
            // Level 3 already gives video packets this search as a first pass.
            super::ZSTD
                if n >= 256 << 10
                    && best * 10 > n * 7
                    && (best * 100 < n * 96 || uneven_bytes(raw))
                    && !(level == 3 && video_packets(raw)) =>
            {
                Some(Self::Packet)
            }
            super::DELTA16 | super::SHUFFLE if best * 10 <= n * 9 => Some(Self::Lanes),
            PACKED_ROWS => Some(Self::Rows),
            _ => None,
        }
    }

    /// Search the bytes behind a finished payload. Transformed frames keep
    /// no copy of them, so decode the first result again. Nothing else reads
    /// an unshared input once its frame has a kind, so decode over it.
    pub(super) fn run(
        self,
        raw: &mut Arc<Vec<u8>>,
        packed: &mut Vec<u8>,
        stride: bool,
        parallel: bool,
    ) -> io::Result<()> {
        let (header, coder) = match self {
            Self::Deep => return refine(raw, packed).map(drop),
            Self::Packet => return binary_trial(raw, packed, parallel),
            Self::Lanes if stride && deep_candidate(raw.len(), packed.len()) => {
                (1, text_coder(false, 19, 4, 5)?)
            }
            // Skipping four- and five-byte matches costs little here, since
            // equal fields sit side by side. It also speeds up decoding.
            Self::Lanes => (usize::from(stride), lazy_encoder(19, 5, 6, 48)?),
            Self::Rows => (4, lazy_encoder(19, 4, 4, 48)?),
        };
        let mut copy;
        let data = match Arc::get_mut(raw) {
            Some(raw) => raw,
            None => {
                copy = vec![0; raw.len()];
                &mut copy
            }
        };
        let n = zstd::bulk::decompress_to_buffer(&packed[header..], data)?;
        let cap = packed.len() - header - 1;
        bounded_trial(coder, &data[..n], packed, header, cap, false);
        Ok(())
    }
}

// Photos and office files can store almost incompressible streams with a
// skewed byte histogram, where short matches still save a few percent.
// Encrypted and tightly packed data is flat, so another search is wasted.
// Sample one page in eight and compare the sum of squares to a flat one.
fn uneven_bytes(raw: &[u8]) -> bool {
    let mut counts = [0u64; 256];
    let mut total = 0;
    for page in raw.chunks(4096).step_by(8) {
        for &b in page {
            counts[usize::from(b)] += 1;
        }
        total += page.len() as u64;
    }
    let squares: u64 = counts.iter().map(|n| n * n).sum();
    squares * 256 * 32 > total * total * 33
}

fn text_coder(
    decimal: bool,
    hash: u32,
    search: u32,
    min_match: u32,
) -> io::Result<Compressor<'static>> {
    use zstd::zstd_safe::{CParameter::*, Strategy as Mode};
    let mut deep = Compressor::new(9)?;
    for parameter in [
        ContentSizeFlag(false),
        WindowLog(22),
        ChainLog(if decimal { 15 } else { 20 }),
        HashLog(hash),
        SearchLog(search),
        MinMatch(min_match),
        // Keep comparing parses until a match is this long. Highly
        // repetitive frames shrink by up to a tenth, and decode as fast.
        TargetLength(256),
        Strategy(Mode::ZSTD_btopt),
    ] {
        deep.set_parameter(parameter)?;
    }
    Ok(deep)
}

impl Task {
    // Strong text evidence lets us skip the preliminary level-five
    // encode. Keep references, numeric predictors and mixed data on
    // their ordinary paths, as well as unusually dense or sparse text.
    pub(super) fn direct_words(
        &self,
        raw: &[u8],
        out: &mut Vec<u8>,
        idle: &mut Option<Compressor<'static>>,
    ) -> io::Result<bool> {
        if self.level != 3
            || raw.len() < 1 << 20
            || self
                .present
                .as_ref()
                .is_some_and(|p| !p.source || !self.prior.is_empty())
        {
            return Ok(false);
        }
        let word = word_text(raw);
        if (!word && !structured_text(raw))
            || rows::promising(raw, raw.len())
            || !matches!(text_search(raw, true), Some(TextSearch::Prose))
        {
            return Ok(false);
        }
        // Release the idle per-worker dictionary before the larger
        // search, just as the ordinary two-pass route does.
        *idle = None;
        let mut coder = if word {
            text_coder(false, 19, 5, 6)?
        } else {
            text_coder(false, 18, 4, 5)?
        };
        out.clear();
        // Zstd needs a few spare bytes to finish. Leave room for them, so the
        // result never depends on the buffer left by an earlier frame.
        out.reserve_exact(raw.len() / 2 + 64);
        if let Ok(n) = coder.compress_to_buffer(raw, out)
            && (raw.len() / 32..=raw.len() / 2).contains(&n)
        {
            return Ok(true);
        }
        out.clear();
        Ok(false)
    }
}

// Spend extra search time on compressible data. Near-raw frames
// can shrink slightly while creating many more short matches to decode.
// Require a material win before replacing the original Zstd stream.
pub(super) fn refine(raw: &[u8], current: &mut Vec<u8>) -> io::Result<bool> {
    let best = current.len();
    if !deep_candidate(raw.len(), best) {
        return Ok(false);
    }
    let decimal = long_decimals(raw);
    let (hash, search, min_match) = if decimal {
        (12, 6, 5)
    } else if word_text(raw) {
        (19, 5, 6)
    } else if structured_text(raw) {
        (18, 4, 5)
    } else {
        (19, 4, 5)
    };
    let deep = text_coder(decimal, hash, search, min_match)?;
    // We have already paid for the deep search. Keep improvements of at
    // least one percent on compressible frames, with no extra trial.
    Ok(bounded_trial(
        deep,
        raw,
        current,
        0,
        best - best.div_ceil(100),
        false,
    ))
}

/// Normalize the addresses in machine code and compress it. Leave the
/// normalized bytes in raw and their compressed form in out, or restore the
/// input if they do not shrink. A deep search first releases the worker's
/// idle encoder, since it brings its own, larger workspace.
pub(super) fn pack_code(
    raw: &mut [u8],
    out: &mut Vec<u8>,
    idle: &mut Option<Compressor<'static>>,
) -> io::Result<bool> {
    use super::branch::{quick, transform};
    transform(raw, false);
    // The deep search beat both quick ones on every frame from real programs.
    // Start with it when four short samples already shrink enough.
    if raw.len() >= 256 << 10 {
        let sample: Vec<_> = [1, 3, 5, 7]
            .iter()
            .flat_map(|i| &raw[(raw.len() - 16384) * i / 8..][..16384])
            .copied()
            .collect();
        if zstd::bulk::compress(&sample, 3)?.len() * 10 <= sample.len() * 7 {
            *idle = None;
            text_coder(false, 19, 4, 5)?.compress_to_buffer(raw, out)?;
            if out.len() < raw.len() {
                return Ok(true);
            }
        }
    }
    if quick(raw, out)? {
        if deep_candidate(raw.len(), out.len()) {
            *idle = None;
            refine(raw, out)?;
        }
        return Ok(true);
    }
    transform(raw, true);
    out.clear();
    Ok(false)
}

/// Group the bytes of a finished frame by their position in numbers or
/// records, if that beats its present payload. The next search then runs on
/// the lanes.
pub(super) fn regroup(
    raw: &[u8],
    kind: u8,
    packed: &mut Vec<u8>,
    encoder: impl FnOnce() -> io::Result<Compressor<'static>>,
) -> io::Result<bool> {
    let n = raw.len();
    let best = if kind == RAW { n } else { packed.len() };
    if n < 256 << 10 || best * 100 <= n {
        return Ok(false);
    }
    let present = (kind == super::SHUFFLE).then(|| usize::from(packed[0]));
    let dense = present.is_none() && best * 100 > n * 93;
    let Some((stride, share)) = super::shuffle::compare(raw, present, dense)? else {
        return Ok(false);
    };
    // The sample is rough. A frame that is grouped already gets the benefit
    // of the doubt, and one that barely shrinks needs a clear gain first.
    let limit = match present {
        Some(_) => 1020,
        None if dense => 985,
        None => 1005,
    };
    if share >= limit {
        return Ok(false);
    }
    let lanes = super::shuffle::forward(raw, stride);
    if kind == RAW {
        // The buffer can hold a rejected trial. Leave room for the stride.
        packed.clear();
        packed.push(0);
    }
    let cap = best - best.div_ceil(50);
    let wins = bounded_trial(encoder()?, &lanes, packed, 1, cap, false);
    if wins {
        packed[0] = stride as u8;
    }
    Ok(wins)
}

/// Number columns take about three times as long to restore as plain Zstd.
/// Store a table that way when a cheap search needs no more space for it.
pub(super) fn plain_table(raw: &[u8], packed: &mut Vec<u8>) -> io::Result<bool> {
    let coder = lazy_encoder(18, 4, 6, 32)?;
    Ok(bounded_trial(coder, raw, packed, 0, packed.len(), false))
}

// A short tail can fit beside the incumbent in a recycled full-size slot.
// Keep the same output limit, including on failed trials. The first header
// bytes of the incumbent stay in front of a winner.
fn bounded_trial(
    mut coder: Compressor<'_>,
    raw: &[u8],
    current: &mut Vec<u8>,
    header: usize,
    cap: usize,
    recycle: bool,
) -> bool {
    let best = current.len();
    if best + cap <= current.capacity() {
        current.resize(best + cap, 0);
        let result = coder.compress_to_buffer(raw, &mut current[best..]);
        drop(coder);
        if let Ok(n) = result {
            current.copy_within(best..best + n, header);
            current.truncate(header + n);
            return true;
        }
        current.truncate(best);
    } else {
        let mut scratch = Vec::with_capacity(cap);
        if coder.compress_to_buffer(raw, &mut scratch).is_ok() {
            if recycle || header > 0 {
                // Parallel 4 MiB slots repeatedly need a full output buffer.
                // Release the coder and keep the existing allocation rather
                // than replacing it with a short-lived undersized winner.
                drop(coder);
                current.truncate(header);
                current.extend_from_slice(&scratch);
            } else {
                *current = scratch;
            }
            return true;
        }
    }
    false
}

/// Compare a wider text search with the complete ordinary Zstd winner.
/// Keep both in the slot's existing allocation. A poor candidate cannot
/// overwrite the original or grow the buffer, even on a mixed frame.
pub(super) fn refine_text(raw: &[u8], packed: &mut Vec<u8>) -> io::Result<()> {
    let best = packed.len();
    if best < raw.len() / 32 || best * 2 > raw.len() || best * 2 > packed.capacity() {
        return Ok(());
    }
    let Some(search) = text_search(raw, best * 3 > raw.len()) else {
        return Ok(());
    };
    compare_text(raw, packed, text_encoder(search)?)?;
    refine_decimal(raw, packed)
}

// Short decimal values in arrays repeat punctuation and leading digits.
// A tiny table favors nearby matches and leaves unrelated digits as literals.
// Keep the full previous result for comparison, including on mixed frames.
fn refine_decimal(raw: &[u8], packed: &mut Vec<u8>) -> io::Result<()> {
    if ![1, 3, 5, 7].iter().all(|i| {
        let pos = (raw.len() - 1024) * i / 8;
        let sample = &raw[pos..pos + 1024];
        sample.iter().filter(|&&b| b == b'.').count() >= 102
            && sample.iter().filter(|b| b.is_ascii_digit()).count() >= 614
    }) {
        return Ok(());
    }
    compare_text(raw, packed, short_decimal_encoder()?)
}

fn short_decimal_encoder() -> io::Result<Compressor<'static>> {
    use zstd::zstd_safe::CParameter::{HashLog, MinMatch};
    let mut text = text_encoder(TextSearch::Decimal)?;
    text.set_parameter(HashLog(11))?;
    text.set_parameter(MinMatch(6))?;
    Ok(text)
}

fn compare_text(raw: &[u8], packed: &mut Vec<u8>, mut text: Compressor<'_>) -> io::Result<()> {
    let best = packed.len();
    debug_assert!(best * 2 <= packed.capacity());
    packed.resize(best * 2, 0);
    let result = text.compress_to_buffer(raw, &mut packed[best..]);
    if let Ok(n) = result
        && n < best
    {
        packed.copy_within(best..best + n, 0);
        packed.truncate(n);
    } else {
        // The candidate can exhaust its output slice. The first half
        // remains a complete valid stream even when compression fails.
        packed.truncate(best);
    }
    Ok(())
}

fn dictionary(bytes: &[u8]) -> Option<&[u8]> {
    let tail = &bytes[bytes.len().saturating_sub(65536)..];
    (!tail.is_empty() && !tail.starts_with(&0xec30a437u32.to_le_bytes())).then_some(tail)
}
#[cfg(test)]
pub(super) fn decode_rows(data: &[u8], len: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    decode_rows_into(data, len, &mut out)?;
    Ok(out)
}

pub(super) fn decode_rows_into(mut data: &[u8], len: usize, out: &mut Vec<u8>) -> io::Result<()> {
    let n = u32::from_le_bytes(take(&mut data)?) as usize;
    if n == 0 || n > len {
        return Err(invalid());
    }
    let bytes = zstd::bulk::decompress(data, n)?;
    if bytes.len() != n {
        return Err(invalid());
    }
    rows::decode_into(&bytes, len, out)
}
#[cfg(test)]
fn restore(
    data: &[u8],
    len: usize,
    prior: &VecDeque<Vec<u8>>,
    out: &mut Vec<u8>,
) -> io::Result<()> {
    restore_with(data, len, out, |back: u8| {
        prior
            .iter()
            .rev()
            .nth(usize::from(back).checked_sub(1).ok_or_else(invalid)?)
            .map(Vec::as_slice)
            .ok_or_else(invalid)
    })
}

fn copy_count(input: &mut impl Read) -> io::Result<usize> {
    let count = u16::from_le_bytes(take(input)?) as usize;
    if !(1..=MAX_MATCHES).contains(&count) {
        return Err(invalid());
    }
    Ok(count)
}

const COPY_BYTES: usize = 13;
const COPY_BATCH: usize = 128;

// Probe only the copy table and optional dictionary ID. Never trust an
// unchecked distance as a frame number, including on the second read.
pub(super) fn dependencies(mut input: impl Read) -> io::Result<u8> {
    let mut mask = 0;
    let mut add = |back: u8| -> io::Result<()> {
        if !(1..=WINDOW as u8).contains(&back) {
            return Err(invalid());
        }
        mask |= 1u8 << (back - 1);
        Ok(())
    };
    // A selected extraction may be probing a file, not a memory buffer.
    // Read up to 128 commands per request, stopping before the literals.
    let mut left = copy_count(&mut input)?;
    let mut batch = [0; COPY_BATCH * COPY_BYTES + 1];
    loop {
        let n = left.min(COPY_BATCH);
        left -= n;
        let size = n * COPY_BYTES;
        input.read_exact(&mut batch[..size + usize::from(left == 0)])?;
        for command in batch[..size].as_chunks::<COPY_BYTES>().0 {
            add(command[0])?;
        }
        if left == 0 {
            let dict = batch[size];
            if dict > 1 {
                add(dict - 1)?;
            }
            return Ok(mask);
        }
    }
}

fn copy_fields(command: &[u8; COPY_BYTES]) -> (u8, usize, usize, usize) {
    let word = |at| u32::from_le_bytes(command[at..at + 4].try_into().unwrap()) as usize;
    (command[0], word(1), word(5), word(9))
}

pub(super) fn patch_header_size(count: [u8; 2]) -> io::Result<usize> {
    Ok(3 + copy_count(&mut count.as_slice())? * COPY_BYTES)
}

#[cfg(test)]
pub(super) fn restore_with<'a>(
    data: &[u8],
    len: usize,
    out: &mut Vec<u8>,
    history: impl Fn(u8) -> io::Result<&'a [u8]>,
) -> io::Result<()> {
    restore_with_tail(data, len, out, None, history)
}

// A full indexed restore can read uncompressed literals into the output
// tail. The ordinary and prefilled paths validate exactly the same commands.
pub(super) fn restore_with_tail<'a>(
    mut data: &[u8],
    len: usize,
    out: &mut Vec<u8>,
    tail: Option<usize>,
    history: impl Fn(u8) -> io::Result<&'a [u8]>,
) -> io::Result<()> {
    let count = copy_count(&mut data)?;
    let (table, payload) = data
        .split_at_checked(count * COPY_BYTES)
        .ok_or_else(invalid)?;
    let (&kind, data) = payload.split_first().ok_or_else(invalid)?;
    let commands = table.as_chunks::<COPY_BYTES>().0;
    // Resolve each previous frame at most once. Keep the compact on-disk
    // commands as our copy plan instead of allocating a vector of slices.
    // A valid copy source always contains at least MIN bytes.
    let mut sources = [&[][..]; WINDOW + 1];
    let mut resolve = |back: u8| -> io::Result<&'a [u8]> {
        if !(1..=WINDOW as u8).contains(&back) {
            return Err(invalid());
        }
        let slot = &mut sources[usize::from(back)];
        if slot.is_empty() {
            *slot = history(back)?;
        }
        Ok(*slot)
    };
    let mut left = len;
    let mut next = 0;
    for command in commands {
        let (back, start, source, n) = copy_fields(command);
        if start < next || start > len || n < MIN || n > len - start {
            return Err(invalid());
        }
        let frame = resolve(back)?;
        if source > frame.len() || n > frame.len() - source {
            return Err(invalid());
        }
        next = start + n;
        left -= n;
    }
    let dict = if kind > 1 {
        dictionary(resolve(kind - 1)?).ok_or_else(invalid)?
    } else {
        &[][..]
    };
    // Only replay the immutable table after checking every source and
    // destination range. Both paths use portable bulk slice copies.
    let copies = commands.iter().map(|command| {
        let (back, start, source, n) = copy_fields(command);
        (start, &sources[usize::from(back)][source..source + n])
    });
    if kind != 0 || tail.is_some() {
        // Decode into the final buffer's tail. Each reference fills part
        // of the gap between the write cursor and the unread literals.
        // The trailing literals are already in their final positions.
        let mut read = len - left;
        if let Some(n) = tail {
            if kind != 0 || !data.is_empty() || n != left || out.len() != len {
                return Err(invalid());
            }
        } else {
            if out.capacity() < len {
                *out = vec![0; len];
            } else {
                out.resize(len, 0);
            }
            let n = zstd::bulk::Decompressor::with_dictionary(dict)?
                .decompress_to_buffer(data, &mut out[read..])?;
            if n != left {
                return Err(invalid());
            }
        }
        let mut write = 0;
        for (start, bytes) in copies {
            let gap = start - write;
            out.copy_within(read..read + gap, write);
            read += gap;
            write = start + bytes.len();
            debug_assert!(write <= read);
            out[start..write].copy_from_slice(bytes);
        }
        return Ok(());
    }
    let mut remaining = data;
    if remaining.len() != left {
        return Err(invalid());
    }
    out.clear();
    out.reserve_exact(len);
    for (start, bytes) in copies {
        let (prefix, rest) = remaining.split_at(start - out.len());
        out.extend_from_slice(prefix);
        out.extend_from_slice(bytes);
        remaining = rest;
    }
    out.extend_from_slice(remaining);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_only_replace_a_larger_patch_and_keep_the_full_tail() -> io::Result<()> {
        let input = b"abcdefg!".repeat(165_536);
        let mut raw = input;
        raw.extend_from_slice(b"odd");
        let mut patch = vec![7; 100];
        assert!(!prefer_lanes(&raw, &mut patch)?);
        assert_eq!(patch, [7; 100]);
        patch.resize(raw.len(), 7);
        assert!(prefer_lanes(&raw, &mut patch)?);
        assert_eq!(patch[0], 8);
        let decoded = zstd::bulk::decompress(&patch[1..], raw.len())?;
        assert!(super::super::shuffle::inverse(&decoded, 8) == raw);
        Ok(())
    }

    #[test]
    fn normalized_search_restores_the_input_on_a_miss() -> io::Result<()> {
        use super::super::branch::transform;
        let mut state = 42u32;
        let mut raw: Vec<_> = (0..256 << 10)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        let original = raw.clone();
        let mut out = Vec::with_capacity(zstd::zstd_safe::compress_bound(raw.len()));
        assert!(!pack_code(&mut raw, &mut out, &mut None)?);
        assert!(out.is_empty());
        assert_eq!(raw, original);
        raw.fill(0xe8);
        assert!(pack_code(&mut raw, &mut out, &mut None)?);
        let mut restored = zstd::bulk::decompress(&out, raw.len())?;
        transform(&mut restored, true);
        assert!(restored.iter().all(|&v| v == 0xe8));
        Ok(())
    }

    #[test]
    fn one_search_matches_the_former_three_on_code() -> io::Result<()> {
        use super::super::branch::{quick, transform};
        const N: usize = 1 << 20;
        let mut state = 7u32;
        let mut random = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 7) % n
        };
        // Calls to a few fixed targets between short groups of known bytes.
        let groups: Vec<[u8; 6]> = (0..60).map(|_| [0; 6].map(|_| random(256) as u8)).collect();
        let mut code = Vec::with_capacity(N + 64);
        while code.len() < N {
            let target = (random(40) * 4096).wrapping_sub(code.len() as u32 + 5);
            code.push(0xe8);
            code.extend_from_slice(&target.to_le_bytes());
            for _ in 0..random(5) {
                code.extend_from_slice(&groups[random(60) as usize]);
                code.push(random(16) as u8);
            }
        }
        // Noise at the four sample positions hides the code around it.
        let mut hidden = code.clone();
        for i in [1, 3, 5, 7] {
            let pos = (hidden.len() - 16384) * i / 8;
            hidden[pos..pos + 16384].fill_with(|| random(256) as u8);
        }
        for original in [code, hidden] {
            let mut raw = original.clone();
            transform(&mut raw, false);
            let bound = zstd::zstd_safe::compress_bound(raw.len());
            let mut former = Vec::with_capacity(bound);
            assert!(quick(&raw, &mut former)?);
            let first = former.len();
            assert!(refine(&raw, &mut former)?);
            assert!(former.len() < first);
            let mut input = original.clone();
            let mut out = Vec::with_capacity(bound);
            assert!(pack_code(&mut input, &mut out, &mut None)?);
            assert!(out == former && input == raw);
            let mut restored = zstd::bulk::decompress(&out, raw.len())?;
            transform(&mut restored, true);
            assert!(restored == original);
        }
        Ok(())
    }

    #[test]
    fn structured_search_requires_consistent_code_or_markup() {
        let mut source = b"let result = parse(value); ".repeat(1 << 16);
        assert!(structured_text(&source));
        assert!(!structured_text(&source[..65536]));
        let len = source.len();
        source[len / 4..len / 2].fill(0);
        assert!(!structured_text(&source));
        assert!(structured_text(&b"<p>value</p>".repeat(1 << 17)));
        assert!(!structured_text(&b"0.1234567890123456,".repeat(1 << 16)));
        assert!(!structured_text(&b"some ordinary words ".repeat(1 << 16)));
    }

    #[test]
    fn word_search_requires_large_consistent_text() {
        let mut data = b"some ordinary words ".repeat(1 << 17);
        assert!(word_text(&data));
        assert!(!word_text(&data[..1 << 20]));
        let n = data.len();
        data[n / 4..n / 2].fill(0);
        assert!(!word_text(&data));
        assert!(word_text(&b"<li>text</li>".repeat(1 << 18)));
        assert!(!word_text(&b"let id = f(a, b); ".repeat(1 << 17)));
        assert!(!word_text(&b"0.1234567890123456,".repeat(1 << 17)));
    }

    #[test]
    fn decimal_probe_requires_digits_and_separators_across_the_whole_frame() {
        let mut data = b"0.1234567890123456,".repeat(65536);
        assert!(long_decimals(&data));
        assert!(!long_decimals(&data[..65536]));
        let n = data.len();
        data[n / 4..n / 2].fill(b'0');
        assert!(!long_decimals(&data));
        data.fill(b'.');
        assert!(!long_decimals(&data));
    }
    #[test]
    fn parallel_binary_winner_keeps_the_full_slot_and_exact_payload() -> io::Result<()> {
        let raw = b"aaBBccDD".repeat(super::super::LARGE / 8);
        let mut slot = Vec::with_capacity(zstd::zstd_safe::compress_bound(raw.len()));
        slot.resize(raw.len() * 3 / 4, 42);
        let mut reference = slot.clone();
        let storage = slot.as_ptr();
        binary_trial(&raw, &mut reference, false)?;
        binary_trial(&raw, &mut slot, true)?;
        assert_eq!(storage, slot.as_ptr());
        assert_eq!(slot, reference);
        assert_eq!(zstd::bulk::decompress(&slot, raw.len())?, raw);
        Ok(())
    }

    #[test]
    fn binary_trial_uses_tail_room_or_moves_identical_winner() -> io::Result<()> {
        let raw = b"aaBBccDD".repeat(1 << 18);
        let best = raw.len() * 3 / 4;
        let mut tight = vec![42; best];
        let mut recycled = Vec::with_capacity(raw.len() * 2);
        recycled.extend_from_slice(&tight);
        let old_tight = tight.as_ptr();
        let old_recycled = recycled.as_ptr();
        binary_trial(&raw, &mut tight, false)?;
        binary_trial(&raw, &mut recycled, false)?;
        assert_ne!(old_tight, tight.as_ptr());
        assert_eq!(old_recycled, recycled.as_ptr());
        assert_eq!(tight, recycled);
        assert_eq!(zstd::bulk::decompress(&tight, raw.len())?, raw);
        // Even an unsuccessful attempt in a spare tail must restore length.
        recycled.clear();
        recycled.extend_from_slice(&[1, 2, 3]);
        binary_trial(&raw, &mut recycled, false)?;
        assert_eq!(recycled, [1, 2, 3]);
        Ok(())
    }

    #[test]
    fn binary_trial_preserves_shorter_input_and_can_roundtrip() -> io::Result<()> {
        let data = b"a123bcde".repeat(1 << 17);
        let mut packed = vec![1, 2, 3];
        binary_trial(&data, &mut packed, false)?;
        assert_eq!(packed, [1, 2, 3]);
        packed.resize(data.len(), 0);
        binary_trial(&data, &mut packed, false)?;
        assert_eq!(zstd::bulk::decompress(&packed, data.len())?, data);
        Ok(())
    }

    #[test]
    fn deeper_search_keeps_the_winner_on_a_miss() -> io::Result<()> {
        // A high-entropy input will not fit inside the limited output buffer.
        let mut state = 42u32;
        let noise: Vec<u8> = (0..256 << 10)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        for spare in [0, noise.len()] {
            let mut payload = Vec::with_capacity(noise.len() / 3 + spare);
            payload.resize(noise.len() / 3, 17);
            let original = payload.clone();
            assert!(!refine(&noise, &mut payload)?);
            assert_eq!(payload, original);
            let data = vec![b'x'; noise.len()];
            assert!(refine(&data, &mut payload)?);
            assert_eq!(zstd::bulk::decompress(&payload, data.len())?, data);
            assert!(!refine(&data, &mut payload)?);
        }
        Ok(())
    }

    #[test]
    fn second_search_follows_the_kind_and_ratio() {
        use super::super::{DELTA16, SHUFFLE, ZSTD};
        let flat = noise(1 << 20);
        let mut uneven = flat.clone();
        uneven.iter_mut().step_by(40).for_each(|b| *b = 255);
        let choose =
            |kind, raw: &[u8], percent| Search::choose(kind, 3, raw, raw.len() * percent / 100 + 1);
        for (percent, expected) in [
            (0, None),
            (2, Some(Search::Deep)),
            (69, Some(Search::Deep)),
            (70, Some(Search::Packet)),
            (95, Some(Search::Packet)),
            (96, None),
        ] {
            assert_eq!(choose(ZSTD, &flat, percent), expected, "{percent}");
        }
        assert_eq!(choose(ZSTD, &uneven, 99), Some(Search::Packet));
        assert_eq!(choose(ZSTD, &uneven[..128 << 10], 50), None);
        for kind in [DELTA16, SHUFFLE] {
            assert_eq!(choose(kind, &flat, 89), Some(Search::Lanes));
            assert_eq!(choose(kind, &flat, 90), None);
            assert_eq!(choose(kind, &flat[..32 << 10], 50), None);
        }
        assert_eq!(choose(PACKED_ROWS, &flat, 10), Some(Search::Rows));
        // Address-normalized frames are searched before their input is lost.
        for kind in [RAW, ROWS, PATCH, FOUR, BRANCH] {
            assert_eq!(choose(kind, &uneven, 50), None);
        }
    }

    #[test]
    fn second_search_shrinks_each_kind_of_stream() -> io::Result<()> {
        let random = noise(3 << 20);
        // Short repeats at long distances, between bytes that never repeat.
        let phrases: Vec<_> = random[..1 << 20]
            .chunks(16)
            .enumerate()
            .flat_map(|(i, new)| {
                let old = i * 7919 % 4096 * 16;
                [new, &random[old..old + 6]].concat()
            })
            .collect();
        for (search, header, level) in [
            (Search::Packet, 0, 1),
            (Search::Lanes, 1, 1),
            (Search::Rows, 4, 1),
        ] {
            let mut packed = vec![9; header];
            packed.extend(zstd::bulk::compress(&phrases, level)?);
            let first = packed.len();
            search.run(
                &mut Arc::new(phrases.clone()),
                &mut packed,
                header == 1,
                false,
            )?;
            assert!(packed.len() * 100 < first * 99, "{search:?}");
            assert_eq!(packed[..header], vec![9; header]);
            assert!(zstd::bulk::decompress(&packed[header..], phrases.len())? == phrases);
        }
        Ok(())
    }

    #[test]
    fn second_search_keeps_a_payload_it_cannot_shrink() -> io::Result<()> {
        let lanes = b"aaaaaaaabbbbbbbbccccccccc0123456".repeat(1 << 13);
        for (search, header) in [(Search::Lanes, vec![8]), (Search::Rows, vec![0, 0, 4, 0])] {
            let mut first = header.clone();
            first.extend(zstd::bulk::compress(&lanes, 1)?);
            first.push(0);
            // A trailing byte is not a valid stream, so the caller sees it.
            assert!(
                search
                    .run(&mut Arc::new(lanes.clone()), &mut first, true, false)
                    .is_err()
            );
            first.pop();
            let mut packed = first.clone();
            search.run(&mut Arc::new(lanes.clone()), &mut packed, true, false)?;
            assert!(packed.len() <= first.len());
            assert_eq!(packed[..header.len()], header);
            assert!(zstd::bulk::decompress(&packed[header.len()..], lanes.len())? == lanes);
            let winner = packed.clone();
            search.run(&mut Arc::new(lanes.clone()), &mut packed, true, false)?;
            assert_eq!(packed, winner);
        }
        Ok(())
    }

    #[test]
    fn regrouping_replaces_a_larger_payload_and_its_stride() -> io::Result<()> {
        use super::super::{SHUFFLE, ZSTD, shuffle};
        // Each position in these four-byte records has a value range of its own.
        let raw: Vec<_> = noise(1 << 20)
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|b| [b[0] & 63, 64 | b[1] & 31, 128 | b[2] & 7, 192 | b[3] & 3])
            .collect();
        let grouped = |stride: u8| -> io::Result<Vec<u8>> {
            let lanes = shuffle::forward(&raw, usize::from(stride));
            Ok([&[stride][..], &zstd::bulk::compress(&lanes, 1)?].concat())
        };
        for (kind, first, stride) in [
            // A rejected trial of any length can be left beside a raw frame.
            (RAW, vec![7; raw.len() + 9], Some(8)),
            (RAW, Vec::new(), Some(8)),
            (ZSTD, zstd::bulk::compress(&raw, 1)?, Some(4)),
            // Pretend that a better search got below the groups.
            (ZSTD, vec![7; raw.len() / 2], None),
            (SHUFFLE, grouped(3)?, Some(4)),
            // Eight lanes pack about as well as the present four.
            (SHUFFLE, grouped(4)?, None),
        ] {
            let best = if kind == RAW { raw.len() } else { first.len() };
            let mut tight = first.clone();
            tight.shrink_to_fit();
            let mut roomy = first.clone();
            roomy.reserve_exact(2 * raw.len());
            for packed in [&mut tight, &mut roomy] {
                let wins = regroup(&raw, kind, packed, || Compressor::new(3))?;
                assert_eq!(wins, stride.is_some());
                if let Some(stride) = stride {
                    assert_eq!(packed[0], stride);
                    assert!(packed.len() < best * 3 / 4);
                    let lanes = zstd::bulk::decompress(&packed[1..], raw.len())?;
                    assert!(shuffle::inverse(&lanes, usize::from(stride)) == raw);
                } else {
                    assert!(*packed == first);
                }
            }
            assert!(tight == roomy);
        }
        Ok(())
    }

    fn noise(n: usize) -> Vec<u8> {
        let mut state = 131u32;
        (0..n)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    }

    #[test]
    fn copy_batches_stop_before_literals_and_resolve_each_frame_once() {
        use std::cell::Cell;

        struct Probe<'a> {
            data: &'a [u8],
            reads: usize,
        }
        impl Read for Probe<'_> {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                self.reads += 1;
                self.data.read(dst)
            }
        }

        let frames: [[u8; MIN]; WINDOW] = std::array::from_fn(|i| [i as u8; MIN]);
        for count in [COPY_BATCH - 1, COPY_BATCH, COPY_BATCH + 1, MAX_MATCHES] {
            let mut patch = (count as u16).to_le_bytes().to_vec();
            for i in 0..count {
                patch.push((i % WINDOW + 1) as u8);
                for value in [i * MIN, 0, MIN] {
                    patch.extend((value as u32).to_le_bytes());
                }
            }
            patch.push(0);
            // Include a literal when the copy table leaves space for one.
            if count < MAX_MATCHES {
                patch.push(42);
            }
            let mut probe = Probe {
                data: &patch,
                reads: 0,
            };
            assert_eq!(dependencies(&mut probe).unwrap(), u8::MAX);
            assert_eq!(probe.reads, 1 + count.div_ceil(COPY_BATCH));
            let tail = probe.data;
            assert_eq!(tail.len(), usize::from(count < MAX_MATCHES));
            let len = count * MIN + tail.len();
            let lookups = Cell::new(0);
            let mut out = Vec::new();
            restore_with(&patch, len, &mut out, |back| {
                lookups.set(lookups.get() + 1);
                Ok(&frames[usize::from(back) - 1])
            })
            .unwrap();
            assert_eq!(lookups.get(), WINDOW);
            assert_eq!(out.len(), len);
            for (i, chunk) in out.as_chunks::<MIN>().0.iter().enumerate() {
                assert_eq!(chunk, &frames[i % WINDOW]);
            }
            assert_eq!(&out[count * MIN..], tail);

            // Even a bad final entry must fail before applying the first copy.
            let last = 2 + (count - 1) * COPY_BYTES;
            patch[last + 5..last + 9].copy_from_slice(&u32::MAX.to_le_bytes());
            out.clear();
            out.push(55);
            assert!(restore_with(&patch, len, &mut out, |_| Ok(&frames[0])).is_err());
            assert_eq!(out, [55]);
            patch[last] = 0;
            assert!(dependencies(&patch[..]).is_err());
        }
    }

    #[test]
    fn repeated_source_compares_complete_patch_across_unrelated_frames() -> io::Result<()> {
        let source = (0..25_000)
            .map(|i| format!("  call({i}, {});\n", i * 97))
            .collect::<String>()
            .into_bytes();
        assert!(source_frame(&source));
        let prose = b"An ordinary paragraph of prose.\n".repeat(20_000);
        assert!(!source_frame(&prose));
        let table = b"123456;7890;123456;7890\n".repeat(25_000);
        assert!(!source_frame(&table));
        let mut history = History::default();
        assert!(!history.prepare(&source, 3).retain());
        history.binary_peak = SOURCE_BUDGET + super::super::LARGE;
        assert!(history.prepare(&source, 3).retain());
        assert!(!history.prepare(&prose, 3).retain());
        assert!(!history.prepare(&table, 3).retain());
        let mut shifted = b"// edited\n".to_vec();
        shifted.extend_from_slice(&source);
        let prior = VecDeque::from([source, prose, table]);
        let task = history.prepare(&shifted, 3);
        let mut coder = Compressor::new(3)?;
        for serial in [true, false] {
            let mut packed = Vec::new();
            let mut backup = None;
            let kind = task.encode(&shifted, &mut coder, &mut packed, &mut backup, serial)?;
            let winner = if let Some(candidate) = backup {
                assert!(kind.is_none());
                candidate
            } else {
                assert_eq!(kind, Some(PATCH));
                packed
            };
            assert_eq!(dependencies(&winner[..])?, 1 << 2);
            assert!(winner.len() < coder.compress(&shifted)?.len());
            let mut restored = Vec::new();
            restore(&winner, shifted.len(), &prior, &mut restored)?;
            assert!(restored == shifted);
        }
        Ok(())
    }

    #[test]
    fn source_window_caps_bytes_without_changing_frame_distances() {
        let source = Arc::new(b"   call(value);\n".repeat(1 << 18));
        let mut history = History::default();
        let binary = Arc::new(noise(super::super::LARGE));
        for _ in 0..4 {
            history.prepare_shared(&binary, 3);
        }
        for _ in 0..WINDOW {
            history.prepare_shared(&source, 3);
        }
        assert_eq!(source.len(), super::super::LARGE);
        let task = history.prepare_shared(&source, 3);
        let count = SOURCE_BUDGET / source.len();
        assert_eq!(task.prior.len(), count);
        assert_eq!(task.prior.last().unwrap().0 as usize, count);
        assert_eq!(history.slots.iter().flatten().count(), count);
    }

    #[test]
    fn balanced_preserves_sparse_reuse_below_the_direct_patch_cutoff() -> io::Result<()> {
        const FRAME: usize = 2 << 20;
        const REUSED: usize = 96 << 10;
        let mut source = noise(2 * FRAME);
        let mut next = source.split_off(FRAME);
        next[..REUSED].copy_from_slice(&source[..REUSED]);
        let mut history = History::default();
        history.prepare(&source, 3);
        let task = history.prepare(&next, 3);
        let mut coder = Compressor::new(3)?;
        let mut packed = Vec::new();
        assert_eq!(task.independent(&next, &mut coder, &mut packed)?, Some(RAW));
        let mut backup = None;
        let kind = task.encode(&next, &mut coder, &mut packed, &mut backup, true)?;
        assert_eq!(kind, Some(PATCH));
        assert!(backup.is_none());
        assert!(packed.len() > FRAME - FRAME / 16);
        assert!(packed.len() <= FRAME - REUSED + COPY_BYTES + 3);
        let mut out = Vec::new();
        let prior = VecDeque::from([source]);
        restore(&packed, FRAME, &prior, &mut out)?;
        assert_eq!(out, next);

        // A compressible suffix leaves the decision to the slot. It needs
        // the original data and an empty output for its independent pass.
        next[FRAME - REUSED..].fill(0);
        let mut history = History::default();
        history.prepare(&prior[0], 3);
        let task = history.prepare(&next, 3);
        packed.clear();
        let kind = task.encode(&next, &mut coder, &mut packed, &mut backup, true)?;
        assert_eq!(kind, None);
        assert!(packed.is_empty());
        let candidate = backup.take().unwrap();
        assert!(candidate.len() < coder.compress(&next)?.len());
        // A pool must be able to continue the independent pass without a
        // speculative residual allocation or bytes from a prior attempt.
        let kind = task.encode(&next, &mut coder, &mut packed, &mut backup, false)?;
        assert_eq!(kind, None);
        assert!(packed.is_empty() && backup.is_none());
        restore(&candidate, FRAME, &prior, &mut out)?;
        assert_eq!(out, next);
        Ok(())
    }

    #[test]
    fn small_patch_includes_every_byte_and_preserves_dense_ties() -> io::Result<()> {
        let source = noise(128 << 10);
        let mut shifted = vec![42; 57];
        shifted.extend_from_slice(&source[2..]);
        let mut history = History::default();
        let first = history.prepare(&source, 12);
        assert!(first.smaller_patch(source.len())?.is_none());
        let task = history.prepare(&shifted, 12);
        let patch = task.smaller_patch(shifted.len())?.unwrap();
        assert!(patch.len() < 100);
        assert!(task.smaller_patch(patch.len())?.is_none());
        assert!(task.smaller_patch(patch.len() - 1)?.is_none());
        let mut out = Vec::new();
        restore(&patch, shifted.len(), &VecDeque::from([source]), &mut out)?;
        assert_eq!(out, shifted);
        Ok(())
    }

    #[test]
    fn small_reuses_history_for_balanced_matches_between_edits() -> io::Result<()> {
        let source = noise(1 << 20);
        let mut edited = source.clone();
        for i in (8192..edited.len()).step_by(8192) {
            edited[i] ^= 1;
        }
        let mut history = History::default();
        history.prepare(&source, 12);
        let task = history.prepare(&edited, 12);
        let original = task.smaller_patch(edited.len())?;
        let limit = original.as_ref().map_or(edited.len(), Vec::len);
        // Keep the original Small bound. Its coarser anchors miss some
        // repeats even though the exact bytes are still in the window.
        let balanced = task.into_balanced();
        let mut packed = Vec::new();
        let mut backup = None;
        let mut encoder = Compressor::new(3)?;
        assert_eq!(
            balanced.encode(&edited, &mut encoder, &mut packed, &mut backup, true)?,
            Some(PATCH)
        );
        assert!(packed.len() < limit);
        assert!(packed.len() < edited.len() / 8);
        assert_eq!(dependencies(&packed[..])?, 1);
        let mut output = Vec::new();
        restore(
            &packed,
            edited.len(),
            &VecDeque::from([source]),
            &mut output,
        )?;
        assert!(edited == output);
        Ok(())
    }

    #[test]
    fn video_packet_search_needs_distributed_markers_and_keeps_standard_zstd() -> io::Result<()> {
        let mut raw = noise(1 << 20);
        assert!(!video_packets(&raw));
        let marker = [0, 0, 1, 0xb6];
        for chunk in raw[..128 << 10].chunks_mut(4096) {
            chunk[..4].copy_from_slice(&marker);
        }
        assert!(!video_packets(&raw));
        for packet in raw.chunks_mut(4096) {
            packet[..4].copy_from_slice(&marker);
            packet[8..256].fill(0x55);
        }
        assert!(video_packets(&raw));
        let task = History::default().prepare(&raw, 3);
        let mut encoded = Vec::new();
        let mut encoder = Compressor::new(3)?;
        let kind = task.independent(&raw, &mut encoder, &mut encoded)?;
        assert_eq!(kind, Some(super::super::ZSTD));
        assert!(encoded.len() < raw.len());
        assert_eq!(zstd::bulk::decompress(&encoded, raw.len())?, raw);
        Ok(())
    }

    #[test]
    fn marker_index_keeps_first_offsets_even_on_collisions() {
        // Sixteen anchors allocate 64 slots. Force eight distinct words
        // and one miss into the same slot, with a duplicate of each hit.
        let keys: Vec<_> = (0u64..)
            .filter(|&key| Markers::hash(key) & 63 == 0)
            .take(9)
            .collect();
        let mut ordered = Vec::new();
        for (i, &key) in keys[..8].iter().enumerate() {
            ordered.extend([(key, 2 * i), (key, 2 * i + 1)]);
        }
        let index = Markers::new(ordered);
        assert_eq!(index.overflow.len(), 7);
        for (i, &key) in keys.iter().enumerate() {
            let expected = (i < 8).then_some(2 * i);
            assert_eq!(index.lookup(key, Markers::hash(key)), expected);
        }
    }

    #[test]
    fn balanced_marker_density_is_bounded_and_shifted_marker_free_runs_match() {
        let mut bytes = noise(256 << 10);
        for pair in bytes[64 << 10..].as_chunks_mut::<2>().0 {
            pair.copy_from_slice(&[0xd3, 0]);
        }
        let task = History::default().prepare(&bytes, 3);
        let piece = task.present.unwrap();
        let anchors = &piece.markers().ordered;
        assert!(anchors.len() <= bytes.len().div_ceil(MIN / 8) + 1);
        assert_eq!(anchors.last().unwrap().1, bytes.len() - 8);

        let mut bytes = noise(256 << 10);
        for b in &mut bytes {
            if *b == 0xd3 {
                *b = 0x23;
            }
        }
        let mut shifted = vec![19; 73];
        shifted.extend_from_slice(&bytes);
        shifted.push(42);
        let mut history = History::default();
        history.prepare(&bytes, 3);
        let task = history.prepare(&shifted, 3);
        let hits = task.matches(task.present.as_ref().unwrap());
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].start, hits[0].len), (73, bytes.len()));
    }

    #[test]
    fn balanced_markers_capture_repeats_between_edits() -> io::Result<()> {
        let source = noise(1 << 20);
        let mut changed = source.clone();
        for i in (8192..changed.len()).step_by(8192) {
            changed[i] ^= 1;
        }
        let mut history = History::default();
        history.prepare(&source, 3);
        let task = history.prepare(&changed, 3);
        let here = task.present.as_ref().unwrap();
        let hits = task.matches(here);
        assert!(hits.len() > 1);
        let mut packed = Vec::new();
        task.patch(&changed, &hits, &mut packed)?;
        assert!(packed.len() < changed.len() / 8);
        assert_eq!(dependencies(&packed[..])?, 1);
        let mut restored = Vec::new();
        restore(
            &packed,
            changed.len(),
            &VecDeque::from([source]),
            &mut restored,
        )?;
        assert!(restored == changed);
        Ok(())
    }

    #[test]
    fn backward_distance_and_byte_equality() {
        let source = noise(256 << 10);
        let mut shifted = vec![9; 57];
        shifted.extend_from_slice(&source[2..]);
        shifted[102400] ^= 1;
        let mut history = History::default();
        history.prepare(&source, 3);
        let mut prev = VecDeque::from([source.clone()]);
        for _ in 1..WINDOW {
            let filler = vec![0; 32768];
            history.prepare(&filler, 3);
            prev.push_back(filler);
        }
        let task = history.prepare(&shifted, 3);
        let matches = task.matches(task.present.as_ref().unwrap());
        assert!(matches.len() >= 2);
        assert!(matches.iter().all(|m| m.back as usize == WINDOW));
        let mut packed = Vec::new();
        task.patch(&shifted, &matches, &mut packed).unwrap();
        let mut restored = Vec::new();
        restore(&packed, shifted.len(), &prev, &mut restored).unwrap();
        assert_eq!(restored, shifted);
        for i in 0..packed.len() {
            assert!(restore(&packed[..i], shifted.len(), &prev, &mut restored).is_err());
        }
        for (pos, byte) in [(0, 0), (2, 0), (2, 9), (6, 255), (10, 255), (14, 255)] {
            let mut bad = packed.clone();
            bad[pos] = byte;
            assert!(restore(&bad, shifted.len(), &prev, &mut restored).is_err());
        }
        let mut different = vec![0; source.len()];
        different[200..208].copy_from_slice(&source[200..208]);
        assert!(extend(&source, &different, 200, 200, 0, 1).is_none());
    }

    #[test]
    fn patch_reuses_output_with_overlapping_literals() {
        let source = noise(65536);
        let prior = VecDeque::from([source.clone()]);
        let task = History::default().prepare(&source, 3);
        // Both gaps exceed the remaining copy bytes, so each move overlaps.
        let hits = [
            Match {
                start: 16384,
                source: 900,
                len: MIN,
                back: 1,
            },
            Match {
                start: 40960,
                source: 7000,
                len: MIN,
                back: 1,
            },
        ];
        let mut packed = Vec::with_capacity(65536);
        let mut restored = Vec::new();
        for literals in [vec![23; 57344], noise(57344), vec![79; 57344]] {
            let mut raw = literals[..16384].to_vec();
            raw.extend_from_slice(&source[900..900 + MIN]);
            raw.extend_from_slice(&literals[16384..36864]);
            raw.extend_from_slice(&source[7000..7000 + MIN]);
            raw.extend_from_slice(&literals[36864..]);
            packed.clear();
            task.patch(&raw, &hits, &mut packed).unwrap();
            let plain = zstd::bulk::compress(&literals, 3).unwrap();
            if plain.len() < literals.len() {
                assert_eq!(packed[28], 1);
                assert_eq!(&packed[29..], plain.as_slice());
                assert!(restore(&packed, raw.len() - 1, &prior, &mut restored).is_err());
                assert!(restore(&packed, raw.len() + 1, &prior, &mut restored).is_err());
            } else {
                assert_eq!(packed[28], 0);
                assert_eq!(&packed[29..], literals.as_slice());
            }
            restore(&packed, raw.len(), &prior, &mut restored).unwrap();
            assert_eq!(restored, raw);
        }
    }

    #[test]
    fn repeated_anchors_keep_nearest_frame_and_first_offset() {
        let source = noise(1 << 17);
        let mut history = History::default();
        history.prepare(&source, 3);
        history.prepare(&[0; 16384], 3);
        history.prepare(&source, 3);
        history.prepare(&[0; 16384], 3);
        let task = history.prepare(&source, 3);
        let hits = task.matches(task.present.as_ref().unwrap());
        assert_eq!(hits.len(), 1);
        let m = &hits[0];
        assert_eq!((m.start, m.source, m.len, m.back), (0, 0, source.len(), 2));
    }

    #[test]
    fn residual_dictionary_is_self_contained() {
        let source = noise(65536);
        let mut bytes = source.clone();
        bytes.extend_from_slice(&source[8192..24576]);
        bytes.extend_from_slice(&[0; 32768]);
        let mut history = History::default();
        history.prepare(&source, 3);
        let task = history.prepare(&bytes, 3);
        let mut packed = Vec::new();
        task.patch(
            &bytes,
            &[Match {
                start: 0,
                source: 0,
                len: 65536,
                back: 1,
            }],
            &mut packed,
        )
        .unwrap();
        assert_eq!(packed[15], 2);
        assert_eq!(dependencies(packed.as_slice()).unwrap(), 1);
        let mut other = packed.clone();
        other[15] = 9;
        assert_eq!(dependencies(other.as_slice()).unwrap(), 0x81);
        other[15] = 10;
        assert!(dependencies(other.as_slice()).is_err());
        assert!(dependencies(&packed[..15]).is_err());
        let mut restored = Vec::new();
        restore(
            &packed,
            bytes.len(),
            &VecDeque::from([source]),
            &mut restored,
        )
        .unwrap();
        assert_eq!(restored, bytes);
        assert!(dictionary(&0xec30a437u32.to_le_bytes()).is_none());
    }

    #[test]
    fn text_search_reuses_output_space_and_preserves_the_previous_winner() -> io::Result<()> {
        let mut text = noise(2 << 20);
        for (i, byte) in text.iter_mut().enumerate() {
            *byte = if i % 6 == 0 { b' ' } else { b'a' + *byte % 8 };
        }
        text.extend_from_within(..);
        let mut first = Compressor::new(3)?;
        first.set_parameter(zstd::zstd_safe::CParameter::WindowLog(19))?;
        let mut packed = first.compress(&text)?;
        packed.reserve(text.len());
        let capacity = packed.capacity();
        let n = packed.len();
        refine_text(&text, &mut packed)?;
        assert!(packed.len() < n);
        assert_eq!(packed.capacity(), capacity);
        let winner = packed.clone();
        refine_text(&text, &mut packed)?;
        assert!(packed == winner);
        assert!(zstd::bulk::decompress(&packed, text.len())? == text);
        // Confident text can emit exactly the same stream in one pass.
        packed.clear();
        assert!(direct_text(&text, &mut packed, &mut first)?);
        assert!(packed == winner);
        assert_eq!(packed.capacity(), capacity);
        Ok(())
    }

    #[test]
    fn uncertain_text_leaves_an_empty_buffer_for_other_codecs() -> io::Result<()> {
        let mut out = Vec::new();
        let mut rows = b"1234567.89,1234567.89\n".repeat(65536);
        // A tiny decimal stream should still get a chance at row prediction.
        assert!(!direct_text(&rows, &mut out, &mut Compressor::new(3)?)?);
        assert!(out.is_empty());
        let pos = (rows.len() - 1024) * 5 / 8;
        rows[pos] = 0;
        assert!(text_search(&rows, true).is_none());
        assert!(!direct_text(&rows, &mut out, &mut Compressor::new(3)?)?);
        assert!(out.is_empty());
        Ok(())
    }

    #[test]
    fn cached_decimal_trial_preserves_the_full_search() -> io::Result<()> {
        use std::io::Write;
        let mut raw = Vec::new();
        for pair in noise(1 << 19).as_chunks::<2>().0 {
            let value = u16::from_le_bytes(*pair) % 1000;
            write!(raw, "042.{value:03} ")?;
        }
        let mut encoder = Compressor::new(3)?;
        let mut plain = encoder.compress(&raw)?;
        plain.reserve(raw.len());
        refine_text(&raw, &mut plain)?;
        let mut packed = Vec::with_capacity(zstd::zstd_safe::compress_bound(raw.len()));
        let capacity = packed.capacity();
        assert!(direct_text(&raw, &mut packed, &mut encoder)?);
        assert!(packed.len() <= plain.len());
        assert_eq!(capacity, packed.capacity());
        assert!(zstd::bulk::decompress(&packed, raw.len())? == raw);
        Ok(())
    }

    #[test]
    fn decimal_lanes_keep_partial_records_and_the_size_bound() -> io::Result<()> {
        use std::io::Write;
        let mut packed = Vec::with_capacity(3 << 20);
        let capacity = packed.capacity();
        for width in [8, 10] {
            let mut data = b"offset".to_vec();
            for pair in noise(1 << 18).as_chunks::<2>().0 {
                let value = u16::from_le_bytes(*pair) % 1000;
                write!(data, "{:0digits$}.{value:03} ", 42, digits = width - 5)?;
            }
            data.extend_from_slice(b"42.");
            let plain = short_decimal_encoder()?.compress(&data)?;
            packed.clear();
            packed.extend_from_slice(&plain);
            assert!(refine_numeric(&data, &mut packed)?);
            assert_eq!(usize::from(packed[0]), width);
            assert!(packed.len() < plain.len());
            assert_eq!(packed.capacity(), capacity);
            let lanes = zstd::bulk::decompress(&packed[1..], data.len())?;
            assert!(super::super::shuffle::inverse(&lanes, width) == data);

            // A tie, including the stride byte, must keep the original.
            packed.fill(77);
            let incumbent = packed.clone();
            assert!(!refine_numeric(&data, &mut packed)?);
            assert_eq!(packed, incumbent);
        }
        Ok(())
    }

    #[test]
    fn decimal_lanes_preserve_the_original_when_probes_mislead() -> io::Result<()> {
        let mut data = noise(2 << 20);
        for i in [1, 3, 5, 7] {
            let start = (data.len() - 1024) * i / 8;
            data[start..start + 1024].copy_from_slice(&b"123.456 ".repeat(128));
        }
        let incumbent = noise(1 << 19);
        let mut out = incumbent.clone();
        assert!(!refine_numeric(&data, &mut out)?);
        assert_eq!(out, incumbent);
        Ok(())
    }

    #[test]
    fn short_decimals_keep_the_smaller_stream_in_place() -> io::Result<()> {
        use std::io::Write;
        let mut table = Vec::new();
        let mut value = 0_i32;
        for &step in noise(1 << 18).as_chunks::<2>().0 {
            let delta = i32::from(u16::from_le_bytes(step) % 1024) - 512;
            value = (value + delta).rem_euclid(50_000);
            write!(table, "{}.{:04} ", 20 + value / 10000, value % 10000)?;
        }
        let mut packed = text_encoder(TextSearch::Decimal)?.compress(&table)?;
        packed.reserve(table.len());
        let capacity = packed.capacity();
        let previous = packed.len();
        refine_decimal(&table, &mut packed)?;
        assert!(packed.len() < previous);
        assert_eq!(packed.capacity(), capacity);
        assert!(zstd::bulk::decompress(&packed, table.len())? == table);
        // A smaller existing stream must survive an exhausted output slice.
        let mut shorter = vec![42; 64];
        shorter.reserve(64);
        refine_decimal(&table, &mut shorter)?;
        assert_eq!(shorter, [42; 64]);
        Ok(())
    }

    #[test]
    fn dense_decimals_remain_exact_and_never_replace_a_shorter_stream() -> io::Result<()> {
        let mut table = noise(2 << 20);
        for (i, byte) in table.iter_mut().enumerate() {
            *byte = match i % 16 {
                0 => b',',
                3 => b'.',
                15 => b'0',
                _ => b'0' + *byte % 10,
            };
        }
        let mut packed = zstd::bulk::compress(&table, 3)?;
        packed.reserve(table.len());
        let previous = packed.len();
        let capacity = packed.capacity();
        refine_text(&table, &mut packed)?;
        assert!(packed.len() <= previous);
        assert_eq!(packed.capacity(), capacity);
        assert!(zstd::bulk::decompress(&packed, table.len())? == table);
        // Also exercise the insufficient spare-capacity guard.
        let mut tight = packed.clone().into_boxed_slice().into_vec();
        refine_text(&table, &mut tight)?;
        assert!(tight == packed);
        Ok(())
    }

    #[test]
    fn numeric_rows_and_limits() {
        let raw = (0..8192)
            .map(|i| format!("{i:08},{:09},12345,12345\n", i * 50))
            .collect::<String>();
        let mut data = Vec::new();
        let task = History::default().prepare(raw.as_bytes(), 3);
        let mut coder = Compressor::new(3).unwrap();
        let kind = task
            .encode(raw.as_bytes(), &mut coder, &mut data, &mut None, true)
            .unwrap()
            .unwrap();
        match kind {
            PACKED_ROWS => assert_eq!(decode_rows(&data, raw.len()).unwrap(), raw.as_bytes()),
            ROWS => assert_eq!(rows::decode(&data, raw.len()).unwrap(), raw.as_bytes()),
            _ => panic!("Expected row encoding"),
        }
        assert!(decode_rows(&[255; 8], 1024).is_err());
        assert!(restore(&[255, 255], 1024, &VecDeque::new(), &mut Vec::new()).is_err());
        assert!(!use_window([8 << 20, 8 << 20].into_iter()));
        assert!(use_window([8 << 20, 9 << 20].into_iter()));
    }
}

#[cfg(test)]
mod parser_fuzz {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn patch_references_match_the_restored_sources() {
        // Two 4 KiB copies, at opposite ends of the eight-frame window.
        let mut seed = vec![2, 0];
        for (distance, start) in [(1, 0u32), (8, 4096)] {
            seed.push(distance);
            seed.extend(start.to_le_bytes());
            seed.extend(0u32.to_le_bytes());
            seed.extend(4096u32.to_le_bytes());
        }
        seed.push(0);
        let frames: [[u8; 4096]; WINDOW] = std::array::from_fn(|i| [i as u8; 4096]);
        crate::parser_fuzz::mutate_bytes(&seed, |data| {
            let observed = Cell::new(0u8);
            let mut out = Vec::new();
            let result = restore_with(data, 8192, &mut out, |back| {
                let i = usize::from(back).checked_sub(1).ok_or_else(invalid)?;
                let frame = frames.get(i).ok_or_else(invalid)?;
                observed.set(observed.get() | (1 << i));
                Ok(frame.as_slice())
            });
            if result.is_ok() {
                assert_eq!(out.len(), 8192);
                assert_eq!(dependencies(data).unwrap(), observed.get());
            } else {
                assert_ne!(data, seed);
            }
        });
    }
}
