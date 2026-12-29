//! RAR archives that RAR 7.30 made: dates, passwords, several parts and threads. The files are
//! those of vendor/rar-reader/tests/fixtures/quarkfold.
use anyhow::Result;
use quarkfold_engine::{
    Format, Job, PasswordRejected, PasswordRequired, extract, extract_member, list, read_member,
    repack, test,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[path = "../../../vendor/rar-reader/tests/made/mod.rs"]
#[allow(dead_code)]
mod made;

/// 2021-07-01 12:34:56.1234567 UTC. Each item is a second later than the one before.
const START: Duration = Duration::new(1_625_142_896, 123_456_700);
const FILES: [(&str, u64, u32); 5] = [
    ("words.txt", 20000, 0xbcaf_387d),
    ("noise.bin", 5001, 0x2e52_0e69),
    ("folder/note.txt", 777, 0x7391_d171),
    ("folder/inner/empty.txt", 0, 0),
    ("folder/inner/last.txt", 3000, 0x42b2_cfff),
];
const FOLDERS: [&str; 2] = ["folder/inner", "folder"];
/// Archives, how many parts they have, and whether files and names are encrypted.
const ARCHIVES: [(&str, usize, bool, bool); 6] = [
    ("split.part1.rar", 3, false, false),
    ("solid.rar", 1, false, false),
    ("locked.rar", 1, true, false),
    ("locked-names.rar", 1, true, true),
    ("locked-split.part1.rar", 3, true, false),
    ("locked-stored.part1.rar", 5, true, true),
];

fn fixture(name: &str) -> PathBuf {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rar-reader");
    vendor.join("tests/fixtures/quarkfold").join(name)
}

fn job(threads: usize, password: Option<&str>) -> Result<Job> {
    let mut job = Job::default();
    job.options.threads = threads;
    if let Some(password) = password {
        job.set_password(password.into())?;
    }
    Ok(job)
}

fn modified(path: &Path) -> Result<SystemTime> {
    Ok(fs::metadata(path)?.modified()?)
}

#[test]
fn contents_and_dates_are_restored() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for (name, parts, ..) in ARCHIVES {
        let archive = fixture(name);
        for threads in [1, 4] {
            let job = job(threads, Some("abc"))?;
            assert_eq!(list(&archive, &job)?.len(), 7, "{name}");
            let summary = test(&archive, &job)?;
            assert_eq!((summary.count, summary.bytes), (7, 28778), "{name}");
            let sizes = (1..=parts).map(|i| {
                let part = name.replace("part1", &format!("part{i}"));
                fs::metadata(fixture(&part)).map(|m| m.len())
            });
            assert_eq!(summary.packed, sizes.sum::<std::io::Result<u64>>()?);
            let out = dir.path().join(format!("{name} {threads}"));
            assert_eq!(extract(&archive, &out, &job)?, summary, "{name}");
            let names = FILES.iter().map(|f| f.0).chain(FOLDERS);
            for (i, path) in names.enumerate() {
                let date = UNIX_EPOCH + START + Duration::from_secs(i as u64);
                assert_eq!(modified(&out.join(path))?, date, "{path} in {name}");
            }
            for (path, size, sum) in FILES {
                let data = fs::read(out.join(path))?;
                assert_eq!((data.len() as u64, crc32fast::hash(&data)), (size, sum));
            }
        }
        for (path, size, sum) in FILES {
            let job = job(4, Some("abc"))?;
            let data = read_member(&archive, path, size, size, &job)?;
            assert_eq!(crc32fast::hash(&data), sum, "{path} in {name}");
            let out = dir.path().join("member");
            extract_member(&archive, &out, path, size, &job)?;
            assert!(fs::read(out.join(path))? == data);
            fs::remove_dir_all(out)?;
        }
    }
    Ok(())
}

#[test]
fn missing_and_wrong_passwords_are_told_apart_and_leave_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("out");
    for (name, _, encrypted, names) in ARCHIVES {
        let archive = fixture(name);
        let (none, wrong) = (job(1, None)?, job(1, Some("abd"))?);
        if !encrypted {
            // A password that nobody needs does no harm.
            test(&archive, &wrong)?;
            continue;
        }
        if names {
            assert!(list(&archive, &none).unwrap_err().is::<PasswordRequired>());
            assert!(list(&archive, &wrong).unwrap_err().is::<PasswordRejected>());
        } else {
            assert_eq!(list(&archive, &none)?.len(), 7);
        }
        let results = |job: &Job| {
            [
                test(&archive, job),
                extract(&archive, &out, job),
                extract_member(&archive, &out, "words.txt", 20000, job),
                read_member(&archive, "words.txt", 20000, 20000, job).map(|_| unreachable!()),
            ]
            .map(|result| result.unwrap_err())
        };
        for error in results(&none) {
            assert!(error.is::<PasswordRequired>(), "{name}: {error:#}");
        }
        for error in results(&wrong) {
            assert!(error.is::<PasswordRejected>(), "{name}: {error:#}");
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 0, "{name}");
    }
    Ok(())
}

