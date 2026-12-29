//! Recovery records: what they repair, and when they must not write a copy.
use anyhow::Result;
use quarkfold_engine::{
    Edits, Format, Job, create, edit,
    recovery::{self, Amount, Verdict},
    test,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PIECE: usize = 4096;
/// Header and end of a records file.
const HEADER: usize = 88;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 16) as usize % n
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| (self.next() >> 24) as u8).collect()
    }
}

struct Case {
    dir: tempfile::TempDir,
    archive: PathBuf,
    records: PathBuf,
    original: Vec<u8>,
}

impl Case {
    /// An archive of `len` random bytes in two files, and its records.
    fn new(name: &str, len: usize, amount: Amount) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("data");
        fs::create_dir(&source)?;
        fs::write(source.join("one.bin"), Rng(915).bytes(len / 3))?;
        fs::write(source.join("two.bin"), Rng(77).bytes(len - len / 3))?;
        let archive = dir.path().join(name);
        create(&archive, &[source], &Job::default())?;
        let records = dir.path().join("records.qfr");
        recovery::create_with(&archive, &records, amount, &Job::default())?;
        let original = fs::read(&archive)?;
        Ok(Self {
            dir,
            archive,
            records,
            original,
        })
    }

    /// Rename a file in the archive. Returns the new bytes.
    fn rename(&self, name: &str) -> Result<Vec<u8>> {
        let rename = Edits {
            rename: vec![("data/one.bin".into(), format!("data/{name}"))],
            ..Edits::default()
        };
        let edited = self.output();
        edit(&self.archive, &edited, &rename, &Job::default())?;
        fs::rename(edited, &self.archive)?;
        Ok(fs::read(&self.archive)?)
    }

    fn unsure(&self) -> Result<bool> {
        match self.check()? {
            Verdict::Repairable { unsure, .. } => Ok(unsure),
            other => panic!("{other:?}"),
        }
    }

    fn output(&self) -> PathBuf {
        self.dir.path().join(format!(
            "fixed.{}",
            Format::detect(&self.archive).unwrap().ext()
        ))
    }

    fn check(&self) -> Result<Verdict> {
        recovery::check(&self.archive, &self.records, &Job::default())
    }

    /// Damage the archive, then expect the original back byte for byte.
    fn repairs(
        &self,
        places: usize,
        unsure: bool,
        damage: impl FnOnce(&mut Vec<u8>),
    ) -> Result<()> {
        let mut broken = self.original.clone();
        damage(&mut broken);
        fs::write(&self.archive, &broken)?;
        let verdict = self.check()?;
        let Verdict::Repairable {
            places: found,
            unsure: doubt,
            ..
        } = verdict
        else {
            panic!("{verdict:?}")
        };
        assert_eq!((found, doubt), (places, unsure));
        let output = self.output();
        recovery::repair(&self.archive, &self.records, &output, &Job::default())?;
        assert!(fs::read(&output)? == self.original);
        assert!(fs::read(&self.archive)? == broken);
        test(&output, &Job::default())?;
        fs::remove_file(output)?;
        fs::write(&self.archive, &self.original)?;
        Ok(())
    }

    /// Nothing may be written unless the verdict is that it can be repaired.
    fn refuses(&self, expected: Verdict) -> Result<()> {
        assert_eq!(self.check()?, expected);
        let before = fs::read_dir(self.dir.path())?.count();
        let output = self.output();
        let error = recovery::repair(&self.archive, &self.records, &output, &Job::default());
        assert!(error.is_err());
        assert_eq!(fs::read_dir(self.dir.path())?.count(), before);
        Ok(())
    }
}

fn flip(bytes: &mut [u8]) {
    for byte in bytes {
        *byte ^= 0x5a;
    }
}

