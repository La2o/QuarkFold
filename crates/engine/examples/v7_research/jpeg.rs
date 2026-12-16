//! Recode a complete baseline JPEG entropy scan without decoding pixels.
//! The original Huffman tables, amplitude bits, and surrounding bytes
//! remain part of the record. Unsupported scans leave the prior choice intact.
use super::*;
const SCALE: u32 = 4096;
const LOW: u32 = 1 << 23;
const CONTEXTS: usize = 128;
const MIN_SCAN: usize = 32768;

fn take<'a>(src: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, b) = src.split_at_checked(n)?;
    *src = b;
    Some(a)
}

fn number(src: &mut &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(take(src, 4)?.try_into().ok()?) as usize)
}

#[derive(Default, Clone, Copy)]
struct Code {
    bits: u16,
    width: u8,
}

#[derive(Default)]
struct Table {
    // Canonical code ranges, in order of increasing bit length.
    first: [u32; 16],
    groups: [Vec<u8>; 16],
    codes: Vec<Code>,
}

impl Table {
    fn parse(&mut self, bytes: &mut &[u8]) -> Option<()> {
        if !self.codes.is_empty() {
            return None;
        }
        self.codes.resize(256, Code::default());
        let mut code = 0u32;
        for (i, &count) in take(bytes, 16)?.iter().enumerate() {
            self.first[i] = code;
            if code + u32::from(count) >= 2 << i {
                return None;
            }
            for &symbol in take(bytes, usize::from(count))? {
                let slot = &mut self.codes[usize::from(symbol)];
                if slot.width != 0 {
                    return None;
                }
                *slot = Code {
                    bits: code as u16,
                    width: i as u8 + 1,
                };
                self.groups[i].push(symbol);
                code += 1;
            }
            code <<= 1;
        }
        Some(())
    }

    fn symbol(&self, bits: &mut ReaderBits) -> Option<u8> {
        let mut code = 0;
        for i in 0..16 {
            code = (code << 1) | bits.read(1)?;
            if let Some(&value) = self.groups[i].get(code.wrapping_sub(self.first[i]) as usize) {
                return Some(value);
            }
        }
        None
    }
}

struct Scan {
    tables: [Table; 4],
    start: usize,
    mcus: usize,
    luma: usize,
}

impl Scan {
    fn parse(bytes: &[u8], offset: usize) -> Option<Self> {
        let mut src = bytes.get(offset..)?;
        if take(&mut src, 2)? != [255, 216] {
            return None;
        }
        let mut tables: [Table; 4] = Default::default();
        let mut layout = None;
        loop {
            let &[255, marker, hi, lo] = take(&mut src, 4)? else {
                return None;
            };
            let n = usize::from(u16::from_be_bytes([hi, lo])).checked_sub(2)?;
            let mut chunk = take(&mut src, n)?;
            match marker {
                0xc0 if layout.is_none() => {
                    let &[8, yh, yl, xh, xl, 3, 1, sample, _, 2, 17, _, 3, 17, _] = chunk else {
                        return None;
                    };
                    let (h, v) = (usize::from(sample >> 4), usize::from(sample & 15));
                    if !(1..=2).contains(&h) || !(1..=2).contains(&v) {
                        return None;
                    }
                    let cols = usize::from(u16::from_be_bytes([xh, xl])).div_ceil(8 * h);
                    let rows = usize::from(u16::from_be_bytes([yh, yl])).div_ceil(8 * v);
                    layout = Some((cols * rows, h * v));
                }
                0xc4 => {
                    while !chunk.is_empty() {
                        let id = match take(&mut chunk, 1)?[0] {
                            0 => 0,
                            16 => 1,
                            1 => 2,
                            17 => 3,
                            _ => return None,
                        };
                        tables[id].parse(&mut chunk)?;
                    }
                }
                0xda => {
                    if chunk != [3, 1, 0, 2, 17, 3, 17, 0, 63, 0]
                        || tables.iter().any(|t| t.codes.is_empty())
                    {
                        return None;
                    }
                    let (mcus, luma) = layout?;
                    if mcus == 0 || mcus > FRAME {
                        return None;
                    }
                    return Some(Self {
                        tables,
                        start: bytes.len() - src.len(),
                        mcus,
                        luma,
                    });
                }
                0xdb | 0xe0..=0xef | 0xfe => (),
                _ => return None,
            }
        }
    }

