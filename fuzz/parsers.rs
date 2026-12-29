//! In-memory mutation tests. Each case starts from its own replayable seed.
use crate::{Entry, Index, Job, Preset, chunk, indexed};
use sha2::{Digest, Sha256};
use std::{env, io::Cursor, panic, path::Component};

const LIMIT: usize = 8192;
const RAW: u8 = 0;
const ZSTD: u8 = 2;

pub(crate) struct Mutator(u64);

impl Mutator {
    /// Take turns by the seed of the case. Only before the first draw.
    pub(crate) fn turn(&self, bound: usize) -> usize {
        (self.0 % bound as u64) as usize
    }

    // SplitMix64 keeps adjacent case seeds independent and reproducible.
    pub(crate) fn draw(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((n ^ (n >> 31)) % bound as u64) as usize
    }

    pub(crate) fn change(&mut self, original: &[u8]) -> Vec<u8> {
        let mut bytes = original.to_vec();
        for _ in 0..=self.draw(4) {
            if bytes.is_empty() {
                break;
            }
            let at = self.draw(bytes.len());
            match self.draw(6) {
                0 => bytes.truncate(at),
                1 => bytes[at] ^= 1 << self.draw(8),
                2 => bytes[at] = self.draw(256) as u8,
                3 => bytes.insert(at, self.draw(256) as u8),
                4 => {
                    bytes.remove(at);
                }
                _ => {
                    let n = 1 + self.draw(8.min(bytes.len() - at));
                    let dest = self.draw(bytes.len() - n + 1);
                    bytes.copy_within(at..at + n, dest);
                }
            }
        }
        bytes
    }
}

fn setting(name: &str, default: u64) -> u64 {
    match env::var(name) {
        Ok(value) => value.parse().expect("Expected an unsigned decimal integer"),
        Err(env::VarError::NotPresent) => default,
        Err(e) => panic!("{name}: {e}"),
    }
}

pub(crate) fn campaign(check: impl Fn(&mut Mutator) + panic::RefUnwindSafe) {
    counted("QFOLD_FUZZ_CASES", 256, check);
}

/// A campaign whose cases cost more than most gets its own variable for the
/// count, so that the daily job can set it apart. Returns the count.
pub(crate) fn counted(
    variable: &str,
    default: u64,
    check: impl Fn(&mut Mutator) + panic::RefUnwindSafe,
) -> u64 {
    let start = setting("QFOLD_FUZZ_SEED", 12345);
    let cases = setting(variable, default);
    assert!((1..=100_000).contains(&cases));
    for i in 0..cases {
        let seed = start.wrapping_add(i);
        if let Err(failure) = panic::catch_unwind(|| check(&mut Mutator(seed))) {
            eprintln!("Replay with QFOLD_FUZZ_SEED={seed} {variable}=1");
            panic::resume_unwind(failure);
        }
    }
    cases
}

pub(crate) fn mutate_bytes(seed: &[u8], check: impl Fn(&[u8]) + panic::RefUnwindSafe) {
    check(seed);
    campaign(|rng| check(&rng.change(seed)));
}

fn job() -> Job {
    limited(LIMIT as u64)
}

fn limited(max_bytes: u64) -> Job {
    let mut job = Job::default();
    job.options.max_entries = 8;
    job.options.max_bytes = max_bytes;
    job.options.threads = 1;
    job
}

fn entry(name: &str) -> Entry {
    file(name, 4)
}

fn file(name: &str, size: usize) -> Entry {
    Entry {
        name: name.into(),
        size: size as u64,
        dir: false,
    }
}

#[test]
fn member_names() {
    let job = job();
    let names = [
        "notes.txt",
        "docs/page.md",
        "café.txt",
        "data/画像.bin",
        "new folder/1",
    ];
    campaign(|rng| {
        let name = names[rng.draw(names.len())];
        let bytes = rng.change(name.as_bytes());
        let name = String::from_utf8_lossy(&bytes);
        let entry = entry(&name);
        let mut index = Index::default();
        if index.register(&entry, &job).is_ok() {
            assert!(!name.is_empty() && !name.contains(['\\', ':', '\0']));
            assert!(
                std::path::Path::new(name.as_ref())
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
            );
            assert!(index.register(&entry, &job).is_err());
        }
    });
}

