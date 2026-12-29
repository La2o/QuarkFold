//! Whole v6 archives with one changed structure and checksums that agree with
//! the change. An independent reader below says what each case holds.
//! Verification, extraction, selections and edits must all give that answer.
use super::*;
use crate::indexed::V6;
use crate::parser_fuzz::{Mutator, counted};
use sha2::{Digest, Sha256};
use std::sync::{Arc, LazyLock, atomic::AtomicUsize};

const RAW: u8 = 0;
const ZSTD: u8 = 2;
const PATCH: u8 = 5;
const LARGE: u32 = 4 << 20;
/// The entry that edits remove.
const GONE: &str = "gone";

/// Paths and contents, without content for a folder.
type Files = BTreeMap<String, Option<Vec<u8>>>;

/// One block, as it is stored and as the directory describes it.
#[derive(Clone)]
struct Part {
    tag: u8,
    header: Frame,
    listed: Frame,
    payload: Vec<u8>,
    /// What an unchanged payload of this kind holds.
    known: Option<(u8, Arc<Vec<u8>>)>,
}

impl Part {
    fn new(tag: u8, payload: Vec<u8>, content: Vec<u8>) -> Self {
        let header = Frame {
            raw: content.len() as u32,
            packed: payload.len() as u32,
            crc: crc32fast::hash(&content),
        };
        Self {
            tag,
            header,
            listed: header,
            payload,
            known: Some((tag, Arc::new(content))),
        }
    }

    fn raw(content: Vec<u8>) -> Self {
        Self::new(RAW, content.clone(), content)
    }

    fn zstd(content: Vec<u8>) -> Self {
        Self::new(ZSTD, zstd::bulk::compress(&content, 1).unwrap(), content)
    }

    fn kind(&self) -> u8 {
        self.tag & !qf::RETAIN
    }

    fn retained(&self) -> bool {
        self.tag & qf::RETAIN != 0
    }

    fn content(&self) -> Vec<u8> {
        self.known.as_ref().unwrap().1.to_vec()
    }

    fn change(&mut self, payload: Vec<u8>) {
        self.header.packed = payload.len() as u32;
        self.payload = payload;
        self.known = None;
    }

    fn agrees(&self) -> bool {
        fields(&self.header) == fields(&self.listed)
    }

    fn stored(&self) -> Vec<u8> {
        let mut out = vec![self.tag];
        out.extend(fields(&self.header).into_iter().flat_map(u32::to_le_bytes));
        out.extend(&self.payload);
        out
    }

    /// The content of a block that needs no other one, before its checksum is
    /// compared. A changed payload goes through the decoder under test, so this
    /// does not notice a fault there. LZMA and PPMd blocks have a campaign of
    /// their own.
    fn alone(&self) -> Option<Vec<u8>> {
        if self.kind() == RAW {
            return Some(self.payload.clone());
        }
        if let Some((kind, content)) = &self.known
            && *kind == self.kind()
        {
            return Some(content.to_vec());
        }
        let mut input = Cursor::new(self.stored());
        let read = qf::Selection::default().read(&mut input, 0, |_| Ok((0, self.header)));
        Some(read.ok()?.to_vec())
    }

    /// Whether a planner can see which blocks a patch refers to.
    fn describable(&self) -> bool {
        let near = |n: &u8| (1..=8).contains(n);
        self.agrees()
            && (self.kind() != PATCH
                || table(&self.payload).is_some_and(|(copies, mode, _)| {
                    copies.iter().all(|c| near(&c[0])) && (mode < 2 || near(&(mode - 1)))
                }))
    }
}

fn fields(frame: &Frame) -> [u32; 3] {
    [frame.raw, frame.packed, frame.crc]
}

type CopyBytes = [u8; 13];

/// The copies of a patch, how its literals are stored, and the literals.
fn table(patch: &[u8]) -> Option<(&[CopyBytes], u8, &[u8])> {
    let count = usize::from(u16::from_le_bytes(patch.get(..2)?.try_into().ok()?));
    let (copies, rest) = patch[2..].split_at_checked(13 * count)?;
    let (&mode, literals) = rest.split_first()?;
    (1..=1024)
        .contains(&count)
        .then_some((copies.as_chunks().0, mode, literals))
}

fn word(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize
}

fn dictionary(source: &[u8]) -> Option<&[u8]> {
    let tail = &source[source.len().saturating_sub(65536)..];
    (!tail.starts_with(&0xec30a437u32.to_le_bytes())).then_some(tail)
}

fn patched<'a>(
    patch: &[u8],
    len: usize,
    source: impl Fn(u8) -> Option<&'a [u8]>,
) -> Option<Vec<u8>> {
    let (table, mode, literals) = table(patch)?;
    let mut copies = Vec::new();
    let (mut end, mut left) = (0, len);
    for copy in table {
        let (start, from, n) = (word(&copy[1..]), word(&copy[5..]), word(&copy[9..]));
        if start < end || n < 4096 || start + n > len {
            return None;
        }
        copies.push((start, source(copy[0])?.get(from..from + n)?));
        end = start + n;
        left -= n;
    }
    let literals = if mode == 0 {
        literals.to_vec()
    } else {
        let shared = match mode {
            1 => &[][..],
            _ => dictionary(source(mode - 1)?)?,
        };
        zstd::bulk::Decompressor::with_dictionary(shared)
            .and_then(|mut zstd| zstd.decompress(literals, left))
            .ok()?
    };
    if literals.len() != left {
        return None;
    }
    let (mut out, mut rest) = (Vec::with_capacity(len), literals.as_slice());
    for (start, bytes) in copies {
        let (gap, more) = rest.split_at(start - out.len());
        out.extend(gap);
        out.extend(bytes);
        rest = more;
    }
    out.extend(rest);
    Some(out)
}

#[derive(Clone)]
struct Item {
    name: String,
    /// File, folder, copy or recipe.
    tag: u8,
    size: u64,
    mtime: i64,
    extra: u64,
}

impl Item {
    fn new(name: &str, tag: u8, size: usize, extra: usize) -> Self {
        Self {
            name: name.into(),
            tag,
            size: size as u64,
            mtime: 1_600_000_000,
            extra: extra as u64,
        }
    }

