//! Edit a v6 archive without unpacking it.
//! Frames whose content stays the same are copied in their compressed form.
//! Only frames that lose bytes, or refer to such a frame, are encoded again.
//! Added files follow in new frames.
use super::*;
use crate::indexed::{Builder, Directory, Frame, Kind, MAX_FRAMES, Record};
use protection::ReadSeek;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::{ops::Range, rc::Rc};

const MIN_COPY: u64 = 16 << 10;
const MIN_TARGET: u64 = 64 << 10;
/// What a stored file that does not match an added one costs at least, so that
/// many of them cannot take long.
const DIFFERENT: u64 = 64 << 10;
/// The writer stays below this in a whole archive, readers in one entry.
const OPERATIONS: usize = 1_000_000;

/// Part of the new payload, in order.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    /// A range of the original payload.
    Old(Range<u64>),
    New(Vec<u8>),
}

#[derive(Default)]
struct Pieces(Vec<Piece>);

impl Pieces {
    fn old(&mut self, range: Range<u64>) {
        if range.is_empty() {
            return;
        }
        if let Some(Piece::Old(last)) = self.0.last_mut()
            && last.end == range.start
        {
            last.end = range.end;
        } else {
            self.0.push(Piece::Old(range));
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        if let Some(Piece::New(last)) = self.0.last_mut() {
            last.extend_from_slice(bytes);
        } else {
            self.0.push(Piece::New(bytes.to_vec()));
        }
    }
}

struct Block {
    start: u64,
    physical: u64,
    frame: Frame,
    kind: u8,
    /// Patches may refer to this frame.
    retain: bool,
    /// One bit per distance, for the frames that a patch refers to.
    sources: u8,
}

impl Block {
    fn end(&self) -> u64 {
        self.start + u64::from(self.frame.raw)
    }
}

/// The frames that a patch refers to, by its bits.
fn sources(i: usize, mask: u8) -> impl Iterator<Item = Option<usize>> {
    (1..=8)
        .filter(move |n| mask & (1 << (n - 1)) != 0)
        .map(move |n| i.checked_sub(n))
}

/// Random access to the original payload.
struct Blocks {
    file: Box<dyn ReadSeek>,
    map: Vec<Block>,
    selection: qf::Selection,
    last: Option<(usize, Rc<Vec<u8>>)>,
}

impl Blocks {
    fn new(mut file: Box<dyn ReadSeek>, frames: Vec<Frame>, job: &Job) -> Result<Self> {
        let (mut start, mut physical) = (0, crate::indexed::V6.len() as u64);
        let mut map = Vec::with_capacity(frames.len());
        for frame in frames {
            job.check()?;
            let (kind, retain, sources) = qf::describe(&mut file, physical, &frame)?;
            map.push(Block {
                start,
                physical,
                frame,
                kind,
                retain,
                sources,
            });
            start += u64::from(frame.raw);
            physical += 13 + u64::from(frame.packed);
        }
        Ok(Self {
            file,
            map,
            selection: qf::Selection::default(),
            last: None,
        })
    }

    fn at(&self, pos: u64) -> usize {
        self.map.partition_point(|b| b.end() <= pos)
    }

    /// The checked content of one frame.
    fn content(&mut self, i: usize) -> io::Result<Rc<Vec<u8>>> {
        self.decode(i, || Ok(()))
    }

    /// Run the check before each frame that this needs.
    fn decode(&mut self, i: usize, check: impl Fn() -> io::Result<()>) -> io::Result<Rc<Vec<u8>>> {
        if let Some((n, bytes)) = &self.last
            && *n == i
        {
            return Ok(bytes.clone());
        }
        let map = &self.map;
        let bytes = self.selection.read(&mut self.file, i, |i| {
            check()?;
            let b = map.get(i).ok_or(io::ErrorKind::InvalidData)?;
            Ok((b.physical, b.frame))
        })?;
        self.last = Some((i, bytes.clone()));
        Ok(bytes)
    }

    /// The size of all frames that must be decoded to read one, or nothing if
    /// that is above the limit.
    fn cost(&self, i: usize, limit: u64) -> Option<u64> {
        // Tiny frames take time too.
        const LEAST: u64 = 4 << 10;
        if self.last.as_ref().is_some_and(|(n, _)| *n == i) {
            return Some(0);
        }
        let mut cost = 0;
        let mut pending = BTreeSet::from([i]);
        while let Some(i) = pending.pop_last() {
            if self.selection.holds(i) {
                continue;
            }
            let block = self.map.get(i)?;
            cost += u64::from(block.frame.raw).max(LEAST);
            if cost > limit {
                return None;
            }
            pending.extend(sources(i, block.sources).flatten());
        }
        Some(cost)
    }

    /// The checked content of one frame, or nothing if decoding it and the
    /// frames that it refers to takes more than the budget.
    fn content_within(
        &mut self,
        i: usize,
        budget: &mut u64,
        job: &Job,
    ) -> io::Result<Option<Rc<Vec<u8>>>> {
        let Some(cost) = self.cost(i, *budget) else {
            *budget = budget.saturating_sub(DIFFERENT);
            return Ok(None);
        };
        *budget -= cost;
        self.decode(i, || job.check()).map(Some)
    }

    /// The first bytes of a file.
    fn start(
        &mut self,
        file: &Stored,
        limit: u64,
        budget: &mut u64,
        job: &Job,
    ) -> Result<Option<Vec<u8>>> {
        let limit = file.size.min(limit) as usize;
        let mut bytes = Vec::with_capacity(limit);
        for (_, part) in &file.parts {
            let mut pos = part.start;
            while pos < part.end && bytes.len() < limit {
                let i = self.at(pos);
                let block = self.map.get(i).context("Missing QFold frame")?;
                let (start, end) = (block.start, block.end().min(part.end));
                let Some(content) = self.content_within(i, budget, job)? else {
                    return Ok(None);
                };
                let content = &content[(pos - start) as usize..(end - start) as usize];
                bytes.extend_from_slice(&content[..content.len().min(limit - bytes.len())]);
                pos = end;
            }
        }
        Ok(Some(bytes))
    }

