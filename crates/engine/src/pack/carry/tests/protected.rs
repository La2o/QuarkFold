//! Edits of password-protected archives without a rebuild.
use super::added::{add, apply};
use super::*;

const AGE: &[u8] = b"age-encryption.org/v1\n";

fn protected(password: &str) -> Result<Job> {
    let mut job = Job::default();
    job.set_password(password.into())?;
    Ok(job)
}

#[test]
fn protected_archives_stay_protected() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &versions())?;
    let base = versions().swap_remove(0).1;
    let added = [
        ("private-name.bin", noise(30, 300_000)),
        ("same.bin", base.clone()),
    ];
    write(&new, &added)?;
    let mut expected = tree(&source)?;
    let moved = expected.remove("data/d/last.txt").unwrap();
    expected.insert("data/d/private.txt".into(), moved);
    expected.remove("data/a/base.bin");
    expected.extend(tree(&new)?);
    let changes = Edits {
        remove: vec!["data/a/base.bin".into()],
        rename: vec![("data/d/last.txt".into(), "data/d/private.txt".into())],
        ..add(&added.each_ref().map(|(name, _)| new.join(name)))
    };
    for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
        let mut job = protected("first")?;
        job.options.preset = preset;
        job.options.thorough = true;
        let archive = dir.path().join(format!("{preset:?}.qfold"));
        create(&archive, &[source.join("data")], &job)?;
        let outputs = ["one", "two"].map(|n| dir.path().join(format!("{preset:?}-{n}.qfold")));
        for output in &outputs {
            apply(&archive, output, &changes, &expected, &job)?;
        }
        // Every edit has its own key.
        let [one, two] = outputs.each_ref().map(fs::read);
        let (one, two) = (one?, two?);
        assert!(one.starts_with(AGE) && two.starts_with(AGE));
        let parts = one[1000..].as_chunks::<64>().0;
        let same = parts.iter().zip(two[1000..].as_chunks::<64>().0);
        assert_eq!(same.filter(|(a, b)| a == b).count(), 0);
        for part in [b"private-name".as_slice(), &added[0].1[..64], &base[..64]] {
            assert!(memchr::memmem::find(&one, part).is_none());
        }

        let count = fs::read_dir(dir.path())?.count();
        let refused = dir.path().join("refused.qfold");
        let error = edit(&archive, &refused, &changes, &Job::default()).unwrap_err();
        assert!(error.is::<PasswordRequired>(), "{error:#}");
        let error = edit(&archive, &refused, &changes, &protected("second")?).unwrap_err();
        assert!(error.is::<PasswordRejected>(), "{error:#}");
        assert_eq!(fs::read_dir(dir.path())?.count(), count);
    }
    Ok(())
}

#[test]
fn plain_and_older_archives_become_protected_ones() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    write(&source, &versions())?;
    let mut expected = tree(&source)?;
    expected.remove("data/a/base.bin");
    let changes = Edits {
        remove: vec!["data/a/base.bin".into()],
        ..Edits::default()
    };
    let job = protected("first")?;
    let plain = dir.path().join("plain.qfold");
    create(&plain, &[source.join("data")], &Job::default())?;
    let output = dir.path().join("plain-edited.qfold");
    apply(&plain, &output, &changes, &expected, &job)?;
    assert!(fs::read(&output)?.starts_with(AGE));

    let mut older = protected("first")?;
    older.options.qfold_mode = QfoldMode::Indexed;
    let v5 = dir.path().join("v5.qfold");
    create(&v5, &[source.join("data")], &older)?;
    let output = dir.path().join("v5-edited.qfold");
    let summary = edit(&v5, &output, &changes, &job)?;
    assert!(job.unpacked());
    assert!(fs::read(&output)?.starts_with(AGE));
    let restored = dir.path().join("restored");
    assert_eq!(crate::extract(&output, &restored, &job)?, summary);
    assert!(tree(&restored)? == expected);
    Ok(())
}

/// Program source that shares nothing longer than a few bytes.
fn code(seed: u64, n: usize) -> Vec<u8> {
    let mut text: Vec<u8> = noise(seed, n / 3)
        .as_chunks::<8>()
        .0
        .iter()
        .flat_map(|x| format!("  call_{:x}(value);\n", u64::from_le_bytes(*x)).into_bytes())
        .collect();
    text.truncate(n);
    assert_eq!(text.len(), n);
    text
}

