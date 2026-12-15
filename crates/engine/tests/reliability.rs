//! Backward compatibility, repeatable file-set tests and failure atomicity.
//! Run with cargo test -p quarkfold-engine --release --test reliability.
use anyhow::{Result, ensure};
use quarkfold_engine::{
    Job, Preset, QfoldMode, create, extract, extract_selected, list_with_index, recovery, test,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};
use walkdir::WalkDir;

// Fixed archives to test readers independently of future encoder changes.
// See fixtures/qfold/README.md for their provenance and source bytes.
const SAMPLES: [&[u8]; 6] = [
    include_bytes!("fixtures/qfold/v1.qfold"),
    include_bytes!("fixtures/qfold/v2.qfold"),
    include_bytes!("fixtures/qfold/v3.qfold"),
    include_bytes!("fixtures/qfold/v4.qfold"),
    include_bytes!("fixtures/qfold/v5.qfold"),
    include_bytes!("fixtures/qfold/v6.qfold"),
];

#[test]
fn fixed_v1_through_v6_restore_the_original_files() -> Result<()> {
    for (i, sample) in SAMPLES.iter().enumerate() {
        let version = i + 1;
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("old.qfold");
        let out = tmp.path().join("restore");
        fs::write(&path, sample)?;
        assert_eq!(usize::from(sample[7]), version);
        let job = Job::default();
        let (entries, indexed) = list_with_index(&path, &job)?;
        assert_eq!(indexed, version >= 5);
        let shared = if version == 2 {
            // v2 introduced the delta16 transform.
            assert_eq!(sample[8], 3);
            (0..=u16::MAX)
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
                .repeat(2)
        } else {
            (0..=u8::MAX).collect::<Vec<_>>().repeat(1024)
        };
        let edited = [shared.as_slice(), b"append"].concat();
        let expected = [
            ("base.bin", shared.as_slice()),
            ("copy.bin", shared.as_slice()),
            ("edited.bin", edited.as_slice()),
            ("zero", &[]),
        ];
        let summary = test(&path, &job)?;
        assert_eq!(summary.count, expected.len());
        assert_eq!(summary.bytes, 3 * 262144 + 6);
        assert_eq!(summary.packed, sample.len() as u64);
        assert_eq!(extract(&path, &out, &job)?, summary);
        assert_eq!(fs::read_dir(&out)?.count(), expected.len());
        assert_eq!(entries.len(), expected.len());
        for (name, bytes) in expected {
            assert!(
                entries
                    .iter()
                    .any(|e| !e.dir && e.name == name && e.size == bytes.len() as u64)
            );
            ensure!(fs::read(out.join(name))? == bytes, "v{version}: {name}");
        }
        if indexed {
            let select = tmp.path().join("partial");
            extract_selected(&path, &select, &["edited.bin".into()], &job)?;
            assert_eq!(fs::read_dir(&select)?.count(), 1);
            assert!(fs::read(select.join("edited.bin"))? == edited);
        }
        assert!(fs::read(path)? == *sample);
    }
    Ok(())
}

// Deterministic xorshift32 so a failing case can be replayed on any platform.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

fn snapshot(root: &Path) -> Result<BTreeMap<String, Option<Vec<u8>>>> {
    let mut tree = BTreeMap::new();
    for item in WalkDir::new(root).min_depth(1) {
        let item = item?;
        let relative = item
            .path()
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        let data = if item.file_type().is_dir() {
            None
        } else {
            ensure!(item.file_type().is_file());
            Some(fs::read(item.path())?)
        };
        tree.insert(relative, data);
    }
    Ok(tree)
}