/// A small archive: the stored blocks up to the index, and the directory.
struct Archive {
    blocks: Vec<u8>,
    directory: Vec<u8>,
    job: Job,
}

impl Archive {
    fn new(blocks: &[(u8, &[u8])], records: &[(Entry, indexed::Kind)], job: Job) -> Self {
        let mut stored = Vec::new();
        let mut frames = Vec::new();
        for &(kind, raw) in blocks {
            let payload = match kind {
                RAW => raw.to_vec(),
                _ => zstd::bulk::compress(raw, 1).unwrap(),
            };
            let frame = indexed::Frame {
                raw: raw.len() as u32,
                packed: payload.len() as u32,
                crc: crc32fast::hash(raw),
            };
            stored.push(kind);
            for n in [frame.raw, frame.packed, frame.crc] {
                stored.extend(n.to_le_bytes());
            }
            stored.extend(payload);
            frames.push(frame);
        }
        let content: Vec<u8> = blocks.iter().flat_map(|(_, raw)| *raw).copied().collect();
        stored.push(crate::qf::END);
        stored.extend((content.len() as u64).to_le_bytes());
        stored.extend(crc32fast::hash(&content).to_le_bytes());

        let mut builder = indexed::Builder::new(records.len()).unwrap();
        for (entry, kind) in records {
            builder.push(entry, 0, *kind).unwrap();
        }
        let mut encoded = Vec::new();
        builder.finish(&mut encoded, &frames).unwrap();
        Self {
            blocks: stored,
            directory: zstd::bulk::decompress(&encoded[..encoded.len() - 56], LIMIT).unwrap(),
            job,
        }
    }

    // Recompress only our own short metadata buffer after mutation. This reaches
    // record validation instead of stopping every case at the outer checksum.
    fn image(&self, magic: &[u8; 8], directory: &[u8]) -> Cursor<Vec<u8>> {
        let mut bytes = [magic, self.blocks.as_slice()].concat();
        let packed = zstd::bulk::compress(directory, 1).unwrap();
        bytes.extend(&packed);
        bytes.extend((packed.len() as u64).to_le_bytes());
        bytes.extend((directory.len() as u64).to_le_bytes());
        bytes.extend(Sha256::digest(packed));
        bytes.extend(b"QF5IDX\r\n");
        Cursor::new(bytes)
    }

    fn load(&self, magic: &[u8; 8], directory: &[u8]) -> anyhow::Result<indexed::Directory> {
        indexed::Directory::load(&mut self.image(magic, directory), &self.job)
    }

    fn mutate(&self) {
        campaign(|rng| {
            let magic = [indexed::MAGIC, indexed::V6][rng.draw(2)];
            let changed = rng.change(&self.directory);
            let Ok(dir) = self.load(magic, &changed) else {
                return;
            };
            assert_eq!(dir.hybrid, magic == indexed::V6);
            assert!((1..=self.job.options.max_entries).contains(&dir.records.len()));
            let size = dir.records.iter().map(|r| r.entry.size).sum::<u64>();
            assert!(size <= self.job.options.max_bytes);
            // The content of the entries fills the blocks without a gap.
            let mut end = 0;
            for record in &dir.records {
                assert_eq!(record.offset, end);
                end += match record.kind {
                    indexed::Kind::File => record.entry.size,
                    indexed::Kind::Recipe(n) => {
                        assert!(n < record.entry.size);
                        n
                    }
                    indexed::Kind::Directory => {
                        assert!(record.entry.dir && record.entry.size == 0);
                        0
                    }
                    indexed::Kind::Copy(_) => 0,
                };
            }
            assert_eq!(
                dir.frames.iter().map(|f| u64::from(f.raw)).sum::<u64>(),
                end
            );
            let packed: u64 = dir.frames.iter().map(|f| 13 + u64::from(f.packed)).sum();
            assert_eq!(packed + 13, self.blocks.len() as u64);
        });
    }
}

