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
fn close_during_paused_edit_wakes_worker_and_preserves_original() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let src = dir.path().join("sample");
    fs::write(&src, b"editor input")?;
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
    // Gate the worker before it starts. A progress phase can start and
    // finish in one scheduler slice on a busy runner. The engine test
    // cancels at the exact post-write boundary separately.
    let job = app.job_for(&task);
    job.pause();
    let worker = Running::start(&ctx, task, job);
    let active = worker.job.clone();
    app.running = Some(worker);
    close_request(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel jobs and exit");
    await_close(&mut app, &ctx);
    assert!(active.cancelled.load(Relaxed) && !active.is_paused());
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

fn finish_foreground(app: &mut App, ctx: &Context) {
    let limit = Instant::now() + Duration::from_secs(15);
    while app.running.is_some() {
        assert!(Instant::now() < limit);
        app.poll(ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn preview_before_creating_and_only_successful_tests_pop_up() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("test.txt");
    let archive = dir.path().join("passed.zip");
    fs::write(&file, [18; 8192])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.pending = vec![file.clone()];
    app.protect = true;
    click(&mut app, &ctx, "Estimate");
    finish_foreground(&mut app, &ctx);
    let p = app.preview.expect("projection");
    assert!(p.packed.1 < p.bytes);
    assert!(app.password_prompt.is_none() && !archive.exists());
    assert_eq!(app.pending, std::slice::from_ref(&file));
    for dark in [true, false] {
        theme::apply(&ctx, dark);
        app.dark = dark;
        let _ = frame(&mut app, &ctx, compact_input(1.5));
        let output = frame(&mut app, &ctx, compact_input(1.5));
        for label in [
            "Choose destination…",
            "Estimate",
            "Cancel",
            "Estimated size",
            "Estimated time",
            "Space change",
        ] {
            visible_label(&output, label);
        }
    }
    click(&mut app, &ctx, "Cancel");
    assert!(app.pending.is_empty() && app.preview.is_none());
    create(&archive, &[file], &Job::default())?;
    app.start(&ctx, Task::Test(archive.clone()));
    finish_foreground(&mut app, &ctx);
    assert_eq!(app.passed.as_ref().unwrap().1.count, 1);
    assert!(!app.browser_ready());
    let _ = frame(&mut app, &ctx, compact_input(1.5));
    let output = frame(&mut app, &ctx, compact_input(1.5));
    visible_label(&output, "Archive test passed");
    visible_label(&output, "passed.zip");
    click(&mut app, &ctx, "OK");
    assert!(app.browser_ready());
    app.start(&ctx, Task::Test(archive.clone()));
    app.running.as_ref().unwrap().job.cancel();
    finish_foreground(&mut app, &ctx);
    assert!(app.passed.is_none());
    fs::write(&archive, b"damaged")?;
    app.start(&ctx, Task::Test(archive));
    finish_foreground(&mut app, &ctx);
    assert!(app.passed.is_none() && app.error.is_some());
    Ok(())
}

#[test]
fn retry_after_failure_respects_hold_settings_and_existing_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("missing.txt");
    let archive = dir.path().join("retry.qfold");
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.qfold_mode = QfoldMode::Indexed;
    app.start(&ctx, Task::Create(vec![file.clone()], archive.clone()));
    finish_foreground(&mut app, &ctx);
    assert!(app.error.take().is_some());
    app.queue.page = Page::Jobs;
    app.qfold_mode = QfoldMode::V6;
    fs::write(&archive, "occupied")?;
    assert!(app.queue.retry(0).is_err());
    assert_eq!(fs::read(&archive)?, b"occupied");
    fs::remove_file(&archive)?;
    fs::write(&file, "retry contents")?;
    click(&mut app, &ctx, "Retry");
    assert_eq!(app.queue.waiting.len(), 1);
    assert!(app.queue.retry(0).is_err());
    app.queue.hold = true;
    app.poll(&ctx);
    assert!(app.queue.active.is_none());
    assert_eq!(
        app.queue.waiting[0].job.options.qfold_mode,
        QfoldMode::Indexed
    );
    click(&mut app, &ctx, "Resume queue");
    let limit = Instant::now() + Duration::from_secs(15);
    while app.queue.busy() {
        assert!(Instant::now() < limit);
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(&fs::read(&archive)?[..8], b"QFAR\r\n\x1a\x05");
    Ok(())
}

#[test]
fn protected_retry_asks_again_before_starting() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let missing = dir.path().join("missing");
    let archive = dir.path().join("protected.zip");
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let mut job = Job::default();
    job.set_password("test-only".to_owned())?;
    app.running = Some(Running::start(
        &ctx,
        Task::Create(vec![missing], archive.clone()),
        job,
    ));
    finish_foreground(&mut app, &ctx);
    app.error = None;
    app.queue.retry(0)?;
    assert!(!app.queue.waiting[0].job.has_password());
    app.poll(&ctx);
    assert!(app.queue.prompting && app.password_prompt.is_some());
    assert!(!archive.exists() && app.queue.active.is_none());
    Ok(())
}
