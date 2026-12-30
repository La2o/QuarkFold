//! Files added without a rebuild.
use super::*;

fn join(first: Tree, second: Tree) -> Tree {
    first.into_iter().chain(second).collect()
}

/// Edit without a rebuild, restore and compare every entry.
pub(super) fn apply(
    archive: &Path,
    output: &Path,
    changes: &Edits,
    expected: &Tree,
    job: &Job,
) -> Result<()> {
    let summary = edit(archive, output, changes, job)?;
    assert!(!job.unpacked());
    let work = tempfile::tempdir()?;
    let restored = work.path().join("restored");
    assert_eq!(crate::extract(output, &restored, job)?, summary);
    assert!(tree(&restored)? == *expected);
    Ok(())
}

pub(super) fn add(paths: &[PathBuf]) -> Edits {
    Edits {
        add: paths.to_vec(),
        ..Edits::default()
    }
}

fn text(name: &str, lines: usize) -> Vec<u8> {
    (0..lines)
        .flat_map(|i| format!("{name} line {i} holds {}\n", i * i % 977).into_bytes())
        .collect()
}

/// Files that share content with each other and with those of `versions`.
fn more() -> Vec<(&'static str, Vec<u8>)> {
    let old: HashMap<_, _> = versions().into_iter().collect();
    let base = noise(20, 1_000_000);
    let second = [&base[..400_000], &noise(21, 50_000), &base[400_000..]].concat();
    let mut near = old["data/d/last.txt"].clone();
    *near.last_mut().unwrap() ^= 1;
    vec![
        ("more/a/base.bin", base.clone()),
        ("more/a/copy.bin", base),
        ("more/a/second.bin", second),
        ("more/b/one.txt", text("new", 300)),
        ("more/b/two.txt", text("new", 300)),
        ("more/c/empty", Vec::new()),
        ("more/c/near.txt", near),
        ("more/c/old.bin", old["data/a/base.bin"].clone()),
        ("more/c/old.txt", old["data/a/first.txt"].clone()),
        ("more/c/recipe.bin", old["data/b/second.bin"].clone()),
    ]
}

#[test]
fn added_files_follow_the_original_blocks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &versions())?;
    write(&new, &more())?;
    fs::create_dir(new.join("more/none"))?;
    write(&new, &[("single.txt", text("single", 5))])?;
    let expected = join(tree(&source)?, tree(&new)?);
    let inputs = [new.join("more"), new.join("single.txt")];
    for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
        for threads in [1, 8] {
            let mut job = Job::default();
            job.options.preset = preset;
            job.options.threads = threads;
            job.options.thorough = true;
            let archive = dir.path().join(format!("{preset:?}-{threads}.qfold"));
            let output = dir
                .path()
                .join(format!("{preset:?}-{threads}-edited.qfold"));
            create(&archive, &[source.join("data")], &job)?;
            apply(&archive, &output, &add(&inputs), &expected, &job)?;

            let (old, mut before) = blocks(&archive, &job)?;
            let (records, mut after) = blocks(&output, &job)?;
            assert!(after.map.len() > before.map.len());
            for i in 0..before.map.len() {
                assert!(before.payload(i)? == after.payload(i)?, "{i}");
            }
            for (a, b) in old.iter().zip(&records) {
                assert_eq!((&a.entry, a.mtime), (&b.entry, b.mtime));
            }
            let kinds: HashMap<_, _> = records
                .iter()
                .map(|r| (r.entry.name.as_str(), r.kind))
                .collect();
            for (name, original) in [
                ("more/a/copy.bin", "more/a/base.bin"),
                ("more/b/two.txt", "more/b/one.txt"),
                ("more/c/old.bin", "data/a/base.bin"),
                ("more/c/old.txt", "data/a/first.txt"),
            ] {
                let Kind::Copy(id) = kinds[name] else {
                    panic!("{name} is stored again");
                };
                assert_eq!(records[id].entry.name, original);
            }
            assert!(matches!(kinds["more/a/second.bin"], Kind::Recipe(_)));
            // A copy cannot refer to a recipe, but the same recipe can be
            // stored again.
            let recipes =
                ["data/b/second.bin", "more/c/recipe.bin"].map(|name| match kinds[name] {
                    Kind::Recipe(n) => n,
                    _ => panic!("{name} is stored in full"),
                });
            assert_eq!(recipes[0], recipes[1]);
            for name in ["more/c/near.txt", "single.txt"] {
                assert!(matches!(kinds[name], Kind::File), "{name}");
            }
        }
    }
    Ok(())
}

