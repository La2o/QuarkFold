use anyhow::Result;
use quarkfold_engine::*;
use std::fs;

fn indexed() -> Job {
    let mut job = Job::default();
    job.options.qfold_mode = QfoldMode::Indexed;
    job
}

fn noise(n: usize) -> Vec<u8> {
    let mut seed = 131u32;
    (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect()
}

#[test]
fn indexed_restore_follows_both_kinds_of_references_without_exposing_sources() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("versions");
    let sub = root.join("later");
    fs::create_dir_all(sub.join("empty"))?;
    let data = noise(5 << 20);
    fs::write(root.join("a"), &data)?;
    fs::write(root.join("b"), &data[..2500])?;
    fs::write(sub.join("same"), &data)?;
    fs::write(sub.join("small"), &data[..2500])?;
    let changed = [&b"inserted bytes"[..], &data[7..]].concat();
    fs::write(sub.join("مجلد"), &changed)?;
    fs::write(sub.join("zero"), [])?;
    let archive = dir.path().join("a.qfold");
    let summary = create(&archive, &[root], &indexed())?;
    assert!(summary.packed < 6 << 20);
    assert!(is_indexed(&archive));
    assert_eq!(fs::read(&archive)?[7], 5);
    for threads in [1, 4] {
        let mut job = Job::default();
        job.options.threads = threads;
        assert_eq!(test(&archive, &job)?, summary);
        assert_eq!(list(&archive, &job)?.len(), summary.count);
        let out = dir.path().join(format!("full-{threads}"));
        assert_eq!(extract(&archive, &out, &job)?, summary);
        assert_eq!(fs::read(out.join("versions/later/مجلد"))?, changed);
    }
    let selected = dir.path().join("selection");
    let paths = ["versions/later/".into(), "versions/later/same".into()];
    let partial = extract_selected(&archive, &selected, &paths, &Job::default())?;
    assert_eq!(partial.count, 6);
    assert_eq!(fs::read_dir(selected.join("versions"))?.count(), 1);
    let dest = selected.join("versions/later");
    assert_eq!(fs::read(dest.join("same"))?, data);
    assert_eq!(fs::read(dest.join("small"))?, &data[..2500]);
    assert_eq!(fs::read(dest.join("مجلد"))?, changed);
    assert!(dest.join("empty").is_dir());
    assert_eq!(fs::metadata(dest.join("zero"))?.len(), 0);
    Ok(())
}

#[test]
fn unrelated_block_damage_does_not_prevent_selective_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("v5.qfold");
    let first = dir.path().join("first");
    let last = dir.path().join("last");
    fs::write(&first, noise(4 << 20))?;
    fs::write(&last, b"final record")?;
    let job = indexed();
    create(&path, &[first, last], &job)?;
    let mut data = fs::read(&path)?;
    data[24] ^= 1;
    fs::write(&path, &data)?;
    assert_eq!(list(&path, &job)?.len(), 2);
    assert!(test(&path, &job).is_err());
    let failed = dir.path().join("failed");
    assert!(extract(&path, &failed, &job).is_err());
    assert!(extract_selected(&path, &failed, &["first".into()], &job).is_err());
    assert!(!failed.exists());
    let ok = dir.path().join("ok");
    extract_selected(&path, &ok, &["last".into()], &job)?;
    assert_eq!(fs::read(ok.join("last"))?, b"final record");
    assert!(!ok.join("first").exists());
    Ok(())
}

#[test]
fn directory_checks_and_limits_apply_even_when_skipping_payloads() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("v5.qfold");
    let out = dir.path().join("out");
    let root = dir.path().join("folder");
    fs::create_dir_all(root.join("nested"))?;
    fs::write(root.join("empty"), [])?;
    let mut job = indexed();
    let summary = create(&path, &[root], &job)?;
    assert_eq!(test(&path, &job)?, summary);
    assert_eq!(summary.bytes, 0);
    let chosen = ["folder".to_string()];
    for paths in [&[][..], &["absent".into()][..], &["../folder".into()][..]] {
        assert!(extract_selected(&path, &out, paths, &job).is_err());
    }
    job.options.max_entries = 1;
    assert!(list(&path, &job).is_err());
    assert!(extract_selected(&path, &out, &chosen, &job).is_err());
    let job = indexed();
    let orig = fs::read(&path)?;
    for i in [
        21,
        orig.len() - 56,
        orig.len() - 48,
        orig.len() - 21,
        orig.len() - 1,
    ] {
        let mut data = orig.clone();
        data[i] ^= 0x80;
        fs::write(&path, data)?;
        assert!(list(&path, &job).is_err());
        assert!(extract_selected(&path, &out, &chosen, &job).is_err());
    }
    fs::write(&path, orig)?;
    job.cancel();
    assert!(extract_selected(&path, &out, &chosen, &job).is_err());
    assert!(!out.exists());
    Ok(())
}

