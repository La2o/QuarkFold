use super::super::secret_tests::{click, enter, finish, frame, settled, shown};
use super::*;
use ::image::{Rgb, RgbImage, Rgba, RgbaImage};
use quarkfold_engine::create;
use std::{io::Write, time::Instant};

const STORY: &str = "Once upon a time\n\n\tthere was a file.";

fn encoded(image: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.into().write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn red(width: u32, height: u32) -> RgbImage {
    RgbImage::from_pixel(width, height, Rgb([200, 30, 40]))
}

/// An archive with one file of each type, and a second text.
fn sample(dir: &Path, name: &str, password: Option<&str>) -> anyhow::Result<PathBuf> {
    let files = [
        ("a.txt", STORY.as_bytes().to_vec()),
        ("b.png", encoded(red(40, 30), ImageFormat::Png)),
        ("c.jpg", encoded(red(41, 30), ImageFormat::Jpeg)),
        ("d.bmp", encoded(red(42, 30), ImageFormat::Bmp)),
        ("e.gif", encoded(red(43, 30), ImageFormat::Gif)),
        ("f.webp", encoded(red(44, 30), ImageFormat::WebP)),
        ("g.exe", b"MZ".to_vec()),
        ("h.md", b"# The end".to_vec()),
    ];
    let mut paths = Vec::new();
    for (name, bytes) in files {
        paths.push(dir.join(name));
        fs::write(paths.last().unwrap(), bytes)?;
    }
    let archive = dir.join(name);
    let mut job = Job::default();
    if let Some(password) = password {
        job.set_password(password.into())?;
    }
    create(&archive, &paths, &job)?;
    Ok(archive)
}

fn open(ctx: &Context, archive: &Path, password: &str) -> App {
    let mut app = App::with_args(ctx, std::iter::once(archive.to_owned()));
    finish(&mut app, ctx);
    if app.password_prompt.is_some() {
        enter(&mut app, ctx, password);
    }
    assert_eq!(app.archive.as_deref(), Some(archive), "{:?}", app.error);
    app
}

fn select(app: &mut App, name: &str) {
    let index = app.rows.iter().position(|e| e.name == name).unwrap();
    app.selected = [index].into();
    app.anchor = app.visible_rows.iter().position(|&i| i == index);
}

/// Draw until the preview is there and the panel has opened.
fn loaded(app: &mut App, ctx: &Context) -> FullOutput {
    let limit = Instant::now() + Duration::from_secs(60);
    frame(app, ctx, vec![]);
    while matches!(app.member_preview.state, State::Loading(_)) {
        assert!(Instant::now() < limit, "preview did not end");
        std::thread::sleep(Duration::from_millis(2));
        frame(app, ctx, vec![]);
    }
    app.member_preview.since = -10.;
    settled(app, ctx)
}

fn press(app: &mut App, ctx: &Context, key: Key) {
    press_with(app, ctx, key, Modifiers::NONE);
}

fn press_with(app: &mut App, ctx: &Context, key: Key, modifiers: Modifiers) {
    let input = RawInput {
        modifiers,
        events: vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..compact_input(1.)
    };
    let _ = ctx.run(input, |ctx| {
        if !app.update_jobs(ctx) {
            app.panels(ctx);
            app.dialogs(ctx);
        }
    });
}

fn note_of(content: Content) -> &'static str {
    match content {
        Content::Note(text) => text,
        Content::Picture { size, .. } => panic!("shown as a picture: {size:?}"),
        Content::Text(page) => panic!("shown as text: {:?}", page.text),
    }
}

fn text_of(bytes: &[u8]) -> String {
    match text(bytes) {
        Content::Text(page) => page.text,
        other => panic!("{}", note_of(other)),
    }
}