    // A block starts with one DC symbol, then zero-run / magnitude pairs.
    // No quantization, IDCT or floating-point operations enter the transform.
    fn visit(&self, mut step: impl FnMut(usize, &Table) -> Option<u8>) -> Option<()> {
        for _ in 0..self.mcus {
            for block in 0..self.luma + 2 {
                let component = usize::from(block >= self.luma);
                let mut k = 0;
                while k < 64 {
                    let table = &self.tables[2 * component + usize::from(k > 0)];
                    let symbol = step(component * 64 + k, table)?;
                    if k == 0 {
                        if symbol > 11 {
                            return None;
                        }
                    } else if symbol == 0 {
                        break;
                    } else if (symbol & 15) > 10 || symbol & 15 == 0 && symbol != 0xf0 {
                        return None;
                    }
                    k += 1 + usize::from(symbol >> 4);
                    if k > 64 {
                        return None;
                    }
                }
            }
        }
        Some(())
    }
}

#[derive(Default)]
struct WriterBits {
    bytes: Vec<u8>,
    bits: u64,
    held: u8,
}

impl WriterBits {
    fn put(&mut self, v: u32, n: u8, stuff: bool) {
        self.bits = (self.bits << n) | u64::from(v);
        self.held += n;
        while self.held >= 8 {
            self.held -= 8;
            let byte = (self.bits >> self.held) as u8;
            self.bytes.push(byte);
            if stuff && byte == 255 {
                self.bytes.push(0);
            }
        }
    }

    // Scan symbols use at most 16 Huffman bits and 11 amplitude bits.
    // Keeping at most 31 pending bits leaves room for one whole symbol.
    fn put_scan(&mut self, v: u32, n: u8) {
        debug_assert!(n <= 27 && self.held < 32);
        self.bits = (self.bits << n) | u64::from(v);
        self.held += n;
        if self.held >= 32 {
            self.held -= 32;
            let chunk = (self.bits >> self.held) as u32;
            // A zero byte in !chunk means a marker byte needs stuffing.
            // The common case writes four bytes without per-byte branches.
            if (!chunk).wrapping_sub(0x0101_0101) & chunk & 0x8080_8080 == 0 {
                self.bytes.extend_from_slice(&chunk.to_be_bytes());
            } else {
                for byte in chunk.to_be_bytes() {
                    self.bytes.push(byte);
                    if byte == 255 {
                        self.bytes.push(0);
                    }
                }
            }
        }
    }

    fn finish(mut self, stuff: bool) -> Vec<u8> {
        let n = (8 - (self.held & 7)) & 7;
        self.put((1 << n) - 1, n, stuff);
        self.bytes
    }
}

#[derive(Default)]
struct ReaderBits<'a> {
    src: &'a [u8],
    bits: u32,
    held: u8,
}

impl ReaderBits<'_> {
    fn read(&mut self, n: u8) -> Option<u32> {
        while self.held < n {
            self.bits = (self.bits << 8) | u32::from(take(&mut self.src, 1)?[0]);
            self.held += 8;
        }
        self.held -= n;
        Some((self.bits >> self.held) & ((1 << n) - 1))
    }
    fn finished(&self) -> bool {
        self.src.is_empty() && (!self.bits & ((1 << self.held) - 1)) == 0
    }
}

#[derive(Default, Clone, Copy)]
struct Range {
    base: u16,
    freq: u16,
}

