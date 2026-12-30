//! The password of the open archive: asked for once, and used for every task with
//! it. Trying it on other archives has its tests in `vault.rs`.
use super::*;
use quarkfold_engine::{Edits, PasswordRequired, create, extract, list};
use std::time::Instant;

pub(super) const PASSWORD: &str = "correct horse";

pub(super) fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        events,
        ..compact_input(1.)
    };
    ctx.run(input, |ctx| {
        if !app.update_jobs(ctx) {
            app.panels(ctx);
            app.dialogs(ctx);
        }
    })
}

/// Draw until a window has found its size and place.
pub(super) fn settled(app: &mut App, ctx: &Context) -> FullOutput {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    frame(app, ctx, vec![])
}

/// Whether the window has this button, also in the menu of a narrow window.
pub(super) fn offered(app: &mut App, ctx: &Context, label: &str) -> bool {
    let more = tr(ctx, "More");
    let output = settled(app, ctx);
    if shown(&output, label) || !shown(&output, more) {
        return shown(&output, label);
    }
    press(app, ctx, more);
    let found = shown(&settled(app, ctx), label);
    if !found {
        press(app, ctx, more);
    }
    found
}

/// Also finds a button in the menu, which stays open for it.
pub(super) fn click(app: &mut App, ctx: &Context, label: &str) {
    offered(app, ctx, label);
    press(app, ctx, label);
}