#[test]
fn additions_never_refer_to_removed_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &versions())?;
    write(&new, &more())?;
    let third = versions().swap_remove(8);
    assert_eq!(third.0, "data/c/third.bin");
    write(&new, &[("more/c/third.bin", third.1)])?;
    let archive = dir.path().join("original.qfold");
    let mut job = Job::default();
    job.options.thorough = true;
    create(&archive, &[source.join("data")], &job)?;
    // What an added file equal to the first version refers to, and whether the
    // second and third version are copies or recipes. Without the first
    // version, the second one becomes an ordinary file.
    for (i, (names, heir, second, third)) in [
        (
            &["data/a/base.bin"][..],
            Some("data/b/copy.bin"),
            "recipe",
            "recipe",
        ),
        // The first version is now a different entry.
        (
            &["data/a", "data/b/copy.bin"],
            Some("data/c/again.bin"),
            "recipe",
            "recipe",
        ),
        (
            &["data/a", "data/b/copy.bin", "data/c/again.bin"],
            None::<&str>,
            "copy",
            "recipe",
        ),
        (&["data"], None, "new", "new"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut expected = tree(&source)?;
        expected.retain(|name, _| !removed(name, names));
        let expected = join(expected, tree(&new)?);
        let changes = Edits {
            remove: names.iter().map(|n| n.to_string()).collect(),
            ..add(&[new.join("more")])
        };
        let output = dir.path().join(format!("{i}.qfold"));
        apply(&archive, &output, &changes, &expected, &job)?;
        let (records, _) = blocks(&output, &job)?;
        let added = records.iter().find(|r| r.entry.name == "more/c/old.bin");
        match (added.unwrap().kind, heir) {
            (Kind::Copy(id), Some(name)) => assert_eq!(records[id].entry.name, name),
            (Kind::File, None) => {}
            _ => panic!("{i}"),
        }
        let kind = |name: &str| {
            let record = records.iter().find(|r| r.entry.name == name);
            record.map(|r| r.kind)
        };
        for (old, new, expected) in [
            ("data/b/second.bin", "more/c/recipe.bin", second),
            ("data/c/third.bin", "more/c/third.bin", third),
        ] {
            match (kind(old), kind(new).unwrap()) {
                (Some(Kind::File), Kind::Copy(id)) => {
                    assert_eq!((records[id].entry.name.as_str(), expected), (old, "copy"));
                }
                (Some(Kind::Recipe(a)), Kind::Recipe(b)) => {
                    assert_eq!((a, expected), (b, "recipe"))
                }
                (None, _) => assert_eq!(expected, "new"),
                _ => panic!("{i} {new}"),
            }
        }
    }
    Ok(())
}

