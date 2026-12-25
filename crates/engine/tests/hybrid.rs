use anyhow::Result;
use quarkfold_engine::{Format, Job, create};
use std::fs;

#[test]
fn preview_extension_is_read_only() {
    assert!(Format::detect(std::path::Path::new("a.q6lab")).is_ok());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x");
    fs::write(&file, b"data").unwrap();
    assert!(create(&dir.path().join("x.q6lab"), &[file], &Job::default()).is_err());
}

#[test]
fn hybrid_repeats_cross_frame_boundaries_and_restore_in_order() -> Result<()> {
    use quarkfold_engine::{QfoldMode, extract, extract_selected, list, test};
    let root = tempfile::tempdir()?;
    let src = root.path().join("tree");
    fs::create_dir_all(src.join("empty"))?;
    let mut seed = 131u32;
    let bytes: Vec<u8> = (0..(768 << 10))
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    let mut data = Vec::new();
    for i in 0..12 {
        data.extend_from_slice(&bytes);
        data.extend(std::iter::repeat_n(i, i as usize + 1));
    }
    fs::write(src.join("a"), &data)?;
    fs::write(src.join("copy"), &data)?;
    fs::write(src.join("zero"), [])?;
    let packed = root.path().join("test.QFOLD");
    let mut job = Job::default();
    assert_eq!(Format::detect(&packed)?, Format::Qf);
    let summary = create(&packed, std::slice::from_ref(&src), &job)?;
    assert!(summary.packed < 3 << 20);
    assert_eq!(&fs::read(&packed)?[..8], b"QFAR\r\n\x1a\x06");
    assert_eq!(list(&packed, &job)?.len(), 5);
    for workers in [1, 4] {
        let out = root.path().join(format!("restore-{workers}"));
        job.options.threads = workers;
        assert_eq!(test(&packed, &job)?, summary);
        extract(&packed, &out, &job)?;
        assert_eq!(fs::read(out.join("tree/a"))?, data);
        assert_eq!(fs::read(out.join("tree/copy"))?, data);
        assert!(out.join("tree/empty").is_dir());
        assert_eq!(fs::metadata(out.join("tree/zero"))?.len(), 0);
    }
    let out = root.path().join("partial");
    let partial = extract_selected(&packed, &out, &["tree/copy".into()], &job)?;
    assert_eq!(partial.count, 1);
    assert_eq!(fs::read(out.join("tree/copy"))?, data);
    assert!(!out.join("tree/a").exists());
    let out = root.path().join("failed");
    let mut damaged = fs::read(&packed)?;
    damaged[32] ^= 1;
    fs::write(&packed, damaged)?;
    assert!(extract(&packed, &out, &job).is_err());
    assert!(!out.exists());
    let invalid = root.path().join("invalid.q6lab");
    job.options.qfold_mode = QfoldMode::Legacy;
    assert!(create(&invalid, std::slice::from_ref(&src), &job).is_err());
    assert!(!invalid.exists());
    Ok(())
}

