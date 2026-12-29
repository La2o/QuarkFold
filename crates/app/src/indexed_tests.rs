use super::*;
use quarkfold_engine::QfoldMode;

fn run(app: &App, ctx: &Context, task: Task) -> anyhow::Result<Done> {
    let job = app.job_for(&task);
    Running::start(ctx, task, job)
        .rx
        .recv_timeout(Duration::from_secs(30))?
}

#[test]
fn open_member_rechecks_the_archive_during_password_retry() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
    let file = tmp.path().join("notes.txt");
    let archive = tmp.path().join("private.qfold");
    fs::write(&file, b"private")?;
    let mut settings = Job::default();
    settings.set_password(filename(tmp.path()))?;
    quarkfold_engine::create(&archive, &[file], &settings)?;
    let request = Member {
        archive: archive.clone(),
        name: "notes.txt".to_owned(),
        size: 7,
        stamp: App::archive_stamp(&archive).unwrap(),
        confirmed: true,
    };
    let Done::PasswordNeeded(task, false) = run(&app, &ctx, Task::OpenMember(request))? else {
        panic!("Expected a fresh password prompt");
    };
    let mut wrong = app.job_for(&task);
    wrong.set_password(format!("wrong-{}", filename(tmp.path())))?;
    let Done::PasswordNeeded(task, true) = Running::start(&ctx, task, wrong)
        .rx
        .recv_timeout(Duration::from_secs(60))??
    else {
        panic!("Expected the same member to be retried");
    };
    assert!(matches!(&task, Task::OpenMember(m) if m.name == "notes.txt" && m.confirmed));
    fs::write(archive, b"replaced")?;
    let Err(error) = run(&app, &ctx, task) else {
        panic!("A changed archive must stop before opening");
    };
    assert_eq!(error.to_string(), view::ARCHIVE_CHANGED);
    Ok(())
}

#[test]
fn indexed_is_default_and_waits_for_password_confirmation() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    assert_eq!(app.format, Some(Format::Qf));
    let create = Task::Create(vec![root.clone()], "sample.qfold".into());
    let job = app.job_for(&create);
    assert_eq!(job.options.qfold_mode, QfoldMode::Auto);
    assert!(!job.options.deduplicate && !job.options.deep_deduplicate);
    assert_eq!(
        app.job_for(&Task::Bench(vec![root])).options.qfold_mode,
        QfoldMode::Auto
    );
    assert_eq!(
        app.job_for(&Task::Create(vec![], "sample.zip".into()))
            .options
            .qfold_mode,
        QfoldMode::Auto
    );
    app.protect = true;
    app.start(&ctx, create);
    assert!(app.running.is_none() && app.password_prompt.is_some());
    assert!(app.error.is_none());
}

#[test]
fn adaptive_settings_stay_in_their_scope() {
    let mut app = App::with_args(&Context::default(), std::iter::empty());
    app.format = Some(Format::Qf);
    let create = Task::Create(vec![], "demo.qfold".into());
    assert!(!app.job_for(&create).options.thorough);
    app.thorough = true;
    app.memory_mib = 64;
    let job = app.job_for(&create);
    assert!(job.options.thorough);
    assert_eq!(job.options.memory_mib, 64);
    assert!(app.job_for(&Task::Bench(vec![])).options.thorough);
    assert!(
        app.job_for(&Task::Preview(vec![], Format::Qf))
            .options
            .thorough
    );
    app.format = None;
    assert!(!app.job_for(&create).options.thorough);
    assert!(
        !app.job_for(&Task::Create(vec![], "demo.zip".into()))
            .options
            .thorough
    );
}

#[test]
fn max_cpu_respects_memory_and_only_affects_creation_and_comparison() {
    let mut app = App::with_args(&Context::default(), std::iter::empty());
    let create = Task::Create(vec![], "sample.qfold".into());
    assert!(!app.max_cpu);
    assert!(app.job_for(&create).options.threads <= 8);
    app.available_threads = 24;
    app.max_cpu = true;
    app.memory_mib = 64;
    let job = app.job_for(&create);
    assert_eq!(job.options.threads, 24);
    assert_eq!(job.options.memory_mib, 64);
    assert_eq!(app.job_for(&Task::Bench(vec![])).options.threads, 24);
    assert!(
        app.job_for(&Task::Test("sample.qfold".into()))
            .options
            .threads
            <= 8
    );
}