fn notes() -> Archive {
    let records = [
        (entry("a"), indexed::Kind::File),
        (entry("b"), indexed::Kind::Copy(0)),
    ];
    Archive::new(&[(RAW, b"note")], &records, job())
}

/// The smallest file that can be a recipe.
const SIZE: usize = 65536;

/// Recipes need more room than the other seeds have.
fn shared_sections() -> Archive {
    let folder = Entry {
        dir: true,
        ..file("docs", 0)
    };
    // The whole of entry 1.
    let mut recipe = (SIZE as u64).to_le_bytes().to_vec();
    recipe.push(1);
    recipe.extend((SIZE as u32).to_le_bytes());
    recipe.extend(1u64.to_le_bytes());
    recipe.extend(0u64.to_le_bytes());
    let records = [
        (folder, indexed::Kind::Directory),
        (file("docs/a", SIZE), indexed::Kind::File),
        (file("docs/b", SIZE), indexed::Kind::Copy(1)),
        (
            file("docs/c", SIZE),
            indexed::Kind::Recipe(recipe.len() as u64),
        ),
    ];
    let blocks = [(ZSTD, [7; SIZE].as_slice()), (RAW, &recipe)];
    Archive::new(&blocks, &records, limited(4 * SIZE as u64))
}

#[test]
fn indexed_directory() {
    notes().mutate();
}

#[test]
fn indexed_directory_with_recipes() {
    shared_sections().mutate();
}

#[test]
fn zarr_chunks() {
    let grid: Vec<u8> = (0..4096u16).flat_map(u16::to_le_bytes).collect();
    let seeds = [
        chunk::encode(b"", Preset::Fast).unwrap(),
        chunk::encode(b"example", Preset::Fast).unwrap(),
        chunk::encode(&[42; 1024], Preset::Fast).unwrap(),
        chunk::encode_grid(&grid, Preset::Fast, 64).unwrap(),
    ];
    campaign(|rng| {
        let original = &seeds[rng.draw(seeds.len())];
        let changed = rng.change(original);
        if let Ok(bytes) = chunk::decode(&changed, LIMIT) {
            assert!(bytes.len() <= LIMIT);
            let encoded = chunk::encode(&bytes, Preset::Fast).unwrap();
            assert_eq!(chunk::decode(&encoded, bytes.len()).unwrap(), bytes);
            if !bytes.is_empty() {
                assert!(chunk::decode(&changed, bytes.len() - 1).is_err());
            }
        }
    });
}

#[test]
fn seed_regressions() {
    let job = job();
    let mut index = Index::default();
    index.register(&entry("café.txt"), &job).unwrap();
    assert!(index.register(&entry("CAFE\u{301}.txt"), &job).is_err());
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("seed.qfold");
    for (archive, count, bytes) in [(notes(), 2, 8), (shared_sections(), 4, 3 * SIZE as u64)] {
        for magic in [indexed::MAGIC, indexed::V6] {
            // The unchanged seeds are complete archives.
            let image = archive.image(magic, &archive.directory);
            std::fs::write(&path, image.into_inner()).unwrap();
            let summary = crate::test(&path, &archive.job).unwrap();
            assert_eq!((summary.count, summary.bytes), (count, bytes));
            for end in 0..archive.directory.len() {
                assert!(archive.load(magic, &archive.directory[..end]).is_err());
            }
        }
    }
    // A recipe holds at least one copy and is smaller than its file.
    for (n, valid) in [(28, false), (29, true), (SIZE - 1, true), (SIZE, false)] {
        let records = [(file("a", SIZE), indexed::Kind::Recipe(n as u64))];
        let archive = Archive::new(&[(ZSTD, &vec![7; n])], &records, limited(SIZE as u64));
        let loaded = archive.load(indexed::V6, &archive.directory);
        assert_eq!(loaded.is_ok(), valid, "{n}");
    }
    let mut data = chunk::encode(b"example", Preset::Fast).unwrap();
    assert_eq!(chunk::decode(&data, 7).unwrap(), b"example");
    *data.last_mut().unwrap() ^= 1;
    assert!(chunk::decode(&data, 7).is_err());
}