    fn within(&self, name: &str) -> bool {
        removed(&self.name, &[name])
    }
}

#[derive(Clone)]
struct Image {
    parts: Vec<Part>,
    items: Vec<Item>,
    /// The tag, size and checksum after the last block.
    end: (u8, u64, u32),
    /// Damage to the checksum and sizes of the directory: where and which bits.
    seal: Option<(usize, u8)>,
}

type Contents = Vec<Option<Vec<u8>>>;

impl Image {
    /// Make everything around the blocks agree with their headers.
    fn settle(&mut self) {
        for part in &mut self.parts {
            part.listed = part.header;
        }
        self.end = self.footer();
    }

    /// Store another recipe in the last entry.
    fn set_recipe(&mut self, size: u64, data: Vec<u8>) {
        let item = self.items.last_mut().unwrap();
        (item.size, item.extra) = (size, data.len() as u64);
        self.parts.pop();
        let parts = data.chunks(LARGE as usize);
        self.parts
            .extend(parts.map(|part| Part::raw(part.to_vec())));
        self.settle();
    }

    fn footer(&self) -> (u8, u64, u32) {
        let mut sum = crc32fast::Hasher::new();
        for Frame { raw, crc, .. } in self.parts.iter().map(|part| part.header) {
            sum.combine(&crc32fast::Hasher::new_with_initial_len(crc, raw.into()));
        }
        (qf::END, sum.total_len(), sum.finalize())
    }

    /// Give raw blocks and patches the checksum of what they now hold.
    fn refresh(&mut self) {
        for i in 0..self.parts.len() {
            if matches!(self.parts[i].kind(), RAW | PATCH) {
                let before = self.contents_until(i, |_| true);
                if let Some(content) = self.content(i, &before, |_| true) {
                    self.parts[i].header.crc = crc32fast::hash(&content);
                }
            }
        }
        self.settle();
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = V6.to_vec();
        for part in &self.parts {
            out.extend(part.stored());
        }
        out.push(self.end.0);
        out.extend(self.end.1.to_le_bytes());
        out.extend(self.end.2.to_le_bytes());
        let mut data = (self.items.len() as u32).to_le_bytes().to_vec();
        for item in &self.items {
            data.push(item.tag);
            data.extend(item.size.to_le_bytes());
            data.extend(item.mtime.to_le_bytes());
            data.extend(item.extra.to_le_bytes());
            data.extend((item.name.len() as u16).to_le_bytes());
            data.extend(item.name.as_bytes());
        }
        data.extend((self.parts.len() as u32).to_le_bytes());
        for part in &self.parts {
            data.extend(fields(&part.listed).into_iter().flat_map(u32::to_le_bytes));
        }
        let packed = zstd::bulk::compress(&data, 1).unwrap();
        out.extend(&packed);
        let seal = out.len();
        out.extend((packed.len() as u64).to_le_bytes());
        out.extend((data.len() as u64).to_le_bytes());
        out.extend(Sha256::digest(&packed));
        out.extend(b"QF5IDX\r\n");
        if let Some((at, bits)) = self.seal {
            out[seal + at] ^= bits;
        }
        out
    }

    /// What block `i` holds, before its checksum is compared. Some readers do
    /// without the mark of a source.
    fn content(
        &self,
        i: usize,
        before: &Contents,
        unmarked: impl Fn(usize) -> bool,
    ) -> Option<Vec<u8>> {
        let part = &self.parts[i];
        let content = if part.kind() == PATCH {
            patched(&part.payload, part.header.raw as usize, |back| {
                let source = i
                    .checked_sub(back.into())
                    .filter(|_| (1..=8).contains(&back))?;
                (self.parts[source].retained() || unmarked(source))
                    .then(|| before[source].as_deref())?
            })?
        } else {
            part.alone()?
        };
        (part.agrees()
            && part.payload.len() == part.header.packed as usize
            && content.len() == part.header.raw as usize)
            .then_some(content)
    }

    fn contents_until(&self, end: usize, unmarked: impl Fn(usize) -> bool) -> Contents {
        let mut contents = Contents::new();
        for i in 0..end {
            let content = self
                .content(i, &contents, &unmarked)
                .filter(|content| crc32fast::hash(content) == self.parts[i].header.crc);
            contents.push(content);
        }
        contents
    }

    fn contents(&self, unmarked: impl Fn(usize) -> bool) -> Contents {
        self.contents_until(self.parts.len(), unmarked)
    }

    /// Change the length of a block and of the entry that it ends in.
    fn resize(&mut self, i: usize, raw: u32) {
        let raws = self.parts[..=i].iter().map(|part| part.header.raw);
        let end = raws.map(u64::from).sum::<u64>();
        let offsets = self.offsets().unwrap();
        let last = (0..offsets.len())
            .rfind(|&n| self.items[n].tag == 0 && offsets[n] < end)
            .unwrap();
        let old = std::mem::replace(&mut self.parts[i].header.raw, raw);
        let size = self.items[last].size + u64::from(raw);
        for (n, item) in self.items.iter_mut().enumerate() {
            if n == last || item.tag == 2 && item.extra == last as u64 {
                item.size = size.wrapping_sub(old.into());
            }
        }
    }

