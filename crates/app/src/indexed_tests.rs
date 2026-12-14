use super::*;

fn run(app: &App, ctx: &Context, task: Task) -> anyhow::Result<Done> {
    let job = app.job_for(&task);
    Running::start(ctx, task, job)
        .rx
        .recv_timeout(Duration::from_secs(30))?
}

#[test]
fn indexed_mode_is_explicit_and_never_bypasses_password_protection() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    app.format = Some(Format::Qf);
    let create = Task::Create(vec![root.clone()], "sample.qfold".into());
    assert!(!app.job_for(&create).options.indexed);
    app.indexed = true;
    app.deduplicate = true;
    app.deep_deduplicate = true;
    let job = app.job_for(&create);
    assert!(job.options.indexed);
    assert!(!job.options.deduplicate && !job.options.deep_deduplicate);
    assert!(!app.job_for(&Task::Bench(vec![root])).options.indexed);
    assert!(
        !app.job_for(&Task::Create(vec![], "sample.zip".into()))
            .options
            .indexed
    );
    app.protect = true;
    app.start(&ctx, create);
    assert!(app.running.is_none() && app.password_prompt.is_none());
    assert!(app.error.unwrap().contains("indexed"));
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
    app.format = Some(Format::Qf);
    app.indexed = true;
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
    run(&app, &ctx, Task::Recovery(source.clone(), records.clone()))?;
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
