use super::super::secret_tests::{finish, shown};
use super::*;
use quarkfold_engine::{Edits, create};

/// One frame as the window draws it, so that the keys pass every check.
fn draw(app: &mut App, ctx: &Context, input: RawInput) -> FullOutput {
    let mut window = eframe::Frame::_new_kittest();
    ctx.run(input, |ctx| eframe::App::update(app, ctx, &mut window))
}

fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        events,
        ..compact_input(1.)
    };
    draw(app, ctx, input)
}

fn settled(app: &mut App, ctx: &Context) -> FullOutput {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    frame(app, ctx, vec![])
}

fn key(app: &mut App, ctx: &Context, key: Key, modifiers: Modifiers, pressed: bool) {
    let event = Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let input = RawInput {
        modifiers,
        events: vec![event],
        ..compact_input(1.)
    };
    draw(app, ctx, input);
}

fn press_with(app: &mut App, ctx: &Context, code: Key, modifiers: Modifiers) {
    key(app, ctx, code, modifiers, true);
    key(app, ctx, code, modifiers, false);
}

fn press(app: &mut App, ctx: &Context, code: Key) {
    press_with(app, ctx, code, Modifiers::NONE);
}

fn click_at(app: &mut App, ctx: &Context, pos: Pos2, button: PointerButton) {
    for pressed in [true, false] {
        let click = Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(app, ctx, vec![Event::PointerMoved(pos), click]);
    }
}

fn click(app: &mut App, ctx: &Context, label: &str) {
    let pos = visible_label(&settled(app, ctx), label);
    click_at(app, ctx, pos, PointerButton::Primary);
}

/// A side button of the mouse, and the archive that it may open.
fn side(app: &mut App, ctx: &Context, button: PointerButton) {
    click_at(app, ctx, pos2(500., 400.), button);
    finish(app, ctx);
    frame(app, ctx, vec![]);
}

fn back(app: &mut App, ctx: &Context) {
    side(app, ctx, PointerButton::Extra1);
}

fn forward(app: &mut App, ctx: &Context) {
    side(app, ctx, PointerButton::Extra2);
}

fn open(app: &mut App, ctx: &Context, archive: &Path) {
    app.start(ctx, Task::Open(archive.to_owned()));
    finish(app, ctx);
    frame(app, ctx, vec![]);
}

fn at(app: &App) -> &Path {
    app.archive.as_deref().unwrap_or(&app.folder)
}

fn select(app: &mut App, name: &str) {
    app.refresh_rows();
    let row = app.row_named(name).unwrap();
    app.go_to(row, false);
}

/// The names of the selected rows.
fn names(app: &App) -> Vec<&str> {
    let rows = app.selected.iter();
    rows.map(|&id| app.tree.name(&app.rows, id).unwrap())
        .collect()
}

fn entries(list: &[(&str, bool)]) -> Vec<Entry> {
    let entry = |&(name, dir): &(&str, bool)| Entry {
        name: name.into(),
        dir,
        size: 1,
    };
    list.iter().map(entry).collect()
}

/// An app with a list that was not read from a file.
/// A .qf file is an old one without an index.
fn listed(ctx: &Context, dir: &Path, archive: &str, rows: Vec<Entry>) -> App {
    let mut app = App::with_args(ctx, std::iter::once(dir.to_owned()));
    let indexed = !archive.ends_with(".qf");
    app.show_archive(dir.join(archive), rows, indexed, false);
    settled(&mut app, ctx);
    app
}

/// Three folders inside each other, and an archive with a folder in the last one.
fn sample(root: &Path) -> anyhow::Result<([PathBuf; 3], PathBuf)> {
    let one = root.join("one");
    let two = one.join("two");
    let three = two.join("three");
    fs::create_dir_all(three.join("docs"))?;
    fs::write(three.join("docs/a.txt"), b"a")?;
    fs::write(three.join("docs/b.txt"), b"b")?;
    fs::write(two.join("middle.txt"), b"m")?;
    let archive = three.join("box.zip");
    create(&archive, &[three.join("docs")], &Job::default())?;
    Ok(([one, two, three], archive))
}