#[test]
fn a_few_bytes_across_a_piece_border_are_repaired() -> Result<()> {
    for name in ["a.qfold", "a.zip", "a.7z", "a.tar.zst"] {
        let case = Case::new(name, 3 << 20, Amount::Normal)?;
        // Damage to the index could also be an edit. A TAR.ZST has no index.
        let stream = name == "a.tar.zst";
        // The border that defeated version 1.
        case.repairs(1, stream, |b| flip(&mut b[(1 << 20) - 10..(1 << 20) + 10]))?;
        case.repairs(1, stream || name == "a.7z", |b| flip(&mut b[..20]))?;
        case.repairs(1, name != "a.7z", |b| {
            let end = b.len();
            flip(&mut b[end - 20..]);
        })?;
    }
    Ok(())
}

#[test]
fn long_damage_many_spots_and_a_changed_length_are_repaired() -> Result<()> {
    for (amount, share, cut) in [(Amount::Normal, 25, 10), (Amount::Strong, 90, 50)] {
        let case = Case::new("a.qfold", 6 << 20, amount)?;
        let len = case.original.len();
        case.repairs(1, false, |b| {
            flip(&mut b[len / 3..len / 3 + len * share / 1000])
        })?;
        case.repairs(1, true, |b| b.truncate(len - len * cut / 1000))?;
        case.repairs(1, true, |b| b.extend(Rng(3).bytes(5000)))?;
        // As many single bytes as there are repair pieces.
        let pieces = len.div_ceil(PIECE);
        let spots = match amount {
            Amount::Normal => (pieces * 4).div_ceil(128),
            Amount::Strong => (pieces * 13).div_ceil(128),
        };
        case.repairs(spots, false, |b| {
            for i in 0..spots {
                b[i * (pieces / spots) * PIECE + i] ^= 1;
            }
        })?;
        let mut broken = case.original.clone();
        for i in 0..=spots {
            broken[i * (pieces / (spots + 1)) * PIECE + i] ^= 1;
        }
        fs::write(&case.archive, &broken)?;
        case.refuses(Verdict::TooMuch)?;
    }
    Ok(())
}

#[test]
fn damaged_records_still_repair() -> Result<()> {
    let case = Case::new("a.qfold", 2 << 20, Amount::Normal)?;
    let good = fs::read(&case.records)?;
    let pieces = case.original.len().div_ceil(PIECE);
    let repair = (pieces * 4).div_ceil(128);
    let tags = (pieces + repair) * 16;
    let first_piece = HEADER + tags;
    let second = first_piece + repair * PIECE;
    assert_eq!(good.len(), second + tags + HEADER);
    let mut mutations: Vec<Vec<u8>> = [
        0..HEADER,
        HEADER..HEADER + tags,
        0..first_piece + PIECE,
        first_piece + 5..first_piece + 6,
        second..second + tags,
        second - 9..good.len(),
        good.len() - HEADER..good.len(),
    ]
    .into_iter()
    .map(|range| {
        let mut side = good.clone();
        flip(&mut side[range]);
        side
    })
    .collect();
    // Without its end, and with something added.
    mutations.push(good[..second - PIECE].to_vec());
    mutations.push([&good[..], b"added"].concat());
    for side in mutations {
        fs::write(&case.records, side)?;
        assert_eq!(
            case.check()?,
            Verdict::Undamaged {
                records_damaged: true
            }
        );
        case.repairs(1, false, |b| flip(&mut b[PIECE * 9 - 10..PIECE * 9 + 10]))?;
    }
    // Both headers are gone.
    let mut side = good.clone();
    side[20] ^= 1;
    side[good.len() - 1] ^= 1;
    fs::write(&case.records, side)?;
    assert!(case.check().is_err());
    // Both tags of one good piece are gone, so that piece is restored as well.
    let mut side = good.clone();
    side[HEADER + 16 * 40] ^= 1;
    side[second + 16 * 40] ^= 1;
    fs::write(&case.records, side)?;
    assert_eq!(
        case.check()?,
        Verdict::Undamaged {
            records_damaged: true
        }
    );
    case.repairs(2, false, |b| b[PIECE * 9] ^= 1)
}

#[test]
fn an_undamaged_archive_is_not_copied() -> Result<()> {
    let case = Case::new("a.zip", 100_000, Amount::Normal)?;
    case.refuses(Verdict::Undamaged {
        records_damaged: false,
    })
}