/// A patch of program source stays readable only if its source is marked. The
/// writer marks such blocks by itself after 16 MiB of binary data, which an
/// edit does not see.
#[test]
fn renewed_blocks_keep_their_marks_for_later_patches() -> Result<()> {
    const MIB: usize = 1 << 20;
    let first = [code(1, 2000), code(2, 3 * MIB / 2)].concat();
    // A full block, which refers to the first one.
    let part = 5 * MIB / 4;
    let second = [&first[2000..2000 + part], &code(3, 4 * MIB - part)].concat();
    // Refers to the second one only.
    let third = [&second[2 * MIB..3 * MIB], &code(4, MIB)].concat();
    assert_eq!(second.len(), qf::LARGE);
    let mut data: Vec<_> = (0..4).map(|i| noise(10 + i, 4 * MIB)).collect();
    let files = [
        ("binary", data.concat()),
        ("between", vec![b'-'; 800]),
        ("gone.c", first[..2000].to_vec()),
        ("first.c", first[2000..].to_vec()),
        ("second.c", second.clone()),
        ("third.c", third.clone()),
    ];
    // The binary data leaves the history before the source is stored.
    data.extend(vec![vec![b'-'; 100]; 8]);
    data.extend([first, second, third]);
    let total = data.iter().map(|b| b.len() as u64).sum();

    let dir = tempfile::tempdir()?;
    let new = dir.path().join("new.c");
    fs::write(&new, code(5, 1000))?;
    for (threads, password) in [(1, true), (8, true), (8, false)] {
        let mut job = if password {
            protected("test")?
        } else {
            Job::default()
        };
        job.options.threads = threads;
        let mut out = Vec::new();
        let fill = |out: &mut dyn Write| -> Result<()> {
            let frames = qf::encode(out, 3, threads, total, 6, |stream| {
                stream.accept_frames();
                for block in &data {
                    stream.write_all(block)?;
                    stream.submit()?;
                }
                Ok(())
            })?;
            let mut records = Builder::new(files.len())?;
            for (name, bytes) in &files {
                let entry = Entry {
                    name: name.to_string(),
                    dir: false,
                    size: bytes.len() as u64,
                };
                records.push(&entry, 1_600_000_000, Kind::File)?;
            }
            records.finish(out, &frames)
        };
        if password {
            let mut encrypted = protection::writer(&mut out, &job)?;
            fill(&mut encrypted)?;
            encrypted.finish()?;
        } else {
            fill(&mut out)?;
        }
        let archive = dir.path().join(format!("{threads}-{password}.qfold"));
        fs::write(&archive, out)?;
        let (_, original) = blocks(&archive, &job)?;
        let sources = |b: &Blocks| b.map.iter().map(|b| b.sources).collect::<Vec<_>>();
        assert_eq!(sources(&original)[12..], [0, 1, 1]);

        let output = dir
            .path()
            .join(format!("{threads}-{password}-edited.qfold"));
        let changes = Edits {
            remove: ["binary", "gone.c"].map(String::from).to_vec(),
            ..add(std::slice::from_ref(&new))
        };
        edit(&archive, &output, &changes, &job)?;
        assert!(!job.unpacked());
        let (_, edited) = blocks(&output, &job)?;
        // The second block no longer fits its source and is compressed again.
        assert_eq!(sources(&edited)[8..], [0, 0, 1, 0]);
        assert!(edited.map[9].retain);
        let restored = tempfile::tempdir()?;
        let restored = restored.path().join("restored");
        crate::extract(&output, &restored, &job)?;
        for (name, bytes) in files.iter().filter(|(name, _)| name.len() > 6) {
            assert!(fs::read(restored.join(name))? == *bytes, "{name}");
        }
        assert_eq!(fs::read(restored.join("new.c"))?, fs::read(&new)?);
    }
    Ok(())
}

#[test]
fn damaged_protected_archives_never_publish_a_wrong_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new.bin");
    let base = noise(1, 400_000);
    write(
        &source,
        &[
            ("data/a.bin", base.clone()),
            ("data/b.bin", noise(2, 100_000)),
            ("data/c.txt", b"text\n".repeat(9000)),
        ],
    )?;
    fs::write(&new, base)?;
    let job = protected("first")?;
    let archive = dir.path().join("original.qfold");
    create(&archive, &[source.join("data")], &job)?;
    let original = fs::read(&archive)?;
    let changes = Edits {
        remove: vec!["data/b.bin".into()],
        ..add(&[new])
    };
    let damaged = dir.path().join("damaged.qfold");
    let output = dir.path().join("edited.qfold");
    let count = fs::read_dir(dir.path())?.count() + 1;
    for i in 0..64 {
        let mut bytes = original.clone();
        let at = i * (bytes.len() - 1) / 63;
        if i % 2 == 1 {
            bytes.truncate(at);
        } else {
            bytes[at] ^= 1 << (i / 2 % 8);
        }
        fs::write(&damaged, &bytes)?;
        assert!(edit(&damaged, &output, &changes, &job).is_err(), "{i}");
        assert_eq!(fs::read_dir(dir.path())?.count(), count, "{i}");
    }
    Ok(())
}

/// No temporary folder can be created in this process, so an edit that needs
/// one fails.
#[test]
fn protected_edits_use_no_temporary_folder() -> Result<()> {
    const FOLDER: &str = "QUARKFOLD_TEST_EDIT_WITHOUT_TEMP";
    if let Some(folder) = std::env::var_os(FOLDER) {
        let folder = PathBuf::from(folder);
        assert!(!std::env::temp_dir().exists());
        let archive = folder.join("original.qfold");
        let job = protected("first")?;
        for recompress in [false, true] {
            let changes = Edits {
                remove: vec!["data/a.bin".into()],
                recompress,
                ..add(&[folder.join("new.bin")])
            };
            let output = folder.join(format!("{recompress}.qfold"));
            let result = edit(&archive, &output, &changes, &job);
            assert_eq!(result.is_err(), recompress, "{result:?}");
        }
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    write(
        dir.path(),
        &[
            ("data/a.bin", noise(1, 100_000)),
            ("data/b.bin", noise(2, 100_000)),
            ("new.bin", noise(2, 100_000)),
        ],
    )?;
    let archive = dir.path().join("original.qfold");
    create(&archive, &[dir.path().join("data")], &protected("first")?)?;
    let missing = dir.path().join("missing");
    let mut child = std::process::Command::new(std::env::current_exe()?);
    child
        .args(["--exact", "--nocapture"])
        .arg("pack::carry::tests::protected::protected_edits_use_no_temporary_folder")
        .env(FOLDER, dir.path());
    for name in ["TMP", "TEMP", "TMPDIR"] {
        child.env(name, &missing);
    }
    let run = child.output()?;
    let text = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && text.contains("1 passed"), "{text}");
    assert!(dir.path().join("false.qfold").exists());
    Ok(())
}
