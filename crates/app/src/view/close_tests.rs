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
fn the_close_question_reads_from_the_top_in_arabic() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    locale::initialize(&ctx);
    let mut app = App::with_args(&ctx, std::iter::empty());
    locale::set_arabic(&ctx, true);
    let output = dir.path().join("a.zip");
    app.queue
        .enqueue(vec![dir.path().join("a")], output, Job::default(), true)
        .unwrap();
    close_request(&mut app, &ctx);
    let _ = frame(&mut app, &ctx, compact_input(1.));
    let output = frame(&mut app, &ctx, compact_input(1.));
    let text = "Closing the app cancels work in progress and discards the waiting list. Completed archives stay on disk.";
    assert!(rtl::reads_down(&output, tr(&ctx, text)));
    Ok(())
}

#[test]
fn the_line_below_the_list_keeps_its_start_in_arabic() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    locale::initialize(&ctx);
    let mut app = App::with_args(&ctx, std::iter::empty());
    let missing = dir.path().join("missing");
    let task = Task::Create(vec![missing], dir.path().join("Photos.zip"));
    app.queue.active = Some(Running::start(&ctx, task, Job::default()));
    finish_queue(&mut app, &ctx);
    let lines = [
        r"The archive was saved, but without its repair file: Destination already exists: D:\a.qfr",
        "5.3 KiB to 267 B   ·   Ratio 4.9%   ·   0.02 s",
    ];
    app.queue.history[0].detail = lines.join("\n");
    locale::set_arabic(&ctx, true);
    let _ = frame(&mut app, &ctx, compact_input(1.));
    let output = frame(&mut app, &ctx, compact_input(1.));
    let full = messages::translate(&ctx, lines[0]);
    assert!(rtl::shows_start(&output, &full));
    visible_label(&output, "·   Photos.zip");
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
    app.thorough = true;
    app.start(&ctx, Task::Create(vec![file.clone()], archive.clone()));
    finish_foreground(&mut app, &ctx);
    assert!(app.error.take().is_some());
    app.queue.page = Page::Jobs;
    app.thorough = false;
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
    assert!(app.queue.waiting[0].job.options.thorough);
    click(&mut app, &ctx, "Resume queue");
    let limit = Instant::now() + Duration::from_secs(15);
    while app.queue.busy() {
        assert!(Instant::now() < limit);
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(&fs::read(&archive)?[..8], b"QFAR\r\n\x1a\x06");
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

/// Files with these names below `dir`, and a folder for their archives.
fn group_of(dir: &Path, names: &[&str]) -> anyhow::Result<(Vec<PathBuf>, PathBuf)> {
    let items = names.iter().map(|name| dir.join(name)).collect::<Vec<_>>();
    for item in &items {
        fs::write(item, format!("contents of {}", item.display()))?;
    }
    let out = dir.join("out");
    fs::create_dir(&out)?;
    Ok((items, out))
}

fn queue_group(app: &mut App, ctx: &Context, items: &[PathBuf], out: &Path) {
    app.pending = items.to_vec();
    app.format = Some(Format::Zip);
    app.queue_separately(ctx, Format::Zip, out);
    assert!(app.error.is_none(), "{:?}", app.error);
}

fn finish_queue(app: &mut App, ctx: &Context) {
    let limit = Instant::now() + Duration::from_secs(120);
    while app.queue.busy() && app.password_prompt.is_none() {
        assert!(Instant::now() < limit, "archives did not end");
        app.poll(ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn shows(app: &mut App, ctx: &Context, text: &str) -> bool {
    use super::super::secret_tests::{settled, shown};
    shown(&settled(app, ctx), text)
}

fn counts(app: &App) -> (usize, usize, usize, usize) {
    let g = &app.queue.groups[0];
    (g.total, g.created, g.failed, g.cancelled)
}

#[test]
fn a_failure_in_a_group_stops_nothing_and_can_be_tried_again() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    queue_group(&mut app, &ctx, &items, &out);
    fs::remove_file(&items[1])?;
    finish_queue(&mut app, &ctx);
    assert!(out.join("one.zip").exists() && out.join("three.zip").exists());
    assert_eq!(fs::read_dir(&out)?.count(), 2);
    assert_eq!(counts(&app), (3, 2, 1, 0));
    assert!(app.error.is_none());
    // The bar below the files says it too, and the later success hides nothing.
    assert!(shows(&mut app, &ctx, "2 created") && shows(&mut app, &ctx, "1 failed"));
    app.queue.page = Page::Jobs;
    let reason = app.queue.history[1].detail.clone();
    assert!(app.queue.history[1].unsolved() && reason.contains("two"));
    assert!(shows(&mut app, &ctx, &reason));

    // Meanwhile somebody took the name.
    fs::write(&items[1], "here again")?;
    fs::write(out.join("two.zip"), "of somebody else")?;
    click(&mut app, &ctx, "Retry");
    finish_queue(&mut app, &ctx);
    assert_eq!(counts(&app), (3, 3, 0, 0));
    assert_eq!(fs::read(out.join("two.zip"))?, b"of somebody else");
    let entries = quarkfold_engine::list(&out.join("two (2).zip"), &Job::default())?;
    assert_eq!(entries[0].name, "two");
    assert!(shows(&mut app, &ctx, "3 created") && !shows(&mut app, &ctx, "1 failed"));
    assert_eq!(app.recent[0], out.join("two (2).zip"));
    click(&mut app, &ctx, "Clear history");
    assert!(app.queue.groups.is_empty() && app.queue.history.is_empty());
    Ok(())
}

#[test]
fn an_early_failure_stays_visible_after_many_archives() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let names = (0..60).map(|n| format!("file {n}")).collect::<Vec<_>>();
    let names = names.iter().map(String::as_str).collect::<Vec<_>>();
    let (items, out) = group_of(dir.path(), &names)?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    queue_group(&mut app, &ctx, &items, &out);
    fs::remove_file(&items[1])?;
    finish_queue(&mut app, &ctx);
    assert_eq!(counts(&app), (60, 59, 1, 0));
    assert_eq!(app.queue.history.len(), 51);
    let failed = app.queue.history.back().unwrap();
    assert!(failed.unsolved() && failed.detail.contains("file 1"));
    let reason = failed.detail.clone();
    app.queue.page = Page::Jobs;
    let _ = frame(&mut app, &ctx, compact_input(1.));
    let _ = frame(&mut app, &ctx, compact_input(1.));
    let output = frame(&mut app, &ctx, compact_input(1.));
    for text in ["59 created", "1 failed", "Retry", "file 1.zip", &reason] {
        visible_label(&output, text);
    }
    assert_eq!(app.recent, [out.join("file 59.zip")]);
    // Once it was tried again, it is history like everything else.
    app.queue.retry(50)?;
    app.queue.cancel_waiting(0);
    assert_eq!(app.queue.history.len(), 50);
    assert_eq!(counts(&app), (59, 59, 0, 0));
    Ok(())
}

/// Type the password twice into the question for new archives.
fn enter_twice(app: &mut App, ctx: &Context, password: &str) {
    use super::super::secret_tests::{frame, settled};
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert!(app.password_prompt.is_some());
    for next in [Key::Tab, Key::Enter] {
        settled(app, ctx);
        frame(app, ctx, vec![Event::Text(password.into())]);
        frame(app, ctx, vec![key(next)]);
    }
    assert!(app.password_prompt.is_none());
}

#[test]
fn a_group_asks_once_for_the_password_of_all_its_archives() -> anyhow::Result<()> {
    let secret = "correct horse";
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.protect = true;
    queue_group(&mut app, &ctx, &items, &out);
    fs::remove_file(&items[1])?;
    // A single archive behind the group gets a question of its own.
    let single = dir.path().join("single.zip");
    app.start(&ctx, Task::Create(vec![items[0].clone()], single.clone()));
    finish_queue(&mut app, &ctx);
    assert_eq!(fs::read_dir(&out)?.count(), 0);
    enter_twice(&mut app, &ctx, secret);
    assert!(app.queue.groups[0].password.is_some());
    // The next archives start although a window is open, and nothing is asked.
    app.about = true;
    while app.queue.waiting.len() > 1 || app.queue.active.is_some() {
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.password_prompt.is_none());
    app.about = false;
    finish_queue(&mut app, &ctx);
    assert_eq!(counts(&app), (3, 2, 1, 0));
    assert!(app.password_prompt.is_some() && !single.exists());
    assert!(app.queue.groups[0].password.is_none());
    enter_twice(&mut app, &ctx, "another");
    finish_queue(&mut app, &ctx);
    let open = |path: &Path, password: &str| {
        let mut job = Job::default();
        job.set_password(password.into()).unwrap();
        quarkfold_engine::test(path, &job)
    };
    for name in ["one.zip", "three.zip"] {
        let error = quarkfold_engine::test(&out.join(name), &Job::default()).unwrap_err();
        assert!(error.is::<quarkfold_engine::PasswordRequired>(), "{name}");
        open(&out.join(name), secret)?;
    }
    open(&single, "another")?;

    // The password is gone, so trying again asks again.
    fs::write(&items[1], "here again")?;
    let index = app.queue.history.iter().position(Record::unsolved).unwrap();
    app.queue.retry(index)?;
    finish_queue(&mut app, &ctx);
    enter_twice(&mut app, &ctx, secret);
    finish_queue(&mut app, &ctx);
    assert!(quarkfold_engine::test(&out.join("two.zip"), &Job::default()).is_err());
    open(&out.join("two.zip"), secret)?;
    assert!(app.queue.groups[0].password.is_none());
    for record in &app.queue.history {
        assert!(!record.detail.contains(secret) && !record.detail.contains("another"));
    }
    assert!(!app.message.contains(secret) && app.error.is_none());
    Ok(())
}

#[test]
fn leaving_the_question_of_a_group_creates_nothing() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.protect = true;
    queue_group(&mut app, &ctx, &items, &out);
    finish_queue(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel");
    assert!(app.password_prompt.is_none() && !app.queue.busy());
    assert_eq!(counts(&app), (3, 0, 0, 3));
    assert_eq!(fs::read_dir(&out)?.count(), 0);
    assert!(shows(&mut app, &ctx, "3 cancelled"));
    Ok(())
}

#[test]
fn cancelling_a_group_keeps_finished_archives_and_other_jobs() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three", "four"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    queue_group(&mut app, &ctx, &items, &out);
    let single = dir.path().join("single.zip");
    app.start(&ctx, Task::Create(vec![items[0].clone()], single.clone()));
    // Its worker stops before the first byte, however fast this PC is.
    let gate = |q: &Queue, name: &str| {
        let waits = |w: &&Waiting| w.order.path().ends_with(name);
        q.waiting.iter().find(waits).unwrap().job.pause();
    };
    gate(&app.queue, "two.zip");
    let limit = Instant::now() + Duration::from_secs(60);
    while !out.join("one.zip").exists() || app.queue.waiting.len() > 3 {
        assert!(Instant::now() < limit);
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(shows(&mut app, &ctx, "2 of 4"));
    app.queue.page = Page::Jobs;
    // Taking one out leaves the others in place.
    click(&mut app, &ctx, "Remove");
    assert!(shows(&mut app, &ctx, "2 of 3"));
    click(&mut app, &ctx, "Cancel all");
    finish_queue(&mut app, &ctx);
    assert_eq!(counts(&app), (3, 1, 0, 2));
    let left = fs::read_dir(&out)?.map(|entry| entry.unwrap().file_name());
    assert_eq!(left.collect::<Vec<_>>(), ["one.zip"]);
    assert!(single.exists());
    Ok(())
}

#[test]
fn closing_the_app_forgets_the_password_of_a_group() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.protect = true;
    queue_group(&mut app, &ctx, &items, &out);
    app.queue.waiting[0].job.pause();
    finish_queue(&mut app, &ctx);
    enter_twice(&mut app, &ctx, "correct horse");
    assert!(app.queue.groups[0].password.is_some());
    close_request(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel jobs and exit");
    assert!(app.queue.groups.is_empty() && app.queue.waiting.is_empty());
    await_close(&mut app, &ctx);
    assert_eq!(fs::read_dir(&out)?.count(), 0);
    Ok(())
}

#[test]
fn a_running_group_keeps_its_views_and_its_names() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "Äpfel"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    queue_group(&mut app, &ctx, &items, &out);
    let waiting = out.join("Äpfel.zip");
    assert!(app.queue.reserved(&waiting));
    // Windows does not tell these apart, and Linux does.
    assert_eq!(app.queue.reserved(&out.join("äpfel.ZIP")), cfg!(windows));
    for item in &app.queue.waiting {
        item.job.pause();
    }
    app.poll(&ctx);
    app.queue.page = Page::Details;
    let first = app.queue.active.as_mut().unwrap();
    first.compact = true;
    first.job.resume();
    let limit = Instant::now() + Duration::from_secs(60);
    while !app.queue.waiting.is_empty() {
        assert!(Instant::now() < limit);
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    let second = app.queue.active.as_ref().unwrap();
    assert!(second.compact && app.queue.page == Page::Details);
    assert!(app.queue.reserved(&waiting));
    second.job.resume();
    finish_queue(&mut app, &ctx);
    assert!(app.queue.page == Page::Jobs && !app.queue.compact);
    assert_eq!(counts(&app), (2, 2, 0, 0));
    Ok(())
}

/// The letters have the same capital in some tables, but these are two files.
#[test]
fn similar_names_can_wait_side_by_side() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let archives = ["kız.zip", "kiz.zip"].map(|name| out.join(name));
    for archive in &archives {
        let added = app
            .queue
            .enqueue(items.clone(), archive.clone(), Job::default(), false);
        assert_eq!(added, Ok(()));
    }
    finish_queue(&mut app, &ctx);
    assert!(archives.iter().all(|archive| archive.exists()));
    assert_eq!(fs::read_dir(&out)?.count(), archives.len());
    Ok(())
}

#[test]
fn a_running_group_outlasts_many_newer_ones() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (items, out) = group_of(dir.path(), &["one", "two", "three"])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.protect = true;
    queue_group(&mut app, &ctx, &items, &out);
    finish_queue(&mut app, &ctx);
    enter_twice(&mut app, &ctx, "correct horse");
    app.protect = false;
    for _ in 0..51 {
        queue_group(&mut app, &ctx, &items[..1], &out);
    }
    finish_queue(&mut app, &ctx);
    assert!(app.password_prompt.is_none(), "asked again");
    let oldest = app.queue.groups.back().unwrap();
    assert_eq!((oldest.number, oldest.created), (1, 3));
    assert!(oldest.password.is_none());
    // Of those that have ended, the newest 50 stay.
    queue_group(&mut app, &ctx, &items[..1], &out);
    assert_eq!(app.queue.groups.len(), 51);
    assert_eq!(app.queue.groups.back().unwrap().number, 3);
    finish_queue(&mut app, &ctx);
    Ok(())
}