    /// Whether every byte of a file equals a source of the same size. The first
    /// bytes are decoded already. Without enough budget to find out, the answer
    /// is no.
    fn equals(
        &mut self,
        file: &Stored,
        first: &[u8],
        source: &Path,
        budget: &mut u64,
        compared: &mut u64,
        job: &Job,
    ) -> Result<bool> {
        let mut input = open_source(source)?;
        let mut bytes = Vec::new();
        let mut done = first.len() as u64;
        Read::by_ref(&mut input)
            .take(done)
            .read_to_end(&mut bytes)?;
        if bytes != first {
            *budget = budget.saturating_sub(DIFFERENT + done);
            return Ok(false);
        }
        let mut parts: Vec<_> = file
            .parts
            .iter()
            .map(|(at, part)| {
                let skip = done.saturating_sub(*at);
                (at + skip, part.start + skip..part.end)
            })
            .collect();
        // In the order of the payload, a frame is seldom decoded twice.
        parts.sort_by_key(|(_, part)| part.start);
        for (at, part) in parts {
            input.seek(SeekFrom::Start(at))?;
            let mut pos = part.start;
            while pos < part.end {
                job.check()?;
                let i = self.at(pos);
                let block = self.map.get(i).context("Missing QFold frame")?;
                let (start, frame) = (block.start, block.frame);
                let n = block.end().min(part.end) - pos;
                bytes.clear();
                Read::by_ref(&mut input).take(n).read_to_end(&mut bytes)?;
                // The checksum of a whole frame rules out most other files
                // without decoding it.
                let mut equal = bytes.len() as u64 == n
                    && (n != u64::from(frame.raw) || crc32fast::hash(&bytes) == frame.crc);
                if equal {
                    let Some(content) = self.content_within(i, budget, job)? else {
                        return Ok(false);
                    };
                    let at = (pos - start) as usize;
                    equal = content[at..at + bytes.len()] == bytes[..];
                }
                done += n;
                if !equal {
                    *budget = budget.saturating_sub(DIFFERENT + done);
                    return Ok(false);
                }
                pos += n;
                // Another source can be compared with the same file.
                if done > *compared {
                    job.done.fetch_add(done - *compared, Relaxed);
                    *compared = done;
                }
            }
        }
        Ok(true)
    }

    /// Free the decoded frames.
    fn release(&mut self) {
        self.last = None;
        self.selection = qf::Selection::default();
    }

    fn payload(&mut self, i: usize) -> io::Result<Vec<u8>> {
        let block = &self.map[i];
        let mut bytes = vec![0; block.frame.packed as usize];
        self.file.seek(SeekFrom::Start(block.physical + 13))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn read<const N: usize>(&mut self, pos: u64) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        let mut done = 0;
        while done < N {
            let at = pos + done as u64;
            let i = self.at(at);
            let start = self.map.get(i).ok_or(io::ErrorKind::UnexpectedEof)?.start;
            let content = self.content(i)?;
            let part = &content[(at - start) as usize..];
            let n = part.len().min(N - done);
            bytes[done..done + n].copy_from_slice(&part[..n]);
            done += n;
        }
        Ok(bytes)
    }
}

enum Operation {
    Literal(Range<u64>),
    /// Where the operation is stored, its source entry, offset and length.
    Copy(Range<u64>, usize, u64, u64),
}

fn operations(
    blocks: &mut Blocks,
    records: &[Record],
    at: usize,
    length: u64,
    job: &Job,
) -> Result<Vec<Operation>> {
    let record = &records[at];
    let end = record.offset + length;
    let size = record.entry.size;
    ensure!(
        u64::from_le_bytes(blocks.read(record.offset)?) == size,
        "Invalid QFold recipe length"
    );
    let mut pos = record.offset + 8;
    let mut done = 0;
    let mut list = Vec::new();
    while done < size {
        job.check()?;
        ensure!(
            pos + 5 <= end && list.len() < OPERATIONS,
            "Invalid QFold recipe payload"
        );
        let [tag, length @ ..] = blocks.read::<5>(pos)?;
        let n = u64::from(u32::from_le_bytes(length));
        ensure!(n > 0 && n <= size - done, "Invalid QFold operation length");
        let next = match tag {
            0 => {
                list.push(Operation::Literal(pos + 5..pos + 5 + n));
                pos + 5 + n
            }
            1 => {
                ensure!(pos + 21 <= end, "Invalid QFold recipe payload");
                let id = u64::from_le_bytes(blocks.read(pos + 5)?);
                let offset = u64::from_le_bytes(blocks.read(pos + 13)?);
                let source = usize::try_from(id)
                    .ok()
                    .and_then(|i| records[..at].get(i))
                    .filter(|r| matches!(r.kind, Kind::File) && r.entry.size >= MIN_TARGET)
                    .context("Invalid QFold copy target")?;
                ensure!(
                    n >= MIN_COPY
                        && offset
                            .checked_add(n)
                            .is_some_and(|end| end <= source.entry.size),
                    "Invalid QFold copy range"
                );
                list.push(Operation::Copy(pos..pos + 21, id as usize, offset, n));
                pos + 21
            }
            _ => anyhow::bail!("Unknown QFold recipe operation"),
        };
        ensure!(next <= end, "Invalid QFold recipe payload");
        pos = next;
        done += n;
    }
    ensure!(pos == end, "Invalid QFold recipe payload");
    Ok(list)
}

/// Where the content of a recipe is: the offset in the file, and the range of
/// the original payload.
fn parts(list: &[Operation], records: &[Record]) -> Vec<(u64, Range<u64>)> {
    let mut at = 0;
    list.iter()
        .map(|operation| {
            let part = match operation {
                Operation::Literal(range) => range.clone(),
                Operation::Copy(_, id, offset, n) => {
                    let start = records[*id].offset + offset;
                    start..start + n
                }
            };
            let start = at;
            at += part.end - part.start;
            (start, part)
        })
        .collect()
}

/// A recipe with the same operations.
fn repeat(list: &[Operation]) -> sections::Recipe {
    let mut recipe = sections::Recipe::new();
    for operation in list {
        match operation {
            Operation::Literal(range) => recipe.literal((range.end - range.start) as u32),
            Operation::Copy(_, id, offset, n) => recipe.copy(*id, *offset, *n as u32),
        }
    }
    recipe
}

/// Sections of a removed file that another file now holds: the length, the
/// new entry and the offset in it, by offset in the removed file.
type Moved = HashMap<usize, BTreeMap<u64, (u64, usize, u64)>>;

/// Write a recipe that no longer refers to removed files. If nothing is left
/// to refer to, the entry becomes an ordinary file. Also return a recipe for
/// another file with the same content.
fn recipe(
    list: &[Operation],
    records: &[Record],
    index: usize,
    places: &[Option<usize>],
    moved: &mut Moved,
    pieces: &mut Pieces,
    job: &Job,
) -> Result<(Kind, sections::Recipe)> {
    enum Step {
        Keep(Range<u64>),
        Copy(usize, u64, u64),
        Literal(Range<u64>),
    }
    let size = records[index].entry.size;
    let place = places[index].context("Missing QFold entry")?;
    let mut steps = Vec::new();
    let mut copies = false;
    let mut again = sections::Recipe::new();
    'list: for operation in list {
        match operation {
            Operation::Literal(range) => {
                again.literal((range.end - range.start) as u32);
                steps.push(Step::Keep(range.start - 5..range.end));
            }
            Operation::Copy(stored, id, offset, n) => {
                if let Some(new) = places[*id] {
                    copies = true;
                    again.copy(new, *offset, *n as u32);
                    steps.push(if new == *id {
                        Step::Keep(stored.clone())
                    } else {
                        Step::Copy(new, *offset, *n)
                    });
                    continue;
                }
                let base = records[*id].offset;
                let (mut pos, end) = (*offset, offset + n);
                while pos < end {
                    job.check()?;
                    // Every copy can end up as many steps. With too many, the
                    // entry becomes an ordinary file below.
                    if steps.len() > OPERATIONS {
                        break 'list;
                    }
                    let sections = moved.get(id);
                    let held = sections.and_then(|m| {
                        let (start, &(len, entry, at)) = m.range(..=pos).next_back()?;
                        let n = (start + len).checked_sub(pos)?.min(end - pos);
                        (n >= MIN_COPY).then_some((entry, at + pos - start, n))
                    });
                    if let Some((entry, at, n)) = held {
                        copies = true;
                        again.copy(entry, at, n as u32);
                        steps.push(Step::Copy(entry, at, n));
                        pos += n;
                        continue;
                    }
                    let next = sections
                        .and_then(|m| m.range(pos + 1..end).next())
                        .map_or(end, |(start, _)| *start);
                    again.literal((next - pos) as u32);
                    steps.push(Step::Literal(base + pos..base + next));
                    pos = next;
                }
            }
        }
    }
    let length = 8 + steps
        .iter()
        .map(|step| match step {
            Step::Keep(range) => range.end - range.start,
            Step::Copy(..) => 21,
            Step::Literal(range) => 5 + range.end - range.start,
        })
        .sum::<u64>();
    if copies && length < size && steps.len() <= OPERATIONS {
        pieces.add(&size.to_le_bytes());
        for step in steps {
            match step {
                Step::Keep(range) => pieces.old(range),
                Step::Copy(entry, offset, n) => {
                    pieces.add(&[1]);
                    pieces.add(&(n as u32).to_le_bytes());
                    pieces.add(&(entry as u64).to_le_bytes());
                    pieces.add(&offset.to_le_bytes());
                }
                Step::Literal(range) => {
                    pieces.add(&[0]);
                    pieces.add(&((range.end - range.start) as u32).to_le_bytes());
                    pieces.old(range);
                }
            }
        }
        return Ok((Kind::Recipe(length), again));
    }
    let mut at = 0;
    for operation in list {
        let n = match operation {
            Operation::Literal(range) => {
                pieces.old(range.clone());
                range.end - range.start
            }
            Operation::Copy(_, id, offset, n) => {
                let base = records[*id].offset + offset;
                pieces.old(base..base + n);
                if places[*id].is_none() {
                    let sections = moved.entry(*id).or_default();
                    sections.entry(*offset).or_insert((*n, place, at));
                }
                *n
            }
        };
        at += n;
    }
    Ok((Kind::File, again))
}