#[test]
fn pictures_and_text_are_shown_from_every_kind_of_archive() -> anyhow::Result<()> {
    for (name, password) in [
        ("plain.zip", None),
        ("plain.qfold", None),
        ("plain.7z", None),
        ("plain.tar.gz", None),
        ("locked.zip", Some("secret")),
        ("locked.qfold", Some("secret")),
        ("locked.7z", Some("secret")),
    ] {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), name, password)?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive, "secret");
        let slow = !name.ends_with("zip") && !name.ends_with("qfold");
        for (at, (file, width)) in [
            ("b.png", 40),
            ("c.jpg", 41),
            ("d.bmp", 42),
            ("e.gif", 43),
            ("f.webp", 44),
        ]
        .into_iter()
        .enumerate()
        {
            select(&mut app, file);
            let mut output = loaded(&mut app, &ctx);
            if slow {
                assert!(matches!(app.member_preview.state, State::Ask(SLOW)));
                click(&mut app, &ctx, LOAD);
                output = loaded(&mut app, &ctx);
            }
            if name == "locked.zip" && at == 0 {
                // A ZIP lists its names to everyone. Only the first file asks.
                assert!(matches!(app.member_preview.state, State::Locked));
                visible_label(&output, "This file is protected with a password.");
                click(&mut app, &ctx, "Enter password…");
                finish(&mut app, &ctx);
                enter(&mut app, &ctx, "secret");
                output = loaded(&mut app, &ctx);
            }
            let State::Picture { texture, size } = &app.member_preview.state else {
                panic!("{name}: no picture of {file}");
            };
            assert_eq!((*size, texture.size()), ([width, 30], [width as usize, 30]));
            assert!(shown(&output, &format!("{width} × 30")), "{name}: {file}");
            assert!(app.error.is_none() && app.password_prompt.is_none());
        }
        select(&mut app, "a.txt");
        loaded(&mut app, &ctx);
        if slow {
            click(&mut app, &ctx, LOAD);
        }
        let output = loaded(&mut app, &ctx);
        visible_label(&output, "Once upon a time");
        visible_label(&output, "    there was a file.");
        select(&mut app, "g.exe");
        let output = loaded(&mut app, &ctx);
        visible_label(&output, NO_PREVIEW);
        visible_label(&output, "2 B");
    }
    Ok(())
}

#[test]
fn misleading_and_damaged_pictures_are_refused() {
    let png = encoded(red(300, 200), ImageFormat::Png);
    let mismatch = "This file does not match its extension";
    assert_eq!(note_of(picture(&png, ImageFormat::Jpeg)), mismatch);
    assert_eq!(note_of(picture(b"MZ program", ImageFormat::Png)), mismatch);
    assert_eq!(note_of(picture(b"", ImageFormat::Gif)), mismatch);
    let noise = RgbImage::from_fn(300, 200, |x, y| {
        let n = x.wrapping_mul(2654435761).wrapping_add(y * y * 7919) >> 3;
        Rgb([n as u8, (n >> 8) as u8, (n >> 16) as u8])
    });
    for format in [
        ImageFormat::Png,
        ImageFormat::Bmp,
        ImageFormat::Gif,
        ImageFormat::WebP,
    ] {
        let whole = encoded(noise.clone(), format);
        assert!(matches!(picture(&whole, format), Content::Picture { .. }));
        let cut = picture(&whole[..whole.len() / 2], format);
        assert_eq!(note_of(cut), BROKEN, "{format:?}");
    }

    // A few bytes that claim a picture of 60000 x 60000 pixels, or one of 9000 x
    // 9000 with a single byte for each.
    let gray = encoded(::image::GrayImage::new(8, 8), ImageFormat::Png);
    for (mut huge, side) in [(png, 60_000u32), (gray, 9000)] {
        huge[16..20].copy_from_slice(&side.to_be_bytes());
        huge[20..24].copy_from_slice(&side.to_be_bytes());
        let mut crc = !0u32;
        for byte in &huge[12..29] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            }
        }
        huge[29..33].copy_from_slice(&(!crc).to_be_bytes());
        assert_eq!(note_of(picture(&huge, ImageFormat::Png)), TOO_MANY_PIXELS);
    }
    let mut huge = encoded(red(8, 8), ImageFormat::Gif);
    huge[6..10].copy_from_slice(&[0xff; 4]);
    assert_eq!(note_of(picture(&huge, ImageFormat::Gif)), TOO_MANY_PIXELS);
    let mut huge = encoded(red(8, 8), ImageFormat::Jpeg);
    let frame = huge.windows(2).position(|b| b == [0xff, 0xc0]).unwrap();
    huge[frame + 5..frame + 9].copy_from_slice(&[0xff; 4]);
    assert_eq!(note_of(picture(&huge, ImageFormat::Jpeg)), TOO_MANY_PIXELS);
}