fn file_set(case: u32) -> Result<()> {
    let mut rng = Rng(0x0af0_1d01 + case);
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("input");
    let root = input.join("tree");
    let dir = root.join("sub");
    fs::create_dir_all(dir.join("empty"))?;
    let len = (256 << 10) + rng.next() % (64 << 10);
    let base = rng.bytes(len);
    fs::write(root.join("original"), &base)?;
    fs::write(dir.join("copy"), &base)?;
    let cut = rng.next() % len;
    let edit = [&base[..cut], b"inserted", &base[cut..]].concat();
    fs::write(dir.join("مجلد.bin"), edit)?;
    let boundary = [0, 1, 511, 512, 513, 16384, 65535, 65536, 65537];
    for (i, n) in boundary.into_iter().enumerate() {
        let data = match rng.next() % 3 {
            0 => vec![rng.next() as u8; n],
            1 => rng.bytes(n),
            _ => base[..n].to_vec(),
        };
        let folder = if rng.next().is_multiple_of(2) {
            &dir
        } else {
            &root
        };
        fs::write(folder.join(format!("{i}.dat")), data)?;
    }
    let expected = snapshot(&input)?;
    let mut writer = Job::default();
    writer.options.threads = if case.is_multiple_of(2) { 3 } else { 1 };
    writer.options.preset = [Preset::Fast, Preset::Balanced, Preset::Small][case as usize % 3];
    match case % 5 {
        0 => writer.options.qfold_mode = QfoldMode::Legacy,
        1 => writer.options.deduplicate = true,
        2 => writer.options.deep_deduplicate = true,
        3 => {
            writer.options.qfold_mode = QfoldMode::Indexed;
            writer.options.thorough = true;
        }
        _ => {}
    }
    if case.is_multiple_of(2) {
        writer.options.memory_mib = 24;
    }
    let archive = tmp.path().join("files.qfold");
    let saved = create(&archive, &[root], &writer)?;
    let mut reader = Job::default();
    reader.options.threads = 4 - writer.options.threads;
    if !case.is_multiple_of(2) {
        reader.options.memory_mib = 24;
    }
    let (entries, indexed) = list_with_index(&archive, &reader)?;
    ensure!(indexed == (case % 5 >= 3));
    ensure!(entries.len() == expected.len());
    for e in entries {
        let content = &expected[&e.name];
        ensure!(e.dir == content.is_none());
        ensure!(e.size == content.as_ref().map_or(0, Vec::len) as u64);
    }
    ensure!(test(&archive, &reader)? == saved);
    let restore = tmp.path().join("out");
    ensure!(extract(&archive, &restore, &reader)? == saved);
    ensure!(snapshot(&restore)? == expected, "full restore mismatch");
    if indexed {
        let chosen = tmp.path().join("selection");
        extract_selected(&archive, &chosen, &["tree/sub".into()], &reader)?;
        ensure!(snapshot(&chosen.join("tree/sub"))? == snapshot(&dir)?);
        ensure!(fs::read_dir(chosen.join("tree"))?.count() == 1);
    }
    Ok(())
}

#[test]
fn randomized_file_trees_cover_every_preset_and_writer() -> Result<()> {
    // Coprime periods of three presets and five writer configurations.
    for case in 0..15 {
        file_set(case).map_err(|e| anyhow::anyhow!("file-set case {case}: {e:#}"))?;
    }
    Ok(())
}

fn reject(bytes: &[u8]) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("broken.qfold");
    let output = tmp.path().join("out");
    fs::write(&archive, bytes)?;
    let mut job = Job::default();
    job.options.threads = 1;
    ensure!(test(&archive, &job).is_err(), "accepted damaged archive");
    ensure!(
        extract(&archive, &output, &job).is_err(),
        "extracted damaged archive"
    );
    ensure!(!output.exists());
    ensure!(
        fs::read_dir(tmp.path())?.count() == 1,
        "staging files leaked"
    );
    ensure!(fs::read(archive)? == bytes);
    Ok(())
}