#[test]
fn indexed_by_default_with_legacy_opt_out_and_no_password_downgrade() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("item");
    let path = dir.path().join("out.qfold");
    let legacy = dir.path().join("v2.qfold");
    fs::write(&src, b"sample")?;
    let inputs = [src];
    let mut writer = Job::default();
    let default = dir.path().join("default.qfold");
    create(&default, &inputs, &writer)?;
    assert!(is_indexed(&default));
    assert_eq!(fs::read(&default)?[7], 6);
    writer.options.qfold_mode = QfoldMode::Legacy;
    create(&legacy, &inputs, &writer)?;
    assert_eq!(fs::read(&legacy)?[7], 2);
    test(&legacy, &Job::default())?;
    assert!(!is_indexed(&legacy));
    assert!(
        extract_selected(
            &legacy,
            &dir.path().join("out"),
            &["item".into()],
            &Job::default()
        )
        .is_err()
    );
    let mut job = indexed();
    assert!(create(&dir.path().join("out.zip"), &inputs, &job).is_err());
    job.set_password("required".to_string())?;
    create(&path, &inputs, &job)?;
    assert!(
        list(&path, &Job::default())
            .unwrap_err()
            .is::<PasswordRequired>()
    );
    assert!(list_with_index(&path, &job)?.1);
    Ok(())
}

#[test]
fn encrypted_v5_authenticates_index_and_requested_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let data = noise((4 << 20) + 137);
    let edited = [b"new prefix".as_slice(), &data].concat();
    let files = ["base.bin", "copy.bin", "edited.bin"].map(|name| root.join(name));
    fs::write(&files[0], &data)?;
    fs::write(&files[1], &data)?;
    fs::write(&files[2], &edited)?;
    let archive = root.join("private.qfold");
    let mut job = Job::default();
    job.set_password("test password".into())?;
    let summary = create(&archive, &files, &job)?;
    assert!(summary.packed < 5 << 20);
    let raw = fs::read(&archive)?;
    assert!(raw.starts_with(b"age-encryption.org/v1\n"));
    let (entries, indexed) = list_with_index(&archive, &job)?;
    assert!(indexed && entries.len() == 3);
    assert_eq!(test(&archive, &job)?, summary);
    let names = ["edited.bin".to_owned(), "copy.bin".to_owned()];
    let out = root.join("selected");
    let mut wrong = Job::default();
    wrong.set_password("wrong".into())?;
    assert!(
        extract_selected(&archive, &out, &names, &wrong)
            .unwrap_err()
            .is::<PasswordRejected>()
    );
    assert!(!out.exists());
    let partial = extract_selected(&archive, &out, &names, &job)?;
    assert_eq!(partial.count, 2);
    assert!(!out.join("base.bin").exists());
    assert_eq!(fs::read(out.join("edited.bin"))?, edited);
    assert_eq!(fs::read(out.join("copy.bin"))?, data);
    let full = root.join("full");
    assert_eq!(extract(&archive, &full, &job)?, summary);
    assert_eq!(fs::read(full.join("edited.bin"))?, edited);
    let failed = root.join("failed");
    let mut damaged = raw.clone();
    damaged[1 << 20] ^= 1;
    fs::write(&archive, damaged)?;
    assert!(extract_selected(&archive, &failed, &names, &job).is_err());
    assert!(!failed.exists());
    assert!(test(&archive, &job).is_err());
    fs::write(&archive, &raw[..raw.len() - 1])?;
    assert!(list(&archive, &job).is_err());
    assert!(extract(&archive, &failed, &job).is_err());
    assert!(!failed.exists());
    Ok(())
}