#[test]
fn pictures_are_reduced_turned_and_never_transparent() {
    let shape = |content| match content {
        Content::Picture { image, size } => (image, size),
        other => panic!("{}", note_of(other)),
    };
    let wide = encoded(red(4000, 1000), ImageFormat::Png);
    let (image, size) = shape(picture(&wide, ImageFormat::Png));
    assert_eq!((image.size, size), ([1600, 400], [4000, 1000]));

    // A camera notes in the file that the photo has to be turned.
    let mut photo = encoded(red(60, 20), ImageFormat::Jpeg);
    let turn =
        b"\xff\xe1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    photo.splice(2..2, turn.iter().copied());
    let (image, size) = shape(picture(&photo, ImageFormat::Jpeg));
    assert_eq!((image.size, size), ([20, 60], [20, 60]));

    let clear = RgbaImage::from_pixel(20, 20, Rgba([0, 0, 0, 0]));
    let (image, _) = shape(picture(&encoded(clear, ImageFormat::Png), ImageFormat::Png));
    assert!(image.pixels.iter().all(|p| p.a() == 255 && p.r() > 200));
}

#[test]
fn text_is_decoded_cleaned_and_cut() {
    assert_eq!(text_of("Grüße, Привет".as_bytes()), "Grüße, Привет");
    assert_eq!(text_of(b"\xef\xbb\xbfa\r\nb\rc\td"), "a\nb\nc    d");
    let utf16 = |bytes: fn(u16) -> [u8; 2]| {
        let text = "\u{feff}Grüße 😀".encode_utf16();
        text.flat_map(bytes).collect::<Vec<_>>()
    };
    assert_eq!(text_of(&utf16(u16::to_le_bytes)), "Grüße 😀");
    assert_eq!(text_of(&utf16(u16::to_be_bytes)), "Grüße 😀");
    let german = b"Gr\xfc\xdfe aus K\xf6ln, \x84Moin\x93";
    assert_eq!(text_of(german), "Grüße aus Köln, „Moin“");
    // The same bytes stand for other letters in another alphabet.
    assert_eq!(note_of(text(b"\xcf\xf0\xe8\xe2\xe5\xf2")), LETTERS);
    assert_eq!(text_of("a\u{202e}gnp.exe".as_bytes()), "a\u{fffd}gnp.exe");

    // One damaged byte does not spoil the rest of a text.
    for story in ["Grüße aus Köln. ", "Привет мир. "] {
        let story = story.repeat(20);
        let damaged = [story.as_bytes(), b"\xff"].concat();
        assert_eq!(text_of(&damaged), format!("{story}\u{fffd}"));
    }
    let cut = "Grüße, größer, schön, ü".as_bytes();
    let cut = text_of(&cut[..cut.len() - 1]);
    assert_eq!(cut, "Grüße, größer, schön, \u{fffd}");
    // Two letters of older Windows text can look like one of UTF-8.
    assert_eq!(text_of(b"\xabCAF\xc9\xbb is open"), "«CAFÉ» is open");

    // The end mark of DOS, colors of a terminal, and a stray control character.
    assert_eq!(text_of(b"@echo off\r\ndir\r\n\x1a"), "@echo off\ndir\n");
    let log = "\x1b[1;32mINFO\x1b[0m started\n".repeat(50);
    assert_eq!(text_of(log.as_bytes()), "INFO started\n".repeat(50));
    assert_eq!(text_of(b"abc\x08def"), "abc\u{fffd}def");

    assert_eq!(note_of(text(b"MZ\x90\0\x03\0\0\0")), NOT_TEXT);
    assert_eq!(note_of(text(&[1, 2, 3, 65, 66])), NOT_TEXT);
    let mut hidden = vec![b'a'; 1000];
    hidden[500] = 0;
    assert_eq!(note_of(text(&hidden)), NOT_TEXT);

    let long = "ä".repeat(MAX_TEXT);
    for shift in ["", "a"] {
        let Content::Text(page) = text(format!("{shift}{long}").as_bytes()) else {
            panic!("not shown");
        };
        assert!(page.more && page.text.len() <= MAX_TEXT);
        assert!(page.text.ends_with('ä'));
    }
}

#[test]
fn long_lines_are_broken_and_missing_letters_reported() {
    let ctx = Context::default();
    let _app = App::with_args(&ctx, std::iter::empty());
    let _ = ctx.run(compact_input(1.), |_| {});
    let page = |text: &str| Page {
        text: text.into(),
        more: false,
        width: 0.,
        rows: Vec::new(),
    };
    let mut story = page(&format!("one two three four\n\n{}", "x".repeat(100)));
    assert!(story.wrap(&ctx, 80.));
    let rows: Vec<_> = story.rows.iter().map(|r| &story.text[r.clone()]).collect();
    assert_eq!(rows[..3], ["one two ", "three four", ""]);
    assert!(rows.len() > 10);
    assert_eq!(rows.concat(), story.text.replace('\n', ""));
    assert!(!page("مرحبا بالعالم").wrap(&ctx, 80.));
    assert!(!page("你好").wrap(&ctx, 80.));
    assert!(page("Καλημέρα Привет Žluťoučký 😀").wrap(&ctx, 80.));
}

