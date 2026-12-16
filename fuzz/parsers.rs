//! In-memory mutation tests. Each case starts from its own replayable seed.
use crate::{Entry, Index, Job, Preset, chunk, indexed};
use sha2::{Digest, Sha256};
use std::{env, io::Cursor, panic, path::Component};

const LIMIT: usize = 8192;

struct Mutator(u64);

impl Mutator {
    // SplitMix64 keeps adjacent case seeds independent and reproducible.
    fn draw(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((n ^ (n >> 31)) % bound as u64) as usize
    }

    fn change(&mut self, original: &[u8]) -> Vec<u8> {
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

fn campaign(check: impl Fn(&mut Mutator) + panic::RefUnwindSafe) {
    let start = setting("QFOLD_FUZZ_SEED", 12345);
    let cases = setting("QFOLD_FUZZ_CASES", 256);
    assert!((1..=100_000).contains(&cases));
    for i in 0..cases {
        let seed = start.wrapping_add(i);
        if let Err(failure) = panic::catch_unwind(|| check(&mut Mutator(seed))) {
            eprintln!("Replay with QFOLD_FUZZ_SEED={seed} QFOLD_FUZZ_CASES=1");
            panic::resume_unwind(failure);
        }
    }
}

pub(crate) fn mutate_bytes(seed: &[u8], check: impl Fn(&[u8]) + panic::RefUnwindSafe) {
    check(seed);
    campaign(|rng| check(&rng.change(seed)));
}

fn job() -> Job {
    let mut job = Job::default();
    job.options.max_entries = 8;
    job.options.max_bytes = LIMIT as u64;
    job.options.threads = 1;
    job
}

fn entry(name: &str) -> Entry {
    Entry {
        name: name.into(),
        size: 4,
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

// Recompress only our own short metadata buffer after mutation. This reaches
// record validation instead of stopping every case at the outer checksum.
fn image(magic: &[u8; 8], directory: &[u8]) -> Cursor<Vec<u8>> {
    let mut bytes = magic.to_vec();
    let crc = crc32fast::hash(b"note");
    bytes.push(0);
    bytes.extend(4u32.to_le_bytes());
    bytes.extend(4u32.to_le_bytes());
    bytes.extend(crc.to_le_bytes());
    bytes.extend(b"note");
    bytes.push(crate::qf::END);
    bytes.extend(4u64.to_le_bytes());
    bytes.extend(crc.to_le_bytes());
    let packed = zstd::bulk::compress(directory, 1).unwrap();
    bytes.extend(&packed);
    bytes.extend((packed.len() as u64).to_le_bytes());
    bytes.extend((directory.len() as u64).to_le_bytes());
    bytes.extend(Sha256::digest(packed));
    bytes.extend(b"QF5IDX\r\n");
    Cursor::new(bytes)
}

fn directory_seed() -> Vec<u8> {
    let mut builder = indexed::Builder::new(2).unwrap();
    builder.push(&entry("a"), 0, indexed::Kind::File).unwrap();
    builder
        .push(&entry("b"), 0, indexed::Kind::Copy(0))
        .unwrap();
    let frame = indexed::Frame {
        raw: 4,
        packed: 4,
        crc: crc32fast::hash(b"note"),
    };
    let mut encoded = Vec::new();
    builder.finish(&mut encoded, &[frame]).unwrap();
    zstd::bulk::decompress(&encoded[..encoded.len() - 56], LIMIT).unwrap()
}

#[test]
fn indexed_directory() {
    let seed = directory_seed();
    let job = job();
    campaign(|rng| {
        let magic = if rng.draw(2) == 0 {
            indexed::MAGIC
        } else {
            indexed::V6
        };
        let changed = rng.change(&seed);
        if let Ok(dir) = indexed::Directory::load(&mut image(magic, &changed), &job) {
            assert_eq!(dir.hybrid, magic == indexed::V6);
            assert!((1..=job.options.max_entries).contains(&dir.records.len()));
            let size = dir.records.iter().map(|r| r.entry.size).sum::<u64>();
            assert!(size <= job.options.max_bytes);
            assert_eq!(dir.frames.len(), 1);
            assert_eq!(dir.frames[0].packed, 4);
        }
    });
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
    let seed = directory_seed();
    for magic in [indexed::MAGIC, indexed::V6] {
        let dir = indexed::Directory::load(&mut image(magic, &seed), &job).unwrap();
        assert_eq!(dir.records.len(), 2);
        assert!(matches!(dir.records[1].kind, indexed::Kind::Copy(0)));
        for end in 0..seed.len() {
            assert!(indexed::Directory::load(&mut image(magic, &seed[..end]), &job).is_err());
        }
    }
    let mut data = chunk::encode(b"example", Preset::Fast).unwrap();
    assert_eq!(chunk::decode(&data, 7).unwrap(), b"example");
    *data.last_mut().unwrap() ^= 1;
    assert!(chunk::decode(&data, 7).is_err());
}