#[test]
fn missing_and_later_parts_are_named() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let part = |i| format!("split.part{i}.rar");
    for i in [1, 2] {
        fs::copy(fixture(&part(i)), dir.path().join(part(i)))?;
    }
    let out = dir.path().join("out");
    for (i, message) in [
        (1, "A part of this archive is missing: "),
        (2, "Open the first part of this RAR archive instead"),
    ] {
        let archive = dir.path().join(part(i));
        let error = extract(&archive, &out, &Job::default()).unwrap_err();
        let error = error.to_string();
        assert!(error.starts_with(message), "{error}");
        assert_eq!(i == 1, error.ends_with(&part(3)), "{error}");
    }
    // A part of another set.
    let stranger = fixture("locked-split.part3.rar");
    fs::copy(stranger, dir.path().join(part(3)))?;
    assert!(extract(&dir.path().join(part(1)), &out, &Job::default()).is_err());
    assert!(!out.exists());
    Ok(())
}

/// One downloaded part is enough to mark the files.
#[cfg(windows)]
#[test]
fn the_download_mark_of_any_part_counts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for i in 1..=3 {
        let part = format!("split.part{i}.rar");
        fs::copy(fixture(&part), dir.path().join(part))?;
    }
    let mark = |path: &Path| PathBuf::from(format!("{}:Zone.Identifier", path.display()));
    let archive = dir.path().join("split.part1.rar");
    let out = dir.path().join("clean");
    extract(&archive, &out, &Job::default())?;
    assert!(fs::read(mark(&out.join("words.txt"))).is_err());
    let second = dir.path().join("split.part2.rar");
    fs::write(mark(&second), b"[ZoneTransfer]\r\nZoneId=3\r\n")?;
    let out = dir.path().join("marked");
    extract(&archive, &out, &Job::default())?;
    let written = fs::read(mark(&out.join("words.txt")))?;
    assert_eq!(written, b"[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok(())
}

#[test]
fn damage_leaves_nothing_behind() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("damaged.rar");
    for name in ["solid.rar", "locked.rar"] {
        let good = fs::read(fixture(name))?;
        for at in [good.len() / 3, good.len() / 2, good.len() - 2000] {
            let mut bytes = good.clone();
            bytes[at] ^= 1;
            fs::write(&archive, bytes)?;
            for threads in [1, 4] {
                let job = job(threads, Some("abc"))?;
                let error = test(&archive, &job).unwrap_err();
                assert!(!error.is::<PasswordRejected>(), "{name} {at}: {error:#}");
                let error = extract(&archive, &dir.path().join("out"), &job).unwrap_err();
                assert!(format!("{error:#}").starts_with("Reading "), "{error:#}");
                assert_eq!(fs::read_dir(dir.path())?.count(), 1, "{name} {at}");
            }
        }
    }
    Ok(())
}

#[test]
fn protected_archives_and_sets_can_be_repacked() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for (name, _, _, names) in ARCHIVES {
        let job = job(2, Some("abc"))?;
        let new = repack(&fixture(name), Format::Zip, &job)?;
        let hidden = new.lost.iter().any(|l| l.starts_with("Hidden file names"));
        assert_eq!(hidden, names, "{name}: {:?}", new.lost);
        let new = repack(&fixture(name), Format::Seven, &job)?;
        assert!(
            !new.lost.iter().any(|l| l.contains("dates")),
            "{:?}",
            new.lost
        );
        let archive = dir.path().join(format!("{name}.7z"));
        new.save(&archive, &job)?;
        let out = dir.path().join(name);
        extract(&archive, &out, &job)?;
        for (i, (path, _, sum)) in FILES.into_iter().enumerate() {
            let date = UNIX_EPOCH + START + Duration::from_secs(i as u64);
            assert_eq!(crc32fast::hash(&fs::read(out.join(path))?), sum);
            assert_eq!(modified(&out.join(path))?, date);
        }
    }
    Ok(())
}

/// An archive cut off between two files has no end. Its first files can still be listed.
#[test]
fn archives_without_an_end_are_damaged() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let good = fs::read(fixture("solid.rar"))?;
    let reader = rar_reader::Archive::open_path(fixture("solid.rar"), Default::default())?;
    assert!(reader.is_complete());
    // Eight bytes are left for the end.
    let archive = dir.path().join("cut.rar");
    fs::write(&archive, &good[..good.len() - 8])?;
    let job = Job::default();
    assert_eq!(list(&archive, &job)?.len(), 7);
    for error in [
        test(&archive, &job).unwrap_err(),
        extract(&archive, &dir.path().join("out"), &job).unwrap_err(),
    ] {
        assert_eq!(error.to_string(), "the RAR archive ends early");
    }
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    let (name, size, sum) = FILES[0];
    let data = read_member(&archive, name, size, size, &job)?;
    assert_eq!(crc32fast::hash(&data), sum);
    Ok(())
}