    /// Where the content of each entry starts, if the directory is valid.
    fn offsets(&self) -> Option<Vec<u64>> {
        let (mut index, job) = (Index::default(), Job::default());
        let (mut offsets, mut at) = (Vec::new(), 0u64);
        for (i, item) in self.items.iter().enumerate() {
            let entry = Entry {
                name: item.name.clone(),
                dir: item.tag == 1,
                size: item.size,
            };
            index.register(&entry, &job).ok()?;
            let stored = match item.tag {
                0 | 1 if item.extra == 0 => item.size,
                2 if item.extra < i as u64 && item.size > 0 => {
                    let source = &self.items[item.extra as usize];
                    (source.tag == 0 && source.size == item.size).then_some(0)?
                }
                3 if item.size >= 65536 && (29..item.size).contains(&item.extra) => item.extra,
                _ => return None,
            };
            // The years 1601 to 9999.
            if !(-11_644_473_600..=253_402_300_799).contains(&item.mtime) {
                return None;
            }
            offsets.push(at);
            at = at.checked_add(stored)?;
        }
        let listed = || self.parts.iter().map(|part| part.listed);
        let sum = |n: fn(Frame) -> u32| listed().map(|f| u64::from(n(f))).sum::<u64>();
        let packed: usize = self.parts.iter().map(|part| part.payload.len()).sum();
        (self.seal.is_none()
            && listed().all(|f| (1..=LARGE).contains(&f.raw) && (1..=f.raw).contains(&f.packed))
            && sum(|f| f.raw) == at
            && sum(|f| f.packed) == packed as u64)
            .then_some(offsets)
    }

    fn range(&self, contents: &Contents, from: u64, n: u64) -> Option<Vec<u8>> {
        let (mut out, mut start) = (Vec::new(), 0);
        for (part, content) in self.parts.iter().zip(contents) {
            let end = start + u64::from(part.listed.raw);
            let (a, b) = (from.max(start), (from + n).min(end));
            if a < b {
                out.extend(&content.as_ref()?[(a - start) as usize..(b - start) as usize]);
            }
            start = end;
        }
        Some(out)
    }

    fn recipe(&self, i: usize, offsets: &[u64], contents: &Contents) -> Option<Vec<u8>> {
        let item = &self.items[i];
        let data = self.range(contents, offsets[i], item.extra)?;
        let mut rest = data.as_slice();
        let mut number = |n: usize| {
            let (bytes, more) = rest.split_at_checked(n)?;
            rest = more;
            Some(bytes)
        };
        let long = |bytes: &[u8]| u64::from_le_bytes(bytes.try_into().unwrap());
        if long(number(8)?) != item.size {
            return None;
        }
        let (mut out, mut copied) = (Vec::new(), false);
        while (out.len() as u64) < item.size {
            let tag = number(1)?[0];
            let n = word(number(4)?);
            if n == 0 || n as u64 > item.size - out.len() as u64 {
                return None;
            }
            match tag {
                0 => out.extend(number(n)?),
                1 => {
                    let (id, offset) = (long(number(8)?), long(number(8)?));
                    let id = usize::try_from(id).ok().filter(|id| *id < i)?;
                    let source = &self.items[id];
                    if source.tag != 0
                        || source.size < 65536
                        || n < 16384
                        || offset.checked_add(n as u64)? > source.size
                    {
                        return None;
                    }
                    out.extend(self.range(contents, offsets[id] + offset, n as u64)?);
                    copied = true;
                }
                _ => return None,
            }
        }
        (copied && rest.is_empty()).then_some(out)
    }

    /// The chosen entries, if all of them can be restored.
    fn files(
        &self,
        offsets: &[u64],
        contents: &Contents,
        chosen: impl Fn(&Item) -> bool,
    ) -> Option<Files> {
        let mut files = Files::new();
        for (i, item) in self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| chosen(item))
        {
            let content = match item.tag {
                0 => Some(self.range(contents, offsets[i], item.size)?),
                2 => Some(self.range(contents, offsets[item.extra as usize], item.size)?),
                3 => Some(self.recipe(i, offsets, contents)?),
                _ => None,
            };
            files.insert(item.name.clone(), content);
        }
        Some(files)
    }

    /// Whether no chosen file is also needed as a folder.
    fn is_tree(&self, chosen: impl Fn(&Item) -> bool) -> bool {
        let chosen: Vec<_> = self.items.iter().filter(|item| chosen(item)).collect();
        chosen.iter().filter(|item| item.tag != 1).all(|file| {
            let folder = format!("{}/", file.name);
            chosen.iter().all(|item| !item.name.starts_with(&folder))
        })
    }

    /// The blocks that still hold something when the first entry is gone.
    fn kept(&self, offsets: &[u64]) -> Vec<bool> {
        let mut ranges = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            let held = |copy: &Item| copy.tag == 2 && copy.extra == i as u64;
            let left = |item: &Item| !item.within(GONE);
            if left(item) || self.items.iter().any(|copy| held(copy) && left(copy)) {
                let n = [item.size, 0, 0, item.extra][usize::from(item.tag)];
                ranges.push(offsets[i]..offsets[i] + n);
            }
        }
        let mut start = 0;
        self.parts
            .iter()
            .map(|part| {
                let block = start..start + u64::from(part.listed.raw);
                start = block.end;
                ranges
                    .iter()
                    .any(|r| r.start.max(block.start) < r.end.min(block.end))
            })
            .collect()
    }
}

fn lines(n: usize) -> Vec<u8> {
    (0..n)
        .flat_map(|i| format!("Line {i} holds {} and {}.\n", i * i % 977, i % 13).into_bytes())
        .collect()
}

/// Content for which the writers choose the different kinds of blocks.
mod content {
    use super::noise;

    /// Columns that a row block predicts.
    pub fn rows(n: usize) -> Vec<u8> {
        (0..n)
            .flat_map(|i| format!("{},{},{}\n", 1000 + i, 70_000 + 7 * i, 5 * i).into_bytes())
            .collect()
    }

    /// Four symbols without a pattern.
    pub fn four(n: usize) -> Vec<u8> {
        noise(11, n)
            .into_iter()
            .map(|b| b"ACGT"[usize::from(b % 4)])
            .collect()
    }

    /// Words in an uneven random order.
    pub fn prose(n: usize) -> Vec<u8> {
        let words: Vec<_> = noise(15, 400)
            .chunks(5)
            .map(|word| word.iter().map(|b| b'a' + b % 26).collect::<Vec<_>>())
            .collect();
        noise(16, n)
            .into_iter()
            .flat_map(|b| {
                let word = &words[usize::from(b).pow(2) / 820];
                [&word[..2 + usize::from(b % 4)], b" "].concat()
            })
            .collect()
    }