pub(super) fn press(app: &mut App, ctx: &Context, label: &str) {
    let pos = visible_label(&settled(app, ctx), label);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

/// Let the present task end, or stop at its question.
pub(super) fn finish(app: &mut App, ctx: &Context) {
    let limit = Instant::now() + Duration::from_secs(120);
    while app.running.is_some() {
        assert!(Instant::now() < limit, "task did not end");
        app.poll(ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Type a password into the open prompt and wait for the task.
pub(super) fn enter(app: &mut App, ctx: &Context, password: &str) {
    assert!(app.password_prompt.is_some(), "no prompt: {:?}", app.error);
    settled(app, ctx);
    frame(app, ctx, vec![Event::Text(password.into())]);
    frame(
        app,
        ctx,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    finish(app, ctx);
}

pub(super) fn shown(output: &FullOutput, text: &str) -> bool {
    output
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(text)))
}

pub(super) fn locked(password: &str) -> Job {
    let mut job = Job::default();
    job.set_password(password.into()).unwrap();
    job
}

/// A folder with a protected archive of one file, and that file.
fn sample(ext: &str) -> anyhow::Result<(tempfile::TempDir, PathBuf, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("private.txt");
    let archive = dir.path().join("locked").with_extension(ext);
    fs::write(&file, b"confidential")?;
    create(&archive, std::slice::from_ref(&file), &locked(PASSWORD))?;
    Ok((dir, archive, file))
}

fn open(ctx: &Context, archive: &Path) -> App {
    let mut app = App::with_args(ctx, std::iter::once(archive.to_owned()));
    finish(&mut app, ctx);
    if app.password_prompt.is_some() {
        enter(&mut app, ctx, PASSWORD);
    }
    assert_eq!(app.archive.as_deref(), Some(archive), "{:?}", app.error);
    app
}

fn rename() -> Edits {
    Edits {
        rename: vec![("private.txt".into(), "renamed.txt".into())],
        ..Edits::default()
    }
}

#[test]
fn protected_archives_can_be_edited_with_one_password() -> anyhow::Result<()> {
    for ext in ["qfold", "7z", "zip"] {
        let (dir, archive, _) = sample(ext)?;
        let original = fs::read(&archive)?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        // A ZIP shows its names to everyone.
        assert_eq!(app.secret.is_some(), ext != "zip");
        assert_eq!(app.archive_protected, ext != "zip");

        click(&mut app, &ctx, "Edit archive…");
        assert!(app.editor.is_some(), "{ext}");
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Save as new archive…");
        assert_eq!(shown(&output, "The password stays the same"), ext != "zip");
        assert_eq!(shown(&output, "Older QFold archives"), ext == "qfold");
        app.editor = None;

        let added = dir.path().join("added.txt");
        fs::write(&added, b"also private")?;
        let copy = dir.path().join("copy").with_extension(ext);
        let changes = Edits {
            add: vec![added],
            ..rename()
        };
        app.start(&ctx, Task::Edit(archive.clone(), copy.clone(), changes));
        finish(&mut app, &ctx);
        if ext == "zip" {
            assert!(!copy.exists());
            let output = settled(&mut app, &ctx);
            assert!(shown(&output, "without encryption"));
            assert!(shown(&output, "until you close QuarkFold"));
            enter(&mut app, &ctx, "wrong");
            assert!(!copy.exists() && app.secret.is_none());
            assert!(shown(&settled(&mut app, &ctx), "Incorrect password"));
            enter(&mut app, &ctx, PASSWORD);
        }
        assert!(
            app.password_prompt.is_none() && app.error.is_none(),
            "{ext}"
        );
        // The new archive is shown in its folder, so the old one was left.
        assert!(app.archive.is_none() && app.secret.is_none());

        let out = dir.path().join("out");
        let error = extract(&copy, &out, &Job::default()).unwrap_err();
        assert!(error.is::<PasswordRequired>(), "{ext}: {error:#}");
        extract(&copy, &out, &locked(PASSWORD))?;
        assert_eq!(fs::read(out.join("renamed.txt"))?, b"confidential");
        assert_eq!(fs::read(out.join("added.txt"))?, b"also private");
        assert_eq!(list(&copy, &locked(PASSWORD))?.len(), 2);
        assert_eq!(fs::read(&archive)?, original);
    }
    Ok(())
}

#[test]
fn a_closed_prompt_writes_nothing_and_keeps_the_archive_open() -> anyhow::Result<()> {
    let (dir, archive, _) = sample("zip")?;
    let original = fs::read(&archive)?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive);
    let copy = dir.path().join("copy.zip");
    app.start(&ctx, Task::Edit(archive.clone(), copy, rename()));
    finish(&mut app, &ctx);
    click(&mut app, &ctx, "Cancel");
    assert!(app.password_prompt.is_none() && app.running.is_none());
    assert!(app.secret.is_none() && app.error.is_none());
    assert_eq!(app.message, "Cancelled");
    assert_eq!(app.archive.as_ref(), Some(&archive));
    assert_eq!(fs::read(&archive)?, original);
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn the_password_stays_until_the_archive_is_left() -> anyhow::Result<()> {
    let (dir, archive, _) = sample("zip")?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive);
    app.start(&ctx, Task::Test(archive.clone()));
    finish(&mut app, &ctx);
    enter(&mut app, &ctx, PASSWORD);
    assert!(app.passed.take().is_some());
    assert!(app.secret.is_some() && app.archive_protected);
    // Neither a second task nor reading the archive again asks once more.
    app.start(&ctx, Task::Test(archive.clone()));
    finish(&mut app, &ctx);
    assert!(app.passed.take().is_some());
    app.start(&ctx, Task::Open(archive.clone()));
    finish(&mut app, &ctx);
    assert!(app.secret.is_some() && app.archive_protected);
    assert!(app.reading_job()?.has_password());
    // Opening a file writes an unprotected copy, which has to be said.
    app.start(&ctx, Task::Test(archive.clone()));
    finish(&mut app, &ctx);
    app.passed = None;
    app.begin_member(&ctx, 0);
    assert!(app.member_prompt.is_some());
    let output = settled(&mut app, &ctx);
    visible_label(
        &output,
        "Saves a temporary copy without password protection.",
    );
    app.member_prompt = None;

    app.browse(dir.path().to_owned());
    assert!(app.secret.is_none() && !app.reading_job()?.has_password());
    app.start(&ctx, Task::Open(archive.clone()));
    finish(&mut app, &ctx);
    app.start(&ctx, Task::Test(archive));
    finish(&mut app, &ctx);
    // It is remembered, so there is no second question.
    assert!(app.passed.take().is_some() && app.secret.is_some());
    app.shutdown();
    assert!(app.secret.is_none());
    Ok(())
}

#[test]
fn a_password_that_was_known_is_kept_like_a_typed_one() -> anyhow::Result<()> {
    let (_dir, archive, _) = sample("zip")?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive);
    assert!(app.secret.is_none());
    for (password, fits) in [("wrong", false), (PASSWORD, true)] {
        let task = Task::Test(archive.clone());
        app.start_known(
            &ctx,
            task,
            locked(password),
            Zeroizing::new(password.to_owned()),
        );
        finish(&mut app, &ctx);
        assert_eq!(app.passed.take().is_some(), fits);
        assert_eq!(app.password_prompt.take().is_some(), !fits);
        assert_eq!(app.secret.is_some() && app.archive_protected, fits);
    }
    assert!(app.reading_job()?.has_password());
    Ok(())
}

/// ZipCrypto checks one byte of the password. "typo 7" passes that check here
/// and then fails like a damaged file.
pub(super) const ZIPCRYPTO: &[u8] = b"PK\x03\x04\x14\0\x01\0\0\0\0\0!Z\xd6\xe2\xbdR\
    \x18\0\0\0\x0c\0\0\0\x0b\0\0\0private.txt\
    r\xd1l\xc6\xdf\xaf\xb9\x92[k\x14\xc4\x0e\xf1<\xed\x1e\xbcf\xbcj\xbf.\xff\
    PK\x01\x02\x14\0\x14\0\x01\0\0\0\0\0!Z\xd6\xe2\xbdR\
    \x18\0\0\0\x0c\0\0\0\x0b\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0private.txt\
    PK\x05\x06\0\0\0\0\x01\0\x01\x009\0\0\0A\0\0\0\0\0";

/// The same with three bytes, too few to prove a password.
pub(super) const TINY: &[u8] = b"PK\x03\x04\x14\0\x01\0\0\0\0\0!Z\xc2A$5\
    \x0f\0\0\0\x03\0\0\0\x0b\0\0\0private.txt\
    r\xd1l\xc6\xdf\xaf\xb9\x92[k\x14\xa3\x0f\xcf\x13\
    PK\x01\x02\x14\0\x14\0\x01\0\0\0\0\0!Z\xc2A$5\
    \x0f\0\0\0\x03\0\0\0\x0b\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0private.txt\
    PK\x05\x06\0\0\0\0\x01\0\x01\x009\0\0\08\0\0\0\0\0";

#[test]
fn a_password_that_did_not_work_is_not_kept() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("old.zip");
    fs::write(&archive, ZIPCRYPTO)?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive);
    app.start(&ctx, Task::Test(archive.clone()));
    finish(&mut app, &ctx);
    enter(&mut app, &ctx, "typo 7");
    let error = app.error.take().unwrap();
    assert!(error.contains("Invalid checksum"), "{error}");
    assert!(app.secret.is_none());
    app.start(&ctx, Task::Test(archive));
    finish(&mut app, &ctx);
    enter(&mut app, &ctx, PASSWORD);
    assert!(app.passed.is_some() && app.secret.is_some());
    Ok(())
}