#[test]
fn hybrid_selection_follows_only_required_frames() -> Result<()> {
    use quarkfold_engine::{
        PasswordRejected, PasswordRequired, extract_selected, is_indexed, list_with_index, test,
    };
    let root = tempfile::tempdir()?;
    let dir = root.path().join("files");
    fs::create_dir_all(dir.join("selected"))?;
    let mut state = 0x31415926u32;
    let mut generate = || -> Vec<u8> {
        (0..1 << 20)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    };
    let a = generate();
    let mut d = generate();
    let mut e = generate();
    // Unshared margins and middles keep the file-level shortlist empty.
    d[150000..450000].copy_from_slice(&a[150000..450000]);
    e[600000..900000].copy_from_slice(&d[600000..900000]);
    fs::write(dir.join("a"), a)?;
    for name in ["b", "c", "f", "g", "h"] {
        fs::write(dir.join(name), generate())?;
    }
    fs::write(dir.join("d"), d)?;
    fs::write(dir.join("selected/private-entry.bin"), &e)?;
    let job = Job::default();
    let file = root.path().join("test.qfold");
    create(&file, std::slice::from_ref(&dir), &job)?;
    assert!(is_indexed(&file));
    let raw = fs::read(&file)?;
    let mut cursor = 8;
    let mut offsets = vec![];
    for _ in 0..8 {
        offsets.push(cursor);
        let size = u32::from_le_bytes(raw[cursor + 5..cursor + 9].try_into()?) as usize;
        cursor += 13 + size;
    }
    assert_eq!(raw[offsets[3]] & 127, 5);
    assert_eq!(raw[offsets[7]] & 127, 5);
    let wanted = ["files/selected/".to_string()];
    let entry = "files/selected/private-entry.bin";
    let mut changed = raw.clone();
    changed[offsets[1] + 70] ^= 1;
    fs::write(&file, changed)?;
    assert!(test(&file, &job).is_err());
    let chosen = root.path().join("chosen");
    extract_selected(&file, &chosen, &wanted, &job)?;
    assert_eq!(fs::read(chosen.join(entry))?, e);
    assert_eq!(fs::read_dir(chosen.join("files"))?.count(), 1);
    let failed = root.path().join("failed");
    for pos in [offsets[0] + 128, offsets[3], offsets[7] + 15] {
        let mut changed = raw.clone();
        changed[pos] ^= 128;
        fs::write(&file, changed)?;
        assert!(extract_selected(&file, &failed, &wanted, &job).is_err());
        assert!(!failed.exists());
    }
    let protected = root.path().join("protected.qfold");
    let mut secure = Job::default();
    secure.set_password("hybrid test".into())?;
    let summary = create(&protected, &[dir], &secure)?;
    let ciphertext = fs::read(&protected)?;
    assert!(ciphertext.starts_with(b"age-encryption.org/v1\n"));
    assert!(
        !ciphertext
            .windows(entry.len())
            .any(|w| w == entry.as_bytes())
    );
    assert!(
        list_with_index(&protected, &job)
            .unwrap_err()
            .is::<PasswordRequired>()
    );
    assert!(list_with_index(&protected, &secure)?.1);
    assert_eq!(test(&protected, &secure)?, summary);
    let full = root.path().join("full");
    quarkfold_engine::extract(&protected, &full, &secure)?;
    assert_eq!(fs::read(full.join(entry))?, e);
    assert_eq!(fs::read_dir(full.join("files"))?.count(), 8);
    let mut wrong = Job::default();
    wrong.set_password("wrong".into())?;
    assert!(
        extract_selected(&protected, &failed, &wanted, &wrong)
            .unwrap_err()
            .is::<PasswordRejected>()
    );
    assert!(!failed.exists());
    let out = root.path().join("decrypted");
    let single = [entry.to_owned()];
    assert_eq!(
        extract_selected(&protected, &out, &single, &secure)?.count,
        1
    );
    assert_eq!(fs::read(out.join(entry))?, e);
    assert!(!out.join("files/a").exists());
    let mut broken = ciphertext.clone();
    broken[128 << 10] ^= 1;
    fs::write(&protected, broken)?;
    assert!(extract_selected(&protected, &failed, &single, &secure).is_err());
    assert!(!failed.exists());
    fs::write(&protected, &ciphertext[..ciphertext.len() - 1])?;
    assert!(list_with_index(&protected, &secure).is_err());
    Ok(())
}