#[test]
fn only_the_last_of_many_files_is_shown() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut files = Vec::new();
    for i in 0..10 {
        files.push(dir.path().join(format!("{i}.png")));
        fs::write(
            &files[i],
            encoded(red(1000 + i as u32, 900), ImageFormat::Png),
        )?;
    }
    let archive = dir.path().join("many.zip");
    create(&archive, &files, &Job::default())?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive, "");
    settled(&mut app, &ctx);
    let mut jobs = Vec::new();
    for _ in 0..10 {
        press(&mut app, &ctx, Key::ArrowDown);
        let State::Loading(worker) = &app.member_preview.state else {
            panic!("not loading");
        };
        jobs.push(worker.job.clone());
    }
    let stopped = |job: &Arc<Job>| job.cancelled.load(Relaxed);
    assert!(jobs[..9].iter().all(stopped) && !stopped(&jobs[9]));
    loaded(&mut app, &ctx);
    let State::Picture { size, .. } = &app.member_preview.state else {
        panic!("no picture");
    };
    assert_eq!(*size, [1009, 900]);
    // Nothing from the archive stays when it is left.
    app.browse(dir.path().to_owned());
    assert!(app.member_preview.target.is_none());
    assert!(matches!(app.member_preview.state, State::Ready));
    Ok(())
}

/// The second half runs in a process whose folder for temporary files does not
/// exist, so writing one would fail.
#[test]
fn a_preview_of_a_protected_archive_writes_no_file() -> anyhow::Result<()> {
    const NAME: &str = "view::preview::tests::a_preview_of_a_protected_archive_writes_no_file";
    if let Some(archive) = std::env::var_os("QUARKFOLD_TEST_PREVIEW") {
        assert!(tempfile::tempfile().is_err());
        let ctx = Context::default();
        let mut app = open(&ctx, Path::new(&archive), "secret");
        for file in ["a.txt", "b.png"] {
            select(&mut app, file);
            loaded(&mut app, &ctx);
            if matches!(app.member_preview.state, State::Ask(_)) {
                click(&mut app, &ctx, LOAD);
                loaded(&mut app, &ctx);
            }
            if matches!(app.member_preview.state, State::Locked) {
                click(&mut app, &ctx, "Enter password…");
                finish(&mut app, &ctx);
                enter(&mut app, &ctx, "secret");
            }
            assert!(matches!(
                app.member_preview.state,
                State::Text(_) | State::Picture { .. }
            ));
        }
        println!("previews shown");
        return Ok(());
    }
    for name in ["locked.zip", "locked.qfold", "locked.7z"] {
        let dir = tempfile::tempdir()?;
        let archive = sample(dir.path(), name, Some("secret"))?;
        let before = fs::read_dir(dir.path())?.count();
        let missing = dir.path().join("missing");
        let output = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", NAME, "--nocapture"])
            .env("QUARKFOLD_TEST_PREVIEW", &archive)
            .envs(["TMP", "TEMP", "TMPDIR"].map(|key| (key, &missing)))
            .output()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{name}: {text}{errors}");
        assert!(text.contains("previews shown"), "{name}: {text}");
        assert_eq!(fs::read_dir(dir.path())?.count(), before, "{name}");
    }
    Ok(())
}