#[test]
fn side_buttons_go_through_folders_and_an_archive() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ([one, two, three], archive) = sample(dir.path())?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(one.clone()));
    app.browse(two.clone());
    select(&mut app, "middle.txt");
    app.browse(three.clone());
    let docs = app.rows.iter().position(|e| e.name == "docs").unwrap();
    app.refresh_rows();
    app.toggle_branch(docs);
    select(
        &mut app,
        &Path::new("docs").join("b.txt").display().to_string(),
    );
    open(&mut app, &ctx, &archive);
    select(&mut app, "docs/b.txt");
    // Up leads to the folder from which the archive was opened, also after a
    // step that comes from elsewhere.
    app.browse(dir.path().into());

    back(&mut app, &ctx);
    assert_eq!(at(&app), archive);
    assert_eq!(app.folder, three);
    assert_eq!(names(&app), ["docs/b.txt"]);
    // Something new changes the numbers of the rows but not the selection.
    fs::create_dir(three.join("a new folder"))?;
    fs::write(two.join("a new file.txt"), b"")?;
    back(&mut app, &ctx);
    assert_eq!(at(&app), three);
    assert_eq!(
        names(&app),
        [Path::new("docs").join("b.txt").to_str().unwrap()]
    );
    back(&mut app, &ctx);
    assert_eq!(at(&app), two);
    assert_eq!(names(&app), ["middle.txt"]);
    back(&mut app, &ctx);
    assert_eq!(at(&app), one);
    back(&mut app, &ctx);
    assert_eq!(at(&app), one, "nothing before the first place");

    for place in [&two, &three, &archive] {
        forward(&mut app, &ctx);
        assert_eq!(at(&app), place);
    }
    // The same with the keyboard, on a Mac also with brackets.
    press_with(&mut app, &ctx, Key::ArrowLeft, Modifiers::ALT);
    assert_eq!(at(&app), three);
    ctx.set_os(os::OperatingSystem::Windows);
    press_with(&mut app, &ctx, Key::OpenBracket, Modifiers::COMMAND);
    assert_eq!(at(&app), three);
    ctx.set_os(os::OperatingSystem::Mac);
    press_with(&mut app, &ctx, Key::OpenBracket, Modifiers::COMMAND);
    assert_eq!(at(&app), two);
    press_with(&mut app, &ctx, Key::CloseBracket, Modifiers::COMMAND);
    assert_eq!(at(&app), three);
    press_with(&mut app, &ctx, Key::ArrowLeft, Modifiers::ALT);
    press_with(&mut app, &ctx, Key::ArrowRight, Modifiers::ALT);
    assert_eq!(at(&app), three);

    // A new step ends the way forward. Backspace is one.
    press(&mut app, &ctx, Key::Backspace);
    assert_eq!(at(&app), two);
    forward(&mut app, &ctx);
    assert_eq!(at(&app), two);
    back(&mut app, &ctx);
    assert_eq!(at(&app), three);
    assert!(app.error.is_none());
    Ok(())
}