#[test]
fn branch_frames_restore_individually_and_in_full() -> Result<()> {
    use quarkfold_engine::{extract, extract_selected};
    let root = tempfile::tempdir()?;
    let dir = root.path().join("bin");
    fs::create_dir(&dir)?;
    let mut bytes = Vec::new();
    while bytes.len() < (3 << 20) {
        // Vary spacing so the fixed-stride shuffle doesn't win the probe.
        let pos = bytes.len() as u32;
        let gap = ((pos.wrapping_mul(2654435761)) >> 28) as usize;
        bytes.extend(std::iter::repeat_n(0x90, gap));
        bytes.extend([0x90, 0x48, 0x83, 0xc4, 0x28, 0xe8]);
        bytes.extend(12345678u32.wrapping_sub(pos).to_le_bytes());
        bytes.extend([0x45, 0x33, 0xc0, 0xff, 0xe9]);
        bytes.extend(1200000u32.wrapping_sub(pos).to_le_bytes());
    }
    fs::write(dir.join("a"), &bytes)?;
    fs::write(dir.join("b"), &bytes)?;
    fs::write(dir.join("c"), b"other")?;
    let file = root.path().join("code.qfold");
    let job = Job::default();
    create(&file, &[dir], &job)?;
    assert_eq!(fs::read(&file)?[8] & 127, 8);
    let out = root.path().join("out");
    extract_selected(&file, &out, &["bin/b".into(), "bin/c".into()], &job)?;
    assert_eq!(fs::read(out.join("bin/b"))?, bytes);
    assert_eq!(fs::read(out.join("bin/c"))?, b"other");
    assert!(!out.join("bin/a").exists());
    let all = root.path().join("full");
    extract(&file, &all, &job)?;
    assert_eq!(fs::read(all.join("bin/a"))?, bytes);
    Ok(())
}

#[test]
fn small_binary_selection_checks_hidden_patch_source() -> Result<()> {
    use quarkfold_engine::{Preset, extract_selected};
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("files");
    fs::create_dir(&dir)?;
    let mut state = 0x31415926u32;
    let mut generate = || -> Vec<u8> {
        (0..256 << 10)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    };
    let a = generate();
    let mut b = generate();
    // Keep the file-level probes independent and shift an interior region.
    b[45000..120000].copy_from_slice(&a[45007..120007]);
    b[140000..215000].copy_from_slice(&a[140007..215007]);
    fs::write(dir.join("a"), &a)?;
    fs::write(dir.join("b"), &b)?;
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    job.options.threads = 1;
    let file = tmp.path().join("test.qfold");
    create(&file, &[dir], &job)?;
    let mut wire = fs::read(&file)?;
    let offset = 21 + u32::from_le_bytes(wire[13..17].try_into()?) as usize;
    assert_eq!(wire[offset] & 127, 5);
    assert!(wire.len() < 400 << 10);
    let selected = ["files/b".to_owned()];
    let out = tmp.path().join("chosen");
    extract_selected(&file, &out, &selected, &job)?;
    assert_eq!(fs::read(out.join("files/b"))?, b);
    assert!(!out.join("files/a").exists());

    wire[90_000] ^= 1;
    fs::write(&file, wire)?;
    let failed = tmp.path().join("failed");
    assert!(extract_selected(&file, &failed, &selected, &job).is_err());
    assert!(!failed.exists());
    Ok(())
}