// One rANS model per component class and zigzag position. Reserve one
// count per observed symbol and assign rounding residual to the mode.
// DC and AC alphabets each use fewer than 256 symbols.
fn write_model(counts: &[u32; 256], out: &mut Vec<u8>) -> [Range; 256] {
    let mut table = [Range::default(); 256];
    let total = counts.iter().sum::<u32>();
    let used = counts.iter().filter(|&&n| n != 0).count();
    out.push(used as u8);
    if total == 0 {
        return table;
    }
    let mut remaining = SCALE;
    let mut best = 0;
    for (i, &count) in counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        if count > counts[best] {
            best = i;
        }
        let freq =
            1 + (u64::from(count) * u64::from(SCALE - used as u32) / u64::from(total)) as u32;
        remaining -= freq;
        table[i].freq = freq as u16;
    }
    table[best].freq += remaining as u16;
    let mut base = 0;
    for (i, r) in table.iter_mut().enumerate() {
        if r.freq == 0 {
            continue;
        }
        r.base = base;
        base += r.freq;
        out.push(i as u8);
        out.extend(r.freq.to_le_bytes());
    }
    table
}

fn pack(raw: &[u8], limit: usize) -> Option<Vec<u8>> {
    let offset = raw.windows(3).position(|s| s == [255, 216, 255])?;
    let scan = Scan::parse(raw, offset)?;
    let mut src = &raw[scan.start..];
    let mut bytes = Vec::new();
    while !src.starts_with(&[255, 217]) {
        let byte = take(&mut src, 1)?[0];
        if byte == 255 && take(&mut src, 1)?[0] != 0 {
            return None;
        }
        bytes.push(byte);
    }
    if bytes.len() < MIN_SCAN {
        return None;
    }
    let mut counts = vec![[0u32; 256]; CONTEXTS];
    let mut sequence = Vec::new();
    let mut amplitudes = WriterBits::default();
    let mut bits = ReaderBits {
        src: &bytes,
        ..Default::default()
    };
    scan.visit(|ctx, t| {
        let sym = t.symbol(&mut bits)?;
        let n = sym & 15;
        amplitudes.put(bits.read(n)?, n, false);
        if sequence.len() >= 2 * raw.len() {
            return None;
        }
        counts[ctx][usize::from(sym)] += 1;
        sequence.push((ctx as u8, sym));
        Some(sym)
    })?;
    if !bits.finished() {
        return None;
    }
    let side = zstd::bulk::compress(&[&raw[..scan.start], src].concat(), 3).ok()?;
    let values = amplitudes.finish(false);
    let mut packed = Vec::new();
    for length in [offset, side.len(), values.len()] {
        packed.extend((length as u32).to_le_bytes());
    }
    packed.extend(side);
    packed.extend(values);
    let ranges: Vec<_> = counts.iter().map(|c| write_model(c, &mut packed)).collect();
    if packed.len() >= limit {
        return None;
    }
    let start = packed.len();
    // Byte-renormalized rANS with a 12-bit scale. Walking backwards
    // lets the decoder choose the next context from the previous symbol.
    let mut state = LOW;
    for (ctx, symbol) in sequence.into_iter().rev() {
        let r = ranges[usize::from(ctx)][usize::from(symbol)];
        let f = u32::from(r.freq);
        while state >= f << 19 {
            packed.push(state as u8);
            state >>= 8;
        }
        state = ((state / f) << 12) + (state % f) + u32::from(r.base);
    }
    packed.extend(state.to_be_bytes());
    packed[start..].reverse();
    (packed.len() <= limit).then_some(packed)
}

pub(super) fn encode(raw: &[u8], limit: usize) -> Result<Option<Vec<u8>>> {
    if !(MIN_SCAN..=FRAME).contains(&raw.len()) {
        return Ok(None);
    }
    Ok(pack(raw, limit.min(raw.len())))
}