/// A solid stream can hold data that belongs to no file of ours.
#[test]
fn unwanted_entries_of_a_solid_stream_are_harmless() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("made.rar");
    // Large enough for several threads.
    let large = made::Entry::long("large", 10_000);
    let mut folder = made::Entry::new("folder", 0, made::Block::first().end(true));
    (folder.solid, folder.folder) = (true, true);
    let mut last = made::Entry::long("last", 10_000);
    last.solid = true;
    let size = last.size as u64;
    for damaged in [false, true] {
        if damaged {
            // The checksum in the header of its block.
            folder.data[1] ^= 1;
        }
        let entries = [large.clone(), folder.clone(), last.clone()];
        fs::write(&archive, made::archive(true, &entries))?;
        for threads in [1, 4] {
            let mut job = job(threads, None)?;
            job.track_items();
            let results = [
                test(&archive, &job).map(|s| s.bytes),
                read_member(&archive, "last", size, size, &job).map(|d| 2 * d.len() as u64),
            ];
            for result in results {
                match result {
                    Ok(bytes) => assert!(!damaged && bytes == 2 * size),
                    Err(e) => assert!(damaged, "{threads}: {e:#}"),
                }
            }
        }
    }
    Ok(())
}

/// A RAR 4 archive with one stored file.
fn old(name: &str, data: &[u8], date: u32) -> Vec<u8> {
    old_part(name, data, date, 0, 0)
}

/// The same with the flags of its first and its last header.
fn old_part(name: &str, data: &[u8], date: u32, main: u16, end: u16) -> Vec<u8> {
    let block = |kind: u8, flags: u16, body: &[u8]| {
        let mut block = vec![kind];
        block.extend(flags.to_le_bytes());
        block.extend((7 + body.len() as u16).to_le_bytes());
        block.extend(body);
        let sum = crc32fast::hash(&block) as u16;
        [&sum.to_le_bytes()[..], &block].concat()
    };
    let size = (data.len() as u32).to_le_bytes();
    let mut file = [size, size].concat();
    file.push(2);
    file.extend(crc32fast::hash(data).to_le_bytes());
    file.extend(date.to_le_bytes());
    file.extend([29, 0x30]);
    file.extend((name.len() as u16).to_le_bytes());
    file.extend(0x20u32.to_le_bytes());
    file.extend(name.as_bytes());
    [
        &b"Rar!\x1a\x07\0"[..],
        &block(0x73, main, &[0; 6]),
        &block(0x74, 0x8000, &file),
        data,
        &block(0x7b, end, &[]),
    ]
    .concat()
}

/// The parts meet between two files, so only the end of the first tells of the second.
#[test]
fn rar4_sets_name_a_missing_part() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let [first, second] = [1, 2].map(|i| dir.path().join(format!("set.part{i}.rar")));
    fs::write(&first, old_part("one", b"first", 0, 0x111, 0x4001))?;
    let job = Job::default();
    for error in [
        list(&first, &job).map(drop).unwrap_err(),
        test(&first, &job).map(drop).unwrap_err(),
    ] {
        let error = error.to_string();
        assert!(error.starts_with("A part of this archive is missing: "));
        assert!(error.ends_with("set.part2.rar"), "{error}");
    }
    fs::write(&second, old_part("two", b"second", 0, 0x11, 0x4000))?;
    assert_eq!(test(&first, &job)?.count, 2);
    Ok(())
}

#[test]
fn rar4_dates_are_in_local_time() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("old.rar");
    // 2019-01-15 and 2019-07-15 12:30:40
    for (month, utc) in [(1u32, 1_547_555_440i64), (7, 1_563_193_840)] {
        let date = 39 << 25 | month << 21 | 15 << 16 | 12 << 11 | 30 << 5 | 20;
        fs::write(&archive, old("file", b"content", date))?;
        let reader = rar_reader::Archive::open_path(&archive, Default::default())?;
        let stored = reader.entries()[0].modified.unwrap();
        assert_eq!(stored.unix_seconds(), utc);
        let out = dir.path().join(format!("out{month}"));
        extract(&archive, &out, &Job::default())?;
        let found = modified(&out.join("file"))?.duration_since(UNIX_EPOCH)?;
        assert_eq!(Some(found.as_secs() as i64), stored.moment());
    }
    // No date at all.
    fs::write(&archive, old("file", b"content", 0))?;
    let out = dir.path().join("undated");
    extract(&archive, &out, &Job::default())?;
    let age = modified(&out.join("file"))?.elapsed().unwrap_or_default();
    assert!(age < Duration::from_secs(600), "{age:?}");
    Ok(())
}