    /// 16-bit samples with small steps.
    pub fn samples(n: usize) -> Vec<u8> {
        let mut sample = 0i16;
        noise(12, n)
            .into_iter()
            .flat_map(|b| {
                sample = sample.wrapping_add(i16::from(b % 63) - 31);
                sample.to_le_bytes()
            })
            .collect()
    }

    /// 16-bit samples with steps that change slowly.
    pub fn waves(n: usize) -> Vec<u8> {
        let (mut sample, mut step) = (0i16, 0i16);
        noise(17, n)
            .into_iter()
            .flat_map(|b| {
                step = (step + i16::from(b % 5) - 2).clamp(-60, 60);
                sample = sample.wrapping_add(step);
                sample.to_le_bytes()
            })
            .collect()
    }

    /// Letters between bytes of numbers.
    pub fn lanes(n: usize) -> Vec<u8> {
        prose(n / 2)
            .into_iter()
            .zip(samples(2 * n))
            .take(n)
            .flat_map(|(a, b)| [a, b, 0, 1])
            .collect()
    }

    /// Records of 20 bytes that share a field.
    pub fn records(n: usize) -> Vec<u8> {
        let mut bytes = noise(13, 20 * n);
        for record in bytes.as_chunks_mut::<20>().0 {
            record[..8].copy_from_slice(b"abcdefgh");
        }
        bytes
    }

    /// Calls to nearby functions between other bytes.
    pub fn calls(n: usize) -> Vec<u8> {
        let mut bytes = noise(14, n);
        for (i, call) in bytes.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            let target = (i % 40 * 512) as i32 - (16 * i) as i32;
            call[0] = 0xe8;
            call[1..5].copy_from_slice(&target.to_le_bytes());
            call[5..].fill(0x90 + (i % 3) as u8);
        }
        bytes
    }
}

/// Let the writer of a preset divide and compress the content.
fn image(level: i32, contents: &[Vec<u8>], items: Vec<Item>) -> Result<Image> {
    let mut out = Vec::new();
    let total: usize = contents.iter().map(Vec::len).sum();
    let frames = qf::encode(&mut out, level, 1, total as u64, 6, |to| {
        for content in contents {
            to.write_all(content)?;
            to.submit()?;
        }
        Ok(())
    })?;
    assert_eq!(frames.len(), contents.len());
    let mut rest = &out[V6.len()..];
    let mut parts = Vec::new();
    for (frame, content) in frames.iter().zip(contents) {
        let (block, more) = rest.split_at(13 + frame.packed as usize);
        let kind = block[0] & !qf::RETAIN;
        let mut part = Part::new(kind, block[13..].to_vec(), content.clone());
        part.tag = block[0];
        assert_eq!(fields(&part.header), fields(frame));
        parts.push(part);
        rest = more;
    }
    let mut image = Image {
        parts,
        items,
        end: (0, 0, 0),
        seal: None,
    };
    image.settle();
    Ok(image)
}

/// One step of a recipe: a literal, or a copy from an entry and an offset.
enum Operation {
    Literal(Vec<u8>),
    Copy(u64, u64, u32),
}

fn encoded(list: &[Operation]) -> (u64, Vec<u8>) {
    let (mut size, mut out) = (0, vec![0; 8]);
    for operation in list {
        match operation {
            Operation::Literal(bytes) => {
                size += bytes.len() as u64;
                out.push(0);
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend(bytes);
            }
            Operation::Copy(id, offset, n) => {
                size += u64::from(*n);
                out.push(1);
                out.extend(n.to_le_bytes());
                out.extend(id.to_le_bytes());
                out.extend(offset.to_le_bytes());
            }
        }
    }
    out[..8].copy_from_slice(&size.to_le_bytes());
    (size, out)
}

/// Archives with every kind of block and record. The first has the references
/// and is the cheapest to restore.
fn build() -> Result<Vec<Image>> {
    let source = noise(1, 65536);
    let near = [&noise(2, 9000), &source[4000..30_000], &noise(3, 1000)].concat();
    let far = [
        &source[36_000..60_000],
        &content::prose(300),
        &near[..18_000],
    ]
    .concat();
    let (size, steps) = encoded(&[
        Operation::Copy(2, 512, 40_000),
        Operation::Literal(b"between".to_vec()),
        Operation::Copy(2, 0, 30_000),
    ]);
    let mut blocks = vec![lines(6), source.clone(), near.clone()];
    blocks.extend((1..=6).map(|i| content::prose(50 * i)));
    blocks.extend([far.clone(), steps.clone()]);
    let several: usize = blocks[3..9].iter().map(Vec::len).sum();
    let mut linked = image(
        3,
        &blocks,
        vec![
            Item::new(GONE, 0, blocks[0].len(), 0),
            Item::new("dir", 1, 0, 0),
            Item::new("dir/source", 0, source.len(), 0),
            Item::new("dir/near", 0, near.len(), 0),
            // The first two share a block, and the second fills several.
            Item::new("short", 0, 100, 0),
            Item::new("several", 0, several - 100, 0),
            Item::new("dir/far", 0, far.len(), 0),
            Item::new("twin", 2, near.len(), 3),
            Item::new("recipe", 3, size as usize, steps.len()),
        ],
    )?;
    // Recipes are changed byte by byte.
    *linked.parts.last_mut().unwrap() = Part::raw(steps);

    let simple = |level, blocks: &[Vec<u8>]| {
        let several = blocks[2..].iter().map(Vec::len).sum();
        let items = vec![
            Item::new(GONE, 0, blocks[0].len(), 0),
            Item::new("source", 0, blocks[1].len(), 0),
            Item::new("several", 0, several, 0),
            Item::new("twin", 2, several, 2),
        ];
        image(level, blocks, items)
    };
    Ok(vec![
        linked,
        simple(
            3,
            &[
                lines(6),
                source[..20_000].to_vec(),
                content::rows(300),
                content::rows(2500),
                content::four(65536),
                content::samples(5000),
                content::records(500),
            ],
        )?,
        simple(
            12,
            &[
                // An archive that starts with PPMd has a reader of its own.
                content::prose(1500),
                source[..40_000].to_vec(),
                content::prose(500),
                content::prose(2000),
                content::calls(65536),
                content::waves(8000),
                content::lanes(8000),
                near,
            ],
        )?,
        // Only blocks of at least 256 KiB use this filter.
        simple(3, &[lines(6), lines(3), content::calls(256 << 10)])?,
    ])
}