#[test]
fn files_are_replaced_and_taken_paths_are_refused() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(
        &source,
        &[
            ("note.txt", text("old", 90)),
            ("folder/file.txt", text("file", 90)),
            ("other.txt", text("other", 90)),
        ],
    )?;
    write(
        &new,
        &[
            ("note.txt", text("new", 80)),
            ("folder", text("not a folder", 9)),
            ("upper/NOTE.TXT", text("upper", 9)),
        ],
    )?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let job = Job::default();
    let inputs = ["note.txt", "folder", "other.txt"].map(|n| source.join(n));
    create(&archive, &inputs, &job)?;

    let mut expected = tree(&source)?;
    let old = expected.remove("note.txt").unwrap();
    expected.insert("note.txt".into(), tree(&new)?["note.txt"].clone());
    let replace = Edits {
        remove: vec!["note.txt".into()],
        ..add(&[new.join("note.txt")])
    };
    apply(&archive, &output, &replace, &expected, &job)?;
    fs::remove_file(&output)?;
    let keep = Edits {
        rename: vec![("note.txt".into(), "older.txt".into())],
        ..add(&[new.join("note.txt")])
    };
    expected.insert("older.txt".into(), old);
    apply(&archive, &output, &keep, &expected, &job)?;
    fs::remove_file(&output)?;

    let count = fs::read_dir(dir.path())?.count();
    for (path, message) in [
        ("note.txt", "Duplicate path"),
        ("upper/NOTE.TXT", "Duplicate path"),
        ("folder", "Duplicate path"),
    ] {
        let error = edit(&archive, &output, &add(&[new.join(path)]), &job).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }
    // The folder record is gone, but its file is still there.
    let below = Edits {
        rename: vec![("other.txt".into(), "folder.txt/other.txt".into())],
        ..add(&[new.join("folder.txt")])
    };
    fs::write(new.join("folder.txt"), b"file")?;
    let error = edit(&archive, &output, &below, &job).unwrap_err();
    assert!(format!("{error:#}").contains("File used as a directory"));
    assert_eq!(fs::read_dir(dir.path())?.count(), count);
    Ok(())
}

#[test]
fn a_source_that_changes_during_the_edit_is_refused() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &[("data/file.bin", noise(1, 100_000))])?;
    let archive = dir.path().join("original.qfold");
    create(&archive, &[source.join("data")], &Job::default())?;
    let output = dir.path().join("edited.qfold");
    fs::create_dir(&new)?;
    let count = fs::read_dir(dir.path())?.count();
    // One is stored, the other refers to the file in the archive.
    for bytes in [noise(2, 100_000), noise(1, 100_000)] {
        for size in [100_000, 99_999, 100_001] {
            write(&new, &[("added.bin", bytes.clone())])?;
            let path = new.join("added.bin");
            let changed = path.clone();
            let job = Job {
                staged: Some(Box::new(move || {
                    fs::write(&changed, noise(3, size)).unwrap();
                })),
                ..Job::default()
            };
            let error = edit(&archive, &output, &add(&[path]), &job).unwrap_err();
            assert!(format!("{error:#}").contains("Source changed"), "{error:#}");
            assert_eq!(fs::read_dir(dir.path())?.count(), count);
        }
    }
    Ok(())
}

#[test]
fn limits_count_old_and_new_entries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write(dir.path(), &[("a/1", vec![1; 1000]), ("b/2", vec![2; 500])])?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    create(&archive, &[dir.path().join("a")], &Job::default())?;
    let changes = add(&[dir.path().join("b")]);
    let count = fs::read_dir(dir.path())?.count();
    for (entries, bytes) in [(3, 1500), (4, 1499)] {
        let mut job = Job::default();
        job.options.max_entries = entries;
        job.options.max_bytes = bytes;
        let error = edit(&archive, &output, &changes, &job).unwrap_err();
        assert!(format!("{error:#}").contains("exceeds limits"));
        assert_eq!(fs::read_dir(dir.path())?.count(), count);
    }
    let mut job = Job::default();
    job.options.max_entries = 4;
    job.options.max_bytes = 1500;
    assert_eq!(edit(&archive, &output, &changes, &job)?.bytes, 1500);
    Ok(())
}

#[test]
fn cancelling_at_any_point_leaves_nothing_behind() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &versions())?;
    write(&new, &more())?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let mut job = Job::default();
    job.options.thorough = true;
    create(&archive, &[source.join("data")], &job)?;
    let changes = Edits {
        remove: vec!["data/a/base.bin".into(), "data/d/last.txt".into()],
        ..add(&[new.join("more")])
    };
    let count = fs::read_dir(dir.path())?.count();
    let mut checks = 1;
    loop {
        let mut job = Job::default();
        job.options.thorough = true;
        job.checks.store(checks, Relaxed);
        if edit(&archive, &output, &changes, &job).is_ok() {
            assert!(!job.cancelled.load(Relaxed));
            break;
        }
        assert!(job.cancelled.load(Relaxed));
        assert_eq!(fs::read_dir(dir.path())?.count(), count, "{checks}");
        checks += checks / 6 + 1;
    }
    assert!(checks > 100, "{checks}");
    let job = Job {
        cancel_after_staging: true,
        ..Job::default()
    };
    fs::remove_file(&output)?;
    assert!(edit(&archive, &output, &changes, &job).is_err());
    assert_eq!(fs::read_dir(dir.path())?.count(), count);
    Ok(())
}