#[test]
fn only_places_that_opened_are_kept_and_missing_ones_skipped() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ([one, two, three], archive) = sample(dir.path())?;
    let locked = dir.path().join("locked.qfold");
    let mut job = Job::default();
    job.set_password("secret".into())?;
    create(&locked, &[one.join("two/middle.txt")], &job)?;
    let broken = dir.path().join("broken.zip");
    fs::write(&broken, b"PK\x03\x04nothing")?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(one.clone()));
    app.browse(two.clone());
    app.browse(two.clone());
    app.browse(dir.path().join("missing"));
    assert!(app.error.take().is_some());
    open(&mut app, &ctx, &broken);
    assert!(app.error.take().is_some());
    assert_eq!(app.keys.back.len(), 1);
    open(&mut app, &ctx, &archive);
    open(&mut app, &ctx, &archive);
    assert_eq!(app.keys.back.len(), 2);
    assert!(app.keys.forward.is_empty());

    // Two folders are gone, so the step ends before them.
    app.browse(three.clone());
    app.browse(dir.path().into());
    fs::rename(&two, dir.path().join("elsewhere"))?;
    back(&mut app, &ctx);
    assert_eq!(at(&app), one);
    assert!(app.error.is_none());
    let output = settled(&mut app, &ctx);
    let status = "Skipped 3 places that can no longer be opened.";
    assert!(shown(&output, status), "{}", app.message);
    forward(&mut app, &ctx);
    assert_eq!(at(&app), dir.path());

    // Nothing but a missing place is left.
    app.browse(dir.path().join("elsewhere"));
    fs::rename(&one, dir.path().join("other"))?;
    app.keys.back.remove(1);
    back(&mut app, &ctx);
    assert_eq!(at(&app), dir.path().join("elsewhere"));
    let gone = "Skipped one. It can no longer be opened.";
    assert_eq!(app.message, gone);

    // An archive that stays closed adds nothing and does not block the way.
    let last = dir.path().join("elsewhere/three");
    app.browse(dir.path().into());
    app.start(&ctx, Task::Open(locked.clone()));
    finish(&mut app, &ctx);
    super::super::secret_tests::enter(&mut app, &ctx, "secret");
    assert_eq!(at(&app), locked);
    app.browse(dir.path().join("other"));
    app.browse(last.clone());
    fs::remove_dir(dir.path().join("other"))?;
    // The password that worked before opens it without a question.
    back(&mut app, &ctx);
    assert!(app.password_prompt.is_none());
    assert_eq!(at(&app), locked);
    forward(&mut app, &ctx);
    assert_eq!(at(&app), last);
    app.forget_passwords();
    fs::create_dir(dir.path().join("other"))?;
    app.browse(dir.path().join("other"));
    app.browse(last.clone());
    fs::remove_dir(dir.path().join("other"))?;
    back(&mut app, &ctx);
    assert!(app.password_prompt.is_some());
    assert_eq!(at(&app), last);
    let output = settled(&mut app, &ctx);
    let cancel = visible_label(&output, "Cancel");
    click_at(&mut app, &ctx, cancel, PointerButton::Primary);
    frame(&mut app, &ctx, vec![]);
    assert!(app.password_prompt.is_none() && app.keys.forward.is_empty());
    // The status line has room for one sentence.
    let output = settled(&mut app, &ctx);
    let status = "Skipped other. It can no longer be opened.";
    let drawn = output.shapes.iter().any(
        |s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == status && !t.galley.elided),
    );
    assert!(drawn, "{}", app.message);
    back(&mut app, &ctx);
    assert_eq!(at(&app), dir.path());

    // A failure was explained in its own window and keeps its sign.
    let spoiled = dir.path().join("spoiled.zip");
    let gone = dir.path().join("gone");
    fs::copy(last.join("box.zip"), &spoiled)?;
    fs::create_dir(&gone)?;
    open(&mut app, &ctx, &spoiled);
    app.browse(gone.clone());
    app.browse(last.clone());
    fs::remove_dir(&gone)?;
    fs::write(&spoiled, b"PK\x03\x04nothing")?;
    back(&mut app, &ctx);
    assert!(app.error.take().is_some());
    settled(&mut app, &ctx);
    assert_eq!(app.message, "Stopped");

    for n in 0..2 * MOST {
        let next = if n % 2 == 0 {
            &last
        } else {
            &dir.path().into()
        };
        app.browse(next.clone());
    }
    assert_eq!(app.keys.back.len(), MOST);
    Ok(())
}