fn unpack(mut src: &[u8], n: usize) -> Option<Vec<u8>> {
    let offset = number(&mut src)?;
    let side = number(&mut src)?;
    let values = number(&mut src)?;
    let side = take(&mut src, side)?;
    if zstd::zstd_safe::find_frame_compressed_size(side) != Ok(side.len()) {
        return None;
    }
    // Reuse this allocation for the restored scan, retaining the prefix
    // in place. Leave room for four stuffed bytes before the length check.
    let mut envelope = Vec::with_capacity(n + 8);
    zstd::bulk::Decompressor::new()
        .ok()?
        .decompress_to_buffer(side, &mut envelope)
        .ok()?;
    let expected = n.checked_sub(envelope.len())?;
    if expected < MIN_SCAN {
        return None;
    }
    let scan = Scan::parse(&envelope, offset)?;
    if !envelope[scan.start..].starts_with(&[255, 217]) {
        return None;
    }
    let mut amps = ReaderBits {
        src: take(&mut src, values)?,
        ..Default::default()
    };
    let mut ranges = vec![[Range::default(); 256]; CONTEXTS];
    // Fixed 128 KiB of ranges and 512 KiB of slot-to-symbol mappings.
    let mut lookup = vec![0; CONTEXTS * SCALE as usize];
    for (ctx, table) in ranges.iter_mut().enumerate() {
        let count = take(&mut src, 1)?[0];
        let mut base = 0;
        let mut last = None;
        for _ in 0..count {
            let &[sym, lo, hi] = take(&mut src, 3)? else {
                return None;
            };
            let freq = u16::from_le_bytes([lo, hi]);
            if freq == 0
                || u32::from(base) + u32::from(freq) > SCALE
                || last.is_some_and(|v| sym <= v)
            {
                return None;
            }
            last = Some(sym);
            table[usize::from(sym)] = Range { base, freq };
            let start = ctx * SCALE as usize + usize::from(base);
            lookup[start..start + usize::from(freq)].fill(sym);
            base += freq;
        }
        if count != 0 && u32::from(base) != SCALE {
            return None;
        }
    }
    let mut state = number(&mut src)? as u32;
    if !(LOW..LOW << 8).contains(&state) {
        return None;
    }
    let suffix = envelope.split_off(scan.start);
    let mut out = WriterBits {
        bytes: envelope,
        ..Default::default()
    };

    let end = scan.start + expected;
    let mut remaining = 2 * n;
    scan.visit(|ctx, table| {
        remaining = remaining.checked_sub(1)?;
        let slot = state & (SCALE - 1);
        let sym = lookup[ctx * SCALE as usize + slot as usize];
        let r = ranges[ctx][usize::from(sym)];
        let code = table.codes[usize::from(sym)];
        if r.freq == 0 || code.width == 0 {
            return None;
        }
        state = u32::from(r.freq) * (state >> 12) + (slot - u32::from(r.base));
        while state < LOW {
            state = (state << 8) | u32::from(take(&mut src, 1)?[0]);
        }
        let lower = sym & 15;
        if lower > 11 {
            return None;
        }
        let word = (u32::from(code.bits) << lower) | amps.read(lower)?;
        out.put_scan(word, code.width + lower);
        if out.bytes.len() > end {
            return None;
        }
        Some(sym)
    })?;
    if state != LOW || !src.is_empty() || !amps.finished() {
        return None;
    }
    let mut output = out.finish(true);
    if output.len() != end {
        return None;
    }
    output.extend_from_slice(&suffix);
    Some(output)
}