#[test]
fn a_remembered_password_opens_only_what_it_fits() -> anyhow::Result<()> {
    let (dir, archive, file) = sample("7z")?;
    let other = dir.path().join("other.7z");
    fs::copy(&archive, &other)?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive);
    app.start(&ctx, Task::Test(other));
    finish(&mut app, &ctx);
    assert!(app.passed.take().is_some() && app.password_prompt.is_none());
    assert!(app.secret.is_some() && app.archive.as_ref() == Some(&archive));

    // An unprotected archive that took the place of the open one stays so.
    fs::remove_file(&archive)?;
    create(&archive, std::slice::from_ref(&file), &Job::default())?;
    let copy = dir.path().join("copy.7z");
    app.start(&ctx, Task::Edit(archive.clone(), copy.clone(), rename()));
    finish(&mut app, &ctx);
    assert_eq!(list(&copy, &Job::default())?[0].name, "renamed.txt");

    // A password that does not fit is forgotten, and the user is not blamed.
    fs::remove_file(&archive)?;
    create(&archive, std::slice::from_ref(&file), &locked(PASSWORD))?;
    let mut app = open(&ctx, &archive);
    fs::remove_file(&archive)?;
    create(&archive, std::slice::from_ref(&file), &locked("another"))?;
    app.start(&ctx, Task::Test(archive));
    finish(&mut app, &ctx);
    assert!(app.password_prompt.is_some() && app.secret.is_none());
    assert!(!shown(&settled(&mut app, &ctx), "Incorrect password"));
    enter(&mut app, &ctx, "another");
    assert!(app.passed.is_some() && app.secret.is_some());
    Ok(())
}

#[test]
fn the_edit_prompt_fits_the_minimum_window() {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    for dark in [true, false] {
        app.dark = dark;
        theme::apply(&ctx, dark);
        for ext in ["qfold", "7z", "zip"] {
            let archive = PathBuf::from("private-".repeat(30)).with_extension(ext);
            let task = Task::Edit(archive, "copy".into(), rename());
            app.password_prompt = Some(PasswordPrompt::new(task, Job::default(), true));
            let output = settled(&mut app, &ctx);
            for label in ["Password required", "Password", "Save", "Cancel"] {
                visible_label(&output, label);
            }
        }
    }
}

#[test]
fn a_new_archive_passes_its_password_to_no_other() -> anyhow::Result<()> {
    let (dir, _, file) = sample("zip")?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let paths = ["first.zip", "second.zip"].map(|name| dir.path().join(name));
    for path in &paths {
        let queued = app
            .queue
            .enqueue(vec![file.clone()], path.clone(), Job::default(), true);
        queued.unwrap();
    }
    let limit = Instant::now() + Duration::from_secs(120);
    for (path, password) in paths.iter().zip([PASSWORD, "another"]) {
        while app.password_prompt.is_none() {
            assert!(Instant::now() < limit, "no question for {}", path.display());
            app.poll(&ctx);
            std::thread::sleep(Duration::from_millis(2));
        }
        // Typed twice, because nobody could open it after a mistake.
        settled(&mut app, &ctx);
        frame(&mut app, &ctx, vec![Event::Text(password.into())]);
        let tab = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, &ctx, vec![tab]);
        settled(&mut app, &ctx);
        frame(&mut app, &ctx, vec![Event::Text(password.into())]);
        enter(&mut app, &ctx, "");
        assert!(app.password_prompt.is_none());
        assert!(app.secret.is_none());
    }
    while app.queue.busy() {
        assert!(Instant::now() < limit, "archives did not end");
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    for (path, password) in paths.iter().zip([PASSWORD, "another"]) {
        assert!(quarkfold_engine::test(path, &Job::default()).is_err());
        quarkfold_engine::test(path, &locked(password))?;
    }
    Ok(())
}
