use anyhow::Result;
use quarkfold_engine::{Edits, Job, Preset, QfoldMode, create, edit, extract, list, test};
use std::{
    fs,
    sync::{Arc, mpsc},
    time::Duration,
};

#[test]
fn paused_creation_can_resume_or_cancel_without_publishing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("sample");
    fs::write(&input, b"test data")?;
    for cancel in [false, true] {
        let output = dir.path().join(format!("output-{cancel}.qfold"));
        let job = Arc::new(Job::default());
        job.pause();
        assert!(job.is_paused());
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| -> Result<()> {
            scope.spawn(|| {
                tx.send(create(&output, std::slice::from_ref(&input), &job))
                    .unwrap()
            });
            assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
            assert!(!output.exists());
            if cancel {
                job.cancel();
                job.pause();
            } else {
                job.resume();
            }
            assert!(!job.is_paused());
            let result = rx.recv_timeout(Duration::from_secs(5))?;
            assert_eq!(result.is_ok(), !cancel);
            assert_eq!(output.exists(), !cancel);
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn restart_reuses_verified_frames_and_ignores_changed_or_damaged_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let input = root.join("sample");
    let cache = root.join("checkpoints");
    for preset in [Preset::Balanced, Preset::Small] {
        let data = b"some real source text with repetition\n".repeat(8000);
        fs::write(&input, &data)?;
        let mut job = Job::default();
        job.options.preset = preset;
        job.use_checkpoints(&cache)?;
        let run = |pass: &str| -> Result<()> {
            let archive = root.join(format!("out-{preset:?}-{pass}.qfold"));
            create(&archive, std::slice::from_ref(&input), &job)?;
            let out = archive.with_extension("unpacked");
            extract(&archive, &out, &Job::default())?;
            assert_eq!(fs::read(out.join("sample"))?, fs::read(&input)?);
            Ok(())
        };
        run("fresh")?;
        assert_eq!(job.reused_bytes(), 0);
        run("resumed")?;
        assert_eq!(job.reused_bytes(), data.len() as u64);
        for entry in fs::read_dir(&cache)? {
            fs::write(entry?.path(), b"bad checkpoint")?;
        }
        run("damaged")?;
        assert_eq!(job.reused_bytes(), 0);
        let mut changed = data;
        changed[37] ^= 1;
        fs::write(&input, &changed)?;
        run("modified")?;
        assert_eq!(job.reused_bytes(), 0);
    }
    Ok(())
}

#[test]
fn checkpoints_reject_passwords_legacy_and_nested_cache() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let source = root.join("data");
    fs::create_dir(&source)?;
    fs::write(source.join("private"), b"secret")?;
    let inputs = [source.clone()];
    let out = root.join("out.qfold");
    let mut job = Job::default();
    job.use_checkpoints(&source.join("nested"))?;
    assert!(create(&out, &inputs, &job).is_err());
    assert!(!source.join("nested").exists());
    let cache = root.join("cache");
    job.use_checkpoints(&cache)?;
    job.options.qfold_mode = QfoldMode::Indexed;
    assert!(create(&out, &inputs, &job).is_err());
    job.options.qfold_mode = QfoldMode::V6;
    job.set_password("test password".into())?;
    assert!(create(&out, &inputs, &job).is_err());
    assert!(!cache.exists() && !out.exists());
    Ok(())
}

#[test]
fn edits_are_transactional_and_include_subtrees() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let source = root.join("docs");
    fs::create_dir_all(source.join("sub/empty"))?;
    fs::write(source.join("sub/hello"), b"keep")?;
    fs::write(source.join("old"), b"remove")?;
    let new = root.join("new");
    fs::write(&new, b"add")?;
    let job = Job::default();
    for ext in ["zip", "7z", "qfold"] {
        let archive = root.join(format!("original.{ext}"));
        create(&archive, std::slice::from_ref(&source), &job)?;
        let original = fs::read(&archive)?;
        let output = root.join(format!("edited.{ext}"));
        let changes = Edits {
            add: vec![new.clone()],
            remove: vec!["docs/old".into()],
            rename: vec![("docs/sub".into(), "docs/renamed".into())],
            ..Edits::default()
        };
        let summary = edit(&archive, &output, &changes, &job)?;
        let out = root.join(ext);
        assert_eq!(extract(&output, &out, &job)?, summary);
        assert_eq!(fs::read(out.join("docs/renamed/hello"))?, b"keep");
        assert!(out.join("docs/renamed/empty").is_dir());
        assert_eq!(fs::read(out.join("new"))?, b"add");
        assert!(!out.join("docs/sub").exists() && !out.join("docs/old").exists());
        assert!(edit(&archive, &output, &changes, &job).is_err());
        assert!(edit(&archive, &archive, &changes, &job).is_err());
        assert_eq!(fs::read(&archive)?, original);
    }
    Ok(())
}