#[test]
fn edited_archives_can_be_edited_again() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    write(&source, &versions())?;
    write(&new, &more())?;
    let last = [
        ("last/base.bin", noise(20, 1_000_000)),
        ("last/old.bin", noise(1, 1_500_000)),
    ];
    write(&new, &last)?;
    for preset in [Preset::Balanced, Preset::Small] {
        let mut job = Job::default();
        job.options.preset = preset;
        job.options.thorough = true;
        let mut archive = dir.path().join(format!("{preset:?}.qfold"));
        create(&archive, &[source.join("data")], &job)?;
        let mut expected = tree(&source)?;
        let added = tree(&new)?;
        // The last steps remove files that added ones refer to.
        for (i, (names, folder)) in [
            (&[][..], Some("more")),
            (&["data/a/base.bin", "more/b/one.txt"], None),
            (&[], Some("last")),
            (&["more/a/base.bin", "data/b/copy.bin"], None),
            (&["data", "more"], None),
        ]
        .into_iter()
        .enumerate()
        {
            expected.retain(|name, _| !removed(name, names));
            let add = folder.map(|f| new.join(f)).into_iter().collect();
            if let Some(folder) = folder {
                let entries = added.iter().filter(|(name, _)| removed(name, &[folder]));
                expected.extend(entries.map(|(name, entry)| (name.clone(), entry.clone())));
            }
            let changes = Edits {
                add,
                remove: names.iter().map(|n| n.to_string()).collect(),
                ..Edits::default()
            };
            let output = dir.path().join(format!("{preset:?}-{i}.qfold"));
            apply(&archive, &output, &changes, &expected, &job)?;
            archive = output;
        }
    }
    Ok(())
}

/// Words in no order, which PPMd compresses best.
fn prose(seed: u64) -> Vec<u8> {
    noise(seed, 40_000)
        .iter()
        .flat_map(|x| {
            format!(
                "{} ",
                ["some", "words", "without", "order"][usize::from(x % 4)]
            )
            .into_bytes()
        })
        .collect()
}

#[test]
fn additions_keep_the_compression_of_a_small_archive() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write(
        dir.path(),
        &[
            ("text.txt", prose(1)),
            ("noise.bin", noise(1, 200_000)),
            ("new.txt", prose(2)),
        ],
    )?;
    let new = add(&[dir.path().join("new.txt")]);
    let small = Preset::Small;
    let mut number = 0;
    for (name, original, preset, dense) in [
        ("text.txt", small, Preset::Balanced, true),
        ("text.txt", small, Preset::Fast, true),
        // No old block tells that this is a Small archive.
        ("noise.bin", small, small, true),
        ("noise.bin", small, Preset::Balanced, false),
        ("text.txt", Preset::Balanced, Preset::Balanced, false),
    ] {
        number += 1;
        let archive = dir.path().join(format!("{number}.qfold"));
        let output = dir.path().join(format!("{number}-edited.qfold"));
        let mut job = Job::default();
        job.options.preset = original;
        create(&archive, &[dir.path().join(name)], &job)?;
        job.options.preset = preset;
        edit(&archive, &output, &new, &job)?;
        let (_, blocks) = blocks(&output, &job)?;
        let last = blocks.map.last().unwrap();
        assert_eq!(qf::is_dense(last.kind), dense, "{number}");
    }
    Ok(())
}