/// A file of the original archive that stays in the new one.
struct Stored {
    size: u64,
    /// Its sections in order: the offset in the file, and where the bytes are
    /// in the original payload.
    parts: Vec<(u64, Range<u64>)>,
    /// Its entry number in the new archive.
    place: usize,
    /// How to store the same content again if the entry is not an ordinary
    /// file. A copy can refer only to those.
    recipe: Option<sections::Recipe>,
}

/// The most bytes to decode when looking for added files in the archive.
fn search_budget(added: u64) -> u64 {
    added.saturating_mul(2).max(64 << 20)
}

/// Find the added files that equal a file which stays in the archive. Return
/// its position in the list of stored files by position in the list of added
/// files. The archive holds no checksums of files, so this decodes and
/// compares them. A stored file that takes more than what is left of the
/// budget is passed over, which only costs space.
fn known(
    blocks: &mut Blocks,
    stored: &[Stored],
    added: &[Source],
    mut budget: u64,
    job: &Job,
) -> Result<HashMap<usize, usize>> {
    let sizes: HashSet<_> = stored.iter().map(|file| file.size).collect();
    let candidates: Vec<_> = (0..added.len())
        .filter(|&i| !added[i].entry.dir && sizes.contains(&added[i].entry.size))
        .collect();
    let mut known = HashMap::new();
    if candidates.is_empty() {
        return Ok(known);
    }
    job.phase("Comparing files", candidates.len());
    job.done.store(0, Relaxed);
    job.total
        .store(stored.iter().map(|file| file.size).sum(), Relaxed);
    let mut waiting = HashMap::<_, Vec<usize>>::new();
    for i in candidates {
        job.check()?;
        let source = &added[i];
        let mut start = Vec::new();
        open_source(&source.path)?
            .take(v5::INLINE)
            .read_to_end(&mut start)?;
        let key = (source.entry.size, crc32fast::hash(&start));
        waiting.entry(key).or_default().push(i);
    }
    // In the order of the payload, neighbors share a decoded frame.
    for (n, file) in stored.iter().enumerate() {
        if waiting.is_empty() || budget == 0 {
            break;
        }
        job.check()?;
        let mut compared = 0;
        if let Some(start) = blocks.start(file, v5::INLINE, &mut budget, job)? {
            let key = (file.size, crc32fast::hash(&start));
            let mut different = Vec::new();
            for i in waiting.remove(&key).unwrap_or_default() {
                let path = &added[i].path;
                if blocks.equals(file, &start, path, &mut budget, &mut compared, job)? {
                    known.insert(i, n);
                } else {
                    different.push(i);
                }
            }
            if !different.is_empty() {
                waiting.insert(key, different);
            }
        }
        job.done.fetch_add(file.size - compared, Relaxed);
    }
    Ok(known)
}