#[test]
fn small_edits_keep_similar_files_together() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("docs");
    fs::create_dir(&source)?;
    let mut x = 1u64;
    let long: Vec<u8> = (0..200_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect();
    fs::write(source.join("a.bin"), &long)?;
    fs::write(source.join("b.txt"), b"text")?;
    fs::write(source.join("c.bin"), &long[1000..])?;
    let new = dir.path().join("new.txt");
    fs::write(&new, b"add")?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    let names = |path| -> Result<Vec<String>> {
        let files = list(path, &Job::default())?.into_iter();
        Ok(files.filter(|e| !e.dir).map(|e| e.name).collect())
    };
    create(&archive, &[source], &job)?;
    assert_eq!(names(&archive)?, ["docs/a.bin", "docs/c.bin", "docs/b.txt"]);
    let changes = Edits {
        add: vec![new],
        ..Edits::default()
    };
    let summary = edit(&archive, &output, &changes, &job)?;
    assert_eq!(
        names(&output)?,
        ["new.txt", "docs/a.bin", "docs/c.bin", "docs/b.txt"]
    );
    let out = dir.path().join("out");
    assert_eq!(extract(&output, &out, &job)?, summary);
    assert!(fs::read(out.join("docs/c.bin"))? == long[1000..]);
    Ok(())
}

#[test]
fn invalid_edits_never_write_outside_or_publish() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let source = root.join("tree");
    fs::create_dir_all(&source)?;
    fs::write(source.join("one"), b"a")?;
    fs::write(source.join("two"), b"b")?;
    let input = root.join("source.qfold");
    let output = root.join("out.qfold");
    let job = Job::default();
    create(&input, &[source], &job)?;
    for to in [
        "../escape",
        "/escape",
        "tree/TWO",
        "tree/two/child",
        "tree/CON",
        "",
    ] {
        let edits = Edits {
            rename: vec![("tree/one".into(), to.into())],
            ..Edits::default()
        };
        assert!(edit(&input, &output, &edits, &job).is_err(), "{to}");
        assert!(!output.exists());
    }
    for names in [vec!["missing"], vec!["tree"], vec!["tree", "tree/one"]] {
        let edits = Edits {
            remove: names.into_iter().map(str::to_owned).collect(),
            ..Edits::default()
        };
        assert!(edit(&input, &output, &edits, &job).is_err());
        assert!(!output.exists());
    }
    test(&input, &job)?;
    Ok(())
}

#[test]
fn cancelled_creation_resumes_after_reopening_checkpoint_directory() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cache = tmp.path().join("cache");
    let source = tmp.path().join("source");
    let out = tmp.path().join("output.qfold");
    let mut data = vec![0; 8 << 20];
    for (i, block) in data.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        block.copy_from_slice(&((i / 23) as u64).to_le_bytes());
    }
    fs::write(&source, &data)?;
    let open = || -> Result<Job> {
        let mut j = Job::default();
        j.options.preset = Preset::Small;
        j.options.threads = 1;
        j.use_checkpoints(&cache)?;
        Ok(j)
    };
    let j = open()?;
    std::thread::scope(|scope| -> Result<()> {
        let writer = scope.spawn(|| create(&out, std::slice::from_ref(&source), &j));
        while !writer.is_finished() {
            if fs::read_dir(&cache).is_ok_and(|mut files| {
                files.any(|entry| {
                    entry.is_ok_and(|f| f.path().extension().is_some_and(|e| e == "qfc"))
                })
            }) {
                j.cancel();
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(writer.join().unwrap().is_err());
        Ok(())
    })?;
    assert!(!out.exists());
    let restarted = open()?;
    create(&out, &[source], &restarted)?;
    assert!(restarted.reused_bytes() >= 2 << 20);
    let restored = tmp.path().join("restored");
    extract(&out, &restored, &Job::default())?;
    assert!(fs::read(restored.join("source"))? == data);
    Ok(())
}

#[test]
fn encrypted_edit_requires_correct_password_and_preserves_protection() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("member");
    fs::write(&source, b"private")?;
    let path = tmp.path().join("example.qfold");
    let output = tmp.path().join("updated.qfold");
    let mut job = Job::default();
    job.set_password("edit-test".into())?;
    create(&path, &[source], &job)?;
    let changes = Edits {
        rename: vec![("member".into(), "renamed".into())],
        ..Edits::default()
    };
    assert!(edit(&path, &output, &changes, &Job::default()).is_err());
    assert!(!output.exists());
    edit(&path, &output, &changes, &job)?;
    assert!(test(&output, &Job::default()).is_err());
    let out = tmp.path().join("contents");
    extract(&output, &out, &job)?;
    assert_eq!(fs::read(out.join("renamed"))?, b"private");
    Ok(())
}