static SEEDS: LazyLock<Vec<Image>> = LazyLock::new(|| build().unwrap());

#[derive(Default)]
struct Counts {
    /// Cases that verification accepts.
    valid: AtomicUsize,
    /// Edits of other archives that still give a valid one.
    edited: AtomicUsize,
}

fn with_folders(files: &Files) -> Files {
    let mut all = files.clone();
    for name in files.keys() {
        for (n, _) in name.match_indices('/') {
            all.insert(name[..n].into(), None);
        }
    }
    all
}

fn settings(threads: usize, protect: bool) -> Result<Job> {
    let mut job = Job::default();
    job.options.threads = threads;
    if protect {
        job.set_password("test".into())?;
    }
    Ok(job)
}

/// Compare every reader with the expected content of an archive.
fn check(image: &Image, protect: bool, counts: &Counts) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("a.qfold");
    let added = dir.path().join("added");
    // Everything that a reader leaves behind is in here.
    let work = dir.path().join("work");
    fs::create_dir(&work)?;
    // The daily job limits the address space, which threads use up.
    let job = settings(2, protect)?;
    let bytes = image.bytes();
    if protect {
        // Encrypt as the writer does, but derive the key in less time.
        let mut key = age::scrypt::Recipient::new(job.password.clone().unwrap());
        key.set_work_factor(2);
        let recipients = std::iter::once(&key as &dyn age::Recipient);
        let mut out =
            age::Encryptor::with_recipients(recipients)?.wrap_output(File::create(&archive)?)?;
        out.write_all(&bytes)?;
        out.finish()?;
    } else {
        fs::write(&archive, bytes)?;
    }
    let content = lines(9);
    fs::write(&added, &content)?;

    let outcome = |name: &str, result: Result<Summary>, expected: Option<Files>| -> Result<()> {
        let output = work.join("out");
        assert_eq!(result.is_ok(), expected.is_some(), "{name}: {result:?}");
        if let Some(files) = expected {
            let restored = tree(&output)?
                .into_iter()
                .map(|(name, (bytes, _))| (name, bytes));
            let (restored, files): (Files, _) = (restored.collect(), with_folders(&files));
            assert!(restored == files, "{name} restores something else");
            fs::remove_dir_all(output)?;
        }
        assert_eq!(fs::read_dir(&work)?.count(), 0, "{name} left something");
        Ok(())
    };
    let out = work.join("out");

    let offsets = image.offsets();
    let strict = image.contents(|_| false);
    let files = |chosen: &dyn Fn(&Item) -> bool| image.files(offsets.as_ref()?, &strict, chosen);
    let all = files(&|_| true).filter(|_| image.end == image.footer());
    for threads in [1, 8] {
        let result = crate::test(&archive, &settings(threads, protect)?);
        assert_eq!(
            result.is_ok(),
            all.is_some(),
            "{threads} threads: {result:?}"
        );
    }
    let whole = all.clone().filter(|_| image.is_tree(|_| true));
    outcome("Extraction", crate::extract(&archive, &out, &job), whole)?;
    let names: BTreeSet<_> = image.items.iter().map(|item| &item.name).collect();
    // A directory with an error leaves nothing to select from.
    let count = if offsets.is_some() { names.len() } else { 1 };
    for name in names.into_iter().take(count) {
        let folder = image
            .items
            .iter()
            .any(|item| item.name == *name && item.tag == 1);
        let expected = files(&|item| item.name == *name || folder && item.within(name));
        let result = crate::extract_selected(&archive, &out, std::slice::from_ref(name), &job);
        outcome(name, result, expected)?;
    }

    for changes in [
        Edits {
            remove: vec![GONE.into()],
            ..Edits::default()
        },
        Edits {
            add: vec![added.clone()],
            ..Edits::default()
        },
    ] {
        let expected = edited(image, protect, &changes).map(|mut files| {
            if !changes.add.is_empty() {
                files.insert("added".into(), Some(content.clone()));
            }
            files
        });
        let output = work.join("edited.qfold");
        let result = edit(&archive, &output, &changes, &job);
        assert!(!job.unpacked());
        let name = if changes.add.is_empty() {
            "Removal"
        } else {
            "Addition"
        };
        assert_eq!(result.is_ok(), expected.is_some(), "{name}: {result:?}");
        if result.is_ok() {
            let moved = dir.path().join("edited.qfold");
            fs::rename(&output, &moved)?;
            outcome(name, crate::extract(&moved, &out, &job), expected)?;
            fs::remove_file(moved)?;
            counts.edited.fetch_add(usize::from(all.is_none()), Relaxed);
        }
        assert_eq!(fs::read_dir(&work)?.count(), 0, "{name} left something");
    }
    counts.valid.fetch_add(usize::from(all.is_some()), Relaxed);
    Ok(())
}

/// What an edit keeps, or nothing if it refuses the archive. This is where an
/// edit accepts more than verification does. It writes a new footer without
/// comparing the old one, and in archives without a password also new marks.
/// It copies blocks without decoding them, so damage in a block that goes
/// away with the removed entry does not matter.
fn edited(image: &Image, protected: bool, changes: &Edits) -> Option<Files> {
    let offsets = image.offsets()?;
    let removes = !changes.remove.is_empty();
    let stays = |item: &Item| !(removes && item.within(GONE));
    let found = !removes || image.items.iter().any(|item| item.within(GONE));
    let kept = if removes {
        image.kept(&offsets)
    } else {
        vec![true; image.parts.len()]
    };
    let contents = image.contents(|source| !protected && kept[source]);
    (found && image.parts.iter().all(Part::describable) && image.is_tree(stays))
        .then(|| image.files(&offsets, &contents, stays))?
        .filter(|files| !files.is_empty())
}