#[test]
fn many_files_of_one_size_are_compared_within_the_budget() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    // They differ only after the part that is compared first.
    let file = |i: u64| [vec![7; 66_000], noise(i + 1, 500)].concat();
    for (root, first) in [(source.join("old"), 0), (new.join("new"), 8)] {
        fs::create_dir_all(&root)?;
        for i in 0..16 {
            fs::write(root.join(format!("{i:02}")), file(first + i))?;
        }
    }
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let job = Job::default();
    create(&archive, &[source.join("old")], &job)?;
    let expected = join(tree(&source)?, tree(&new)?);
    apply(&archive, &output, &add(&[new.join("new")]), &expected, &job)?;

    let (sources, _) = collect(&[new.join("new")], None, &job)?;
    let find = |budget| -> Result<HashMap<usize, usize>> {
        let (plan, _) = plan(&archive, &add(&[]), &sources, &job)?.unwrap();
        let (mut blocks, stored) = (plan.blocks, plan.stored);
        let known = known(&mut blocks, &stored, &sources, budget, &job)?;
        Ok(known
            .into_iter()
            .map(|(i, n)| (i, stored[n].place))
            .collect())
    };
    assert_eq!(find(1 << 40)?.len(), 8);
    assert_eq!(find(0)?.len(), 0);
    // Comparisons that fail use up the budget as well.
    let some = find(22 << 20)?.len();
    assert!((1..8).contains(&some), "{some}");
    let (records, _) = blocks(&archive, &job)?;
    for (new, old) in find(1 << 40)? {
        let name = &records[old].entry.name;
        assert!(fs::read(&sources[new].path)? == fs::read(source.join(name))?);
    }
    Ok(())
}

#[test]
fn the_budget_counts_every_decoded_block() -> Result<()> {
    // Each block repeats part of the previous one.
    let mut out = Vec::new();
    let data: Vec<Vec<u8>> = (0..12u64)
        .map(|i| {
            let part = |i: u64| noise(i + 1, 256 << 10);
            [part(i), part(i + 1)].concat()
        })
        .collect();
    let total = 12 * (512 << 10);
    let frames = qf::encode(&mut out, 3, 1, total, 6, |stream| {
        for block in &data {
            stream.write_all(block)?;
            stream.submit()?;
        }
        Ok(())
    })?;
    let mut records = Builder::new(1)?;
    let entry = Entry {
        name: "file".into(),
        dir: false,
        size: total,
    };
    records.push(&entry, 0, Kind::File)?;
    records.finish(&mut out, &frames)?;
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("a.qfold");
    fs::write(&archive, out)?;
    let job = Job::default();
    let (_, mut chain) = blocks(&archive, &job)?;
    assert!(chain.map[1..].iter().all(|b| b.sources == 1));

    let mut budget = total - 1;
    assert!(chain.content_within(11, &mut budget, &job)?.is_none());
    // Nothing was decoded, so there is room for something else.
    assert_eq!(budget, total - 1 - DIFFERENT);
    let mut budget = total;
    assert!(*chain.content_within(11, &mut budget, &job)?.unwrap() == data[11]);
    assert_eq!(budget, 0);
    // What is held already is free.
    assert!(chain.content_within(11, &mut 0, &job)?.is_some());
    chain.release();
    assert!(chain.content_within(11, &mut 0, &job)?.is_none());

    let cancelled = Job::default();
    cancelled.checks.store(5, Relaxed);
    let mut budget = total;
    assert!(chain.content_within(11, &mut budget, &cancelled).is_err());
    assert!(*chain.content(11)? == data[11]);
    Ok(())
}

#[test]
fn a_damaged_candidate_never_becomes_a_wrong_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    let bytes = text("same", 9000);
    write(&source, &[("old.txt", bytes.clone())])?;
    write(&new, &[("new.txt", bytes)])?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let job = Job::default();
    create(&archive, &[source.join("old.txt")], &job)?;
    let original = fs::read(&archive)?;
    let damaged = dir.path().join("damaged.qfold");
    let (records, data) = blocks(&archive, &job)?;
    assert_eq!(records.len(), 1);
    let end = data.map.last().unwrap();
    let end = end.physical + 13 + u64::from(end.frame.packed);
    let count = fs::read_dir(dir.path())?.count() + 1;
    for i in 0..24 {
        let mut bytes = original.clone();
        bytes[8 + i * (end as usize - 9) / 23] ^= 1 << (i % 8);
        fs::write(&damaged, bytes)?;
        assert!(edit(&damaged, &output, &add(&[new.join("new.txt")]), &job).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), count);
    }
    Ok(())
}

