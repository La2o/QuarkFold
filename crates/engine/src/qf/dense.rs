//! Small preset, independent bounded models per frame. No model settings
//! or allocation sizes are accepted from the input.
use super::{RAW, branch, delta, invalid, shuffle};
use lzma_rust2::{LzmaOptions, LzmaWriter};
use lzma_turbo::{FinishMode, LzmaDecoder, LzmaProps, Status};
use ppmd_turbo::{Params, SevenZDecoder, SevenZEncoder, SevenZStatus};
use std::io::{self, Write};

pub(super) const LZMA: u8 = 9;
pub(super) const PPMD: u8 = 10;
const ADDRESS: u8 = 11;
const DELTA: u8 = 12;
pub(super) const SHUFFLED: u8 = 13;
pub(super) const ORDER: u32 = 8;
pub(super) const MODEL: u32 = 16 << 20;

fn dictionary(n: usize) -> u32 {
    (n as u32).clamp(4096, super::LARGE as u32)
}

const STEP: usize = 64 << 10;

/// A fast Zstandard stream that only counts the bytes it would write.
pub(super) struct Quick(zstd::stream::write::Encoder<'static, Vec<u8>>);

impl Quick {
    pub(super) fn new() -> io::Result<Self> {
        let mut stream = zstd::stream::write::Encoder::new(Vec::new(), 3)?;
        stream.window_log(22)?;
        Ok(Self(stream))
    }

    /// The size of this part after everything that came before it.
    pub(super) fn add(&mut self, part: &[u8]) -> io::Result<usize> {
        let mut size = 0;
        for piece in part.chunks(4 * STEP) {
            self.0.write_all(piece)?;
            size += self.take();
        }
        self.0.flush()?;
        Ok(size + self.take())
    }

    fn take(&mut self) -> usize {
        let written = self.0.get_mut();
        let size = written.len();
        written.clear();
        size
    }
}

/// What a quick look says about one step of a long block.
struct Step {
    /// Bytes that Zstandard needs for it.
    quick: u64,
    /// Printable characters and white space.
    text: usize,
}

/// Look at every step of a long block. The models need far longer, but find
/// much the same steps hard.
fn outline(raw: &[u8]) -> io::Result<Vec<Step>> {
    let mut steps = Vec::new();
    if raw.len() < 1 << 20 {
        return Ok(steps);
    }
    let mut stream = Quick::new()?;
    let is_text = |b: &&u8| b.is_ascii_graphic() || b.is_ascii_whitespace();
    for part in raw.chunks(STEP) {
        steps.push(Step {
            quick: stream.add(part)? as u64,
            text: part.iter().filter(is_text).count(),
        });
    }
    Ok(steps)
}

/// The size a candidate has to match, and what it spent on each step so far.
/// Range encoders append bytes and never retract them. A candidate that
/// exceeds the limit cannot recover, even before its final flush. Preserve
/// ties to keep the original codec preference order.
struct Race<'a> {
    limit: usize,
    outline: &'a [Step],
    spent: Vec<u64>,
}

impl<'a> Race<'a> {
    fn new(limit: usize, outline: &'a [Step]) -> Self {
        Self {
            limit,
            outline,
            spent: Vec::new(),
        }
    }

    /// Whether a candidate should give up after another step of a long block.
    /// From 512 KiB on, expect it to do 20% better on the rest than on similar
    /// steps so far, and twice as well as Zstandard on steps unlike those.
    /// PPMd can trail on code and still win on the text behind it.
    fn lost(&mut self, size: usize) -> bool {
        let before: u64 = self.spent.iter().sum();
        self.spent.push(size as u64 - before);
        let n = self.spent.len();
        if n < 8 || n >= self.outline.len() {
            return false;
        }
        let (seen, rest) = self.outline.split_at(n);
        let mut total = size as u64;
        for step in rest {
            let (mut similar, mut quick, mut spent) = (0, 0, 0);
            for (old, cost) in seen.iter().zip(&self.spent) {
                if old.quick <= 2 * step.quick
                    && step.quick <= 2 * old.quick
                    && old.text.abs_diff(step.text) <= STEP / 10
                {
                    similar += 1;
                    quick += old.quick;
                    spent += cost;
                }
            }
            total += if similar < 2 {
                step.quick / 2
            } else {
                step.quick * spent * 8 / (quick.max(1) * 10)
            };
        }
        total > self.limit as u64
    }
}

const PIECE: usize = 16 << 10;

/// An LZMA candidate that takes its input in pieces.
struct Lz<'a> {
    stream: LzmaWriter<Vec<u8>>,
    race: Race<'a>,
    done: usize,
}

impl<'a> Lz<'a> {
    fn new(len: usize, race: Race<'a>) -> io::Result<Self> {
        let mut opts = LzmaOptions::with_preset(6);
        opts.dict_size = dictionary(len);
        opts.nice_len = 96;
        Ok(Self {
            stream: LzmaWriter::new_no_header(Vec::new(), &opts, false)?,
            race,
            done: 0,
        })
    }

    /// Returns false once the candidate has lost.
    fn add(&mut self, piece: &[u8]) -> io::Result<bool> {
        self.stream.write_all(piece)?;
        self.done += piece.len();
        let size = self.stream.inner().len();
        let lost =
            size > self.race.limit || (self.done.is_multiple_of(STEP) && self.race.lost(size));
        Ok(!lost)
    }