#[test]
fn the_panel_waits_for_a_double_click_and_stays_hidden_on_request() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = sample(dir.path(), "plain.zip", None)?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive, "");
    click(&mut app, &ctx, "g.exe");
    app.member_preview.since = -10.;
    settled(&mut app, &ctx);
    assert!(!app.member_preview.open, "nothing to show for a program");
    click(&mut app, &ctx, "h.md");
    let output = settled(&mut app, &ctx);
    assert!(
        !app.member_preview.open,
        "the second click would miss the row"
    );
    visible_label(&output, "h.md");
    let output = loaded(&mut app, &ctx);
    assert!(app.member_preview.open);
    visible_label(&output, "# The end");

    // Up skips nothing but folders, and the panel stays for every file.
    press(&mut app, &ctx, Key::ArrowUp);
    visible_label(&loaded(&mut app, &ctx), NO_PREVIEW);
    app.clear_selection();
    let hint = "Select a picture or a text file to see it here.";
    visible_label(&settled(&mut app, &ctx), hint);

    app.member_preview.toggle();
    select(&mut app, "a.txt");
    loaded(&mut app, &ctx);
    assert!(!app.member_preview.open);
    assert!(
        matches!(app.member_preview.state, State::Ready),
        "read in vain"
    );
    app.member_preview.toggle();
    visible_label(&loaded(&mut app, &ctx), "Once upon a time");
    // Reading the archive again keeps the panel.
    app.start(&ctx, Task::Open(archive));
    finish(&mut app, &ctx);
    assert!(app.member_preview.open && app.member_preview.target.is_none());
    Ok(())
}

#[test]
fn arrow_keys_move_between_files_only() -> anyhow::Result<()> {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.archive = Some("list.7z".into());
    app.rows = [
        ("a", true),
        ("a/1.bin", false),
        ("b", true),
        ("c.bin", false),
    ]
    .map(|(name, dir)| Entry {
        name: name.into(),
        dir,
        size: 1,
    })
    .into();
    app.tree.flat = true;
    settled(&mut app, &ctx);
    let go = |app: &mut App, key| {
        press(app, &ctx, key);
        app.selected.iter().copied().collect::<Vec<_>>()
    };
    assert_eq!(go(&mut app, Key::ArrowDown), [1]);
    assert_eq!(go(&mut app, Key::ArrowDown), [3]);
    assert_eq!(go(&mut app, Key::ArrowDown), [3]);
    app.anchor = None;
    assert_eq!(go(&mut app, Key::ArrowUp), [1]);
    assert_eq!(go(&mut app, Key::ArrowUp), [1]);

    for modifiers in [Modifiers::SHIFT, Modifiers::ALT, Modifiers::CTRL] {
        press_with(&mut app, &ctx, Key::ArrowDown, modifiers);
        assert_eq!(app.selected, [1].into(), "{modifiers:?}");
    }

    // An open menu and a text field keep their keys.
    let globe = settled(&mut app, &ctx).shapes.iter().find_map(|s| {
        matches!(&s.shape, Shape::Ellipse(_)).then(|| s.shape.visual_bounding_rect().center())
    });
    let click_menu = |app: &mut App| {
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos: globe.unwrap(),
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(app, &ctx, vec![Event::PointerMoved(globe.unwrap()), button]);
        }
    };
    click_menu(&mut app);
    visible_label(&settled(&mut app, &ctx), "Deutsch");
    assert_eq!(go(&mut app, Key::ArrowDown), [1]);
    click_menu(&mut app);
    assert_eq!(go(&mut app, Key::ArrowDown), [3]);
    click(&mut app, &ctx, "Filter by name");
    assert_eq!(go(&mut app, Key::ArrowUp), [3]);
    ctx.memory_mut(|m| m.stop_text_input());
    assert_eq!(go(&mut app, Key::ArrowUp), [1]);

    app.about = true;
    assert_eq!(go(&mut app, Key::ArrowDown), [1]);
    app.about = false;
    app.archive = None;
    assert_eq!(go(&mut app, Key::ArrowDown), [1]);
    Ok(())
}

#[test]
fn a_preview_can_be_cancelled_and_never_blocks_another_task() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = sample(dir.path(), "plain.zip", None)?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive, "");
    let waiting = |app: &mut App| {
        // Hold the turn, so that the worker cannot finish.
        let turn = app.member_preview.turn.clone();
        app.member_preview.reset();
        select(app, "a.txt");
        turn
    };
    let turn = waiting(&mut app);
    let held = turn.lock().unwrap();
    settled(&mut app, &ctx);
    app.member_preview.since = -10.;
    let output = settled(&mut app, &ctx);
    visible_label(&output, "Loading preview…");
    let State::Loading(worker) = &app.member_preview.state else {
        panic!("not loading");
    };
    let job = worker.job.clone();
    click(&mut app, &ctx, "Cancel");
    assert!(job.cancelled.load(Relaxed));
    visible_label(&settled(&mut app, &ctx), STOPPED);
    drop(held);
    click(&mut app, &ctx, LOAD);
    visible_label(&loaded(&mut app, &ctx), "Once upon a time");

    let turn = waiting(&mut app);
    let held = turn.lock().unwrap();
    frame(&mut app, &ctx, vec![]);
    let State::Loading(worker) = &app.member_preview.state else {
        panic!("not loading");
    };
    let job = worker.job.clone();
    app.parts_dialog = true;
    settled(&mut app, &ctx);
    assert!(job.cancelled.load(Relaxed));
    drop(held);
    app.parts_dialog = false;
    visible_label(&loaded(&mut app, &ctx), "Once upon a time");

    // A crash of the decoder ends in the panel as well.
    let (tx, rx) = mpsc::channel();
    let job = Arc::new(Job::default());
    app.member_preview.state = State::Loading(Worker { job, rx });
    drop(tx);
    visible_label(&settled(&mut app, &ctx), "The preview could not be loaded.");
    Ok(())
}