/// Compare files of an archive with files on disk, byte by byte. Return the
/// entry numbers of those that differ.
pub(super) fn different(
    file: Box<dyn ReadSeek>,
    records: &[Record],
    frames: Vec<Frame>,
    mut files: Vec<(usize, &Path)>,
    job: &Job,
) -> Result<HashSet<usize>> {
    let mut blocks = Blocks::new(file, frames, job)?;
    job.phase("Comparing files", files.len());
    job.done.store(0, Relaxed);
    let sizes = files.iter().map(|&(i, _)| records[i].entry.size);
    job.total.store(sizes.sum(), Relaxed);
    let content = |i: usize| match records[i].kind {
        Kind::Copy(source) => &records[source],
        _ => &records[i],
    };
    // In the order of the payload, neighbors share a decoded frame.
    files.sort_by_key(|&(i, _)| content(i).offset);
    let mut different = HashSet::new();
    for (n, (i, path)) in files.into_iter().enumerate() {
        let Record { entry, offset, .. } = content(i);
        job.file_item(n, &records[i].entry.name, entry.size);
        let parts = match records[i].kind {
            Kind::Recipe(length) => {
                parts(&operations(&mut blocks, records, i, length, job)?, records)
            }
            _ => vec![(0, *offset..offset + entry.size)],
        };
        let stored = Stored {
            size: entry.size,
            parts,
            place: i,
            recipe: None,
        };
        let (mut budget, mut compared) = (u64::MAX, 0);
        let equal = blocks
            .equals(&stored, &[], path, &mut budget, &mut compared, job)
            .with_context(|| format!("Reading {}", path.display()))?;
        if !equal {
            different.insert(i);
        }
        job.done.fetch_add(entry.size - compared, Relaxed);
    }
    Ok(different)
}

/// The most frames that the new archive can have.
fn most_frames(steps: &[Step], added: &[Source]) -> u64 {
    const LARGE: u64 = qf::LARGE as u64;
    let old: u64 = steps
        .iter()
        .map(|step| match step {
            Step::Carry(_) => 1,
            // These can fill a frame, end one and leave a rest.
            Step::Encode(_) => 3,
            Step::New(bytes) => 3 + bytes.len() as u64 / LARGE,
        })
        .sum();
    let total: u64 = added.iter().map(|s| s.entry.size).sum();
    // Small can end two frames before a longer file and two after it.
    let long = added.iter().filter(|s| s.entry.size >= v5::INLINE).count();
    old + total / LARGE + 4 * long as u64 + 3
}

pub(super) struct Plan {
    records: Vec<(Entry, i64, Kind)>,
    steps: Vec<Step>,
    blocks: Blocks,
    /// Files with the size of an added one.
    stored: Vec<Stored>,
    /// Keep the dense models of a Small archive in the new frames.
    pub preset: Preset,
}

/// Plan the edit, or return nothing if it needs a full rebuild.
pub(super) fn plan(
    archive: &Path,
    changes: &Edits,
    added: &[Source],
    job: &Job,
) -> Result<Option<(Plan, Index)>> {
    if changes.recompress {
        return Ok(None);
    }
    let file = BufReader::with_capacity(8 << 10, File::open(archive)?);
    let mut file = protection::reader(file, job)?;
    let mut signature = [0; 8];
    if file.read_exact(&mut signature).is_err() || &signature != crate::indexed::V6 {
        return Ok(None);
    }
    let dir = Directory::load(&mut file, job)?;
    let actions = edit::actions(changes)?;
    let mut missing = edit::names(&actions);
    let folders = edit::folders(changes);
    let names: Vec<_> = dir
        .records
        .iter()
        .map(|r| {
            edit::relocate(&r.entry.name, &actions, &mut missing)
                .filter(|name| !r.entry.dir || !folders.contains(name.as_str()))
        })
        .collect();
    edit::all_found(&missing)?;
    let old = &dir.records;
    // The first remaining copy of a removed file takes over its content and
    // its place, so the bytes stay where they are.
    let mut heirs = HashMap::new();
    for (i, r) in old.iter().enumerate() {
        if let Kind::Copy(source) = r.kind
            && names[i].is_some()
            && names[source].is_none()
        {
            heirs.entry(source).or_insert(i);
        }
    }
    let mut blocks = Blocks::new(file, dir.frames, job)?;
    let mut places: Vec<Option<usize>> = vec![None; old.len()];
    let mut records = Vec::with_capacity(old.len());
    let mut pieces = Pieces::default();
    let mut moved = Moved::new();
    let mut index = Index::default();
    let sizes: HashSet<_> = added.iter().map(|s| s.entry.size).collect();
    let mut stored = Vec::new();
    let mut total = 0;
    for (i, r) in old.iter().enumerate() {
        job.check()?;
        let owner = if names[i].is_some() {
            i
        } else if let Some(&heir) = heirs.get(&i) {
            heir
        } else {
            continue;
        };
        if places[i].is_some() {
            // This copy already took the place of its source.
            continue;
        }
        let place = records.len();
        places[i] = Some(place);
        places[owner] = Some(place);
        let kind = match r.kind {
            Kind::Directory => Kind::Directory,
            Kind::File => {
                let part = r.offset..r.offset + r.entry.size;
                pieces.old(part.clone());
                if !part.is_empty() && sizes.contains(&r.entry.size) {
                    stored.push(Stored {
                        size: r.entry.size,
                        parts: vec![(0, part)],
                        place,
                        recipe: None,
                    });
                }
                Kind::File
            }
            Kind::Copy(source) => Kind::Copy(places[source].context("Missing QFold source")?),
            Kind::Recipe(n) => {
                let list = operations(&mut blocks, old, i, n, job)?;
                total += list.len();
                if total > OPERATIONS {
                    return Ok(None);
                }
                let same = list.iter().all(
                    |op| !matches!(op, Operation::Copy(_, id, ..) if places[*id] != Some(*id)),
                );
                let size = r.entry.size;
                let (kind, again) = if same {
                    pieces.old(r.offset..r.offset + n);
                    (r.kind, repeat(&list))
                } else {
                    recipe(&list, old, i, &places, &mut moved, &mut pieces, job)?
                };
                if sizes.contains(&size) {
                    stored.push(Stored {
                        size,
                        parts: parts(&list, old),
                        place,
                        recipe: matches!(kind, Kind::Recipe(_)).then_some(again),
                    });
                }
                kind
            }
        };
        let entry = Entry {
            name: names[owner].clone().context("Missing QFold name")?,
            ..old[owner].entry.clone()
        };
        index.register(&entry, job)?;
        records.push((entry, old[owner].mtime, kind));
    }
    for source in added {
        index.register(&source.entry, job)?;
    }
    let entries = records.iter().map(|(entry, ..)| entry);
    edit::check_tree(entries.chain(added.iter().map(|s| &s.entry)), &index)?;
    let steps = steps(pieces.0, &blocks);
    if most_frames(&steps, added) > MAX_FRAMES as u64 {
        return Ok(None);
    }
    let preset = if blocks.map.iter().any(|b| qf::is_dense(b.kind)) {
        Preset::Small
    } else {
        job.options.preset
    };
    Ok(Some((
        Plan {
            records,
            steps,
            blocks,
            stored,
            preset,
        },
        index,
    )))
}