    fn finish(self) -> io::Result<Option<Vec<u8>>> {
        let bytes = self.stream.finish()?;
        Ok((bytes.len() <= self.race.limit).then_some(bytes))
    }
}

fn lz_limit(data: &[u8], race: Race) -> io::Result<Option<Vec<u8>>> {
    let mut lz = Lz::new(data.len(), race)?;
    for piece in data.chunks(PIECE) {
        if !lz.add(piece)? {
            return Ok(None);
        }
    }
    lz.finish()
}

/// Like `lz_limit` for transformed input that never exists as a whole. The
/// encoder keeps a copy in its window anyway. `fill` writes the bytes that
/// start at the given position.
fn lz_filled(
    len: usize,
    race: Race,
    fill: impl Fn(usize, &mut [u8]),
) -> io::Result<Option<Vec<u8>>> {
    let mut lz = Lz::new(len, race)?;
    let mut buffer = vec![0; PIECE.min(len)];
    for start in (0..len).step_by(PIECE) {
        let piece = &mut buffer[..PIECE.min(len - start)];
        fill(start, piece);
        if !lz.add(piece)? {
            return Ok(None);
        }
    }
    lz.finish()
}

fn address_limit(raw: &[u8], race: Race) -> io::Result<Option<Vec<u8>>> {
    let mut data = raw.to_vec();
    branch::transform(&mut data, false);
    lz_limit(&data, race)
}

fn lanes_limit(raw: &[u8], stride: usize, limit: usize) -> io::Result<Option<Vec<u8>>> {
    // The outline follows the original order. Grouped bytes have another.
    let race = Race::new(limit.saturating_sub(1), &[]);
    let fill = |start, piece: &mut [u8]| shuffle::forward_piece(raw, stride, start, piece);
    Ok(lz_filled(raw.len(), race, fill)?.map(|mut packed| {
        packed.insert(0, stride as u8);
        packed
    }))
}

fn ppm_limit(data: &[u8], mut race: Race) -> io::Result<Option<Vec<u8>>> {
    let params = Params::new(ORDER, MODEL).map_err(io::Error::other)?;
    let mut stream = SevenZEncoder::new(params).map_err(io::Error::other)?;
    // One extra byte distinguishes a tie from an overrun even on the
    // final range-coder flush. Never allocate the full input for a loser.
    let mut bytes = Vec::new();
    let mut steps = data.chunks(STEP);
    let mut rest = steps.next().unwrap_or_default();
    let mut buf = [0; 16 << 10];
    loop {
        let cap = buf.len().min((race.limit - bytes.len()).saturating_add(1));
        let (written, done) = if rest.is_empty() {
            let step = stream
                .finish(&mut buf[..cap], false)
                .map_err(io::Error::other)?;
            (step.produced, step.done)
        } else {
            let step = stream
                .encode(rest, &mut buf[..cap])
                .map_err(io::Error::other)?;
            rest = &rest[step.consumed..];
            (step.produced, false)
        };
        if written > race.limit - bytes.len() {
            return Ok(None);
        }
        bytes.extend_from_slice(&buf[..written]);
        if done {
            return Ok(Some(bytes));
        }
        if rest.is_empty()
            && let Some(step) = steps.next()
        {
            if race.lost(bytes.len()) {
                return Ok(None);
            }
            rest = step;
        }
    }
}

/// Find a grouping that `shuffle::detect` misses. Zstandard proposes one from
/// short pages. LZMA often does better on them as they are, so ask it as well.
fn grouping(raw: &[u8], present: Option<usize>) -> io::Result<Option<usize>> {
    if raw.len() < 256 << 10 {
        return Ok(None);
    }
    let Some((stride, share)) = shuffle::compare(raw, present)? else {
        return Ok(None);
    };
    if share > 1030 {
        return Ok(None);
    }
    let size = |stride: usize| -> io::Result<u64> {
        let pages = shuffle::sample(raw, stride);
        let race = Race::new(usize::MAX, &[]);
        let n = lz_limit(&pages, race)?.map_or(0, |packed| packed.len());
        // Pages of whole groups can be a few bytes short.
        Ok(n as u64 * raw.len() as u64 / pages.len() as u64)
    };
    Ok((size(stride)? < size(present.unwrap_or(1))?).then_some(stride))
}

// On text, PPMd often supplies a tighter bound for the slower LZMA search.
// This probe only orders the candidates. Both still get a chance to win.
fn text_like(raw: &[u8]) -> bool {
    if raw.len() < 64 << 10 {
        return false;
    }
    const SAMPLE: usize = 1024;
    let mut printable = 0;
    let mut letters = 0;
    for i in [1, 3, 5, 7] {
        let start = (raw.len() - SAMPLE) * i / 8;
        for b in &raw[start..start + SAMPLE] {
            printable += usize::from(b.is_ascii_graphic() || b.is_ascii_whitespace());
            letters += usize::from(b.is_ascii_alphabetic());
        }
    }
    printable >= 3 * SAMPLE && letters * 5 >= 4 * SAMPLE
}

