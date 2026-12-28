//! Remove and rename entries of an unencrypted v6 archive without unpacking it.
//! Frames whose content stays the same are copied in their compressed form.
//! Only frames that lose bytes, or refer to such a frame, are encoded again.
use super::*;
use crate::indexed::{Builder, Directory, Frame, Kind, Record};
use std::collections::{BTreeMap, HashMap};
use std::{ops::Range, rc::Rc};

const MIN_COPY: u64 = 16 << 10;
const MIN_TARGET: u64 = 64 << 10;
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
    /// One bit per distance, for the frames that a patch refers to.
    sources: u8,
}

impl Block {
    fn end(&self) -> u64 {
        self.start + u64::from(self.frame.raw)
    }
}

/// Random access to the original payload.
struct Blocks {
    file: BufReader<File>,
    map: Vec<Block>,
    selection: qf::Selection,
    last: Option<(usize, Rc<Vec<u8>>)>,
}

impl Blocks {
    fn new(mut file: BufReader<File>, frames: Vec<Frame>, job: &Job) -> Result<Self> {
        let (mut start, mut physical) = (0, crate::indexed::V6.len() as u64);
        let mut map = Vec::with_capacity(frames.len());
        for frame in frames {
            job.check()?;
            let (kind, sources) = qf::describe(&mut file, physical, &frame)?;
            map.push(Block {
                start,
                physical,
                frame,
                kind,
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
        if let Some((n, bytes)) = &self.last
            && *n == i
        {
            return Ok(bytes.clone());
        }
        let map = &self.map;
        let bytes = self.selection.read(&mut self.file, i, |i| {
            let b = map.get(i).ok_or(io::ErrorKind::InvalidData)?;
            Ok((b.physical, b.frame))
        })?;
        self.last = Some((i, bytes.clone()));
        Ok(bytes)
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

/// Sections of a removed file that another file now holds: the length, the
/// new entry and the offset in it, by offset in the removed file.
type Moved = HashMap<usize, BTreeMap<u64, (u64, usize, u64)>>;

/// Write a recipe that no longer refers to removed files. If nothing is left
/// to refer to, the entry becomes an ordinary file.
fn recipe(
    list: &[Operation],
    records: &[Record],
    places: &[Option<usize>],
    moved: &mut Moved,
    size: u64,
    place: usize,
    pieces: &mut Pieces,
) -> Kind {
    enum Step {
        Keep(Range<u64>),
        Copy(usize, u64, u64),
        Literal(Range<u64>),
    }
    let mut steps = Vec::new();
    let mut copies = false;
    for operation in list {
        match operation {
            Operation::Literal(range) => steps.push(Step::Keep(range.start - 5..range.end)),
            Operation::Copy(stored, id, offset, n) => {
                if let Some(new) = places[*id] {
                    copies = true;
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
                    let sections = moved.get(id);
                    let held = sections.and_then(|m| {
                        let (start, &(len, entry, at)) = m.range(..=pos).next_back()?;
                        let n = (start + len).checked_sub(pos)?.min(end - pos);
                        (n >= MIN_COPY).then_some((entry, at + pos - start, n))
                    });
                    if let Some((entry, at, n)) = held {
                        copies = true;
                        steps.push(Step::Copy(entry, at, n));
                        pos += n;
                        continue;
                    }
                    let next = sections
                        .and_then(|m| m.range(pos + 1..end).next())
                        .map_or(end, |(start, _)| *start);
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
        return Kind::Recipe(length);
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
    Kind::File
}

pub(super) struct Plan {
    records: Vec<(Entry, i64, Kind)>,
    pieces: Vec<Piece>,
    blocks: Blocks,
}

/// Plan the edit, or return nothing if it needs a full rebuild.
pub(super) fn plan(archive: &Path, changes: &Edits, job: &Job) -> Result<Option<(Plan, Index)>> {
    if !changes.add.is_empty() || changes.recompress || job.has_password() {
        return Ok(None);
    }
    let mut file = BufReader::with_capacity(8 << 10, File::open(archive)?);
    let mut signature = [0; 8];
    if file.read_exact(&mut signature).is_err() || &signature != crate::indexed::V6 {
        return Ok(None);
    }
    let dir = Directory::load(&mut file, job)?;
    let actions = edit::actions(changes)?;
    let mut missing = edit::names(&actions);
    let names: Vec<_> = dir
        .records
        .iter()
        .map(|r| edit::relocate(&r.entry.name, &actions, &mut missing))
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
                pieces.old(r.offset..r.offset + r.entry.size);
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
                if same {
                    pieces.old(r.offset..r.offset + n);
                    r.kind
                } else {
                    let size = r.entry.size;
                    recipe(&list, old, &places, &mut moved, size, place, &mut pieces)
                }
            }
        };
        let entry = Entry {
            name: names[owner].clone().context("Missing QFold name")?,
            ..old[owner].entry.clone()
        };
        index.register(&entry, job)?;
        records.push((entry, old[owner].mtime, kind));
    }
    edit::check_tree(records.iter().map(|(entry, ..)| entry), &index)?;
    Ok(Some((
        Plan {
            records,
            pieces: pieces.0,
            blocks,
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

impl Plan {
    /// Keep the dense models of a Small archive in the frames encoded again.
    fn preset(&self, job: &Job) -> Preset {
        if self.blocks.map.iter().any(|b| qf::is_dense(b.kind)) {
            Preset::Small
        } else if job.options.preset == Preset::Fast {
            Preset::Fast
        } else {
            Preset::Balanced
        }
    }

    pub(super) fn write(self, out: &mut dyn Write, job: &Job) -> Result<Vec<(u64, u8)>> {
        let preset = self.preset(job);
        let Self {
            records,
            pieces,
            mut blocks,
        } = self;
        let steps = steps(pieces, &blocks);
        let count = blocks.map.len();
        let mut kept = vec![false; count];
        for step in &steps {
            if let Step::Carry(i) = step {
                kept[*i] = true;
            }
        }
        let sources = |i: usize, mask: u8| {
            (1..=8)
                .filter(move |n| mask & (1 << (n - 1)) != 0)
                .map(move |n| i.checked_sub(n))
        };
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
        let total: u64 = steps.iter().map(size).sum();
        let mut options = job.options;
        options.preset = preset;
        let level = Qf.compression_level(preset).unwrap() as i32;
        let threads = v5::workers(options, true, false, total);
        job.phase("Copying compressed data", records.len());
        let mut tags = Vec::new();
        let frames =
            qf::encode_tracked(out, level, threads, total, 6, Some(&mut tags), |stream| {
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
                                &content
                                    [(range.start - start) as usize..(range.end - start) as usize],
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
                            let (kind, frame) = (block.kind, block.frame);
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
                                stream.carry(kind, payload, &frame, content)?;
                            } else {
                                // The same content keeps its frame, which
                                // later patches can refer to.
                                stream.write_all(&blocks.content(i)?)?;
                                stream.submit()?;
                            }
                            positions[i] = Some(position);
                            job.done.fetch_add(u64::from(frame.raw), Relaxed);
                        }
                    }
                }
                Ok(())
            })?;
        job.check()?;
        job.phase("Writing QFold index", records.len());
        let mut dir = Builder::new(records.len())?;
        for (entry, mtime, kind) in &records {
            dir.push(entry, *mtime, *kind)?;
        }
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

    fn blocks(archive: &Path) -> Result<(Vec<Record>, Blocks)> {
        let job = Job::default();
        let mut file = BufReader::new(File::open(archive)?);
        let dir = Directory::load(&mut file, &job)?;
        Ok((dir.records, Blocks::new(file, dir.frames, &job)?))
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
        assert!(plan(archive, &changes, job)?.is_some());
        let output = work.path().join("edited.qfold");
        let summary = edit(archive, &output, &changes, job)?;
        let restored = work.path().join("restored");
        assert_eq!(crate::extract(&output, &restored, job)?, summary);
        let mut expected = before.clone();
        expected.retain(|name, _| !removed(name, names));
        assert!(tree(&restored)? == expected, "{names:?}");

        let (_, mut data) = blocks(&output)?;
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
            let (records, _) = blocks(&archive)?;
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
        let (plan, _) = plan(&archive, &changes, &job)?.unwrap();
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
        assert!(plan(&archive, &changes, &job)?.is_some());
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
        assert!(plan(&archive, &taken, &job).is_err());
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
        for threads in [1, 8] {
            let mut job = Job::default();
            job.options.threads = threads;
            let archive = dir.path().join(format!("{threads}.qfold"));
            create(&archive, &[source.join("data")], &job)?;
            let patches = |b: &Blocks| b.map.iter().filter(|b| b.sources != 0).count();
            assert!(patches(&blocks(&archive)?.1) >= 2);
            for (name, _) in &files {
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
    fn additions_new_compression_and_other_versions_use_the_full_rebuild() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("a.txt");
        let other = dir.path().join("b.txt");
        fs::write(&file, b"first")?;
        fs::write(&other, b"second")?;
        let inputs = [file.clone(), other];
        let mut job = Job::default();
        let archive = dir.path().join("v6.qfold");
        create(&archive, &inputs, &job)?;
        let remove = |recompress| Edits {
            remove: vec!["b.txt".into()],
            recompress,
            ..Edits::default()
        };
        assert!(plan(&archive, &remove(false), &job)?.is_some());
        assert!(plan(&archive, &remove(true), &job)?.is_none());
        let add = Edits {
            add: vec![file],
            ..remove(false)
        };
        assert!(plan(&archive, &add, &job)?.is_none());
        let all = Edits {
            remove: vec!["a.txt".into(), "b.txt".into()],
            ..Edits::default()
        };
        assert!(plan(&archive, &all, &job).is_err());
        job.options.qfold_mode = QfoldMode::Indexed;
        let old = dir.path().join("v5.qfold");
        create(&old, &inputs, &job)?;
        assert!(plan(&old, &remove(false), &job)?.is_none());
        job.options.qfold_mode = QfoldMode::Auto;
        job.set_password("test".into())?;
        assert!(plan(&archive, &remove(false), &job)?.is_none());
        Ok(())
    }
}