#[test]
fn records_never_bring_back_an_archive_from_before_an_edit() -> Result<()> {
    for name in ["a.qfold", "a.zip", "a.7z"] {
        let case = Case::new(name, 1 << 20, Amount::Strong)?;
        let mut edited = case.rename("new.bin")?;
        case.refuses(Verdict::OtherVersion)?;
        // Damage after the edit must not hide it.
        let middle = edited.len() / 2;
        edited[middle] ^= 1;
        fs::write(&case.archive, &edited)?;
        assert!(test(&case.archive, &Job::default()).is_err());
        assert!(case.unsure()?);
        // Another file of the same length.
        fs::write(&case.archive, Rng(8).bytes(case.original.len()))?;
        case.refuses(Verdict::OtherVersion)?;
    }
    Ok(())
}

#[test]
fn an_unknown_file_type_is_repaired_with_a_doubt() -> Result<()> {
    let mut case = Case::new("a.zip", 1 << 20, Amount::Strong)?;
    case.rename("new.bin")?;
    for name in ["a.bin", "a.docx", "a.zip.001"] {
        let path = case.dir.path().join(name);
        fs::rename(&case.archive, &path)?;
        case.archive = path;
        assert!(case.unsure()?);
    }
    Ok(())
}

// Both versions of the records, because the archive fits one piece of either.
#[test]
fn damage_that_the_test_does_not_notice_is_repaired_with_a_doubt() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = |name: &str| dir.path().join(name);
    let job = Job::default();
    fs::write(path("name.txt"), Rng(5).bytes(500))?;
    let archive = path("a.zip");
    create(&archive, &[path("name.txt")], &job)?;
    let original = fs::read(&archive)?;
    fs::write(path("1.qfr"), version_1(&original))?;
    recovery::create(&archive, &path("2.qfr"), &job)?;
    // Other programs compare this copy of the name with the one in the index.
    let mut local = original.clone();
    let at = local.windows(8).position(|w| w == b"name.txt").unwrap();
    local[at] ^= 1;
    let mut index = original.clone();
    let at = index.windows(8).rposition(|w| w == b"name.txt").unwrap();
    index[at] ^= 1;
    let longer = [&original[..], &[0; 512]].concat();
    for version in ["1", "2"] {
        let records = path(&format!("{version}.qfr"));
        for (i, broken) in [&local, &longer].into_iter().enumerate() {
            fs::write(&archive, broken)?;
            test(&archive, &job)?;
            let doubt = Verdict::Repairable {
                places: 1,
                pieces: 1,
                unsure: true,
            };
            let output = path(&format!("{version}{i}.zip"));
            let found = recovery::repair_copy(&archive, &records, &output, &job)?;
            assert_eq!(found, doubt, "{version} {i}");
            assert!(fs::read(output)? == original);
        }
        // A new name in the index is an edit.
        fs::write(&archive, &index)?;
        test(&archive, &job)?;
        let found = recovery::check(&archive, &records, &job)?;
        assert_eq!(found, Verdict::OtherVersion);
        // Content that the unchanged index contradicts is damage.
        let mut content = original.clone();
        content[300] ^= 1;
        fs::write(&archive, &content)?;
        let Verdict::Repairable { unsure: false, .. } = recovery::check(&archive, &records, &job)?
        else {
            panic!("version {version}")
        };
    }
    Ok(())
}

/// Version 1 records of a file of less than 1 MiB.
fn version_1(bytes: &[u8]) -> Vec<u8> {
    let hash = |parts: &[&[u8]]| Sha256::digest(parts.concat()).to_vec();
    let header = [&b"QFR1\r\n\x1a\n"[..], &(bytes.len() as u64).to_le_bytes()].concat();
    let record = [&hash(&[bytes])[..], bytes].concat();
    let stripe = hash(&[&header, &[0; 8], &record]);
    let root = hash(&[&header, &stripe]);
    [header, record, stripe, root].concat()
}