pub(super) fn decode(data: &[u8], n: usize, crc: u32) -> Result<Vec<u8>> {
    ensure!(
        (MIN_SCAN..=FRAME).contains(&n) && data.len() <= n,
        "Invalid scan size"
    );
    let output = unpack(data, n).context("Invalid entropy scan")?;
    ensure!(crc32fast::hash(&output) == crc, "Scan checksum mismatch");
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Build a scan with small legal DC and AC tables, byte stuffing, a
    // partial byte at the end, and unrelated bytes on each side.
    fn sample() -> Vec<u8> {
        let mut raw = b"prefix".to_vec();
        raw.extend([
            255, 216, 255, 192, 0, 17, 8, 4, 1, 4, 1, 3, 1, 17, 0, 2, 17, 1, 3, 17, 1, 255, 196, 0,
            78,
        ]);
        for id in [0, 16, 1, 17] {
            let dc = id < 16;
            raw.extend([id, 1, 1]);
            raw.extend([0; 14]);
            raw.extend(if dc { [8, 4] } else { [0, 1] });
        }
        raw.extend([255, 218, 0, 12, 3, 1, 0, 2, 17, 3, 17, 0, 63, 0]);
        let mut entropy = WriterBits::default();
        for i in 0..129 * 129 * 3 {
            if i % 3 == 0 {
                entropy.put(0b10_0110, 6, true);
            } else {
                entropy.put(255, 9, true);
            }
            if i % 5 == 0 {
                entropy.put(0b101, 3, true);
            }
            entropy.put(0, 1, true);
        }
        raw.extend(entropy.finish(true));
        raw.extend([255, 217]);
        raw.extend(b"suffix");
        raw
    }

    #[test]
    fn buffered_scan_matches_byte_writer_for_stuffing_and_padding() {
        for tail in 0..32 {
            let mut direct = WriterBits::default();
            let mut buffered = WriterBits::default();
            for width in (1..=27).chain(std::iter::repeat_n(1, tail)) {
                let ones = (1 << width) - 1;
                for word in [ones, 0, ones & 0x55aa_ffff] {
                    direct.put(word, width, true);
                    buffered.put_scan(word, width);
                }
            }
            assert_eq!(buffered.finish(true), direct.finish(true));
        }
    }

    #[test]
    fn scan_round_trip_and_limits() -> Result<()> {
        let raw = sample();
        let n = raw.len();
        let crc = crc32fast::hash(&raw);
        let packed = encode(&raw, n)?.context("Expected JPEG candidate")?;
        assert_eq!(decode(&packed, n, crc)?, raw);
        assert_eq!(encode(&raw, packed.len())?.unwrap(), packed);
        assert!(encode(&raw, packed.len() - 1)?.is_none());
        assert!(decode(&packed, n - 1, crc).is_err());
        assert!(decode(&packed, FRAME + 1, crc).is_err());
        assert!(decode(&packed, n, crc ^ 1).is_err());
        let mut wrong = raw;
        wrong[9] = 194; // Unsupported progressive frame.
        assert!(encode(&wrong, n)?.is_none());
        wrong[9] = 192;
        wrong[30] = 255; // Oversubscribed Huffman table.
        assert!(encode(&wrong, n)?.is_none());
        Ok(())
    }

    #[test]
    fn jpeg_frames_require_revision_eight_and_never_publish_invalid_data() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let raw = sample();
        let payload = encode(&raw, raw.len())?.unwrap();
        let result = dir.path().join("output");
        for (version, corrupt) in [(MIXED_VERSION, false), (COMPACT, true), (COMPACT, false)] {
            let mut writer = Candidate::new(dir.path(), raw.len() as u64, None, &[], version)?;
            let mut bytes = payload.clone();
            if corrupt {
                bytes.push(0);
            }
            emit(&mut writer, &raw, JPEG, &bytes)?;
            // The outer checksums are valid even in the corrupt case.
            let archive = writer.finish(&Sha256::digest(&raw).into())?;
            let restored = run("unpack-parallel", archive.path(), &result, None);
            if version == COMPACT && !corrupt {
                restored?;
                assert_eq!(std::fs::read(&result)?, raw);
            } else {
                assert!(restored.is_err());
                assert!(!result.exists());
            }
        }
        Ok(())
    }

    #[test]
    fn reject_bad_models_lengths_and_terminal_states() -> Result<()> {
        let raw = sample();
        let n = raw.len();
        let crc = crc32fast::hash(&raw);
        let mut packed = encode(&raw, n)?.unwrap();
        let mut bytes = packed.as_slice();
        number(&mut bytes).unwrap();
        let models = 12 + number(&mut bytes).unwrap() + number(&mut bytes).unwrap();
        for i in [3, 7, 11, models + 3, packed.len() - 1] {
            packed[i] ^= 128;
            assert!(decode(&packed, n, crc).is_err());
            packed[i] ^= 128;
        }
        for end in [0, 11, models, packed.len() - 1] {
            assert!(decode(&packed[..end], n, crc).is_err());
        }
        packed.push(0);
        assert!(decode(&packed, n, crc).is_err());
        Ok(())
    }
}
