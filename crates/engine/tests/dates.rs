//! File dates at the edges of what formats and systems can hold.
use anyhow::{Context, Result};
use quarkfold_engine::{Edits, Job, create, edit, extract, extract_member, list, test};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, NtTime};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DATA: &[u8] = b"content";
/// Seconds from 1601, where Windows dates begin, to 1970.
const SINCE_1601: u64 = 11_644_473_600;
const YEAR_9999: u64 = 253_402_300_799;

fn at(seconds: i64) -> SystemTime {
    let distance = Duration::from_secs(seconds.unsigned_abs());
    if seconds < 0 {
        UNIX_EPOCH - distance
    } else {
        UNIX_EPOCH + distance
    }
}

/// Restore a folder "sub" with a file "sub/file" and return the file's date.
fn restore(archive: &Path) -> Result<SystemTime> {
    let job = Job::default();
    assert_eq!(list(archive, &job)?.len(), 2);
    test(archive, &job)?;
    let dir = tempfile::tempdir()?;
    let output = dir.path().join("out");
    extract(archive, &output, &job)?;
    let file = output.join("sub/file");
    assert_eq!(fs::read(&file)?, DATA);
    let member = dir.path().join("member");
    extract_member(archive, &member, "sub/file", DATA.len() as u64, &job)?;
    assert_eq!(fs::read(member.join("sub/file"))?, DATA);
    Ok(fs::metadata(file)?.modified()?)
}

#[test]
fn tar_dates_beyond_every_clock_still_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("dates.tar");
    for seconds in [
        0,
        1_700_000_000,
        YEAR_9999,
        YEAR_9999 + 1,
        1 << 40,
        1 << 62,
        i64::MAX as u64,
        1 << 63,
        u64::MAX,
    ] {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_mtime(seconds);
        header.set_mode(0o755);
        header.set_size(0);
        header.set_entry_type(tar::EntryType::Directory);
        builder.append_data(&mut header, "sub", std::io::empty())?;
        header.set_size(DATA.len() as u64);
        header.set_entry_type(tar::EntryType::Regular);
        builder.append_data(&mut header, "sub/file", DATA)?;
        fs::write(&archive, builder.into_inner()?)?;
        let date = restore(&archive).with_context(|| format!("date {seconds}"))?;
        if seconds <= 1_700_000_000 {
            assert_eq!(date, at(seconds as i64));
        }
    }
    Ok(())
}

#[test]
fn seven_zip_dates_beyond_every_clock_still_restore() -> Result<()> {
    const TICKS: u64 = 10_000_000;
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("dates.7z");
    let recent = (SINCE_1601 + 1_700_000_000) * TICKS + 5 * TICKS / 10;
    for ticks in [
        0,
        1,
        recent,
        (SINCE_1601 + YEAR_9999) * TICKS,
        i64::MAX as u64,
        1 << 63,
        u64::MAX,
    ] {
        let mut writer = ArchiveWriter::create(&archive)?;
        for mut entry in [
            ArchiveEntry::new_directory("sub"),
            ArchiveEntry::new_file("sub/file"),
        ] {
            entry.has_last_modified_date = true;
            entry.last_modified_date = NtTime::new(ticks);
            let data = (!entry.is_directory).then_some(DATA);
            writer.push_archive_entry(entry, data)?;
        }
        writer.finish()?;
        let date = restore(&archive).with_context(|| format!("date {ticks}"))?;
        if ticks == recent {
            assert_eq!(date, at(1_700_000_000) + Duration::from_millis(500));
        }
    }
    Ok(())
}

/// The stored dates of an indexed archive, after changing all of them if asked.
fn dates(archive: &Path, change: Option<i64>) -> Result<Vec<i64>> {
    const FOOTER: usize = 56;
    let mut bytes = fs::read(archive)?;
    let footer = bytes.split_off(bytes.len() - FOOTER);
    let packed = u64::from_le_bytes(footer[..8].try_into()?) as usize;
    let raw = u64::from_le_bytes(footer[8..16].try_into()?) as usize;
    let directory = bytes.split_off(bytes.len() - packed);
    let mut directory = zstd::bulk::decompress(&directory, raw)?;
    let count = u32::from_le_bytes(directory[..4].try_into()?);
    let mut dates = Vec::new();
    let mut at = 4;
    for _ in 0..count {
        let date = &mut directory[at + 9..at + 17];
        if let Some(seconds) = change {
            date.copy_from_slice(&seconds.to_le_bytes());
        }
        dates.push(i64::from_le_bytes(date.try_into()?));
        let name = u16::from_le_bytes(directory[at + 25..at + 27].try_into()?);
        at += 27 + usize::from(name);
    }
    if change.is_some() {
        let directory = zstd::bulk::compress(&directory, 5)?;
        bytes.extend(&directory);
        bytes.extend((directory.len() as u64).to_le_bytes());
        bytes.extend((raw as u64).to_le_bytes());
        bytes.extend(Sha256::digest(&directory));
        bytes.extend(&footer[48..]);
        fs::write(archive, bytes)?;
    }
    Ok(dates)
}