#[test]
fn benchmark_and_creation_presets_are_independent() {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.format = Some(Format::Seven);
    app.preset = Format::Seven.default_preset();
    let create = Task::Create(vec![], "backup.7z".into());
    let bench = Task::Bench(vec![]);
    assert_eq!(app.job_for(&create).options.preset, Preset::Small);
    assert_eq!(app.job_for(&bench).options.preset, Preset::Balanced);
    app.benchmark_preset = Preset::Fast;
    assert_eq!(app.job_for(&create).options.preset, Preset::Small);
    assert_eq!(app.job_for(&bench).options.preset, Preset::Fast);
}

#[test]
fn live_statistics_fit_the_minimum_window() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let input = tmp.path().join("source");
    fs::write(&input, vec![7; 65536])?;
    let task = Task::Create(vec![input], tmp.path().join("output.zip"));
    let job = app.job_for(&task);
    let run = Running::start(&ctx, task, job);
    let Done::Created(_, summary) = run.rx.recv_timeout(Duration::from_secs(30))?? else {
        panic!("expected creation");
    };
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
    let ratio = ratio(summary.packed, summary.bytes);
    // Hold the last progress snapshot open without polling the worker.
    app.running = Some(run);
    for dark in [false, true] {
        app.dark = dark;
        theme::apply(&ctx, dark);
        let mut render = || {
            ctx.run(
                RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| app.dialogs(ctx),
            )
        };
        let _ = render();
        let _ = render();
        let out = render();
        for label in [
            "Time left in phase",
            "Compression ratio",
            "Archive written",
            "All bytes processed in this phase",
            "Elapsed",
            &ratio,
            "Cancel",
        ] {
            assert!(
                out.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text() == label && viewport.contains(t.pos)
                && viewport.contains(t.pos + t.galley.size()))),
                "missing or clipped {label}"
            );
        }
    }
    Ok(())
}

#[test]
fn encrypted_selection_preserves_requested_paths_when_prompting() -> anyhow::Result<()> {
    encrypted_selection("protected.qfold", QfoldMode::Indexed)
}

#[test]
fn v6_password_and_selection() -> anyhow::Result<()> {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    assert_eq!(app.preset, Preset::Balanced);
    app.pending = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))];
    app.format = Some(Format::Qf);
    app.protect = true;
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
    let mut render = || {
        ctx.run(
            RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| app.dialogs(ctx),
        )
    };
    let _ = render();
    let _ = render();
    let out = render();
    for label in [
        "QuarkFold v6",
        "Protect with password",
        "Choose destination…",
    ] {
        assert!(
            out.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text().contains(label)
                    && viewport.contains(t.pos)
                    && viewport.contains(t.pos + t.galley.size())
            )),
            "{label} must remain visible"
        );
    }
    app.start(
        &ctx,
        Task::Create(app.pending.clone(), "protected.qfold".into()),
    );
    assert!(app.password_prompt.is_some());
    assert!(app.running.is_none() && app.error.is_none());
    encrypted_selection("protected.qfold", QfoldMode::V6)
}

fn encrypted_selection(name: &str, mode: QfoldMode) -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
    let output = tmp.path().join("out");
    let input = tmp.path().join("notes");
    let archive = tmp.path().join(name);
    fs::write(&input, b"selected bytes")?;
    let mut job = Job::default();
    job.options.qfold_mode = mode;
    job.set_password("test password".into())?;
    quarkfold_engine::create(&archive, &[input], &job)?;
    let Done::Open(_, _, true) = Running::start(&ctx, Task::Open(archive.clone()), job)
        .rx
        .recv_timeout(Duration::from_secs(60))??
    else {
        panic!("Encrypted indexed archives should support selection");
    };
    let task = Task::ExtractSelected(archive, output.clone(), vec!["notes".into()]);
    let Done::PasswordNeeded(task, false) = run(&app, &ctx, task)? else {
        panic!("Expected a password prompt");
    };
    assert!(!output.exists());
    let mut retry = app.job_for(&task);
    retry.set_password("test password".into())?;
    let Done::Extracted(path, _) = Running::start(&ctx, task, retry)
        .rx
        .recv_timeout(Duration::from_secs(60))??
    else {
        panic!("Expected extraction to complete");
    };
    assert_eq!(path, output);
    assert_eq!(fs::read(output.join("notes"))?, b"selected bytes");
    Ok(())
}