/// How far apart the bytes are that belong together, if this holds numbers.
pub(super) fn layout(raw: &[u8]) -> Option<usize> {
    if branch::promising(raw) {
        None
    } else if delta::promising(raw) {
        Some(0)
    } else {
        shuffle::detect(raw)
    }
}

/// Whether a fast pass finds nothing in any single step.
fn noisy(raw: &[u8]) -> io::Result<bool> {
    let mut encoder = zstd::bulk::Compressor::new(1)?;
    for step in raw.chunks(STEP) {
        if encoder.compress(step)?.len() < step.len() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A fast pass that finds long repeats at any distance, even in noise.
fn repeats(raw: &[u8]) -> io::Result<Vec<u8>> {
    use zstd::zstd_safe::CParameter;
    let mut encoder = zstd::bulk::Compressor::new(3)?;
    encoder.set_parameter(CParameter::WindowLog(22))?;
    encoder.set_parameter(CParameter::EnableLongDistanceMatching(true))?;
    encoder.compress(raw)
}

pub(super) fn encode(raw: &[u8], out: &mut Vec<u8>, restore_overhead: u8) -> io::Result<u8> {
    if raw.is_empty() {
        return Ok(RAW);
    }
    // Avoid an expensive search on uniformly incompressible data. A photo
    // can also look like that to Zstd, but some of its bytes are more common.
    if raw.len() >= 65536
        && raw
            .chunks(65536)
            .all(|s| s.len() < 1024 || super::hybrid::diverse(&s[..1024]))
        && shuffle::random(raw)
        && noisy(raw)?
    {
        // Files that share a frame can still have long parts in common.
        let fast = repeats(raw)?;
        if fast.len() < raw.len() {
            *out = fast;
            return Ok(super::ZSTD);
        }
        return Ok(RAW);
    }
    // Specialized encodings give us a cheap upper bound for the more
    // expensive models. The frame size includes all per-codec metadata.
    let mut best = Vec::new();
    let mut kind = RAW;
    if raw.len() >= 32768
        && super::rows::promising(raw, raw.len() / 2)
        && let Some(rows) = super::rows::encode(raw)
        && rows.len() <= raw.len()
    {
        let packed = zstd::bulk::compress(&rows, 3)?;
        if packed.len() + 4 < rows.len() {
            best.extend_from_slice(&(rows.len() as u32).to_le_bytes());
            best.extend_from_slice(&packed);
            kind = super::hybrid::PACKED_ROWS;
        } else {
            best = rows;
            kind = super::ROWS;
        }
    }
    let mut four = Vec::new();
    if super::four::encode(raw, &mut four)? && (best.is_empty() || four.len() < best.len()) {
        best = four;
        kind = super::hybrid::FOUR;
    }
    // Start with the likely winner. Its size can stop the others early.
    let outline = outline(raw)?;
    let code = branch::promising(raw);
    if code || branch::short_promising(raw) {
        let limit = if best.is_empty() {
            raw.len()
        } else {
            best.len()
        };
        if let Some(data) = address_limit(raw, Race::new(limit - 1, &outline))? {
            best = data;
            kind = ADDRESS;
        }
    }
    // Fast restore needs the runner-up, so retain the original search there.
    // lz_limit accepts an equal length, preserving LZMA's tie priority.
    let ppm_first = restore_overhead == 0 && best.is_empty() && text_like(raw);
    if ppm_first && let Some(model) = ppm_limit(raw, Race::new(raw.len() - 1, &outline))? {
        best = model;
        kind = PPMD;
    }
    let limit = if best.is_empty() {
        raw.len() - 1
    } else {
        best.len()
    };
    if let Some(data) = lz_limit(raw, Race::new(limit, &outline))? {
        best = data;
        kind = LZMA;
    }
    let limit = if best.is_empty() {
        raw.len() - 1
    } else {
        best.len() - usize::from(kind == LZMA)
    };
    let mut alternate = None;
    if !ppm_first
        && raw.len() >= 4096
        && let Some(model) = ppm_limit(raw, Race::new(limit, &outline))?
    {
        if restore_overhead != 0 && !best.is_empty() {
            alternate = Some((kind, best));
        }
        best = model;
        kind = PPMD;
    }
    let limit = if best.is_empty() {
        raw.len() - 1
    } else {
        best.len() - usize::from(matches!(kind, LZMA | PPMD))
    };
    // Short executable frames may also pass the delta or shuffle probe.
    let mut tried = None;
    let extra = if code {
        None
    } else if delta::promising(raw) {
        let fill = |start, piece: &mut [u8]| delta::forward_piece(raw, start, piece);
        lz_filled(raw.len(), Race::new(limit, &[]), fill)?.map(|p| (DELTA, p))
    } else if let Some(stride) = shuffle::detect(raw) {
        tried = Some(stride);
        lanes_limit(raw, stride, limit)?.map(|p| (SHUFFLED, p))
    } else {
        None
    };
    if let Some((tag, data)) = extra {
        kind = tag;
        best = data;
    }
    // Text, tables and code are better off in their own order.
    if matches!(kind, RAW | LZMA | SHUFFLED) {
        let present = (kind == SHUFFLED).then(|| usize::from(best[0]));
        let limit = if best.is_empty() {
            raw.len() - 1
        } else {
            best.len() - 1
        };
        if let Some(stride) = grouping(raw, present)?
            && tried != Some(stride)
            && let Some(data) = lanes_limit(raw, stride, limit)?
        {
            kind = SHUFFLED;
            best = data;
        }
    }
    // Near-raw LZMA frames can be faster to restore as Zstd without
    // spending a byte of the size budget. Keep the normal dense search
    // and avoid this extra pass on compressible data and stored frames.
    if kind == LZMA && best.len() * 10 >= raw.len() * 9 {
        let fast = zstd::bulk::compress(raw, 6)?;
        if fast.len() <= best.len() {
            best = fast;
            kind = super::ZSTD;
        }
    }
    if best.is_empty() || best.len() >= raw.len() {
        return Ok(RAW);
    }
    if restore_overhead != 0 && (kind >= LZMA || kind == super::ZSTD) {
        // The bound refers to this exact Small payload. The v6 index and
        // outer encryption have separate overhead. Never expand past raw.
        let limit = restore_limit(best.len(), raw.len(), restore_overhead);
        if limit == raw.len() {
            return Ok(RAW);
        }
        // Reuse the existing frame tags. Restrict Zstd's match tables to
        // the largest supported frame even for a high compression level.
        let mut encoder = zstd::bulk::Compressor::new(19)?;
        use zstd::zstd_safe::CParameter;
        encoder.set_parameter(CParameter::WindowLog(22))?;
        encoder.set_parameter(CParameter::ChainLog(22))?;
        encoder.set_parameter(CParameter::HashLog(22))?;
        let fast = encoder.compress(raw)?;
        if fast.len() <= limit && (kind != super::ZSTD || fast.len() < best.len()) {
            *out = fast;
            return Ok(super::ZSTD);
        }
        if kind == PPMD
            && let Some((tag, data)) = alternate
            && data.len() <= limit
        {
            *out = data;
            return Ok(tag);
        }
    }
    *out = best;
    Ok(kind)
}

fn restore_limit(size: usize, raw: usize, percent: u8) -> usize {
    // Frame sizes cannot exceed 4 MiB. Round down, including on 32-bit hosts.
    raw.min(size + size * usize::from(percent) / 100)
}

pub(super) fn decode(
    kind: u8,
    mut data: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    ppm: &mut Option<SevenZDecoder>,
    lzma: &mut Option<LzmaDecoder>,
) -> io::Result<()> {
    if !(1..=super::LARGE).contains(&n) || !(LZMA..=SHUFFLED).contains(&kind) {
        return Err(invalid());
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
    // Both raw LZMA and 7z PPMd start with a zero and four range coder
    // bytes. Reject broken prefixes before allocating the output or model.
    if data.len() < 5 || data[0] != 0 {
        return Err(invalid());
    }
    if out.capacity() < n {
        // Request zeroed pages directly on first use. Keep the existing
        // growth bound for a recycled slot that needs a little more room.
        let cap = if out.capacity() == 0 {
            n
        } else {
            n.next_multiple_of(64 << 10)
        };
        *out = vec![0; cap];
        out.truncate(n);
    } else {
        out.resize(n, 0);
    }
    if kind == PPMD {
        let params = Params::new(ORDER, MODEL).map_err(|_| invalid())?;
        // Reset all coding state between frames. Only the allocation survives.
        let size = Some(n as u64);
        let reader = if let Some(reader) = ppm {
            reader.reset(params, size).map_err(|_| invalid())?;
            reader
        } else {
            ppm.insert(SevenZDecoder::new(params, size).map_err(|_| invalid())?)
        };
        // QFold frames have a known size and no PPMd end marker. Require
        // a finished range coder as well as exact input and output lengths.
        reader.set_finish_stream(true);
        let step = reader.decode(data, true, out).map_err(|_| invalid())?;
        if step.status != SevenZStatus::ReachedSize
            || step.consumed != data.len()
            || step.produced != n
        {
            return Err(invalid());
        }
        return Ok(());
    }
    // lzma-turbo already allocates whole 4 KiB pages for these windows.
    // Share the decoder across lengths in the same page. Reset starts with
    // empty history, and the output slice still stops at exactly n bytes.
    let props =
        LzmaProps::new(3, 0, 2, dictionary(n.next_multiple_of(4096))).map_err(|_| invalid())?;
    let reader = match &mut *lzma {
        Some(reader) if reader.props() == props => {
            reader.reset();
            reader
        }
        slot => {
            *slot = None;
            slot.insert(LzmaDecoder::new(props).map_err(|_| invalid())?)
        }
    };
    let step = reader
        .decode(data, out, FinishMode::End)
        .map_err(|_| invalid())?;
    if kind != LZMA {
        // Release the dictionary before allocating inverse transform buffers.
        *lzma = None;
    }
    if step.read != data.len()
        || step.written != n
        || step.status != Status::MaybeFinishedWithoutMark
    {
        return Err(invalid());
    }
    match kind {
        LZMA => (),
        ADDRESS => branch::transform(out, true),
        DELTA => delta::inverse(out),
        SHUFFLED => *out = shuffle::inverse(out, stride),
        _ => return Err(invalid()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ppmd_rust::Ppmd7Encoder;

    mod parser_fuzz;

    fn decode(kind: u8, data: &[u8], n: usize, out: &mut Vec<u8>) -> io::Result<()> {
        super::decode(kind, data, n, out, &mut None, &mut None)
    }

    fn lz(data: &[u8]) -> io::Result<Vec<u8>> {
        let mut opts = LzmaOptions::with_preset(6);
        opts.dict_size = dictionary(data.len());
        opts.nice_len = 96;
        let mut writer = LzmaWriter::new_no_header(Vec::new(), &opts, false)?;
        writer.write_all(data)?;
        writer.finish()
    }

    #[test]
    fn lzma_reuse_resets_state_and_checks_boundaries() -> io::Result<()> {
        let mut cache = None;
        let mut out = Vec::new();
        for (size, fill) in [
            (65536, 3),
            (65536, 9),
            (6000, 4),
            (8192, 5),
            (4097, 6),
            (65536, 3),
        ] {
            let raw = vec![fill; size];
            let mut data = lz(&raw)?;
            super::decode(LZMA, &data, size, &mut out, &mut None, &mut cache)?;
            assert_eq!(out, raw);
            let props = cache.as_ref().unwrap().props();
            let exact = LzmaProps::new(3, 0, 2, dictionary(size)).unwrap();
            assert_eq!(props.dict_size() as usize, exact.window_len());
            assert_eq!(props.window_len(), exact.window_len());
            assert!(super::decode(LZMA, &data, size - 1, &mut out, &mut None, &mut cache).is_err());
            data.push(0);
            assert!(super::decode(LZMA, &data, size, &mut out, &mut None, &mut cache).is_err());
            data.truncate(data.len() - 2);
            assert!(super::decode(LZMA, &data, size, &mut out, &mut None, &mut cache).is_err());
        }
        Ok(())
    }

    /// Text-like data: words drawn unevenly from a vocabulary, with stretches
    /// of skewed bytes. Contexts grow, tie, reorder and saturate.
    fn varied(seed: u32, n: usize) -> Vec<u8> {
        let mut x = seed;
        let mut next = |below: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % below
        };
        // Low values are far more likely than high ones.
        let mut skewed = |below: u32| {
            let top = 1 + next(below);
            next(top)
        };
        let words: Vec<Vec<u8>> = (0..600)
            .map(|_| (0..2 + skewed(9)).map(|_| 97 + skewed(26) as u8).collect())
            .collect();
        let mut out = Vec::with_capacity(n + 3000);
        while out.len() < n {
            if skewed(400) == 200 {
                let width = 1 + skewed(256);
                out.extend((0..skewed(3000)).map(|_| skewed(width) as u8));
            }
            out.extend_from_slice(&words[skewed(600) as usize]);
            out.push(b" ,.\n"[skewed(4) as usize]);
        }
        out.truncate(n);
        out
    }

    /// The model in vendor/ppmd-turbo is changed. An independent coder must
    /// still write the same streams and read back the same bytes.
    #[test]
    fn ppmd_streams_match_an_independent_coder() -> io::Result<()> {
        for (seed, n) in [(1, 300_000), (2, 300_000), (3, 40_000)] {
            let raw = varied(seed, n);
            let expected = ppm(&raw)?;
            let params = Params::new(ORDER, MODEL).map_err(io::Error::other)?;
            let mut stream = SevenZEncoder::new(params).map_err(io::Error::other)?;
            let mut packed = vec![0; expected.len() + 16];
            let (mut read, mut size) = (0, 0);
            while read < n {
                let step = stream
                    .encode(&raw[read..], &mut packed[size..])
                    .map_err(io::Error::other)?;
                read += step.consumed;
                size += step.produced;
                assert!(step.consumed + step.produced > 0);
            }
            let step = stream
                .finish(&mut packed[size..], false)
                .map_err(io::Error::other)?;
            assert!(step.done);
            packed.truncate(size + step.produced);
            assert!(packed == expected);

            let mut out = Vec::new();
            decode(PPMD, &expected, n, &mut out)?;
            assert!(out == raw);
        }
        Ok(())
    }

    #[test]
    fn invalid_dense_headers_do_not_allocate_output_or_models() {
        let mut out = Vec::new();
        let mut ppm = None;
        let mut lzma = None;
        for (kind, prefix) in [
            (LZMA, &[0; 4][..]),
            (PPMD, &[1; 5]),
            (ADDRESS, &[1; 6]),
            (DELTA, &[0; 4]),
            (SHUFFLED, &[1, 0, 0, 0, 0, 0]),
            (SHUFFLED, &[2, 0, 0, 0, 0]),
            (SHUFFLED + 1, &[0; 5]),
        ] {
            let result = super::decode(
                kind,
                prefix,
                super::super::LARGE,
                &mut out,
                &mut ppm,
                &mut lzma,
            );
            assert!(result.is_err());
            assert_eq!(out.capacity(), 0);
            assert!(ppm.is_none() && lzma.is_none());
        }
    }

    fn ppm(data: &[u8]) -> io::Result<Vec<u8>> {
        let mut writer = Ppmd7Encoder::new(Vec::new(), ORDER, MODEL).map_err(io::Error::other)?;
        writer.write_all(data)?;
        writer.finish(false)
    }

    #[test]
    fn model_limits_keep_winners_and_ties_byte_identical() -> io::Result<()> {
        let raw = (0..12000)
            .map(|i| format!("record {i} has value {}\n", i * 59))
            .collect::<String>();
        for (full, limited) in [
            (lz as fn(&[u8]) -> _, lz_limit as fn(&[u8], Race) -> _),
            (ppm, ppm_limit),
        ] {
            let limited = |limit| limited(raw.as_bytes(), Race::new(limit, &[]));
            let original = full(raw.as_bytes())?;
            assert_eq!(limited(original.len())?.unwrap(), original);
            assert!(limited(original.len() - 1)?.is_none());
            assert!(limited(10)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn transformed_pieces_give_the_streams_of_a_full_copy() -> io::Result<()> {
        // Slowly rising 16-bit samples, then records of 24 bytes.
        let mut raw = Vec::new();
        for i in 0..70_000u32 {
            raw.extend_from_slice(&((i / 3 + i % 7) as u16).to_le_bytes());
        }
        for i in 0..8_000u32 {
            raw.extend_from_slice(&[i.to_le_bytes(), (i * 977).to_le_bytes()].concat());
            raw.extend_from_slice(&[7; 16]);
        }
        for n in [100, PIECE, PIECE + 1, 3 * STEP, raw.len() - 3, raw.len()] {
            let raw = &raw[..n];
            let full = lz(&delta::forward(raw))?;
            let pieces = |limit| {
                let fill = |start, piece: &mut [u8]| delta::forward_piece(raw, start, piece);
                lz_filled(n, Race::new(limit, &[]), fill)
            };
            assert!(pieces(full.len())?.as_ref() == Some(&full));
            assert!(pieces(full.len() - 1)?.is_none());
            for stride in [2, 5, 24] {
                let mut full = lz(&shuffle::forward(raw, stride))?;
                full.insert(0, stride as u8);
                assert!(lanes_limit(raw, stride, full.len())?.as_ref() == Some(&full));
                assert!(lanes_limit(raw, stride, full.len() - 1)?.is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn losing_pieces_stop_early_and_costs_follow_the_outline() -> io::Result<()> {
        let mut seed = 5u64;
        let raw: Vec<u8> = (0..1 << 20)
            .map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                (seed >> 40) as u8
            })
            .collect();
        let filled = std::cell::Cell::new(0);
        let fill = |start: usize, piece: &mut [u8]| {
            filled.set(filled.get() + piece.len());
            piece.copy_from_slice(&raw[start..start + piece.len()]);
        };
        assert!(lz_filled(raw.len(), Race::new(1000, &[]), fill)?.is_none());
        // The encoder holds some input back before it writes anything.
        assert!(filled.get() <= raw.len() / 2);
        let mut lz = Lz::new(raw.len(), Race::new(usize::MAX, &[]))?;
        for piece in raw.chunks(PIECE) {
            assert!(lz.add(piece)?);
        }
        assert_eq!(lz.race.spent.len(), raw.len() / STEP);
        Ok(())
    }

    #[test]
    fn delta_frames_restore() -> io::Result<()> {
        // A noisy walk of 16-bit samples and an odd last byte.
        let mut seed = 9u32;
        let mut value = 9000u16;
        let raw: Vec<u8> = (0..70_001)
            .flat_map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                value = value
                    .wrapping_add((seed >> 24) as u16 % 81)
                    .wrapping_sub(40);
                value.to_le_bytes()
            })
            .chain([5])
            .collect();
        let (mut out, mut restored) = (Vec::new(), Vec::new());
        assert_eq!(encode(&raw, &mut out, 0)?, DELTA);
        assert!(out == lz(&delta::forward(&raw))?);
        decode(DELTA, &out, raw.len(), &mut restored)?;
        assert!(restored == raw);
        Ok(())
    }

    #[test]
    fn delta_must_beat_the_other_models() -> io::Result<()> {
        // Text in UTF-16 passes the delta probe, but PPMd needs less for it.
        let words = [
            "archive ", "small ", "frame ", "history ", "matches ", "nothing ", "between ",
            "samples ",
        ];
        let mut seed = 9u32;
        let mut raw = Vec::new();
        while raw.len() < 100_000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            for unit in words[seed as usize >> 29].encode_utf16() {
                raw.extend_from_slice(&unit.to_le_bytes());
            }
        }
        assert!(delta::promising(&raw) && !branch::promising(&raw));
        let model = ppm(&raw)?;
        assert!(model.len() < lz(&delta::forward(&raw))?.len());
        let mut out = Vec::new();
        assert_eq!(encode(&raw, &mut out, 0)?, PPMD);
        assert!(out == model);
        Ok(())
    }

    #[test]
    fn a_race_ends_early_only_when_the_rest_cannot_make_up_for_it() {
        // Report the step at which a candidate gives up. Each pair holds what
        // Zstandard and the candidate spend on a step.
        let run = |limit, steps: &[(u64, usize)], text: &dyn Fn(usize) -> usize| {
            let outline: Vec<_> = steps
                .iter()
                .enumerate()
                .map(|(i, &(quick, _))| Step {
                    quick,
                    text: text(i),
                })
                .collect();
            let mut race = Race::new(limit, &outline);
            let mut size = 0;
            steps.iter().position(|(_, spent)| {
                size += spent;
                race.lost(size)
            })
        };
        let plain = |_| 0;
        let even = [(1000, 900); 32];
        assert_eq!(run(28_800, &even, &plain), None);
        assert_eq!(run(26_000, &even, &plain), Some(16));
        assert_eq!(run(20_000, &even, &plain), Some(7));
        // The second half is unlike the first, because Zstandard finds it
        // easy or because it is text. Wait and see.
        let mut easy = even;
        easy[16..].fill((10, 5));
        assert_eq!(run(14_480, &easy, &plain), None);
        let mut late = even;
        late[16..].fill((1000, 600));
        assert_eq!(run(24_000, &late, &plain), Some(7));
        assert_eq!(run(24_000, &late, &|i| i / 16 * STEP), None);
        // Short blocks have no outline.
        let mut race = Race::new(20_000, &[]);
        assert!((1..=32).all(|i| !race.lost(i * 900)));
    }

    #[test]
    fn stopping_early_survives_a_block_that_changes() -> io::Result<()> {
        let mut state = 29u32;
        let mut random = |n: u32| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 16) % n
        };
        // Numbers in fixed records suit LZMA. PPMd leads on the words.
        let mut records = Vec::new();
        let mut value = 0u32;
        while records.len() < 768 << 10 {
            value = value.wrapping_add(random(3000));
            records.extend_from_slice(&value.to_le_bytes());
            records.extend_from_slice(&[0, 1, 2, 3, 4, 5, 6, random(256) as u8]);
        }
        let mut words = Vec::new();
        while words.len() < 768 << 10 {
            words.extend_from_slice(&b"abcdefghij"[..random(9) as usize + 1]);
            words.push(b" .,\n"[random(4) as usize]);
        }
        let zeros = vec![0; 768 << 10];
        let mut out = Vec::new();
        for raw in [
            words.repeat(2),
            [&records[..], &words].concat(),
            [&words[..], &records].concat(),
            [&zeros[..], &words].concat(),
        ] {
            encode(&raw, &mut out, 0)?;
            assert!(out.len() <= lz(&raw)?.len().min(ppm(&raw)?.len()));
        }
        Ok(())
    }

    #[test]
    fn uneven_bytes_are_not_taken_for_random_ones() -> io::Result<()> {
        let mut state = 0x2545f491u32;
        let mut random = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state >> 8
        };
        // As in a photo, a few values are more common and neighbours are
        // related. Zstandard cannot use either.
        let mut last = 0;
        let photo: Vec<u8> = (0..256 << 10)
            .map(|_| {
                let mut byte = random() as u8;
                if random() % 5 < 2 {
                    byte = last & 0xe0 | byte & 0x1f;
                }
                if random() % 5 == 0 {
                    byte &= 0x7f;
                }
                last = byte;
                byte
            })
            .collect();
        let noise: Vec<u8> = (0..256 << 10).map(|_| random() as u8).collect();
        assert!(zstd::bulk::compress(&photo, 1)?.len() >= photo.len());
        let mut out = Vec::new();
        assert_eq!(encode(&photo, &mut out, 0)?, LZMA);
        assert!(out.len() < photo.len() * 97 / 100);
        assert_eq!(encode(&noise, &mut out, 0)?, RAW);
        Ok(())
    }

    #[test]
    fn packed_files_in_one_frame_share_long_repeats() -> io::Result<()> {
        let mut state = 0x2545f491u32;
        let mut noise = |bytes: usize| -> Vec<u8> {
            let bytes = (0..bytes).map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 8) as u8
            });
            bytes.collect()
        };
        // An edited copy, and an equal header in front of other content.
        let first = noise(1_500_000);
        let second = [&first[..3_000], &noise(900_000)[..]].concat();
        let raw = [&first[..], b"edit", &first[..700_000], &second].concat();
        let mut out = Vec::new();
        assert_eq!(encode(&raw, &mut out, 0)?, super::super::ZSTD);
        assert!(out.len() < 2_400_000 + 4_000);
        assert!(zstd::bulk::decompress(&out, raw.len())? == raw);
        // A repeat that a fast pass can reach needs no slower search either.
        let near = [&first[..300_000], &first[..300_000]].concat();
        assert_eq!(encode(&near, &mut out, 0)?, super::super::ZSTD);
        assert_eq!(encode(&first, &mut out, 0)?, RAW);
        Ok(())
    }

    #[test]
    fn sampled_groupings_join_the_dense_search() -> io::Result<()> {
        let mut seed = 5u64;
        let mut random = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 40) as u32
        };
        // Loud 16-bit sound, which the quick probe takes for noise.
        let sound: Vec<_> = (0..1 << 18)
            .flat_map(|_| [random(), random() % 60 + random() % 60])
            .map(|byte| byte as u8)
            .collect();
        assert_eq!(shuffle::detect(&sound), None);
        let mut out = Vec::new();
        let mut restored = Vec::new();
        assert_eq!(encode(&sound, &mut out, 0)?, SHUFFLED);
        assert_eq!(out[0], 2);
        assert!(out.len() < lz(&sound)?.len().min(ppm(&sound)?.len()));
        decode(SHUFFLED, &out, sound.len(), &mut restored)?;
        assert!(restored == sound);
        Ok(())
    }

    #[test]
    fn near_raw_zstd_keeps_the_dense_size_bound() -> io::Result<()> {
        let mut state = 0x12345678u32;
        let mut raw: Vec<u8> = (0..120_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        raw.resize(128_000, 0);
        let mut payload = Vec::new();
        let tag = encode(&raw, &mut payload, 0)?;
        let limit = lz(&raw)?.len().min(ppm(&raw)?.len());
        assert_eq!(tag, super::super::ZSTD);
        assert!(payload.len() <= limit);
        assert!(zstd::bulk::decompress(&payload, raw.len())? == raw);
        // A fast-restore allowance applies to the new minimum as well.
        let mut other = Vec::new();
        for percent in [1, 5, 100] {
            let kind = encode(&raw, &mut other, percent)?;
            let size = if kind == RAW { raw.len() } else { other.len() };
            assert!(size <= restore_limit(payload.len(), raw.len(), percent));
        }
        Ok(())
    }

    #[test]
    fn text_search_matches_both_full_models() -> io::Result<()> {
        let words = ["red ", "green ", "blue ", "yellow ", "orange ", "violet "];
        let mut state = 13u32;
        let mut varied = Vec::new();
        for _ in 0..16000 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            varied.extend_from_slice(words[(state >> 24) as usize % words.len()].as_bytes());
        }
        let repeated = varied[..32768].repeat(4);
        for (text, winner) in [(varied, PPMD), (repeated, LZMA)] {
            assert!(text_like(&text));
            let lzma = lz(&text)?;
            let model = ppm(&text)?;
            let mut out = Vec::new();
            assert_eq!(encode(&text, &mut out, 0)?, winner);
            assert_eq!(out.len(), lzma.len().min(model.len()));
            assert_eq!(out, if winner == PPMD { model } else { lzma });
        }
        Ok(())
    }

    #[test]
    fn ppm_matches_reference_across_output_chunks_and_model_restarts() -> io::Result<()> {
        let mut state = 123456789u32;
        let raw: Vec<u8> = (0..super::super::LARGE)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state & 31) as u8
            })
            .collect();
        let reference = ppm(&raw)?;
        let packed = ppm_limit(&raw, Race::new(reference.len(), &[]))?.unwrap();
        assert!(packed == reference);
        let mut out = Vec::new();
        decode(PPMD, &reference, raw.len(), &mut out)?;
        assert!(out == raw);
        assert!(decode(PPMD, &reference, raw.len() - 1, &mut out).is_err());
        Ok(())
    }

    #[test]
    fn ppm_reset_validates_each_independent_stream() -> io::Result<()> {
        let mut cache = None;
        let mut out = Vec::new();
        for raw in [b"QFold".repeat(256), b"Archive".repeat(5000)] {
            let data = ppm(&raw)?;
            let n = raw.len();
            let mut invalid_end = data.clone();
            *invalid_end.last_mut().unwrap() ^= 1;
            let mut trailing = data.clone();
            trailing.push(0);
            for bad in [&data[..data.len() - 1], &invalid_end, &trailing] {
                assert!(super::decode(PPMD, bad, n, &mut out, &mut cache, &mut None).is_err());
                super::decode(PPMD, &data, n, &mut out, &mut cache, &mut None)?;
                assert_eq!(out, raw);
            }
        }
        Ok(())
    }

    #[test]
    fn restore_limit_rounds_down_and_never_exceeds_raw() {
        assert_eq!(super::restore_limit(39, 100, 25), 48);
        assert_eq!(super::restore_limit(95, 100, 25), 100);
        assert_eq!(super::restore_limit(4 << 20, 4 << 20, 100), 4 << 20);
    }

    #[test]
    fn numeric_candidate_beats_both_models_and_restores() -> io::Result<()> {
        let data = (0..12000u64)
            .map(|i| format!("time={:010},sensor={:08}\n", i + 1000000, i * 37))
            .collect::<String>();
        let raw = data.as_bytes();
        let mut out = vec![];
        let kind = encode(raw, &mut out, 0)?;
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
    fn short_address_frames_keep_the_smaller_candidate() -> io::Result<()> {
        // A sequence of calls to the same target becomes a repeated word
        // after normalization. Repeated relative offsets do the opposite.
        for same_target in [true, false] {
            let mut raw = vec![0x90; 64 << 10];
            for pos in (0..raw.len()).step_by(16) {
                raw[pos] = 0xe8;
                let offset = if same_target { 123 - pos as i32 } else { 123 };
                raw[pos + 1..pos + 5].copy_from_slice(&offset.to_le_bytes());
            }
            assert!(!branch::promising(&raw));
            assert!(branch::short_promising(&raw));
            let mut packed = Vec::new();
            let kind = encode(&raw, &mut packed, 0)?;
            assert_eq!(kind == ADDRESS, same_target);
            assert!(packed.len() <= lz(&raw)?.len().min(ppm(&raw)?.len()));
            let mut restored = Vec::new();
            decode(kind, &packed, raw.len(), &mut restored)?;
            assert_eq!(restored, raw);
        }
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