#[test]
fn the_promised_stretch_is_repaired_from_the_end_of_a_piece() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    for (i, (pieces, amount, share)) in [(128, Amount::Normal, 25), (78, Amount::Strong, 90)]
        .into_iter()
        .enumerate()
    {
        let path = |name: &str| dir.path().join(format!("{i}-{name}"));
        let (file, records, output) = (path("a.bin"), path("a.qfr"), path("fixed.bin"));
        let original = Rng(6).bytes(pieces * PIECE);
        fs::write(&file, &original)?;
        recovery::create_with(&file, &records, amount, &job)?;
        let mut broken = original.clone();
        flip(&mut broken[PIECE - 1..PIECE - 1 + original.len() * share / 1000]);
        fs::write(&file, &broken)?;
        recovery::repair(&file, &records, &output, &job)?;
        assert!(fs::read(&output)? == original);
    }
    Ok(())
}

#[test]
fn records_of_a_protected_archive_reveal_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("secret-name.txt");
    let word = b"a sentence that must stay private";
    fs::write(&source, word)?;
    let mut job = Job::default();
    job.set_password("correct horse".into())?;
    let archive = dir.path().join("a.qfold");
    create(&archive, &[source], &job)?;
    let records = dir.path().join("a.qfr");
    let open = Job::default();
    recovery::create(&archive, &records, &open)?;
    let side = fs::read(&records)?;
    for word in [&word[..], b"secret-name"] {
        assert!(!side.windows(word.len()).any(|w| w == word));
    }
    let original = fs::read(&archive)?;
    let mut broken = original.clone();
    let end = broken.len() - 5;
    broken[end] ^= 1;
    fs::write(&archive, &broken)?;
    let unsure = |job| match recovery::check(&archive, &records, job) {
        Ok(Verdict::Repairable { unsure, .. }) => unsure,
        other => panic!("{other:?}"),
    };
    // Even with the password: this is the index, which every edit changes.
    assert!(unsure(&open) && unsure(&job));
    let output = dir.path().join("fixed.qfold");
    recovery::repair(&archive, &records, &output, &open)?;
    assert!(fs::read(&output)? == original);
    test(&output, &job)?;
    Ok(())
}

#[test]
fn formats_without_checksums_are_repaired_with_a_doubt() -> Result<()> {
    let case = Case::new("a.tar", 1 << 20, Amount::Normal)?;
    let mut broken = case.original.clone();
    broken[100_000] ^= 1;
    fs::write(&case.archive, &broken)?;
    test(&case.archive, &Job::default())?;
    assert_eq!(
        case.check()?,
        Verdict::Repairable {
            places: 1,
            pieces: 1,
            unsure: true
        }
    );
    let output = case.output();
    recovery::repair(&case.archive, &case.records, &output, &Job::default())?;
    assert!(fs::read(output)? == case.original);
    Ok(())
}

#[test]
fn a_stored_version_1_file_still_repairs() -> Result<()> {
    let original = include_bytes!("fixtures/qfold/v6.qfold");
    let dir = tempfile::tempdir()?;
    let path = |name: &str| dir.path().join(name);
    let (archive, records, output) = (path("a.qfold"), path("a.qfr"), path("fixed.qfold"));
    fs::write(&records, include_bytes!("fixtures/recovery/v1.qfr"))?;
    let job = Job::default();
    fs::write(&archive, original)?;
    assert_eq!(
        recovery::check(&archive, &records, &job)?,
        Verdict::Undamaged {
            records_damaged: false
        }
    );
    assert!(recovery::repair(&archive, &records, &output, &job).is_err());
    let mut broken = original.to_vec();
    flip(&mut broken[20..90]);
    fs::write(&archive, &broken)?;
    assert_eq!(recovery::repair(&archive, &records, &output, &job)?, 1);
    assert!(fs::read(&output)? == original);
    Ok(())
}