#[test]
fn too_many_blocks_use_the_full_rebuild() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("a.qfold");
    let new = dir.path().join("new.txt");
    fs::write(&new, b"new")?;
    let write = |count: u32| -> Result<()> {
        let mut out = crate::indexed::V6.to_vec();
        let frame = Frame {
            raw: 1,
            packed: 1,
            crc: crc32fast::hash(b"a"),
        };
        for _ in 0..count {
            out.push(0);
            out.extend(1u32.to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend(frame.crc.to_le_bytes());
            out.push(b'a');
        }
        out.push(255);
        out.extend(u64::from(count).to_le_bytes());
        out.extend(crc32fast::hash(&vec![b'a'; count as usize]).to_le_bytes());
        let mut records = Builder::new(1)?;
        let entry = Entry {
            name: "many".into(),
            dir: false,
            size: u64::from(count),
        };
        records.push(&entry, 0, Kind::File)?;
        records.finish(&mut out, &vec![frame; count as usize])?;
        Ok(fs::write(&archive, out)?)
    };
    let job = Job::default();
    let most = MAX_FRAMES as u32;
    for (count, fits) in [(most - 3, true), (most - 2, false)] {
        write(count)?;
        assert_eq!(
            planned(&archive, &add(std::slice::from_ref(&new)), &job)?.is_some(),
            fits
        );
    }
    write(1000)?;
    let output = dir.path().join("edited.qfold");
    let summary = edit(&archive, &output, &add(&[new]), &job)?;
    assert!(!job.unpacked());
    // The first entry has no date, so only the content is compared.
    let restored = dir.path().join("restored");
    assert_eq!(crate::extract(&output, &restored, &job)?, summary);
    assert_eq!(fs::read(restored.join("many"))?, vec![b'a'; 1000]);
    assert_eq!(fs::read(restored.join("new.txt"))?, b"new");
    assert_eq!(fs::read_dir(restored)?.count(), 2);
    Ok(())
}

#[test]
fn a_file_that_costs_too_much_does_not_end_the_search() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    const SIZE: u64 = 512 << 10;
    // Each file repeats half of the previous one, except for the last.
    let part = |i: u64| noise(i + 1, SIZE as usize / 2);
    let mut files: Vec<_> = (0..11).map(|i| [part(i), part(i + 1)].concat()).collect();
    files.push([part(20), part(21)].concat());
    let mut out = Vec::new();
    let total = files.iter().map(|b| b.len() as u64).sum();
    let frames = qf::encode(&mut out, 3, 1, total, 6, |stream| {
        for bytes in &files {
            stream.write_all(bytes)?;
            stream.submit()?;
        }
        Ok(())
    })?;
    let mut records = Builder::new(files.len())?;
    for (i, bytes) in files.iter().enumerate() {
        let entry = Entry {
            name: format!("{i}"),
            dir: false,
            size: bytes.len() as u64,
        };
        records.push(&entry, 0, Kind::File)?;
    }
    records.finish(&mut out, &frames)?;
    fs::create_dir(&source)?;
    let archive = dir.path().join("original.qfold");
    fs::write(&archive, out)?;
    let job = Job::default();
    let (_, map) = blocks(&archive, &job)?;
    let sources: Vec<_> = map.map.iter().map(|b| b.sources).collect();
    assert_eq!(sources, [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0]);

    let find = |added: usize, budget, skip: usize| -> Result<bool> {
        write(&new, &[("added", files[added].clone())])?;
        let (sources, _) = collect(&[new.join("added")], None, &job)?;
        let (plan, _) = plan(&archive, &add(&[]), &sources, &job)?.unwrap();
        let (mut blocks, stored) = (plan.blocks, plan.stored);
        let known = known(&mut blocks, &stored[skip..], &sources, budget, &job)?;
        Ok(known.get(&0) == Some(&(added - skip)))
    };
    // Every frame of the chain is charged once.
    assert!(find(5, 6 * SIZE, 5)?);
    assert!(!find(5, 6 * SIZE - 1, 5)?);
    // What does not fit is passed over.
    assert!(find(11, 2 * SIZE, 10)?);
    Ok(())
}