/// A number that is close to the old one or a limit.
fn odd(rng: &mut Mutator, old: u64) -> u64 {
    match rng.draw(8) {
        0 => 0,
        1 => u64::MAX,
        2 => u64::from(u32::MAX),
        3 => u64::from(LARGE) + 1,
        4 => old.wrapping_sub(1),
        5 => old.wrapping_add(1),
        6 => old ^ (1 << rng.draw(64)),
        _ => rng.draw(1 << 17) as u64,
    }
}

fn odd_word(rng: &mut Mutator, old: u32) -> u32 {
    odd(rng, old.into()) as u32
}

/// A raw or Zstandard block with this content.
fn stored_again(rng: &mut Mutator, content: Vec<u8>) -> Part {
    let part = Part::zstd(content);
    if rng.draw(2) == 0 && part.header.packed < part.header.raw {
        part
    } else {
        Part::raw(part.content())
    }
}

fn change_tag(rng: &mut Mutator, image: &mut Image) {
    let part = rng.draw(image.parts.len());
    let part = &mut image.parts[part];
    match rng.draw(4) {
        0 => part.tag = rng.draw(256) as u8,
        1 => part.tag = part.tag & qf::RETAIN | rng.draw(15) as u8,
        _ => {
            let mark = part.tag & qf::RETAIN;
            *part = stored_again(rng, part.content());
            part.tag |= mark;
        }
    }
    image.settle();
}

fn change_marks(rng: &mut Mutator, image: &mut Image) {
    for _ in 0..=rng.draw(3) {
        let part = rng.draw(image.parts.len());
        image.parts[part].tag ^= qf::RETAIN;
    }
}

fn change_sizes(rng: &mut Mutator, image: &mut Image) {
    let i = rng.draw(image.parts.len());
    let part = &mut image.parts[i];
    match rng.draw(7) {
        // The header, the directory and the entries agree.
        0 => {
            let raw = odd_word(rng, part.header.raw);
            image.resize(i, raw);
            image.settle();
        }
        1 => {
            let n = odd_word(rng, part.header.packed).min(1 << 20) as usize;
            let mut payload = part.payload.clone();
            payload.resize(n, 0);
            part.change(payload);
            image.settle();
        }
        // The header and the directory do not.
        2 => {
            let frame = match rng.draw(2) {
                0 => &mut part.header,
                _ => &mut part.listed,
            };
            match rng.draw(2) {
                0 => frame.raw = odd_word(rng, frame.raw),
                _ => frame.packed = odd_word(rng, frame.packed),
            }
        }
        // Zstandard passes over a frame like this one.
        3 | 4 => {
            if !matches!(part.kind(), 2..=4 | 8) {
                let mark = part.tag & qf::RETAIN;
                *part = Part::zstd(part.content());
                part.tag |= mark;
            }
            let known = part.known.take();
            let n = rng.draw(40) as u32;
            let mut payload = part.payload.clone();
            payload.extend(0x184d_2a50u32.to_le_bytes());
            payload.extend(n.to_le_bytes());
            payload.extend(vec![7; n as usize]);
            part.change(payload);
            part.known = known;
            image.settle();
        }
        5 => {
            let content = part.content();
            let (a, b) = content.split_at(1 + rng.draw(content.len() - 1));
            let halves = [a, b].map(|half| stored_again(rng, half.to_vec()));
            image.parts.splice(i..=i, halves);
            image.settle();
        }
        _ => {
            let i = i.min(image.parts.len() - 2);
            let content = [image.parts[i].content(), image.parts[i + 1].content()].concat();
            image.parts.splice(i..=i + 1, [stored_again(rng, content)]);
            image.settle();
        }
    }
}

fn change_checksums(rng: &mut Mutator, image: &mut Image) {
    let part = rng.draw(image.parts.len());
    let part = &mut image.parts[part];
    let bit = 1 << rng.draw(32);
    match rng.draw(8) {
        0 => {
            part.header.crc ^= bit;
            image.settle();
        }
        1 => part.header.crc ^= bit,
        2 => part.listed.crc ^= bit,
        // Another content with the old or the right checksum. With the right
        // one, it also reaches the patches that refer to it.
        n => {
            let (tag, crc, mut content) = (part.tag, part.header.crc, part.content());
            let at = rng.draw(content.len());
            content[at] ^= 1 << rng.draw(8);
            *part = stored_again(rng, content);
            part.tag |= tag & qf::RETAIN;
            if n == 3 {
                part.header.crc = crc;
                image.settle();
            } else {
                image.refresh();
            }
        }
    }
}

fn change_patch(rng: &mut Mutator, image: &mut Image) {
    let patches: Vec<_> = (0..image.parts.len())
        .filter(|&i| image.parts[i].kind() == PATCH)
        .collect();
    let i = patches[rng.draw(patches.len())];
    let part = &image.parts[i];
    let mut patch = part.payload.clone();
    let (copies, mode, _) = table(&patch).unwrap();
    let count = copies.len();
    let copy = 2 + 13 * rng.draw(count);
    // Another source needs a mark, but does not always get one.
    let back = 1 + rng.draw(i.min(8));
    match rng.draw(8) {
        0 => patch = rng.change(&patch),
        1 => patch[copy] = [0, 9, 10, 255][rng.draw(4)],
        2 => {
            let at = copy + 1 + 4 * rng.draw(3);
            let new = odd_word(rng, word(&patch[at..]) as u32);
            patch[at..at + 4].copy_from_slice(&new.to_le_bytes());
        }
        3 => patch[copy] = back as u8,
        // Short copies from the start of another part of the source.
        4 => {
            let n = word(&patch[copy + 9..]).min(4096 + rng.draw(4096));
            let from = rng.draw(word(&patch[copy + 5..]) + 1) as u32;
            patch[copy + 5..copy + 9].copy_from_slice(&from.to_le_bytes());
            if rng.draw(2) == 0 {
                patch[copy + 9..copy + 13].copy_from_slice(&(n as u32).to_le_bytes());
            }
        }
        // The same literals in another form.
        _ => {
            let content = part.content();
            let (mut literals, mut at) = (Vec::new(), 0);
            for copy in copies {
                let start = word(&copy[1..]);
                literals.extend(&content[at..start]);
                at = start + word(&copy[9..]);
            }
            literals.extend(&content[at..]);
            let new = match rng.draw(4) {
                0 => 0,
                1 => 1,
                2 => 1 + back as u8,
                _ => [mode, 10, 255][rng.draw(3)],
            };
            let source = image.parts[i - back].content();
            let shared = match new {
                2..=9 => dictionary(&source).unwrap(),
                _ => &[],
            };
            patch.truncate(2 + 13 * count);
            patch.push(new);
            if new == 0 {
                patch.extend(literals);
            } else {
                let mut zstd = zstd::bulk::Compressor::with_dictionary(1, shared).unwrap();
                patch.extend(zstd.compress(&literals).unwrap());
            }
        }
    }
    image.parts[i].change(patch);
    if rng.draw(4) != 0 {
        image.parts[i - back].tag |= qf::RETAIN;
    }
    if rng.draw(8) == 0 {
        image.settle();
    } else {
        image.refresh();
    }
}

