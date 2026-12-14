use quarkfold_engine::*;
use std::{fs, io::Write, path::Path};

fn sample(root: &Path) -> anyhow::Result<std::path::PathBuf> {
    let base = root.join("sample");
    fs::create_dir_all(base.join("empty"))?;
    fs::write(base.join("zero"), [])?;
    fs::write(base.join("سفر ☀.txt"), "Hello archives\n".repeat(10000))?;
    let mut seed = 13u32;
    let random: Vec<_> = (0..140000)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    fs::write(base.join("noise"), random)?;
    Ok(base)
}
#[test]
fn auto_selects_from_content_and_respects_limits() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let base = sample(temp.path())?;
    let mut job = Job::default();
    for name in ["empty", "zero", "noise"] {
        assert_eq!(recommend(&[base.join(name)], &job)?.format, Format::Zip);
    }
    // Give repetitive data a misleading suffix.
    let data = base.join("video.mp4");
    fs::write(&data, vec![42; 2 << 20])?;
    for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
        job.options.preset = preset;
        let inputs = std::slice::from_ref(&data);
        let choice = recommend(inputs, &job)?;
        assert_eq!(choice.sampled, 256 << 10);
        if preset == Preset::Fast {
            assert_eq!(choice.format, Format::Lz4);
        }
        let out = temp
            .path()
            .join(format!("{preset:?}.{}", choice.format.ext()));
        let summary = create(&out, inputs, &job)?;
        assert_eq!(summary, test(&out, &job)?);
        assert!(summary.packed < summary.bytes / 10);
    }
    job.options.max_bytes = 100;
    assert!(recommend(std::slice::from_ref(&base), &job).is_err());
    job.cancel();
    assert!(recommend(&[base.join("zero")], &job).is_err());
    Ok(())
}
fn round_trip(format: Format) -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let base = sample(temp.path())?;
    let output = base.with_extension(format.ext());
    let dest = temp.path().join("out");
    let mut job = Job::default();
    job.options.threads = 2;
    job.track_items();
    let s = create(&output, std::slice::from_ref(&base), &job)?;
    assert_eq!(job.progress().unwrap().archive_bytes, Some(s.packed));
    let entries = list(&output, &job)?;
    assert_eq!(job.progress().unwrap().archive_bytes, None);
    assert_eq!(entries.len(), 5);
    assert_eq!(test(&output, &job)?, s);
    job.options.max_bytes = 32;
    assert!(extract(&output, &dest, &job).is_err());
    assert!(!dest.exists());
    job.options.max_bytes = 256 << 30;
    assert_eq!(extract(&output, &dest, &job)?, s);
    let progress = job.progress().unwrap();
    assert_eq!(job.done.load(std::sync::atomic::Ordering::Relaxed), s.bytes);
    if matches!(format, Format::Zip | Format::Seven | Format::Qf) {
        assert_eq!(
            job.total.load(std::sync::atomic::Ordering::Relaxed),
            s.bytes
        );
        assert_eq!(progress.items, entries.len());
        assert_eq!(progress.stream, None);
    } else {
        assert_eq!(progress.stream, Some((s.packed, s.packed)));
    }
    assert!(dest.join("sample/empty").is_dir());
    for name in ["zero", "سفر ☀.txt", "noise"] {
        assert_eq!(
            fs::read(base.join(name))?,
            fs::read(dest.join("sample").join(name))?
        );
    }
    assert!(extract(&output, &dest, &job).is_err());
    assert!(create(&output, &[base], &job).is_err());
    Ok(())
}
macro_rules! check {
    ($($name:ident:$format:ident),*)=>{$(
        #[test] fn $name()->anyhow::Result<()>{round_trip(Format::$format)}
    )*};
}
check!(zip_format:Zip,zstd:Zstd,seven:Seven,gzip:Gzip,lz4:Lz4,brotli:Brotli,
    bzip:Bzip2,xz:Xz,lzma:Lzma,lzip:Lzip,snappy:Snappy,tar_format:Tar,qf:Qf);