#[test]
fn every_version_rejects_malformed_frames_without_publishing_output() -> Result<()> {
    for sample in SAMPLES {
        // Partial signature, truncated frame header, payload and footer.
        for cut in [0, 7, 8, 12, 20, 21, sample.len() / 2, sample.len() - 1] {
            reject(&sample[..cut])?;
        }
        for (index, replacement) in [
            (7, 0xfe),
            (8, 0x80),
            (17, sample[17] ^ 1),
            (21, sample[21] ^ 1),
        ] {
            let mut damaged = sample.to_vec();
            damaged[index] = replacement;
            reject(&damaged)?;
        }
        for offset in [9, 13] {
            let mut damaged = sample.to_vec();
            damaged[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            reject(&damaged)?;
        }
        let mut damaged = sample.to_vec();
        *damaged.last_mut().unwrap() ^= 1;
        reject(&damaged)?;
        reject(&[sample, &[0]].concat())?;
    }
    Ok(())
}

// Preserve the checksum to exercise directory validation beyond the outer digest.
#[test]
fn invalid_v5_directories_fail_even_with_an_intact_checksum() -> Result<()> {
    let sample = SAMPLES[4];
    let footer = sample.len() - 56;
    let length =
        |offset: usize| u64::from_le_bytes(sample[offset..offset + 8].try_into().unwrap()) as usize;
    let start = footer - length(footer);
    let data = zstd::bulk::decompress(&sample[start..footer], length(footer + 8))?;
    assert_eq!(&data[31..39], b"base.bin");
    let second = 39;
    assert_eq!(data[second], 2);
    for (offset, value) in [
        (4, 0xff),        // Unknown kind
        (31, 0xff),       // Invalid UTF-8 name
        (second + 17, 1), // A copy referencing itself
        (second + 1, 1),  // A copy with a different size
    ] {
        let mut original = data.clone();
        original[offset] = value;
        let packed = zstd::bulk::compress(&original, 1)?;
        let mut damaged = sample[..start].to_vec();
        damaged.extend_from_slice(&packed);
        damaged.extend((packed.len() as u64).to_le_bytes());
        damaged.extend((original.len() as u64).to_le_bytes());
        damaged.extend(Sha256::digest(&packed));
        damaged.extend(b"QF5IDX\r\n");
        reject(&damaged)?;
    }
    Ok(())
}

#[test]
fn recovery_restores_a_real_indexed_archive_and_refuses_double_damage() -> Result<()> {
    const CHUNK: usize = 1 << 20;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let source = root.join("sample.bin");
    let bytes = Rng(915).bytes(2 * CHUNK + 8192);
    fs::write(&source, &bytes)?;
    let archive = root.join("backup.qfold");
    let records = root.join("backup.qfr");
    let job = Job::default();
    let saved = create(&archive, &[source], &job)?;
    let original = fs::read(&archive)?;
    assert!(original.len() > 2 * CHUNK);
    recovery::create(&archive, &records, &job)?;

    let damaged = root.join("damaged.qfold");
    for index in [0, 1] {
        let mut broken = original.clone();
        if index == 0 {
            broken[CHUNK] ^= 1;
            broken[2 * CHUNK - 1] ^= 1;
        } else {
            broken.truncate(2 * CHUNK);
        }
        fs::write(&damaged, &broken)?;
        assert!(test(&damaged, &job).is_err());
        let fixed = root.join(format!("fixed-{index}.qfold"));
        assert_eq!(recovery::repair(&damaged, &records, &fixed, &job)?, 1);
        assert!(fs::read(&fixed)? == original);
        assert!(fs::read(&damaged)? == broken);
        assert_eq!(test(&fixed, &job)?, saved);
        let out = root.join(format!("out-{index}"));
        assert_eq!(extract(&fixed, &out, &job)?, saved);
        assert!(fs::read(out.join("sample.bin"))? == bytes);
    }

    let mut broken = original.clone();
    broken[CHUNK - 1] ^= 1;
    broken[CHUNK] ^= 1;
    fs::write(&damaged, &broken)?;
    let output = root.join("unrecoverable.qfold");
    assert!(recovery::repair(&damaged, &records, &output, &job).is_err());
    assert!(!output.exists());
    assert!(fs::read(damaged)? == broken);
    assert!(fs::read(archive)? == original);
    Ok(())
}