#[test]
fn compare_keeps_a_real_v6_archive_when_it_wins() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("snapshots");
    fs::create_dir(&root)?;
    let bytes = noise(3 << 20);
    for i in 0..3 {
        fs::write(root.join(i.to_string()), &bytes)?;
    }
    let (scores, winner) = compare_and_keep(&[root], &Job::default())?;
    assert_eq!(scores.len(), 7);
    assert_eq!(winner.smallest(), Format::Qf);
    let saved = dir.path().join("winner.qfold");
    let result = winner.save(&saved, &Job::default())?;
    assert!(is_indexed(&saved));
    assert_eq!(fs::read(&saved)?[7], 6);
    assert_eq!(test(&saved, &Job::default())?, result);
    Ok(())
}

// Independently parse the wire lengths in the worked example in QFOLD-PROOF.md.
#[test]
fn v5_size_identity_and_direct_copy() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    let out = tmp.path().join("data.qfold");
    for size in [0, 3, 65535, 65536, 2 * 1024 * 1024 + 1] {
        let data = noise(size);
        fs::write(&a, &data)?;
        fs::write(&b, &data)?;
        let job = indexed();
        let summary = create(&out, &[a.clone(), b.clone()], &job)?;
        let wire = fs::read(&out)?;
        assert_eq!(summary.bytes, 2 * size as u64);
        let mut at = 8;
        let (mut frames, mut raw, mut packed) = (0, 0, 0);
        while wire[at] != 255 {
            let n = u32::from_le_bytes(wire[at + 1..at + 5].try_into()?) as usize;
            let c = u32::from_le_bytes(wire[at + 5..at + 9].try_into()?) as usize;
            assert!(0 < c && c <= n && n <= 2 << 20);
            raw += n;
            packed += c;
            frames += 1;
            at += 13 + c;
        }
        assert_eq!(raw, size);
        let trailer = wire.len() - 56;
        let d = u64::from_le_bytes(wire[trailer..trailer + 8].try_into()?) as usize;
        let u = u64::from_le_bytes(wire[trailer + 8..trailer + 16].try_into()?) as usize;
        assert_eq!(u, 8 + 2 * (27 + 1) + 12 * frames);
        assert_eq!(wire.len(), 77 + 13 * frames + packed + d);
        let dir = zstd::bulk::decompress(&wire[at + 13..trailer], u)?;
        assert_eq!(dir[4], 0);
        assert_eq!(dir[32], if size == 0 { 0 } else { 2 });
        if size == 3 {
            assert_eq!((frames, packed, u), (1, 3, 76));
            assert_eq!(wire.len(), 93 + d);
        }
        let dest = tmp.path().join(format!("restore-{size}"));
        extract_selected(&out, &dest, &["b".into()], &job)?;
        assert!(!dest.join("a").exists());
        assert_eq!(fs::read(dest.join("b"))?, data);
        fs::remove_file(&out)?;
    }
    Ok(())
}

#[test]
fn selected_small_file_checks_every_dense_frame_before_publication() -> Result<()> {
    // Nonlinear chapter numbers keep both frames on a dense model even
    // when Small also tries Zstd and the specialized row codec.
    let chapters = (0u64..120_000)
        .flat_map(|i| {
            format!(
                "Independent chapters share a short title {}.\n",
                i * i % 8191
            )
            .into_bytes()
        })
        .collect();
    check_selected_small(chapters, 9..=13)
}

#[test]
fn selected_small_file_checks_the_balanced_fallback_before_publication() -> Result<()> {
    check_selected_small(
        b"Independent chapters share a short title.\n".repeat(120_000),
        2..=2,
    )
}

fn check_selected_small(expected: Vec<u8>, tags: std::ops::RangeInclusive<u8>) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("book");
    fs::write(&source, &expected)?;
    let mut job = Job::default();
    job.options.threads = 4;
    job.options.preset = Preset::Small;
    let selected = ["book".to_owned()];

    for protected in [false, true] {
        if protected {
            job.set_password("test passphrase".into())?;
        }
        let archive = dir.path().join(format!("{protected}.qfold"));
        create(&archive, std::slice::from_ref(&source), &job)?;
        let dest = dir.path().join(format!("out-{protected}"));
        extract_selected(&archive, &dest, &selected, &job)?;
        assert_eq!(fs::read(dest.join("book"))?, expected);
        if !protected {
            let mut wire = fs::read(&archive)?;
            let second = 8 + 13 + u32::from_le_bytes(wire[13..17].try_into()?) as usize;
            assert!(tags.contains(&wire[8]));
            assert!(tags.contains(&wire[second]));
            wire[second + 13] ^= 1;
            fs::write(&archive, wire)?;
            let failed = dir.path().join("partial");
            assert!(extract_selected(&archive, &failed, &selected, &job).is_err());
            assert!(!failed.exists());
        }
    }
    Ok(())
}