fn change_footer(rng: &mut Mutator, image: &mut Image) {
    match rng.draw(4) {
        0 => image.end.0 = rng.draw(256) as u8,
        1 => image.end.1 = odd(rng, image.end.1),
        2 => image.end.2 ^= 1 << rng.draw(32),
        // The footer of other content.
        _ => {
            let end = image.end;
            change_checksums(rng, image);
            image.refresh();
            image.end = end;
        }
    }
}

fn change_records(rng: &mut Mutator, image: &mut Image) {
    const NAMES: [&str; 10] = [
        "new",
        "dir/new",
        "dir",
        "TWIN",
        "several/x",
        "../up",
        "",
        "a//b",
        "con",
        "end.",
    ];
    let n = image.items.len();
    let i = rng.draw(n);
    let other = image.items[rng.draw(n)].clone();
    let item = &mut image.items[i];
    match rng.draw(13) {
        0 | 1 => item.name = NAMES[rng.draw(NAMES.len())].into(),
        2 | 11 => {
            let limit = [-11_644_473_600, 253_402_300_799][rng.draw(2)];
            item.mtime = limit + rng.draw(3) as i64 - 1;
        }
        3 => item.tag = rng.draw(5) as u8,
        4 => item.size = odd(rng, item.size),
        5 => item.extra = odd(rng, item.extra),
        6 => {
            let j = rng.draw(n);
            image.items.swap(i, j);
        }
        7 => {
            image.items.remove(i);
        }
        // Another copy of an entry.
        8 | 9 => {
            let to = rng.draw(n);
            image.items.push(Item {
                name: "other".into(),
                tag: 2,
                extra: to as u64,
                size: image.items[to].size,
                ..other
            });
        }
        // Move the end of a file into the next one, or the other way around.
        10 => {
            let j = (i + 1 + rng.draw(2)) % n;
            let part = rng.draw(image.items[i].size as usize + 1) as u64;
            image.items[i].size -= part;
            image.items[j].size += part;
        }
        // The sizes and the checksum of the directory.
        _ => image.seal = Some((rng.draw(56), 1 << rng.draw(8))),
    }
}

fn change_recipe(rng: &mut Mutator, image: &mut Image) {
    let mut left = 65536 + rng.draw(65536);
    let mut list = Vec::new();
    while left > 0 {
        // Mostly the one file that is long enough, and copies that are.
        // Entry 3 is only too short for a source.
        let id = match rng.draw(32) {
            0 => rng.draw(12),
            1 => 3,
            _ => 2,
        };
        let least = 16384 - usize::from(rng.draw(16) == 0);
        let n = left.min(least + [0, rng.draw(32768)][rng.draw(2)]);
        let end = image.items.get(id).map_or(65536, |item| item.size as usize);
        list.push(if n < least || n > end || rng.draw(8) == 0 {
            Operation::Literal(noise(n as u64, n.min(700)))
        } else {
            // Some end with the file, and a few just after it.
            let from = match rng.draw(16) {
                0 => end - n + 1,
                1..4 => end - n,
                _ => rng.draw(end - n + 1),
            };
            Operation::Copy(id as u64, from as u64, n as u32)
        });
        left -= n;
    }
    // Literals are short, but only a file of 64 KiB can be a recipe.
    let (mut size, mut data) = encoded(&list);
    if size < 65536 {
        list.push(Operation::Copy(2, 0, 65536));
        (size, data) = encoded(&list);
    }
    match rng.draw(7) {
        0 => data = rng.change(&data),
        1 => {
            let at = [0, 8, 9, 13, 21][rng.draw(5)] + rng.draw(4);
            data[at] = rng.draw(256) as u8;
        }
        2 => size = odd(rng, size),
        // More than the file needs.
        3 => data.resize(data.len() + 1 + rng.draw(20), 0),
        _ => {}
    }
    image.set_recipe(size, data);
    if rng.draw(16) == 0 {
        let item = image.items.last_mut().unwrap();
        item.extra = odd(rng, item.extra);
    }
}

/// Change one structure in every case. At least one case in eight must be
/// valid, or for a footer at least be edited, so that these are not only
/// refusals. A few cases can miss this share by chance.
fn campaign(change: fn(&mut Mutator, &mut Image), only: Option<usize>, footers: bool) {
    let counts = Counts::default();
    let cases = counted("QFOLD_ARCHIVE_CASES", 8, |rng| {
        // Any eight cases in a row use all archives.
        let seed = only.unwrap_or([0, 0, 0, 0, 1, 1, 2, 3][rng.turn(8)]);
        let mut image = SEEDS[seed].clone();
        change(rng, &mut image);
        // Encryption is slow in a debug build.
        let protect = rng.draw(256) == 0;
        check(&image, protect, &counts).unwrap();
    });
    let [valid, edited] = [counts.valid, counts.edited].map(AtomicUsize::into_inner);
    eprintln!("{cases} cases, {valid} valid, {edited} edits of other ones");
    let accepted = if footers { edited } else { valid };
    assert!(
        cases < 200 || accepted as u64 >= cases / 8,
        "Only {accepted} of {cases} cases accepted"
    );
}