#[derive(Debug, PartialEq)]
enum Step {
    /// Copy a whole frame.
    Carry(usize),
    /// Encode part of a frame again.
    Encode(Range<u64>),
    New(Vec<u8>),
}

fn steps(pieces: Vec<Piece>, blocks: &Blocks) -> Vec<Step> {
    let mut steps = Vec::new();
    for piece in pieces {
        match piece {
            Piece::New(bytes) => steps.push(Step::New(bytes)),
            Piece::Old(range) => {
                let mut pos = range.start;
                while pos < range.end {
                    let i = blocks.at(pos);
                    let block = &blocks.map[i];
                    let end = block.end().min(range.end);
                    steps.push(if pos == block.start && end == block.end() {
                        Step::Carry(i)
                    } else {
                        Step::Encode(pos..end)
                    });
                    pos = end;
                }
            }
        }
    }
    steps
}

/// The limits of the job apply to the preset that the new frames get.
fn workers(preset: Preset, wide: bool, total: u64, job: &Job) -> usize {
    let options = Options {
        preset,
        ..job.options
    };
    v5::workers(options, true, wide, total)
}

impl Plan {
    pub(super) fn write(
        self,
        out: &mut dyn Write,
        added: &[Source],
        job: &Job,
    ) -> Result<Vec<(u64, u8)>> {
        let Self {
            records,
            steps,
            mut blocks,
            stored,
            preset,
        } = self;
        let mut options = job.options;
        options.preset = preset;
        let new = added.iter().map(|s| s.entry.size).sum::<u64>();
        let equal = known(&mut blocks, &stored, added, search_budget(new), job)?;
        blocks.release();
        let mut known = sections::Plan::default();
        for (&i, &n) in &equal {
            if let Some(recipe) = &stored[n].recipe {
                known.1.insert(i, recipe.clone());
            } else {
                known.0.insert(i, stored[n].place);
            }
        }
        drop(stored);
        let skip = equal.into_keys().collect();
        let plan = sections::indexed_plan(added, &skip, options, job, true, None)?;
        let files = v5::Files::new(added, records.len(), known, plan);
        let layout = v5::Layout::new(added, new, preset, true, job)?;
        let count = blocks.map.len();
        let mut kept = vec![false; count];
        for step in &steps {
            if let Step::Carry(i) = step {
                kept[*i] = true;
            }
        }
        // A patch that is encoded again can still use its remaining sources.
        let mut wanted = vec![false; count];
        for step in &steps {
            let (i, again) = match step {
                Step::Carry(i) => (*i, false),
                Step::Encode(range) => (blocks.at(range.start), true),
                Step::New(_) => continue,
            };
            let mask = blocks.map[i].sources;
            if again || sources(i, mask).any(|s| s.is_none_or(|s| !kept[s])) {
                for source in sources(i, mask).flatten() {
                    wanted[source] = true;
                }
            }
        }
        let size = |step: &Step| match step {
            Step::Carry(i) => u64::from(blocks.map[*i].frame.raw),
            Step::Encode(range) => range.end - range.start,
            Step::New(bytes) => bytes.len() as u64,
        };
        let total = steps.iter().map(size).sum::<u64>() + new;
        let level = Qf.compression_level(preset).unwrap() as i32;
        let threads = workers(preset, layout.wide, total, job);
        job.phase("Copying compressed data", records.len());
        job.done.store(0, Relaxed);
        job.total.store(total, Relaxed);
        let mut dir = Builder::new(records.len() + added.len())?;
        for (entry, mtime, kind) in &records {
            dir.push(entry, *mtime, *kind)?;
        }
        let mut tags = Vec::new();
        let track = (!job.has_password()).then_some(&mut tags);
        let frames = qf::encode_tracked(out, level, threads, total, 6, track, |stream| {
            stream.accept_frames();
            // Where each original frame is in the new archive.
            let mut positions = vec![None; count];
            for step in steps {
                job.check()?;
                match step {
                    Step::New(bytes) => stream.write_all(&bytes)?,
                    Step::Encode(range) => {
                        let i = blocks.at(range.start);
                        let start = blocks.map[i].start;
                        let content = blocks.content(i)?;
                        stream.write_all(
                            &content[(range.start - start) as usize..(range.end - start) as usize],
                        )?;
                        // Keep the cuts between frames that stay mostly
                        // whole, and join what is left of the others.
                        let block = &blocks.map[i];
                        if range.end == block.end()
                            && stream.filled() >= block.frame.raw as usize / 2
                        {
                            stream.submit()?;
                        }
                        job.done.fetch_add(range.end - range.start, Relaxed);
                    }
                    Step::Carry(i) => {
                        stream.submit()?;
                        let position = stream.position();
                        let block = &blocks.map[i];
                        let (kind, retain, frame) = (block.kind, block.retain, block.frame);
                        let distances = distances(block.sources, i, position, &positions);
                        if let Some(distances) = distances {
                            let content = if wanted[i] {
                                Some(blocks.content(i)?)
                            } else {
                                None
                            };
                            let mut payload = blocks.payload(i)?;
                            if moves(&distances) {
                                qf::redirect(&mut payload, &distances)?;
                            }
                            let content = content.map(|c| c.as_slice().to_vec());
                            stream.carry(kind, payload, &frame, retain, content)?;
                        } else {
                            // The same content keeps its frame, which
                            // later patches can refer to.
                            stream.renew(&blocks.content(i)?, retain)?;
                        }
                        positions[i] = Some(position);
                        job.done.fetch_add(u64::from(frame.raw), Relaxed);
                    }
                }
            }
            if added.is_empty() {
                return Ok(());
            }
            stream.submit()?;
            blocks.release();
            job.phase("Archiving", added.len());
            v5::append(stream, &files, layout, threads, &mut dir, job)
        })?;
        job.check()?;
        job.phase("Writing QFold index", records.len() + added.len());
        dir.finish(out, &frames)?;
        Ok(v5::retained(tags, &frames))
    }
}