#[test]
fn the_selected_row_stays_in_view() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let rows = (0..5000).map(|n| Entry {
        name: format!("file {n:04}.bin"),
        dir: false,
        size: 5000 - n,
    });
    let mut app = listed(&ctx, dir.path(), "list.7z", rows.collect());
    let seen = |app: &mut App, name: &str| {
        assert_eq!(names(app), [name]);
        visible_label(&frame(app, &ctx, vec![]), name);
    };
    for _ in 0..100 {
        key(&mut app, &ctx, Key::ArrowDown, Modifiers::NONE, true);
    }
    seen(&mut app, "file 0099.bin");
    // Sorting moves the row. The keys go on from its new place.
    for _ in 0..2 {
        app.sort_rows(Column::Size);
        settled(&mut app, &ctx);
        seen(&mut app, "file 0099.bin");
    }
    press(&mut app, &ctx, Key::ArrowDown);
    seen(&mut app, "file 0098.bin");
    app.search = "9.bin".into();
    app.selected.clear();
    settled(&mut app, &ctx);
    press(&mut app, &ctx, Key::ArrowDown);
    seen(&mut app, "file 4999.bin");
    press(&mut app, &ctx, Key::End);
    seen(&mut app, "file 0009.bin");
    press(&mut app, &ctx, Key::ArrowUp);
    seen(&mut app, "file 0019.bin");
    press(&mut app, &ctx, Key::Home);
    seen(&mut app, "file 4999.bin");
    press(&mut app, &ctx, Key::PageDown);
    let page = app.keys.page;
    assert!((3..10).contains(&page), "{page}");
    let name = format!("file {}.bin", 4999 - 10 * page);
    seen(&mut app, &name);
    press(&mut app, &ctx, Key::PageUp);
    seen(&mut app, "file 4999.bin");

    // Several presses in one frame all count.
    let down = Event::Key {
        key: Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(&mut app, &ctx, vec![down; 3]);
    seen(&mut app, "file 4969.bin");
    // Another filter starts at its first hit, not below the old row.
    app.search = "69.bin".into();
    app.selected.clear();
    settled(&mut app, &ctx);
    press(&mut app, &ctx, Key::ArrowDown);
    seen(&mut app, "file 4969.bin");
    // Without a selected row, sorting does not move the list.
    press(&mut app, &ctx, Key::Escape);
    app.sort_rows(Column::Size);
    app.refresh_rows();
    assert_eq!(app.scroll_to, None);
    Ok(())
}

