//! What the shared files offer to the batch, update, repack and preview modules.
use super::secret_tests::{click, enter, finish, frame, settled, shown};
use super::*;
use quarkfold_engine::{PasswordRequired, create};

fn protected(dir: &Path, name: &str, password: &str) -> anyhow::Result<PathBuf> {
    let file = dir.join("file.txt");
    fs::write(&file, b"contents")?;
    let archive = dir.join(name);
    let mut job = Job::default();
    job.set_password(password.into())?;
    create(&archive, &[file], &job)?;
    Ok(archive)
}

fn testing(archive: PathBuf) -> Work {
    let path = archive.clone();
    Work::new("Testing archive", archive, move |job| {
        let summary = quarkfold_engine::test(&path, job)?;
        let threads = job.options.threads;
        Ok(Box::new(move |app, _, cancelled| {
            let late = if cancelled { " late" } else { "" };
            app.message = format!("module {} {threads}{late}", summary.count);
        }))
    })
}

fn stopped(app: &mut App, _: &Context, reason: Stopped) {
    app.message = match reason {
        Stopped::Cancelled => "module cancelled".into(),
        Stopped::NoPassword => "module skipped".into(),
        Stopped::Failed { error, cancelled } => format!("module failed {error:#} {cancelled}"),
    };
}

#[test]
fn module_work_asks_for_passwords_and_hears_how_it_ended() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let first = protected(dir.path(), "first.7z", "one")?;
    let second = protected(dir.path(), "second.7z", "two")?;
    let plain = dir.path().join("plain.7z");
    create(&plain, &[dir.path().join("file.txt")], &Job::default())?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
    let work = |archive: &PathBuf, password: Option<&str>| {
        let mut work = Work {
            detail: "2 / 3".into(),
            stopped,
            password: password.map(|p| p.to_owned().into()),
            entered: Some(|app, password| app.search = password.to_string()),
            action: "Extract archive",
            decline: "Clear filter",
            note: Some("A note of the module"),
            ..testing(archive.clone())
        };
        work.options.threads = 3;
        Task::Module(Box::new(work))
    };
    app.start(&ctx, work(&first, None));
    let output = settled(&mut app, &ctx);
    assert!(app.password_prompt.is_some() || shown(&output, "2 / 3"));
    finish(&mut app, &ctx);
    let output = settled(&mut app, &ctx);
    for label in ["Extract archive", "Clear filter", "A note of the module"] {
        visible_label(&output, label);
    }
    enter(&mut app, &ctx, "one");
    assert_eq!(app.message, "module 1 3");
    assert_eq!(std::mem::take(&mut app.search), "one");
    assert!(app.secret.is_none(), "no archive is open");

    // The module's own password comes first. The prompt follows if it is wrong.
    app.start(&ctx, work(&first, Some("one")));
    finish(&mut app, &ctx);
    assert_eq!(app.message, "module 1 3");
    app.start(&ctx, work(&second, Some("one")));
    finish(&mut app, &ctx);
    assert!(app.password_prompt.is_some());
    assert!(!shown(&settled(&mut app, &ctx), "Incorrect password"));
    click(&mut app, &ctx, "Clear filter");
    assert_eq!(app.message, "module skipped");

    fs::write(&first, b"damaged")?;
    app.start(&ctx, work(&first, None));
    finish(&mut app, &ctx);
    assert!(app.message.starts_with("module failed"), "{}", app.message);
    assert!(app.error.is_none());
    app.start(&ctx, work(&second, None));
    app.running.as_ref().unwrap().job.cancel();
    finish(&mut app, &ctx);
    assert_eq!(app.message, "module cancelled");
    let ending = |error: fn() -> anyhow::Error| {
        let mut work = Work::new("Testing archive", second.clone(), move |job| {
            job.cancel();
            Err(error())
        });
        work.stopped = stopped;
        Task::Module(Box::new(work))
    };
    app.start(&ctx, ending(|| PasswordRequired.into()));
    finish(&mut app, &ctx);
    assert_eq!(app.message, "module cancelled");
    app.start(&ctx, ending(|| anyhow::anyhow!("disk full")));
    finish(&mut app, &ctx);
    assert_eq!(app.message, "module failed disk full true");
    // The work is done, but the module must not go on with the next archive.
    let mut late = testing(plain);
    let run = late.run;
    late.run = Box::new(move |job| {
        let reply = run(job);
        job.cancel();
        reply
    });
    app.start(&ctx, Task::Module(Box::new(late)));
    finish(&mut app, &ctx);
    assert!(app.message.ends_with(" late"), "{}", app.message);

    // Without its own answer, a module gets the usual window.
    app.start(&ctx, Task::Module(Box::new(testing(first))));
    finish(&mut app, &ctx);
    assert!(app.error.is_some());
    Ok(())
}