// 0.15.1 and earlier could store the first moment of 1601, which Windows
// refuses to set again.
#[test]
fn qfold_archives_dated_1601_can_be_restored_and_repaired() -> Result<()> {
    const FIRST: i64 = -(SINCE_1601 as i64);
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("sub");
    // Two blocks, more than 32 folders and even more files use the parallel paths.
    let mut noise = Vec::new();
    for i in 0..300_000u32 {
        noise.extend(&Sha256::digest(i.to_le_bytes())[..20]);
    }
    for i in 0..40 {
        let folder = source.join(i.to_string());
        fs::create_dir_all(&folder)?;
        for (name, part) in ["a", "b"].iter().zip(noise[i * 150_000..].chunks(75_000)) {
            fs::write(folder.join(name), part)?;
        }
    }
    let archive = dir.path().join("old.qfold");
    create(&archive, std::slice::from_ref(&source), &Job::default())?;
    for seconds in [FIRST, YEAR_9999 as i64] {
        dates(&archive, Some(seconds))?;
        for threads in [1, 4] {
            let mut job = Job::default();
            job.options.threads = threads;
            let output = dir.path().join(format!("out-{seconds}-{threads}"));
            extract(&archive, &output, &job)?;
            for i in 0..40 {
                let folder = output.join("sub").join(i.to_string());
                let mut paths = vec![folder.clone()];
                for (name, part) in ["a", "b"].iter().zip(noise[i * 150_000..].chunks(75_000)) {
                    let file = folder.join(name);
                    assert!(fs::read(&file)? == part);
                    paths.push(file);
                }
                if cfg!(windows) {
                    // One step of the Windows clock after the refused date.
                    let step = Duration::from_nanos(if seconds == FIRST { 100 } else { 0 });
                    for path in paths {
                        assert_eq!(fs::metadata(path)?.modified()?, at(seconds) + step);
                    }
                }
            }
        }
    }
    // An edit stores the next second, which released versions can restore.
    dates(&archive, Some(FIRST))?;
    for changes in [
        Edits {
            rename: vec![("sub/1".into(), "sub/one".into())],
            ..Default::default()
        },
        Edits {
            remove: vec!["sub/1".into()],
            recompress: true,
            ..Default::default()
        },
    ] {
        let edited = dir.path().join("edited.qfold");
        edit(&archive, &edited, &changes, &Job::default())?;
        if !changes.recompress || cfg!(windows) {
            assert!(dates(&edited, None)?.iter().all(|&date| date == FIRST + 1));
        }
        extract(&edited, &dir.path().join("edited"), &Job::default())?;
        fs::remove_dir_all(dir.path().join("edited"))?;
        fs::remove_file(edited)?;
    }
    Ok(())
}

#[test]
fn files_with_unusual_dates_survive_every_format() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("sub");
    let file = source.join("file");
    fs::create_dir(&source)?;
    fs::write(&file, DATA)?;
    for seconds in [
        1 - SINCE_1601 as i64,
        -315_619_200,
        0,
        1_700_000_000,
        32_472_144_000,
        568_971_820_800,
    ] {
        for path in [&file, &source] {
            let times = fs::FileTimes::new().set_modified(at(seconds));
            let set = fs::set_times(path, times);
            assert!(set.is_ok() || !cfg!(windows), "{seconds}: {set:?}");
        }
        let stored = fs::metadata(&file)?.modified()?;
        if cfg!(windows) {
            assert_eq!(stored, at(seconds));
        } else if stored != at(seconds) {
            // Not every file system can hold this date.
            continue;
        }
        for (extension, first, last) in [
            ("qfold", i64::MIN, YEAR_9999 as i64),
            ("7z", i64::MIN, i64::MAX),
            ("tar", i64::MIN, i64::MAX),
            ("tar.gz", i64::MIN, i64::MAX),
            ("zip", 315_532_800, 4_354_819_198),
        ] {
            // The tar crate checks for an overflow here in debug builds.
            let debug = cfg!(all(windows, debug_assertions));
            if extension.starts_with("tar") && seconds < 0 && debug {
                continue;
            }
            let archive = dir.path().join(format!("{seconds}.{extension}"));
            create(&archive, std::slice::from_ref(&source), &Job::default())?;
            assert_eq!(
                restore(&archive).with_context(|| format!("{extension} {seconds}"))?,
                at(seconds.clamp(first, last)),
                "{extension} {seconds}"
            );
            if extension == "tar" && seconds < 0 {
                // Other programs know only this form of a negative number.
                let field = &fs::read(&archive)?[136..148];
                assert_eq!(field[..4], [0xff; 4]);
                assert_eq!(field[4..], seconds.to_be_bytes());
            }
        }
    }
    Ok(())
}