#[test]
fn a_file_with_the_same_checksums_is_not_a_copy() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = noise(1, 12 << 20);
    let mut twin = old.clone();
    // Any multiple of the CRC-32 polynomial leaves the checksum as it is.
    for (byte, change) in twin[6 << 20..]
        .iter_mut()
        .zip([0x41, 0x06, 0x71, 0xdb, 0x01])
    {
        *byte ^= change;
    }
    assert_eq!(crc32fast::hash(&old), crc32fast::hash(&twin));
    let new = dir.path().join("new");
    let source = dir.path().join("source");
    write(&source, &[("data/old", old)])?;
    write(&new, &[("twin", twin)])?;
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("edited.qfold");
    let job = Job::default();
    create(&archive, &[source.join("data")], &job)?;
    let expected = join(tree(&source)?, tree(&new)?);
    apply(
        &archive,
        &output,
        &add(&[new.join("twin")]),
        &expected,
        &job,
    )?;
    let (records, _) = blocks(&output, &job)?;
    assert!(matches!(records.last().unwrap().kind, Kind::File));
    Ok(())
}

#[test]
fn a_small_archive_ignores_the_preset_of_the_job() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let first = noise(3, 3_000_000);
    let second = [
        &noise(4, 5000)[..],
        &first[..150_000],
        &noise(6, 3000),
        &first[150_000..],
    ]
    .concat();
    // One long shared part between two new ones.
    let third = [
        &noise(7, 20_011)[..],
        &first[430_333..2_580_777],
        &noise(8, 20_017),
    ]
    .concat();
    write(
        dir.path(),
        &[
            ("text.txt", prose(1)),
            ("new/a.bin", first),
            ("new/b.txt", prose(2)),
            ("new/c.bin", third),
            ("new/d.txt", prose(3)),
            ("new/e.bin", second),
        ],
    )?;
    let archive = dir.path().join("original.qfold");
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    job.options.threads = 1;
    job.options.thorough = true;
    create(&archive, &[dir.path().join("text.txt")], &job)?;
    let mut edited = Vec::new();
    for preset in [Preset::Small, Preset::Balanced, Preset::Fast] {
        job.options.preset = preset;
        let output = dir.path().join(format!("{preset:?}.qfold"));
        edit(&archive, &output, &add(&[dir.path().join("new")]), &job)?;
        edited.push(fs::read(output)?);
    }
    assert!(edited[0] == edited[1] && edited[0] == edited[2]);
    let (records, _) = blocks(&dir.path().join("Small.qfold"), &job)?;
    assert!(records.iter().any(|r| matches!(r.kind, Kind::Recipe(_))));

    // The models of Small need more memory for each worker.
    let mut job = Job::default();
    job.options.preset = Preset::Balanced;
    job.options.threads = 8;
    job.options.memory_mib = 100;
    assert_eq!(workers(Preset::Small, false, 1 << 20, &job), 1);
    assert!(workers(Preset::Balanced, false, 1 << 20, &job) > 1);
    Ok(())
}

#[test]
fn an_output_inside_an_added_folder_is_refused() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write(
        dir.path(),
        &[("old", b"old".to_vec()), ("new/file", b"new".to_vec())],
    )?;
    let archive = dir.path().join("original.qfold");
    let new = dir.path().join("new");
    let job = Job::default();
    create(&archive, &[dir.path().join("old")], &job)?;
    for recompress in [false, true] {
        let changes = Edits {
            recompress,
            ..add(std::slice::from_ref(&new))
        };
        let error = edit(&archive, &new.join("edited.qfold"), &changes, &job).unwrap_err();
        assert!(format!("{error:#}").contains("outside the input folder"));
        assert_eq!(fs::read_dir(&new)?.count(), 1);
    }
    Ok(())
}