#[test]
fn shift_extends_the_selection() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let rows = ["a", "b", "c", "d", "e"].map(|name| (name, false));
    let mut app = listed(&ctx, dir.path(), "list.zip", entries(&rows));
    let mut go = |key, modifiers, expected: &str| {
        press_with(&mut app, &ctx, key, modifiers);
        assert_eq!(names(&app).concat(), expected, "{key:?}");
    };
    let (none, shift) = (Modifiers::NONE, Modifiers::SHIFT);
    go(Key::ArrowDown, none, "a");
    go(Key::ArrowDown, none, "b");
    go(Key::ArrowDown, shift, "bc");
    go(Key::ArrowDown, shift, "bcd");
    go(Key::ArrowUp, shift, "bc");
    go(Key::Home, shift, "ab");
    go(Key::End, shift, "bcde");
    go(Key::PageUp, shift, "ab");
    // Several are marked, so there is no single one to open.
    go(Key::Enter, none, "ab");
    go(Key::ArrowDown, none, "b");
    for other in [Modifiers::ALT, Modifiers::CTRL] {
        go(Key::ArrowDown, other, "b");
    }
    go(Key::End, none, "e");
    go(Key::Home, none, "a");
    // A click is the start of the next range.
    click(&mut app, &ctx, "c");
    press_with(&mut app, &ctx, Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(names(&app).concat(), "cd");
    assert!(app.running.is_none() && app.error.is_none());

    // The range also goes past a folder that cannot be selected.
    let rows = [("a/one", false), ("b/two", false), ("top", false)];
    let mut app = listed(&ctx, dir.path(), "list.qf", entries(&rows));
    assert!(!app.folders_selectable());
    press(&mut app, &ctx, Key::Home);
    press(&mut app, &ctx, Key::ArrowRight);
    press(&mut app, &ctx, Key::ArrowDown);
    assert_eq!(names(&app), ["a/one"]);
    press_with(&mut app, &ctx, Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(names(&app), ["a/one"]);
    // Left and Right still act on the selected row, not on that folder.
    press(&mut app, &ctx, Key::ArrowRight);
    assert_eq!(app.visible_rows.len(), 4);
    press_with(&mut app, &ctx, Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(names(&app), ["a/one", "top"]);
    select(&mut app, "top");
    press_with(&mut app, &ctx, Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(names(&app), ["top"]);
    press_with(&mut app, &ctx, Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(names(&app), ["a/one", "top"]);
    Ok(())
}

/// What was started or changed, without the time it took.
fn effect(app: &mut App) -> String {
    let task = app.running.take().map(|r| (r.label, r.archive));
    let open: Vec<_> = app.tree.unfolded(&app.rows).map(str::to_owned).collect();
    let folder = (app.folder.clone(), app.archive.clone(), open);
    format!("{task:?} {folder:?} {:?}", app.error.take())
}

#[test]
fn enter_does_once_what_a_double_click_does() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ([_, _, three], archive) = sample(dir.path())?;
    let docs = three.join("docs");
    fs::write(three.join("page.pdf"), b"%PDF-1.4\n")?;
    fs::write(three.join("setup.exe"), b"MZ")?;
    for (packed, name) in [
        (false, "docs"),
        (false, "box.zip"),
        (false, "page.pdf"),
        (false, "setup.exe"),
        (true, "docs"),
        (true, "a.txt"),
        (true, "b.exe"),
    ] {
        let start = |ctx: &Context| {
            let mut app = App::with_args(ctx, std::iter::once(three.clone()));
            if packed {
                let rows = entries(&[
                    ("docs", true),
                    ("docs/a.txt", false),
                    ("docs/b.exe", false),
                    ("z", false),
                ]);
                // The archive is another one now, so no viewer can start.
                app.show_archive(archive.clone(), rows, true, false);
                app.archive_stamp = Some((1, std::time::SystemTime::UNIX_EPOCH));
                app.refresh_rows();
                if name != "docs" {
                    app.toggle_branch(0);
                }
            }
            app
        };
        let ctx = Context::default();
        let mut app = start(&ctx);
        let before = effect(&mut app);
        let row = visible_label(&settled(&mut app, &ctx), name);
        click_at(&mut app, &ctx, row, PointerButton::Primary);
        assert_eq!(effect(&mut app), before, "{name}: one click");
        click_at(&mut app, &ctx, row, PointerButton::Primary);
        let clicked = effect(&mut app);
        assert_ne!(clicked, before, "{name}: double click");

        let ctx = Context::default();
        let mut app = start(&ctx);
        settled(&mut app, &ctx);
        let full = if packed && name != "docs" {
            format!("docs/{name}")
        } else {
            name.to_owned()
        };
        select(&mut app, &full);
        // Also with the focus on the list, where egui clicks with Enter.
        ctx.memory_mut(|m| m.request_focus(list_id()));
        settled(&mut app, &ctx);
        key(&mut app, &ctx, Key::Enter, Modifiers::NONE, true);
        assert_eq!(effect(&mut app), clicked, "{name}: Enter");
        // The key is still down.
        for _ in 0..3 {
            key(&mut app, &ctx, Key::Enter, Modifiers::NONE, true);
        }
        assert!(app.running.is_none() && app.error.is_none(), "{name}");
        if !packed && name == "docs" {
            assert_eq!(app.folder, docs);
        }
    }
    Ok(())
}

const ALL: [(Key, Modifiers); 16] = [
    (Key::ArrowDown, Modifiers::NONE),
    (Key::ArrowUp, Modifiers::NONE),
    (Key::ArrowLeft, Modifiers::NONE),
    (Key::ArrowRight, Modifiers::NONE),
    (Key::Home, Modifiers::NONE),
    (Key::End, Modifiers::NONE),
    (Key::PageUp, Modifiers::NONE),
    (Key::PageDown, Modifiers::NONE),
    (Key::ArrowDown, Modifiers::SHIFT),
    (Key::End, Modifiers::SHIFT),
    (Key::A, Modifiers::COMMAND),
    (Key::F, Modifiers::COMMAND),
    (Key::ArrowLeft, Modifiers::ALT),
    (Key::ArrowRight, Modifiers::ALT),
    (Key::Enter, Modifiers::NONE),
    (Key::Backspace, Modifiers::NONE),
];

#[test]
fn nothing_happens_behind_a_window_or_while_typing() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ([one, two, three], archive) = sample(dir.path())?;
    type Show = fn(&mut App, &Context, &Path);
    let windows: [(&str, Show); 15] = [
        ("about", |app, _, _| app.about = true),
        ("error", |app, _, _| app.error = Some("Stopped".into())),
        ("tools", |app, _, _| app.parts_dialog = true),
        ("create", |app, _, zip| app.pending = vec![zip.into()]),
        ("extract", |app, _, zip| {
            app.extract_prompt = Some(zip.into())
        }),
        ("skipped", |app, _, zip| app.skipped = vec![zip.into()]),
        ("bench", |app, _, zip| {
            app.benchmark_inputs = vec![zip.into()]
        }),
        ("batch", |app, _, zip| app.open_batch(vec![zip.into()])),
        ("compare", |app, _, zip| {
            app.compare.open(zip.parent().unwrap(), None)
        }),
        ("picker", |app, _, _| {
            app.picker = Some(Picker::new(app.folder.clone()))
        }),
        ("saved", |app, ctx, _| app.open_saved(ctx)),
        ("passed", |app, _, zip| {
            let summary = quarkfold_engine::Summary {
                count: 1,
                bytes: 1,
                packed: 1,
            };
            app.passed = Some((zip.into(), summary, "0.10 s".into()));
        }),
        ("password", |app, _, zip| {
            let task = Task::Test(zip.into());
            app.password_prompt = Some(PasswordPrompt::new(task, Job::default(), false));
        }),
        ("task", |app, ctx, zip| {
            let job = Job::default();
            job.pause();
            app.running = Some(Running::start(ctx, Task::Test(zip.into()), job));
        }),
        ("filter", |app, ctx, _| {
            let _ = app;
            ctx.memory_mut(|m| m.request_focus(filter_id()));
        }),
    ];
    for (name, show) in windows {
        let buttons = [PointerButton::Extra1, PointerButton::Extra2];
        let keys = ALL.map(Ok).into_iter();
        for input in keys.chain(buttons.map(Err)) {
            // These two leave the filter on purpose.
            let leaves = |code| [Key::ArrowDown, Key::Enter].contains(&code);
            if name == "filter" && input.is_ok_and(|(code, _)| leaves(code)) {
                continue;
            }
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(one.clone()));
            app.browse(three.clone());
            app.browse(two.clone());
            app.browse(three.clone());
            back(&mut app, &ctx);
            select(&mut app, "three");
            settled(&mut app, &ctx);
            show(&mut app, &ctx, &archive);
            settled(&mut app, &ctx);
            let before = (app.selected.clone(), app.keys.back.len());
            match input {
                Ok((code, modifiers)) => press_with(&mut app, &ctx, code, modifiers),
                // A click beside the field ends typing, so stay in it.
                Err(button) => click_at(&mut app, &ctx, pos2(720., 95.), button),
            }
            assert_eq!(at(&app), two, "{name}: {input:?}");
            assert_eq!(app.keys.back.len(), before.1, "{name}: {input:?}");
            // Editing the filter clears the selection, as with any other text.
            if name != "filter" {
                assert_eq!(app.selected, before.0, "{name}: {input:?}");
            }
            assert!(app.tree.unfolded(&app.rows).next().is_none(), "{name}");
            assert_eq!(app.running.is_some(), name == "task", "{name}: {input:?}");
            if name != "filter" {
                assert!(!ctx.memory(|m| m.has_focus(filter_id())), "{name}");
            }
            if let Some(run) = &app.running {
                run.job.cancel();
            }
        }
    }
    // Without a window the same keys do work.
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(two));
    settled(&mut app, &ctx);
    press(&mut app, &ctx, Key::ArrowDown);
    press(&mut app, &ctx, Key::Enter);
    assert_eq!(at(&app), three);
    Ok(())
}