#[test]
fn v6_wide_directory_times_survive_parallel_and_serial_restores() -> Result<()> {
    // Including the root, exercise 31 and 32 directories around the
    // Windows timestamp worker threshold, then a wider tree.
    for count in [30, 31, 260] {
        check_directory_times(count)?;
    }
    Ok(())
}

fn check_directory_times(count: usize) -> Result<()> {
    use std::time::{Duration, UNIX_EPOCH};
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("wide");
    let stamp = |n: u64| UNIX_EPOCH + Duration::from_secs(1_650_000_000 + 2 * n);
    for n in 0..count as u64 {
        let sub = source.join(n.to_string());
        fs::create_dir_all(&sub)?;
        fs::write(sub.join("one"), n.to_string())?;
        fs::write(sub.join("two"), b"sample")?;
        fs::set_times(sub, fs::FileTimes::new().set_modified(stamp(n)))?;
    }
    fs::set_times(
        &source,
        fs::FileTimes::new().set_modified(stamp(count as u64)),
    )?;
    let archive = dir.path().join("test.qfold");
    create(&archive, &[source], &Job::default())?;
    for workers in [1, 4] {
        let mut job = Job::default();
        job.options.threads = workers;
        let dest = dir.path().join(format!("restore-{workers}"));
        let summary = extract(&archive, &dest, &job)?;
        assert_eq!(summary.count, 1 + 3 * count);
        let root = dest.join("wide");
        assert_eq!(fs::metadata(&root)?.modified()?, stamp(count as u64));
        for n in 0..count as u64 {
            let sub = root.join(n.to_string());
            assert_eq!(fs::metadata(&sub)?.modified()?, stamp(n));
            assert_eq!(fs::read_to_string(sub.join("one"))?, n.to_string());
            assert_eq!(fs::read(sub.join("two"))?, b"sample");
        }
    }
    Ok(())
}

#[test]
fn v6_mixed_tree_crosses_batch_and_frame_boundaries() -> Result<()> {
    use std::time::{Duration, UNIX_EPOCH};
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("files");
    fs::create_dir(&source)?;
    let stamp = |i: u32| UNIX_EPOCH + Duration::from_secs(1_655_000_000 + 2 * u64::from(i));
    let data = noise(3 << 20);
    // More than 128 independent entries fit in the first frame. Later entries
    // cross a frame, span several frames, and reference earlier staged bytes.
    for i in 0..270u32 {
        let name = source.join(format!("{i:03}"));
        let contents = match i {
            261 => &data[..],
            262 => &data[..],
            263 => &data[..70_000],
            269 => &[][..],
            _ => &data[i as usize..i as usize + 1537],
        };
        fs::write(&name, contents)?;
        fs::set_times(name, fs::FileTimes::new().set_modified(stamp(i)))?;
    }
    let archive = dir.path().join("many.qfold");
    let expected = create(&archive, std::slice::from_ref(&source), &Job::default())?;
    assert_eq!(expected.count, 271);
    for threads in [1, 4] {
        let mut job = Job::default();
        job.options.threads = threads;
        job.track_items();
        let dest = dir.path().join(format!("restored-{threads}"));
        assert_eq!(extract(&archive, &dest, &job)?, expected);
        assert_eq!(
            job.done.load(std::sync::atomic::Ordering::Relaxed),
            expected.bytes
        );
        for i in 0..270 {
            let name = format!("{i:03}");
            let output = dest.join("files").join(&name);
            assert_eq!(fs::metadata(&output)?.modified()?, stamp(i));
            assert_eq!(fs::read(output)?, fs::read(source.join(name))?);
        }
    }
    Ok(())
}