#[test]
fn indexed_selection_restores_a_subtree_without_its_siblings() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
    let folder = tmp.path().join("projects");
    let archive = tmp.path().join("backup.qfold");
    let output = tmp.path().join("restore");
    fs::create_dir_all(folder.join("drafts"))?;
    fs::write(folder.join("drafts/story.txt"), "notes")?;
    fs::write(folder.join("story.txt"), "other")?;
    run(&app, &ctx, Task::Create(vec![folder], archive.clone()))?;
    let Done::Open(path, rows, true) = run(&app, &ctx, Task::Open(archive.clone()))? else {
        panic!("Expected an indexed archive");
    };
    app.archive = Some(path);
    app.archive_indexed = true;
    app.rows = rows;
    assert!(!app.extracting_selection());
    let index = app
        .rows
        .iter()
        .position(|r| r.dir && r.name == "projects/drafts")
        .unwrap();
    app.selected.insert(index);
    assert!(app.extracting_selection());
    let task = app.extract_task(archive, output.clone());
    assert!(matches!(&task, Task::ExtractSelected(_, _, names) if names == &["projects/drafts"]));
    run(&app, &ctx, task)?;
    assert_eq!(
        fs::read(output.join("projects/drafts/story.txt"))?,
        b"notes"
    );
    assert!(!output.join("projects/story.txt").exists());
    app.browse(output);
    assert!(!app.archive_indexed && !app.extracting_selection());
    Ok(())
}

#[test]
fn recovery_repairs_a_separate_copy_of_an_arbitrary_file() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
    let source = tmp.path().join("source.bin");
    let records = tmp.path().join("source.bin.qfr");
    let output = tmp.path().join("repaired.bin");
    let original = vec![31; (1 << 20) + 54];
    fs::write(&source, &original)?;
    run(
        &app,
        &ctx,
        Task::Recovery(source.clone(), records.clone(), Default::default()),
    )?;
    let mut damaged = original.clone();
    damaged[17] = 42;
    fs::write(&source, &damaged)?;
    let result = run(
        &app,
        &ctx,
        Task::Repair(source.clone(), records, output.clone()),
    )?;
    assert!(matches!(result, Done::Repaired(path, 1) if path == output));
    assert_eq!(fs::read(output)?, original);
    assert_eq!(fs::read(source)?, damaged);
    Ok(())
}

#[test]
fn older_archives_read_normally_and_edits_create_a_new_v6_copy() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(root.to_owned()));
    let source = root.join("old.txt");
    fs::write(&source, b"previous archive")?;
    // Only the fixture generator chooses an older writer.
    for (v, mode) in [(2, QfoldMode::Legacy), (5, QfoldMode::Indexed)] {
        let mut fixture = Job::default();
        fixture.options.qfold_mode = mode;
        let archive = root.join(format!("v{v}.qfold"));
        quarkfold_engine::create(&archive, std::slice::from_ref(&source), &fixture)?;
        let original = fs::read(&archive)?;
        assert_eq!(original[7], v);
        let Done::Open(_, entries, indexed) = run(&app, &ctx, Task::Open(archive.clone()))? else {
            panic!("Expected an archive");
        };
        assert_eq!(indexed, v == 5);
        assert_eq!(entries[0].name, "old.txt");
        assert!(matches!(
            run(&app, &ctx, Task::Test(archive.clone()))?,
            Done::Tested(..)
        ));
        let restored = root.join(format!("v{v}-restored"));
        run(&app, &ctx, Task::Extract(archive.clone(), restored.clone()))?;
        assert_eq!(fs::read(restored.join("old.txt"))?, b"previous archive");
        app.format = Some(Format::Zip);
        let changes = quarkfold_engine::Edits {
            rename: vec![("old.txt".into(), "new.txt".into())],
            ..Default::default()
        };
        let copy = root.join(format!("v{v}-edited.qfold"));
        run(
            &app,
            &ctx,
            Task::Edit(archive.clone(), copy.clone(), changes),
        )?;
        assert_eq!(fs::read(&archive)?, original);
        assert_eq!(&fs::read(&copy)?[..8], b"QFAR\r\n\x1a\x06");
        let out = root.join(format!("v{v}-selected"));
        run(
            &app,
            &ctx,
            Task::ExtractSelected(copy, out.clone(), vec!["new.txt".into()]),
        )?;
        assert_eq!(fs::read(out.join("new.txt"))?, b"previous archive");
    }
    Ok(())
}