#[test]
fn right_opens_and_left_closes_a_folder_and_arabic_swaps_them() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let rows = [("docs/a.txt", false), ("top.txt", false)];
    // In the second archive a folder without an entry cannot be selected.
    for (name, arabic) in [("a.zip", false), ("a.zip", true), ("a.qf", false)] {
        let ctx = Context::default();
        let mut app = listed(&ctx, dir.path(), name, entries(&rows));
        locale::set_arabic(&ctx, arabic);
        settled(&mut app, &ctx);
        let (open, close) = if arabic {
            (Key::ArrowLeft, Key::ArrowRight)
        } else {
            (Key::ArrowRight, Key::ArrowLeft)
        };
        press(&mut app, &ctx, Key::ArrowDown);
        let selected = app.selected.len();
        assert_eq!(selected, usize::from(app.folders_selectable()), "{name}");
        press(&mut app, &ctx, close);
        assert_eq!(app.visible_rows.len(), 2);
        press(&mut app, &ctx, open);
        press(&mut app, &ctx, open);
        assert_eq!(app.visible_rows.len(), 3, "{name} {arabic}");
        press(&mut app, &ctx, Key::ArrowDown);
        assert_eq!(names(&app), ["docs/a.txt"]);
        press(&mut app, &ctx, Key::ArrowUp);
        assert_eq!(app.selected.len(), selected);
        press(&mut app, &ctx, close);
        assert_eq!(app.visible_rows.len(), 2);
        // Enter does the same.
        press(&mut app, &ctx, Key::Enter);
        assert_eq!(app.visible_rows.len(), 3);
    }
    // A folder on the disk is read when it is opened.
    let ([_, two, _], _) = sample(dir.path())?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(two.clone()));
    settled(&mut app, &ctx);
    press(&mut app, &ctx, Key::ArrowDown);
    press(&mut app, &ctx, Key::ArrowRight);
    assert_eq!(app.visible_rows.len(), 4);
    assert_eq!(at(&app), two);
    Ok(())
}