#[test]
fn records_of_an_open_file_wait_to_be_published() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let records = dir.path().join("a.qfr");
    let entries = |dir: &Path| fs::read_dir(dir).map(Iterator::count);
    // A file that no path leads to.
    let mut file = tempfile::tempfile()?;
    std::io::Write::write_all(&mut file, &Rng(4).bytes(300_000))?;
    let job = Job::default();
    drop(recovery::create_from(
        &mut file,
        &records,
        Amount::Strong,
        &job,
    )?);
    assert_eq!(entries(dir.path())?, 0);
    let made = recovery::create_from(&mut file, &records, Amount::Strong, &job)?;
    assert!(!records.exists());
    let size = made.size();
    made.publish()?;
    assert_eq!(fs::metadata(&records)?.len(), size);
    assert_eq!(entries(dir.path())?, 1);
    assert!(recovery::create_from(&mut file, &records, Amount::Strong, &job).is_err());
    Ok(())
}

#[test]
fn empty_and_tiny_files_and_every_piece_border() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    for (i, len) in [0, 1, PIECE - 1, PIECE, PIECE + 1, 5 * PIECE + 7]
        .into_iter()
        .enumerate()
    {
        let path = |name: &str| dir.path().join(format!("{i}-{name}"));
        let (file, records, output) = (path("a.bin"), path("a.qfr"), path("fixed.bin"));
        let original = Rng(6).bytes(len);
        fs::write(&file, &original)?;
        recovery::create(&file, &records, &job)?;
        assert!(recovery::create(&file, &records, &job).is_err());
        let whole = Verdict::Undamaged {
            records_damaged: false,
        };
        assert_eq!(recovery::check(&file, &records, &job)?, whole);
        // At most five pieces, so that even all of them can be lost.
        fs::write(&file, &original[..len.saturating_sub(3 * PIECE)])?;
        if len > 0 {
            recovery::repair(&file, &records, &output, &job)?;
            assert!(fs::read(&output)? == original);
        }
        fs::write(&file, [&original[..], b"more"].concat())?;
        let output = path("shorter.bin");
        assert_eq!(recovery::repair(&file, &records, &output, &job)?, 1);
        assert!(fs::read(&output)? == original);
    }
    Ok(())
}

#[test]
fn limits_and_cancellation_leave_nothing_behind() -> Result<()> {
    let case = Case::new("a.zip", 200_000, Amount::Normal)?;
    let mut broken = case.original.clone();
    broken[5000] ^= 1;
    fs::write(&case.archive, broken)?;
    let mut small = Job::default();
    small.options.max_bytes = case.original.len() as u64 - 1;
    let cancelled = Job::default();
    cancelled.cancel();
    let before = fs::read_dir(case.dir.path())?.count();
    let output = case.output();
    for job in [&small, &cancelled] {
        assert!(recovery::check(&case.archive, &case.records, job).is_err());
        assert!(recovery::repair(&case.archive, &case.records, &output, job).is_err());
        let records = case.dir.path().join("new.qfr");
        assert!(recovery::create(&case.archive, &records, job).is_err());
    }
    assert_eq!(fs::read_dir(case.dir.path())?.count(), before);
    Ok(())
}

// Whatever the records say, a published file is the original.
#[test]
fn random_damage_to_both_files_never_publishes_a_wrong_copy() -> Result<()> {
    let case = Case::new("a.zip", 60_000, Amount::Strong)?;
    let side = fs::read(&case.records)?;
    let mut rng = Rng(2024);
    let mut repaired = 0;
    for _ in 0..40 {
        let mut broken = [case.original.clone(), side.clone()];
        for bytes in &mut broken {
            for _ in 0..rng.below(8) {
                let start = rng.below(bytes.len());
                let end = (start + 1 + rng.below(3000)).min(bytes.len());
                match rng.below(5) {
                    0 => bytes[start..end].fill(0),
                    1 => bytes.truncate(end.max(100)),
                    _ => flip(&mut bytes[start..end]),
                }
            }
        }
        fs::write(&case.archive, &broken[0])?;
        fs::write(&case.records, &broken[1])?;
        let output = case.output();
        if recovery::repair(&case.archive, &case.records, &output, &Job::default()).is_ok() {
            assert!(fs::read(&output)? == case.original);
            fs::remove_file(output)?;
            repaired += 1;
        }
        assert!(!case.output().exists());
    }
    assert!((5..40).contains(&repaired), "{repaired}");
    Ok(())
}