/// How far back the sources of a patch are if it goes to the given position.
/// Nothing if one of them has changed, is gone or is out of reach.
fn distances(
    sources: u8,
    i: usize,
    position: usize,
    positions: &[Option<usize>],
) -> Option<[u8; 8]> {
    let mut distances = [0; 8];
    for (n, distance) in distances.iter_mut().enumerate() {
        if sources & (1 << n) != 0 {
            let source = positions[i.checked_sub(n + 1)?]?;
            let back = position.checked_sub(source)?;
            *distance = (1..=8).contains(&back).then_some(back as u8)?;
        }
    }
    Some(distances)
}

fn moves(distances: &[u8; 8]) -> bool {
    (1..)
        .zip(distances)
        .any(|(before, &now)| now != 0 && now != before)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod added;
    mod protected;
    mod update;

    type Tree = BTreeMap<String, (Option<Vec<u8>>, i64)>;

    fn noise(mut x: u64, n: usize) -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            })
            .collect()
    }

    fn tree(root: &Path) -> Result<Tree> {
        let mut found = Tree::new();
        let mut folders = vec![root.to_owned()];
        while let Some(folder) = folders.pop() {
            for item in fs::read_dir(folder)? {
                let path = item?.path();
                let meta = path.metadata()?;
                let name = path
                    .strip_prefix(root)?
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                let time = filetime::FileTime::from_system_time(meta.modified()?).unix_seconds();
                let bytes = if meta.is_dir() {
                    folders.push(path);
                    None
                } else {
                    Some(fs::read(path)?)
                };
                found.insert(name, (bytes, time));
            }
        }
        Ok(found)
    }

    fn write(root: &Path, files: &[(&str, Vec<u8>)]) -> Result<()> {
        for (i, (name, bytes)) in files.iter().enumerate() {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(&path, bytes)?;
            let time =
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000 + i as u64);
            File::options().write(true).open(path)?.set_modified(time)?;
        }
        Ok(())
    }

    fn blocks(archive: &Path, job: &Job) -> Result<(Vec<Record>, Blocks)> {
        let mut file = protection::reader(BufReader::new(File::open(archive)?), job)?;
        let dir = Directory::load(&mut file, job)?;
        Ok((dir.records, Blocks::new(file, dir.frames, job)?))
    }

    fn planned(archive: &Path, changes: &Edits, job: &Job) -> Result<Option<(Plan, Index)>> {
        let added = if changes.add.is_empty() {
            Vec::new()
        } else {
            collect(&changes.add, None, job)?.0
        };
        plan(archive, changes, &added, job)
    }

    fn removed(name: &str, names: &[&str]) -> bool {
        names
            .iter()
            .any(|n| name == *n || name.starts_with(&format!("{n}/")))
    }

    /// Edit without a rebuild, restore, compare every entry and look for
    /// anything of the removed files in the new archive.
    fn check(archive: &Path, before: &Tree, names: &[&str], job: &Job) -> Result<Blocks> {
        let work = tempfile::tempdir()?;
        let changes = Edits {
            remove: names.iter().map(|n| n.to_string()).collect(),
            ..Edits::default()
        };
        assert!(planned(archive, &changes, job)?.is_some());
        let output = work.path().join("edited.qfold");
        let summary = edit(archive, &output, &changes, job)?;
        let restored = work.path().join("restored");
        assert_eq!(crate::extract(&output, &restored, job)?, summary);
        let mut expected = before.clone();
        expected.retain(|name, _| !removed(name, names));
        assert!(tree(&restored)? == expected, "{names:?}");

        let (_, mut data) = blocks(&output, job)?;
        let mut payload = Vec::new();
        for i in 0..data.map.len() {
            payload.extend_from_slice(&data.content(i)?);
        }
        let holds = |bytes: &[u8], part: &[u8]| memchr::memmem::find(bytes, part).is_some();
        for (name, (bytes, _)) in before {
            let Some(bytes) = bytes.as_ref().filter(|_| removed(name, names)) else {
                continue;
            };
            for part in bytes
                .as_chunks::<64>()
                .0
                .iter()
                .step_by(bytes.len() / 640 + 1)
            {
                let shared = expected
                    .values()
                    .any(|(b, _)| b.as_ref().is_some_and(|b| holds(b, part)));
                assert!(shared || !holds(&payload, part), "{name} is still there");
            }
        }
        Ok(data)
    }

    fn versions() -> Vec<(&'static str, Vec<u8>)> {
        let base = noise(1, 1_500_000);
        let insert = |at: usize, seed, n| [&base[..at], &noise(seed, n), &base[at..]].concat();
        let text = |name: &str, n: usize| {
            (0..n)
                .flat_map(|i| format!("{name} line {i} holds {}\n", i * i % 977).into_bytes())
                .collect::<Vec<_>>()
        };
        vec![
            ("data/a/base.bin", base.clone()),
            ("data/a/first.txt", text("first", 900)),
            ("data/b/copy.bin", base.clone()),
            ("data/b/second.bin", insert(700_000, 2, 70_000)),
            ("data/b/twin.txt", text("first", 900)),
            ("data/c/again.bin", base.clone()),
            ("data/c/empty", Vec::new()),
            ("data/c/long.txt", text("long", 30_000)),
            ("data/c/third.bin", insert(300_000, 3, 80_000)),
            ("data/d/fourth.bin", insert(1_100_000, 4, 90_000)),
            ("data/d/last.txt", text("last", 700)),
        ]
    }

    #[test]
    fn removing_any_entry_keeps_every_other_byte() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write(&source, &versions())?;
        let before = tree(&source)?;
        for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
            let mut job = Job::default();
            job.options.preset = preset;
            job.options.thorough = true;
            let archive = dir.path().join(format!("{preset:?}.qfold"));
            create(&archive, &[source.join("data")], &job)?;
            let (records, _) = blocks(&archive, &job)?;
            let count = |f: fn(&Kind) -> bool| records.iter().filter(|r| f(&r.kind)).count();
            assert_eq!(count(|k| matches!(k, Kind::Copy(_))), 3);
            assert_eq!(count(|k| matches!(k, Kind::Recipe(_))), 3);
            for name in before.keys().filter(|name| *name != "data") {
                check(&archive, &before, &[name], &job)?;
            }
            for names in [
                &["data/a", "data/b/copy.bin", "data/c/again.bin"][..],
                &["data/a/base.bin", "data/b", "data/c/again.bin"],
                &["data/a", "data/b", "data/c"],
                &["data/b/second.bin", "data/c/third.bin", "data/d"],
            ] {
                check(&archive, &before, names, &job)?;
            }
        }
        Ok(())
    }

    #[test]
    fn files_that_shared_a_removed_file_share_the_first_of_them() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write(&source, &versions())?;
        let archive = dir.path().join("original.qfold");
        let mut job = Job::default();
        job.options.thorough = true;
        create(&archive, &[source.join("data")], &job)?;
        let changes = Edits {
            remove: ["data/a", "data/b/copy.bin", "data/c/again.bin"]
                .map(String::from)
                .to_vec(),
            ..Edits::default()
        };
        let (plan, _) = planned(&archive, &changes, &job)?.unwrap();
        let kinds: Vec<_> = plan
            .records
            .iter()
            .filter(|(entry, ..)| entry.name.ends_with(".bin"))
            .map(|(entry, _, kind)| match kind {
                Kind::Recipe(n) => (entry.name.as_str(), *n < entry.size / 2),
                Kind::File => (entry.name.as_str(), false),
                _ => panic!("{}", entry.name),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                ("data/b/second.bin", false),
                ("data/c/third.bin", true),
                ("data/d/fourth.bin", true)
            ]
        );
        Ok(())
    }

    #[test]
    fn renames_keep_content_and_times_without_a_rebuild() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write(&source, &versions())?;
        let archive = dir.path().join("original.qfold");
        let job = Job::default();
        create(&archive, &[source.join("data")], &job)?;
        let changes = Edits {
            remove: vec!["data/a/base.bin".into()],
            rename: [
                ("data/b", "data/moved"),
                ("data/c/again.bin", "data/top.bin"),
            ]
            .map(|(from, to)| (from.into(), to.into()))
            .to_vec(),
            ..Edits::default()
        };
        assert!(planned(&archive, &changes, &job)?.is_some());
        let output = dir.path().join("edited.qfold");
        let restored = dir.path().join("restored");
        let summary = edit(&archive, &output, &changes, &job)?;
        assert_eq!(crate::extract(&output, &restored, &job)?, summary);
        let expected: Tree = tree(&source)?
            .into_iter()
            .filter(|(name, _)| name != "data/a/base.bin")
            .map(|(name, entry)| match name.strip_prefix("data/b") {
                Some(rest) => (format!("data/moved{rest}"), entry),
                None if name == "data/c/again.bin" => ("data/top.bin".into(), entry),
                None => (name, entry),
            })
            .collect();
        assert!(tree(&restored)? == expected);
        let taken = Edits {
            rename: vec![("data/a/first.txt".into(), "data/d/last.txt".into())],
            ..Edits::default()
        };
        assert!(planned(&archive, &taken, &job).is_err());
        Ok(())
    }

    #[test]
    fn patches_follow_their_sources_or_are_encoded_again() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        // Repeats too short for the section planner end up in patches.
        let first = noise(5, 1500 << 10);
        let mix = |seed| {
            let mut bytes = noise(seed, first.len());
            for (to, from) in bytes.chunks_mut(24 << 10).zip(first.chunks(24 << 10)) {
                let n = to.len().min(12 << 10);
                to[..n].copy_from_slice(&from[..n]);
            }
            bytes
        };
        let files = [
            ("data/1.bin", first.clone()),
            ("data/2.bin", noise(6, 900 << 10)),
            ("data/3.bin", mix(7)),
            ("data/4.bin", noise(8, 700 << 10)),
            ("data/5.bin", mix(9)),
        ];
        write(&source, &files)?;
        let before = tree(&source)?;
        for (threads, password) in [(1, false), (8, false), (8, true)] {
            let mut job = Job::default();
            job.options.threads = threads;
            if password {
                job.set_password("test".into())?;
            }
            let archive = dir.path().join(format!("{threads}-{password}.qfold"));
            create(&archive, &[source.join("data")], &job)?;
            let patches = |b: &Blocks| b.map.iter().filter(|b| b.sources != 0).count();
            assert!(patches(&blocks(&archive, &job)?.1) >= 2);
            // Encryption is slow in a debug build.
            let count = if password { 2 } else { files.len() };
            for (name, _) in &files[..count] {
                let edited = check(&archive, &before, &[name], &job)?;
                assert!(patches(&edited) > 0, "{name}");
            }
        }
        Ok(())
    }

    #[test]
    fn damaged_archives_never_publish_a_wrong_edit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write(&source, &versions())?;
        let mut expected = tree(&source)?;
        expected.remove("data/a/base.bin");
        let archive = dir.path().join("original.qfold");
        let mut job = Job::default();
        job.options.thorough = true;
        create(&archive, &[source.join("data")], &job)?;
        let original = fs::read(&archive)?;
        let changes = Edits {
            remove: vec!["data/a/base.bin".into()],
            ..Edits::default()
        };
        let damaged = dir.path().join("damaged.qfold");
        let folder = dir.path().join("out");
        let mut failed = 0;
        for i in 0..64 {
            let mut bytes = original.clone();
            let at = 8 + i * (bytes.len() - 9) / 63;
            if i % 8 == 7 {
                bytes.truncate(at);
            } else {
                bytes[at] ^= 1 << (i % 8);
            }
            fs::write(&damaged, &bytes)?;
            fs::create_dir(&folder)?;
            let output = folder.join("edited.qfold");
            if edit(&damaged, &output, &changes, &job).is_ok() {
                // Damage in unused bytes is gone or harmless.
                let restored = dir.path().join("restored");
                crate::extract(&output, &restored, &job)?;
                assert!(tree(&restored)? == expected, "{i}");
                fs::remove_dir_all(restored)?;
            } else {
                failed += 1;
                assert_eq!(fs::read_dir(&folder)?.count(), 0, "{i}");
            }
            fs::remove_dir_all(&folder)?;
        }
        assert!(failed > 32, "{failed}");
        Ok(())
    }

    #[test]
    fn changed_recipes_are_refused_or_restore_the_same_file() -> Result<()> {
        let entry = |name: &str, size: usize| Entry {
            name: name.into(),
            dir: false,
            size: size as u64,
        };
        // The recipe takes 32 KiB from each of two files around a literal.
        let first = noise(1, 65536);
        let second = noise(2, 65536);
        let mut seed = 65541u64.to_le_bytes().to_vec();
        for (id, offset) in [(1u64, 0u64), (2, 512)] {
            seed.push(1);
            seed.extend(32768u32.to_le_bytes());
            seed.extend(id.to_le_bytes());
            seed.extend(offset.to_le_bytes());
            if id == 1 {
                seed.push(0);
                seed.extend(5u32.to_le_bytes());
                seed.extend(b"value");
            }
        }
        let accepted = std::sync::atomic::AtomicUsize::new(0);
        crate::parser_fuzz::mutate_bytes(&seed, |bytes| {
            let run = || -> Result<()> {
                let dir = tempfile::tempdir()?;
                let archive = dir.path().join("a.qfold");
                let mut out = Vec::new();
                let payload = [b"x", first.as_slice(), &second, bytes].concat();
                let frames = qf::encode(&mut out, 1, 1, payload.len() as u64, 6, |to| {
                    Ok(to.write_all(&payload)?)
                })?;
                let mut records = Builder::new(4)?;
                records.push(&entry("gone", 1), 0, Kind::File)?;
                records.push(&entry("first", 65536), 0, Kind::File)?;
                records.push(&entry("second", 65536), 0, Kind::File)?;
                let n = bytes.len() as u64;
                records.push(&entry("mixed", 65541), 0, Kind::Recipe(n))?;
                records.finish(&mut out, &frames)?;
                fs::write(&archive, out)?;
                let job = Job::default();
                let valid = crate::extract(&archive, &dir.path().join("before"), &job).is_ok();
                for name in ["gone", "first", "second"] {
                    let mut remove = vec!["gone".to_owned()];
                    if name != "gone" {
                        remove.push(name.into());
                    }
                    let changes = Edits {
                        remove,
                        ..Edits::default()
                    };
                    let output = dir.path().join(format!("{name}.qfold"));
                    let result = edit(&archive, &output, &changes, &job);
                    assert_eq!(result.is_ok(), valid, "{result:?}");
                    if valid {
                        let restored = dir.path().join(name);
                        crate::extract(&output, &restored, &job)?;
                        let before = fs::read(dir.path().join("before/mixed"))?;
                        assert!(fs::read(restored.join("mixed"))? == before);
                        assert!(!restored.join(name).exists());
                    }
                }
                accepted.fetch_add(usize::from(valid), Relaxed);
                Ok(())
            };
            run().unwrap();
        });
        assert!(accepted.into_inner() > 0);
        Ok(())
    }

    #[test]
    fn a_recipe_with_too_many_steps_becomes_a_file() -> Result<()> {
        // Entry 1 took over the sections of the removed entry 0 in reverse
        // order, so a copy of all of them turns into as many steps.
        const SECTIONS: usize = 4096;
        let record = |sections: usize| Record {
            entry: Entry {
                name: String::new(),
                dir: false,
                size: sections as u64 * MIN_COPY,
            },
            offset: 0,
            mtime: 0,
            kind: Kind::File,
        };
        let run = |steps: usize, job: &Job| {
            let records = [record(SECTIONS), record(SECTIONS), record(steps)];
            let sections = (0..SECTIONS as u64)
                .map(|i| (i * MIN_COPY, (MIN_COPY, 0, (4095 - i) * MIN_COPY)))
                .collect();
            let mut moved = Moved::from([(0, sections)]);
            let list: Vec<_> = (0..steps)
                .step_by(SECTIONS)
                .map(|i| SECTIONS.min(steps - i) as u64 * MIN_COPY)
                .map(|n| Operation::Copy(0..0, 0, 0, n))
                .collect();
            let places = [None, Some(0), Some(1)];
            let mut pieces = Pieces::default();
            let (kind, again) = recipe(&list, &records, 2, &places, &mut moved, &mut pieces, job)?;
            anyhow::Ok((kind, again.length, list.len(), pieces.0))
        };
        let job = Job::default();
        let length = |steps: usize| 8 + 21 * steps as u64;
        let (kind, again, ..) = run(OPERATIONS, &job)?;
        assert!(matches!(kind, Kind::Recipe(n) if n == length(OPERATIONS)));
        assert_eq!(again, length(OPERATIONS));
        for steps in [OPERATIONS + 1, 2 * OPERATIONS] {
            let (kind, again, copies, pieces) = run(steps, &job)?;
            assert!(matches!(kind, Kind::File));
            assert_eq!(pieces.len(), copies);
            // It stopped at the first step above the limit.
            assert_eq!(again, length(OPERATIONS + 1));
        }
        job.checks.store(1000, Relaxed);
        assert!(run(OPERATIONS, &job).is_err());
        Ok(())
    }

    #[test]
    fn new_compression_and_other_versions_use_the_full_rebuild() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("a.txt");
        let other = dir.path().join("b.txt");
        fs::write(&file, b"first")?;
        fs::write(&other, b"second")?;
        let inputs = [file, other];
        let mut job = Job::default();
        let archive = dir.path().join("v6.qfold");
        create(&archive, &inputs, &job)?;
        let remove = |recompress| Edits {
            remove: vec!["b.txt".into()],
            recompress,
            ..Edits::default()
        };
        assert!(planned(&archive, &remove(false), &job)?.is_some());
        assert!(planned(&archive, &remove(true), &job)?.is_none());
        let other = dir.path().join("c.txt");
        fs::write(&other, b"third")?;
        for recompress in [false, true] {
            let add = Edits {
                add: vec![other.clone()],
                ..remove(recompress)
            };
            assert_eq!(planned(&archive, &add, &job)?.is_none(), recompress);
        }
        let all = Edits {
            remove: vec!["a.txt".into(), "b.txt".into()],
            ..Edits::default()
        };
        assert!(planned(&archive, &all, &job).is_err());
        job.options.qfold_mode = QfoldMode::Indexed;
        let old = dir.path().join("v5.qfold");
        create(&old, &inputs, &job)?;
        assert!(planned(&old, &remove(false), &job)?.is_none());
        job.options.qfold_mode = QfoldMode::Auto;
        job.set_password("test".into())?;
        assert!(planned(&archive, &remove(false), &job)?.is_some());
        Ok(())
    }
}
