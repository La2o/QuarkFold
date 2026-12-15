use super::*;
use quarkfold_engine::{Edits, create};
use std::time::Instant;

fn frame(app: &mut App, ctx: &Context, input: RawInput) -> FullOutput {
    ctx.run(input, |ctx| {
        if !app.update_jobs(ctx) {
            app.panels(ctx);
            app.dialogs(ctx);
        }
    })
}

fn close_request(app: &mut App, ctx: &Context) {
    let mut input = compact_input(1.25);
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    let result = frame(app, ctx, input);
    assert!(
        result.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::CancelClose)
    );
    assert!(app.queue.close == Close::Confirming);
}

fn click(app: &mut App, ctx: &Context, label: &str) {
    let _ = frame(app, ctx, compact_input(1.5));
    let result = frame(app, ctx, compact_input(1.5));
    let pos = visible_label(&result, label);
    for pressed in [true, false] {
        let mut input = compact_input(1.5);
        input.events.push(Event::PointerMoved(pos));
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        let _ = frame(app, ctx, input);
    }
}

fn await_close(app: &mut App, ctx: &Context) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let result = frame(app, ctx, compact_input(1.5));
        if result.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::Close)
        {
            assert!(app.running.is_none() && !app.queue.busy());
            return;
        }
        assert!(Instant::now() < deadline, "workers did not stop");
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn close_precedes_dequeue_and_keep_open_preserves_password_job() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let src = dir.path().join("file");
    let output = dir.path().join("protected.zip");
    fs::write(&src, b"example")?;
    app.queue
        .enqueue(vec![src], output.clone(), Job::default(), true)
        .unwrap();
    close_request(&mut app, &ctx);
    assert!(!app.queue.prompting && app.queue.waiting.len() == 1);
    click(&mut app, &ctx, "Keep open");
    let _ = frame(&mut app, &ctx, compact_input(1.25));
    assert!(app.queue.prompting && app.password_prompt.is_some());
    close_request(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel jobs and exit");
    assert!(app.password_prompt.is_none());
    await_close(&mut app, &ctx);
    assert!(!output.exists());
    Ok(())
}

#[test]
fn confirmed_exit_wakes_paused_writer_and_discards_pending_jobs() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let src = dir.path().join("file");
    fs::write(&src, b"example")?;
    let task = Task::Create(vec![src.clone()], dir.path().join("paused.qfold"));
    let job = app.job_for(&task);
    job.pause();
    let worker = Running::start(&ctx, task, job);
    let paused = worker.job.clone();
    app.queue.active = Some(worker);
    app.start(
        &ctx,
        Task::Create(vec![src], dir.path().join("waiting.zip")),
    );
    close_request(&mut app, &ctx);
    assert_eq!(app.queue.waiting.len(), 1);
    click(&mut app, &ctx, "Cancel jobs and exit");
    assert!(paused.cancelled.load(Relaxed) && !paused.is_paused());
    await_close(&mut app, &ctx);
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
fn close_during_foreground_edit_preserves_original_and_cleans_stage() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let src = dir.path().join("sample");
    // A full Small frame leaves time to observe the rebuild after unpacking.
    let bytes = b"Repeatable sample payload for the archive editor. ".repeat(50_000);
    fs::write(&src, &bytes)?;
    let archive = dir.path().join("original.qfold");
    create(&archive, &[src], &Job::default())?;
    let original = fs::read(&archive)?;
    let output = dir.path().join("updated.qfold");
    let task = Task::Edit(
        archive.clone(),
        output.clone(),
        Edits {
            rename: vec![("sample".into(), "renamed".into())],
            ..Edits::default()
        },
    );
    let mut job = app.job_for(&task);
    job.options.preset = Preset::Small;
    let worker = Running::start(&ctx, task, job);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if worker.job.progress().unwrap().phase == "Archiving" {
            worker.job.pause();
            break;
        }
        assert!(matches!(worker.rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    app.running = Some(worker);
    close_request(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel jobs and exit");
    await_close(&mut app, &ctx);
    assert_eq!(fs::read(&archive)?, original);
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn cancelling_edit_leaves_background_work_alone() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let src = dir.path().join("sample");
    fs::write(&src, b"sample")?;
    let archive = dir.path().join("original.qfold");
    create(&archive, std::slice::from_ref(&src), &Job::default())?;
    let original = fs::read(&archive)?;
    let output = dir.path().join("updated.qfold");
    let task = Task::Edit(
        archive.clone(),
        output.clone(),
        Edits {
            rename: vec![("sample".into(), "renamed".into())],
            ..Edits::default()
        },
    );
    let job = app.job_for(&task);
    job.pause();
    app.running = Some(Running::start(&ctx, task, job));
    let bg = Task::Create(vec![src], dir.path().join("other.zip"));
    let job = app.job_for(&bg);
    job.pause();
    app.queue.active = Some(Running::start(&ctx, bg, job));

    click(&mut app, &ctx, "Cancel");
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.running.is_some() {
        assert!(Instant::now() < deadline, "edit did not stop");
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(app.message, "Cancelled", "{:?}", app.error);
    assert!(app.error.is_none());
    let paused = app.queue.active.as_ref().unwrap().job.clone();
    assert!(paused.is_paused() && !paused.cancelled.load(Relaxed));
    app.shutdown();
    assert!(paused.cancelled.load(Relaxed));
    assert_eq!(fs::read(&archive)?, original);
    assert!(!output.exists());
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}