#[test]
fn tags() {
    campaign(change_tag, None, false);
}

#[test]
fn marks() {
    campaign(change_marks, None, false);
}

#[test]
fn sizes() {
    campaign(change_sizes, None, false);
}

#[test]
fn checksums() {
    campaign(change_checksums, None, false);
}

#[test]
fn patches() {
    campaign(change_patch, Some(0), false);
}

#[test]
fn footers() {
    campaign(change_footer, None, true);
}

#[test]
fn records() {
    campaign(change_records, None, false);
}

#[test]
fn recipes() {
    campaign(change_recipe, Some(0), false);
}

#[test]
fn unchanged_archives_have_every_kind_of_block() -> Result<()> {
    let kinds: BTreeSet<_> = SEEDS
        .iter()
        .flat_map(|image| &image.parts)
        .map(Part::kind)
        .collect();
    assert!(kinds.into_iter().eq(0..=13));
    let sources = |i: usize| -> BTreeSet<_> {
        let (copies, ..) = table(&SEEDS[0].parts[i].payload).unwrap();
        copies.iter().map(|copy| copy[0]).collect()
    };
    // Next to the source and as far away as possible.
    assert!(sources(2).contains(&1) && sources(9).contains(&8));
    for image in SEEDS.iter() {
        assert_eq!(accepted(image, false)?, (true, 0));
    }
    Ok(())
}

/// Whether an archive is valid, and how many of the two edits accept it if not.
fn accepted(image: &Image, protect: bool) -> Result<(bool, usize)> {
    let counts = Counts::default();
    check(image, protect, &counts)?;
    Ok((counts.valid.into_inner() == 1, counts.edited.into_inner()))
}

#[test]
fn headers_of_dense_blocks_agree_with_the_directory() -> Result<()> {
    const PPMD: u8 = 10;
    assert_eq!(SEEDS[2].parts[0].kind(), PPMD);
    for i in [0, 2] {
        let mut image = SEEDS[2].clone();
        image.parts[i].listed.crc ^= 1;
        assert_eq!(accepted(&image, false)?, (false, 0));
    }
    Ok(())
}

/// Limits that the campaigns hardly ever reach with everything else intact.
#[test]
fn small_copies_short_blocks_and_copies_of_copies_are_refused() -> Result<()> {
    let expect = |valid: bool, change: &dyn Fn(&mut Image)| -> Result<()> {
        let mut image = SEEDS[0].clone();
        change(&mut image);
        image.settle();
        assert_eq!(accepted(&image, false)?, (valid, 0));
        Ok(())
    };
    let source = SEEDS[0].parts[1].content();
    for n in [4096, 4095] {
        // A patch with one copy from the start of the source.
        expect(n == 4096, &|image| {
            let content = &source[..image.parts[9].header.raw as usize];
            let mut patch = vec![1, 0, 8];
            patch.extend([0, 0, n].into_iter().flat_map(u32::to_le_bytes));
            patch.push(0);
            patch.extend(&content[n as usize..]);
            image.parts[9] = Part::new(PATCH, patch, content.to_vec());
        })?;
    }
    for missing in [0, 10] {
        // The checksum counts what is missing as zeros.
        expect(missing == 0, &|image| {
            let mut content = image.parts[3].content();
            image.parts[3] = Part::zstd(content.clone());
            content.resize(content.len() + missing, 0);
            image.resize(3, content.len() as u32);
            image.parts[3].header.crc = crc32fast::hash(&content);
        })?;
    }
    for id in [2, 8] {
        // Entry 8 is a copy of entry 2.
        expect(id == 2, &|image| {
            image.items.insert(8, Item::new("again", 2, 65536, 2));
            let (size, data) = encoded(&[Operation::Copy(id, 0, 65536)]);
            image.set_recipe(size, data);
        })?;
    }
    for id in [3, 7] {
        // Entry 7 is a copy of entry 3.
        expect(id == 3, &|image| {
            let size = image.items[id].size as usize;
            image.items.insert(8, Item::new("again", 2, size, id));
        })?;
    }
    Ok(())
}

#[test]
fn a_recipe_has_at_most_a_million_operations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("a.qfold");
    let job = settings(2, false)?;
    let changes = Edits {
        remove: vec![GONE.into()],
        ..Edits::default()
    };
    // The copies make the file larger than its recipe, as it has to be.
    let mut list: Vec<_> = (0..100).map(|_| Operation::Copy(2, 0, 65536)).collect();
    for (more, valid) in [(999_900, true), (1, false)] {
        list.extend((0..more).map(|_| Operation::Literal(vec![b'a'])));
        let mut image = SEEDS[0].clone();
        let (size, data) = encoded(&list);
        image.set_recipe(size, data);
        fs::write(&archive, image.bytes())?;
        assert_eq!(crate::test(&archive, &job).is_ok(), valid);
        let output = dir.path().join(format!("{more}.qfold"));
        assert_eq!(edit(&archive, &output, &changes, &job).is_ok(), valid);
        assert!(!job.unpacked());
    }
    Ok(())
}

/// The known differences between an edit and verification. If an edit is to
/// refuse one of these, change `edited` too.
#[test]
fn edits_accept_some_damage_that_verification_refuses() -> Result<()> {
    let changed = |change: fn(&mut Image)| {
        let mut image = SEEDS[0].clone();
        change(&mut image);
        image
    };
    let unmarked = changed(|image| image.parts[1].tag &= !qf::RETAIN);
    let checksum = changed(|image| image.end.2 ^= 1);
    let size = changed(|image| image.end.1 += 1);
    // The block of the entry that the first edit removes.
    let removed = changed(|image| {
        image.parts[0].header.crc ^= 1;
        image.settle();
    });
    for (image, protect, edits) in [
        (&unmarked, false, 2),
        // Here the new archive keeps the old marks, and its verification fails.
        (&unmarked, true, 0),
        (&checksum, false, 2),
        (&checksum, true, 2),
        (&size, false, 2),
        (&removed, false, 1),
    ] {
        assert_eq!(accepted(image, protect)?, (false, edits));
    }
    Ok(())
}