#[test]
fn every_other_state_has_a_plain_message() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let old = Path::new(env!("CARGO_MANIFEST_DIR"))
        .with_file_name("engine")
        .join("tests/fixtures/qfold/v3.qfold");
    let ctx = Context::default();
    let mut app = open(&ctx, &old, "");
    let index = app.rows.iter().position(|e| !e.dir && e.size > 0).unwrap();
    app.rows[index].name = "notes.txt".into();
    select(&mut app, "notes.txt");
    visible_label(&loaded(&mut app, &ctx), OLD_ARCHIVE);

    let archive = sample(dir.path(), "plain.zip", None)?;
    let mut app = open(&ctx, &archive, "");
    for (size, expected) in [(0, "This file is empty."), (MAX_BYTES + 1, TOO_LARGE)] {
        app.rows[0].size = size;
        select(&mut app, "a.txt");
        visible_label(&loaded(&mut app, &ctx), expected);
    }
    // Another program changed the archive.
    fs::OpenOptions::new()
        .append(true)
        .open(&archive)?
        .write_all(b"more")?;
    select(&mut app, "b.png");
    let output = loaded(&mut app, &ctx);
    visible_label(&output, "The preview could not be loaded.");
    assert!(shown(&output, ARCHIVE_CHANGED));
    assert!(app.error.is_none(), "never a window");
    Ok(())
}

#[test]
fn a_wrong_password_and_a_closed_prompt_lead_back_to_the_panel() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = sample(dir.path(), "locked.zip", Some("secret"))?;
    let ctx = Context::default();
    let mut app = open(&ctx, &archive, "");
    select(&mut app, "a.txt");
    loaded(&mut app, &ctx);
    click(&mut app, &ctx, "Enter password…");
    finish(&mut app, &ctx);
    enter(&mut app, &ctx, "wrong");
    assert!(app.password_prompt.is_some());
    click(&mut app, &ctx, "Cancel");
    assert!(app.password_prompt.is_none() && app.error.is_none());
    assert!(matches!(app.member_preview.state, State::Locked));
    Ok(())
}

#[test]
fn the_panel_fits_in_every_window_theme_and_language() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = sample(dir.path(), "plain.zip", None)?;
    for code in ["en", "ar", "de"] {
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = open(&ctx, &archive, "");
            app.dark = dark;
            theme::apply(&ctx, dark);
            locale::set_language(&ctx, code);
            select(&mut app, "a.txt");
            visible_label(&loaded(&mut app, &ctx), "Once upon a time");
            select(&mut app, "g.exe");
            visible_label(&loaded(&mut app, &ctx), tr(&ctx, NO_PREVIEW));
            for state in [State::Ask(SLOW), State::Locked] {
                select(&mut app, "b.png");
                loaded(&mut app, &ctx);
                let button = match state {
                    State::Locked => "Enter password…",
                    _ => LOAD,
                };
                app.member_preview.state = state;
                visible_label(&settled(&mut app, &ctx), tr(&ctx, button));
            }
            // The list keeps the row that is shown.
            app.member_preview.reset();
            app.clear_selection();
            for size in [vec2(830., 480.), vec2(999., 700.), vec2(1000., 700.)] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.panels(ctx));
                let panel = containers::panel::PanelState::load(&ctx, Id::new("member-preview"))
                    .unwrap()
                    .rect;
                if size.x < 1000. {
                    assert!(panel.height() >= 120. && panel.bottom() < size.y);
                    assert!(panel.top() >= 122. + 36. + 2. * 34.);
                } else {
                    let places = 186.;
                    assert!(size.x - places - panel.width() >= 450.);
                    assert_eq!(panel.left() < 10., code == "ar");
                }
            }
        }
    }
    Ok(())
}