#[test]
fn limits_grow_with_the_added_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write(dir.path(), &[("a", vec![1]), ("b", vec![2])])?;
    let inputs = ["a", "b"].map(|n| dir.path().join(n));
    let (mut sources, _) = collect(&inputs, None, &Job::default())?;
    assert_eq!(most_frames(&[], &sources), 3);
    // Two frames before and after each longer file, and those it fills.
    sources[0].entry.size = 400 << 20;
    assert_eq!(most_frames(&[], &sources), 3 + 100 + 4);
    sources[1].entry.size = 64 << 10;
    assert_eq!(most_frames(&[], &sources), 3 + 100 + 8);

    assert_eq!(search_budget(0), 64 << 20);
    assert_eq!(search_budget(32 << 20), 64 << 20);
    assert_eq!(search_budget(1 << 30), 2 << 30);
    assert_eq!(search_budget(u64::MAX), u64::MAX);
    Ok(())
}

#[test]
fn progress_counts_compared_and_added_bytes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    let new = dir.path().join("new");
    let base = noise(1, 3 << 20);
    let changed = [&base[..1 << 20], &noise(2, 9000), &base[1 << 20..]].concat();
    let mut near = base.clone();
    *near.last_mut().unwrap() ^= 1;
    write(
        &source,
        &[("data/a", base.clone()), ("data/b", changed.clone())],
    )?;
    write(
        &new,
        &[
            ("new/copy", base),
            ("new/near", near),
            ("new/other", noise(3, 200_000)),
            ("new/recipe", changed),
        ],
    )?;
    let archive = dir.path().join("original.qfold");
    let mut job = Job::default();
    job.options.thorough = true;
    create(&archive, &[source.join("data")], &job)?;
    let (sources, _) = collect(&[new.join("new")], None, &job)?;
    let planned = || Ok::<_, anyhow::Error>(plan(&archive, &add(&[]), &sources, &job)?.unwrap().0);
    let progress = || (job.done.load(Relaxed), job.total.load(Relaxed));
    let added = sources.iter().map(|s| s.entry.size).sum::<u64>();

    // The bar moves during a comparison, and only once for each stored file.
    let mut plan = planned()?;
    let sizes: Vec<_> = plan.stored.iter().map(|file| file.size).collect();
    assert_eq!(sizes, [3 << 20, (3 << 20) + 9000]);
    job.done.store(0, Relaxed);
    let copy = &sources
        .iter()
        .find(|s| s.entry.name == "new/copy")
        .unwrap()
        .path;
    let mut compared = 0;
    for _ in 0..2 {
        let equal = |blocks: &mut Blocks, compared: &mut u64| {
            blocks.equals(&plan.stored[0], &[], copy, &mut (1 << 40), compared, &job)
        };
        assert!(equal(&mut plan.blocks, &mut compared)?);
        assert_eq!((compared, progress().0), (3 << 20, 3 << 20));
    }
    let total = sizes.iter().sum();
    let found = known(&mut plan.blocks, &plan.stored, &sources, 1 << 40, &job)?;
    assert_eq!(found.len(), 2);
    assert_eq!(progress(), (total, total));

    let plan = planned()?;
    let stored: u64 = plan.blocks.map.iter().map(|b| u64::from(b.frame.raw)).sum();
    plan.write(&mut Vec::new(), &sources, &job)?;
    let total = stored + added;
    assert_eq!(progress(), (total, total));
    Ok(())
}

#[test]
fn every_edit_reports_whether_it_unpacked_the_archive() -> Result<()> {
    let dir = tempfile::tempdir()?;
    write(dir.path(), &[("old", vec![1]), ("new", vec![2])])?;
    let archive = dir.path().join("original.qfold");
    let new = dir.path().join("new");
    let job = Job::default();
    create(&archive, &[dir.path().join("old")], &job)?;
    for (i, recompress) in [true, false, true].into_iter().enumerate() {
        let changes = Edits {
            recompress,
            ..add(std::slice::from_ref(&new))
        };
        edit(
            &archive,
            &dir.path().join(format!("{i}.qfold")),
            &changes,
            &job,
        )?;
        assert_eq!(job.unpacked(), recompress);
    }
    // Nothing is unpacked from a file that is not an archive.
    let junk = dir.path().join("junk.qfold");
    fs::write(&junk, b"nonsense".repeat(99))?;
    assert!(edit(&junk, &dir.path().join("out.qfold"), &add(&[new]), &job).is_err());
    assert!(!job.unpacked());
    Ok(())
}