#[test]
fn module_windows_keep_the_browser_busy_until_they_close() {
    let ctx = Context::default();
    let open: [fn(&mut App); 3] = [
        |app| app.batch.archives = vec!["a.zip".into()],
        |app| app.update.open = true,
        |app| app.repack.open = true,
    ];
    for open in open {
        let mut app = App::with_args(&ctx, std::iter::empty());
        assert!(app.browser_ready());
        open(&mut app);
        assert!(!app.browser_ready());
        // Until the modules are written, their windows close at once.
        frame(&mut app, &ctx, vec![]);
        assert!(app.browser_ready());
        open(&mut app);
        app.shutdown();
        assert!(app.browser_ready());
    }
    // An extraction of several archives shows other folders while it runs.
    let mut app = App::with_args(&ctx, std::iter::empty());
    open[0](&mut app);
    open[1](&mut app);
    open[2](&mut app);
    app.reset();
    assert!(app.batch.is_open() && !app.update.is_open() && !app.repack.is_open());
}

#[test]
fn extract_hands_several_archives_to_the_batch_module() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    for name in ["a.zip", "b.7z", "c.txt", "d.7z.001"] {
        fs::write(dir.path().join(name), [])?;
    }
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
    app.selected.extend([0, 1]);
    click(&mut app, &ctx, "Extract all");
    assert!(!app.batch.is_open(), "the module is not ready yet");
    app.batch.ready = true;
    for other in [2, 3] {
        app.selected.insert(other);
        assert!(app.batch_inputs().is_empty());
        app.selected.remove(&other);
    }
    let expected = [dir.path().join("a.zip"), dir.path().join("b.7z")];
    assert_eq!(app.batch_inputs(), expected);
    let pos = visible_label(&settled(&mut app, &ctx), "Extract all");
    for pressed in [true, false] {
        let event = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let input = RawInput {
            events: vec![Event::PointerMoved(pos), event],
            ..compact_input(1.)
        };
        let _ = ctx.run(input, |ctx| app.panels(ctx));
    }
    assert_eq!(app.batch.archives, expected);
    assert!(app.extract_prompt.is_none());
    app.batch.archives.clear();
    app.selected.remove(&1);
    assert!(
        app.batch_inputs().is_empty(),
        "one archive goes the usual way"
    );
    Ok(())
}

#[test]
fn extract_shows_the_link_choice_of_every_format_that_has_one() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    for ext in ["zip", "tar.gz", "7z", "rar"] {
        let archive = dir.path().join(format!("sample.{ext}"));
        fs::write(&archive, [])?;
        assert!(links::skippable(Format::detect(&archive)?));
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.selected = app
            .rows
            .iter()
            .position(|e| archive.ends_with(&e.name))
            .into_iter()
            .collect();
        // Left over from an earlier job.
        app.links = LinkPolicy::Skip;
        click(&mut app, &ctx, "Extract all");
        assert_eq!(app.links, LinkPolicy::Reject, "{ext}");
        assert_eq!(app.extract_prompt.as_ref(), Some(&archive));
        visible_label(&settled(&mut app, &ctx), "Skip and report");
    }
    for format in [Format::Qf, Format::Cab] {
        assert!(!links::skippable(format));
    }
    Ok(())
}

#[test]
fn a_module_can_scroll_a_row_into_view() {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.archive = Some("many.zip".into());
    app.rows = (0..500)
        .map(|i| Entry {
            name: format!("file-{i:03}"),
            dir: false,
            size: 1,
        })
        .collect();
    for (row, name) in [(400, "file-400"), (2, "file-002"), (499, "file-499")] {
        assert!(!shown(&settled(&mut app, &ctx), name) || row == 2);
        app.scroll_to = Some(row);
        for _ in 0..60 {
            frame(&mut app, &ctx, vec![]);
        }
        assert!(app.scroll_to.is_none());
        visible_label(&settled(&mut app, &ctx), name);
    }
}