#[test]
fn qf_numeric_rows_and_corruption() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("events.log");
    let packed = tmp.path().join("events.qfold");
    let dest = tmp.path().join("unpacked");
    let job = Job::default();
    let mut stream = Vec::new();
    for i in 0u64..28000 {
        let x = (i * 593 * (1 + i)) % 999_999;
        write!(
            &mut stream,
            "دورة={i:08} start={x} stop={} value=-{}.04\r\n",
            x + 43,
            28000 - i
        )?;
    }
    stream.extend_from_slice(b"final partial row 01234567890123456789");
    fs::write(&source, &stream)?;
    let summary = create(&packed, &[source], &job)?;
    let bytes = fs::read(&packed)?;
    let old = tmp.path().join("events.qf");
    assert!(Format::detect(&old).is_err());
    fs::write(&old, b"unrelated application file")?;
    assert!(Format::detect(&old).is_err());
    fs::write(&old, &bytes)?;
    assert_eq!(test(&old, &job)?, summary);
    assert_eq!(&bytes[..8], b"QFAR\r\n\x1a\x05");
    assert_eq!(bytes[8], 1, "custom predictor did not win the first block");
    assert_eq!(extract(&packed, &dest, &job)?, summary);
    assert_eq!(fs::read(dest.join("events.log"))?, stream);
    let bad_dest = tmp.path().join("partial");
    for i in [0, 7, 8, 12, 16, 17, 21, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[i] ^= 0xff;
        fs::write(&packed, bad)?;
        assert!(
            extract(&packed, &bad_dest, &job).is_err(),
            "accepted change at {i}"
        );
        assert!(!bad_dest.exists());
    }
    fs::write(&packed, &bytes[..bytes.len() - 1])?;
    assert!(test(&packed, &job).is_err());
    let mut trailing = bytes;
    trailing.push(1);
    fs::write(&packed, trailing)?;
    assert!(test(&packed, &job).is_err());
    Ok(())
}

#[test]
fn traversal_and_collisions() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("bad.zip");
    let dest = temp.path().join("out");
    for names in [
        vec!["../escape"],
        vec!["C:/escape"],
        vec!["a\\..\\b"],
        vec!["NUL.txt"],
        vec!["file:stream"],
        vec!["a/.. /file"],
        vec!["a", "A"],
        vec!["file", "file/sub"],
    ] {
        let mut zip = zip::ZipWriter::new(fs::File::create(&path)?);
        for name in names {
            zip.start_file(name, zip::write::SimpleFileOptions::default())?;
            zip.write_all(b"bad")?;
        }
        zip.finish()?;
        assert!(extract(&path, &dest, &Job::default()).is_err());
        assert!(!dest.exists() && !temp.path().join("escape").exists());
    }
    Ok(())
}

#[test]
fn corrupt_data_and_cleanup() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let base = sample(temp.path())?;
    let job = Job::default();
    let output = temp.path().join("bad.zip");
    let noise = fs::read(base.join("noise"))?;
    create(&output, &[base.join("noise")], &job)?;
    let mut bytes = fs::read(&output)?;
    let pos = bytes
        .windows(32)
        .position(|v| v == &noise[..32])
        .expect("noise stored without compression");
    bytes[pos] ^= 42;
    fs::write(&output, bytes)?;
    assert!(test(&output, &job).is_err());
    for ext in ["tar", "tar.gz", "tar.zst", "tar.br", "tar.lz4"] {
        let path = base.with_extension(ext);
        let s = create(&path, std::slice::from_ref(&base), &job)?;
        fs::OpenOptions::new()
            .write(true)
            .open(&path)?
            .set_len(s.packed / 2)?;
        assert!(test(&path, &job).is_err(), "{ext}");
    }
    assert!(create(&base.join("nested.zip"), std::slice::from_ref(&base), &job).is_err());
    job.cancel();
    let cancelled = temp.path().join("cancel.zip");
    assert!(create(&cancelled, &[base], &job).is_err());
    assert!(!cancelled.exists());
    Ok(())
}

#[test]
fn multithreaded_zstd() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("large");
    fs::write(&path, vec![12; 10 << 20])?;
    let output = path.with_extension("tar.zst");
    let mut job = Job::default();
    job.options.threads = 2;
    assert_eq!(create(&output, &[path], &job)?, test(&output, &job)?);
    Ok(())
}

#[test]
fn save_verified_winner_is_a_snapshot() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("data.txt");
    let original = "test file".repeat(700);
    fs::write(&input, &original)?;
    let job = Job::default();
    let (results, winner) = compare_and_keep(std::slice::from_ref(&input), &job)?;
    assert_eq!(results.len(), Format::BENCH.len());
    let smallest = results.iter().min_by_key(|m| m.summary.packed).unwrap();
    assert_eq!(winner.smallest(), smallest.format);
    fs::write(&input, "changed after the comparison")?;
    let dest = dir.path().join(format!("best.{}", winner.smallest().ext()));
    let cancelled = Job::default();
    cancelled.cancel();
    assert!(winner.save(&dest, &cancelled).is_err());
    assert!(!dest.exists());
    assert!(winner.save(&dir.path().join("bad.rar"), &job).is_err());
    assert_eq!(winner.save(&dest, &job)?, smallest.summary);
    assert!(winner.save(&dest, &job).is_err());
    let zip = dir.path().join("share.zip");
    let shared = winner.save(&zip, &job)?;
    assert_eq!(
        shared.packed - smallest.summary.packed,
        winner.zip_extra_bytes()
    );
    let share_dir = dir.path().join("shared");
    extract(&zip, &share_dir, &job)?;
    assert_eq!(fs::read_to_string(share_dir.join("data.txt"))?, original);
    drop(winner);
    let output = dir.path().join("restored");
    extract(&dest, &output, &job)?;
    assert_eq!(fs::read_to_string(output.join("data.txt"))?, original);
    Ok(())
}