#[test]
fn small_preset_supports_protected_selection_and_mixed_file_boundaries() -> Result<()> {
    use quarkfold_engine::{Preset, extract, extract_selected, test};
    let tmp = tempfile::tempdir()?;
    let src = tmp.path().join("files");
    fs::create_dir(&src)?;
    // Use a long cycle so the second frame still exercises a dense codec.
    // The old 8191-line cycle now compresses better with the v6 Zstd trial.
    let text: Vec<u8> = (0u64..70001)
        .flat_map(|i| {
            format!(
                "Varying file sizes and boundaries {}.\n",
                i * 2_654_435_761 % 1_000_000_007
            )
            .into_bytes()
        })
        .collect();
    fs::write(src.join("a"), b"a tiny prefix")?;
    fs::write(src.join("b"), &text)?;
    fs::write(src.join("c"), b"between files")?;
    fs::write(src.join("d"), &text)?;
    fs::write(src.join("e"), [])?;
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    for budget in [64, 256] {
        job.options.memory_mib = budget;
        if budget == 256 {
            job.set_password("local test only".into())?;
        }
        let file = tmp.path().join(format!("s{budget}.qfold"));
        let summary = create(&file, std::slice::from_ref(&src), &job)?;
        assert_eq!(test(&file, &job)?, summary);
        let all = tmp.path().join(format!("all{budget}"));
        extract(&file, &all, &job)?;
        // Selecting the folder reads the frames of the copied text twice.
        let folder = tmp.path().join(format!("folder{budget}"));
        extract_selected(&file, &folder, &["files".into()], &job)?;
        for dest in [all, folder] {
            for name in ["a", "b", "c", "d", "e"] {
                assert_eq!(
                    fs::read(src.join(name))?,
                    fs::read(dest.join("files").join(name))?
                );
            }
        }
        let partial = tmp.path().join(format!("some{budget}"));
        extract_selected(&file, &partial, &["files/c".into(), "files/d".into()], &job)?;
        assert_eq!(fs::read(partial.join("files/d"))?, text);
        assert_eq!(fs::read(partial.join("files/c"))?, b"between files");
        assert_eq!(fs::read_dir(partial.join("files"))?.count(), 2);
        if budget == 64 {
            let data = fs::read(&file)?;
            assert_eq!(&data[..8], b"QFAR\r\n\x1a\x06");
            let second = 21 + u32::from_le_bytes(data[13..17].try_into()?) as usize;
            assert!((9..=13).contains(&data[second]));
            let mut broken = data;
            broken[second + 13] ^= 0x80;
            fs::write(&file, broken)?;
            let failed = tmp.path().join("failed");
            assert!(extract_selected(&file, &failed, &["files/b".into()], &job).is_err());
            assert!(!failed.exists());
        }
    }
    Ok(())
}

#[test]
fn restore_budget_bounds_payload_and_separates_checkpoints() -> Result<()> {
    use quarkfold_engine::{Preset, extract};
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let src = root.join("story");
    let body = b"The same letters again and again. ".repeat(6000);
    fs::write(&src, &body)?;
    let mut baseline = 0;
    for (i, pct) in [0, 1, 25, 100, 100, 0].into_iter().enumerate() {
        let mut job = Job::default();
        job.options.preset = Preset::Small;
        job.options.restore_overhead = pct;
        job.use_checkpoints(&root.join("cache"))?;
        let archive = root.join(format!("{i}.qfold"));
        create(&archive, std::slice::from_ref(&src), &job)?;
        assert_eq!(
            job.reused_bytes(),
            if i >= 4 { body.len() as u64 } else { 0 }
        );
        let bytes = fs::read(&archive)?;
        let payload = u32::from_le_bytes(bytes[13..17].try_into()?) as usize;
        assert_eq!(bytes[21 + payload], 255);
        if i == 0 {
            baseline = payload;
        }
        assert!(payload <= baseline + baseline * usize::from(pct) / 100);
        if pct == 100 {
            assert_eq!(bytes[8], 2, "expected Zstd");
        }
        if i == 5 {
            assert_eq!(payload, baseline);
        }
        let out = archive.with_extension("out");
        extract(&archive, &out, &Job::default())?;
        assert_eq!(fs::read(out.join("story"))?, body);
    }
    Ok(())
}

#[test]
fn restore_budget_rejects_unsupported_settings_before_writing() -> Result<()> {
    use quarkfold_engine::{Preset, QfoldMode};
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("input");
    fs::write(&input, b"input")?;
    for (ext, mode, preset, percent) in [
        ("qfold", QfoldMode::V6, Preset::Small, 101),
        ("qfold", QfoldMode::V6, Preset::Balanced, 25),
        ("qfold", QfoldMode::Indexed, Preset::Small, 25),
        ("zip", QfoldMode::default(), Preset::Small, 25),
    ] {
        let mut job = Job::default();
        job.options.qfold_mode = mode;
        job.options.preset = preset;
        job.options.restore_overhead = percent;
        let archive = dir.path().join(format!("invalid.{ext}"));
        assert!(create(&archive, std::slice::from_ref(&input), &job).is_err());
        assert!(!archive.exists());
    }
    Ok(())
}