#[test]
fn tab_reaches_the_list_once_in_both_directions() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut rounds = Vec::new();
    for count in [1, 300] {
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
            let ctx = Context::default();
            let names: Vec<_> = (0..count).map(|n| format!("dir {n:03}/file")).collect();
            let rows: Vec<_> = names.iter().map(|name| (name.as_str(), false)).collect();
            let mut app = listed(&ctx, dir.path(), "list.zip", entries(&rows));
            let mut tab = || {
                press_with(&mut app, &ctx, Key::Tab, modifiers);
                settled(&mut app, &ctx);
                ctx.memory(|m| m.focused())
            };
            let limit = 60;
            let reached = (0..limit).find(|_| tab() == Some(list_id()));
            assert!(reached.is_some(), "{count} {modifiers:?}");
            let round = (1..limit).find(|_| tab() == Some(list_id()));
            rounds.push(round.expect("Tab leaves the list again"));
        }
    }
    // More rows and a scrollbar are no more stops.
    assert_eq!(rounds, [rounds[0]; 4]);

    // The arrows stay in the list, although egui moves the focus with them.
    let ctx = Context::default();
    let rows = [("a", false), ("b", false)];
    let mut app = listed(&ctx, dir.path(), "list.zip", entries(&rows));
    ctx.memory_mut(|m| m.request_focus(list_id()));
    for code in [Key::ArrowDown, Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft] {
        press(&mut app, &ctx, code);
        assert_eq!(ctx.memory(|m| m.focused()), Some(list_id()), "{code:?}");
    }
    assert_eq!(names(&app), ["a"]);
    // On a button the arrows and Enter belong to the button.
    press_with(&mut app, &ctx, Key::Tab, Modifiers::SHIFT);
    press(&mut app, &ctx, Key::ArrowDown);
    assert_eq!(names(&app), ["a"]);
    Ok(())
}

#[test]
fn the_filter_is_reached_and_left_with_keys() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let rows = [("apple", false), ("pear", false), ("pearl", false)];
    let mut app = listed(&ctx, dir.path(), "list.zip", entries(&rows));
    let typing = || ctx.memory(|m| m.has_focus(filter_id()));
    for leave in [Key::ArrowDown, Key::Enter] {
        press_with(&mut app, &ctx, Key::F, Modifiers::COMMAND);
        assert!(typing());
        frame(&mut app, &ctx, vec![Event::Text("pea".into())]);
        assert!(app.selected.is_empty());
        press(&mut app, &ctx, leave);
        assert!(!typing(), "{leave:?}");
        // The key that left the field opened nothing.
        assert_eq!(names(&app), ["pear"]);
        assert!(app.running.is_none() && app.error.is_none());
        press(&mut app, &ctx, Key::ArrowDown);
        assert_eq!(names(&app), ["pearl"]);

        // Esc leaves the field, then clears the selection.
        press_with(&mut app, &ctx, Key::F, Modifiers::COMMAND);
        press(&mut app, &ctx, Key::Escape);
        assert!(!typing());
        assert_eq!((names(&app), app.search.as_str()), (vec!["pearl"], "pea"));
        press(&mut app, &ctx, Key::Escape);
        assert!(app.selected.is_empty());
        app.search.clear();
        settled(&mut app, &ctx);
    }
    // Without a hit the field keeps the focus for another try.
    press_with(&mut app, &ctx, Key::F, Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![Event::Text("plum".into())]);
    press(&mut app, &ctx, Key::ArrowDown);
    assert!(typing() && app.selected.is_empty());
    Ok(())
}

#[test]
fn back_removes_the_copy_for_undo_like_up() -> anyhow::Result<()> {
    for target in ["folder", "archive"] {
        let dir = tempfile::tempdir()?;
        let ([_, two, three], archive) = sample(dir.path())?;
        let other = two.join("other.zip");
        fs::copy(&archive, &other)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(three.clone()));
        if target == "archive" {
            open(&mut app, &ctx, &other);
        }
        open(&mut app, &ctx, &archive);
        let changes = Edits {
            remove: vec!["docs/a.txt".into()],
            ..Edits::default()
        };
        app.save_in_place(&ctx, changes, |_, _, _| {});
        finish(&mut app, &ctx);
        assert!(app.error.is_none(), "{:?}", app.error);
        let copy = app.undo.as_ref().expect("Undo is offered").copy();
        let copy = copy.to_owned();
        assert!(copy.exists());
        let edited = fs::read(&archive)?;
        // Saving reads the archive again. That is no other place.
        assert!(app.keys.forward.is_empty());

        back(&mut app, &ctx);
        let place = if target == "archive" { &other } else { &three };
        assert_eq!(at(&app), place);
        assert!(app.undo.is_none() && !copy.exists());
        assert_eq!(fs::read(&archive)?, edited);
        forward(&mut app, &ctx);
        assert_eq!(at(&app), archive);
        assert!(app.rows.iter().all(|e| e.name != "docs/a.txt"));
    }
    Ok(())
}

#[test]
fn places_and_passwords_are_never_saved() -> anyhow::Result<()> {
    #[derive(Default)]
    struct Saved(std::collections::BTreeMap<String, String>);
    impl eframe::Storage for Saved {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn flush(&mut self) {}
    }

    let dir = tempfile::tempdir()?;
    let ([one, two, _], _) = sample(dir.path())?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(one));
    app.browse(two);
    app.secret = Some(Zeroizing::new("correct horse".into()));
    assert_eq!(app.keys.back.len(), 1);
    let mut saved = Saved::default();
    #[cfg(windows)]
    {
        app.placement = Some(([0, 0, 900, 600], false));
    }
    eframe::App::save(&mut app, &mut saved);
    assert!(!eframe::App::persist_egui_memory(&app));
    // The position of the window and nothing else.
    #[cfg(windows)]
    assert_eq!(saved.0.keys().collect::<Vec<_>>(), ["placement"]);
    for value in saved.0.values() {
        assert!(
            !value.contains("two") && !value.contains("horse"),
            "{value}"
        );
    }
    Ok(())
}
