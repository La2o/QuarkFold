//! Add, delete and rename in the open archive, saved in place, and Undo.
use super::edit::Change;
use super::secret_tests::{click, enter, finish, frame, settled, shown};
use super::*;
use quarkfold_engine::{Edits, create, extract, list};
use std::sync::atomic::Ordering::Relaxed;

type Result<T = ()> = anyhow::Result<T>;

fn press(app: &mut App, ctx: &Context, key: Key) {
    let event = Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    frame(app, ctx, vec![event]);
}

fn drag(app: &mut App, ctx: &Context, at: Pos2, files: &[PathBuf], drop: bool) -> FullOutput {
    let mut input = compact_input(1.);
    input.events.push(Event::PointerMoved(at));
    for path in files {
        let path = Some(path.clone());
        if drop {
            let file = DroppedFile {
                path,
                ..Default::default()
            };
            input.dropped_files.push(file);
        } else {
            let file = HoveredFile {
                path,
                ..Default::default()
            };
            input.hovered_files.push(file);
        }
    }
    ctx.run(input, |ctx| {
        app.panels(ctx);
        app.dialogs(ctx);
    })
}

/// An open archive of docs/a.txt, docs/b.txt and docs/sub/c.txt.
struct Sample {
    dir: tempfile::TempDir,
    archive: PathBuf,
    before: Vec<u8>,
    ctx: Context,
    app: App,
}

fn write(path: PathBuf, text: &str) -> Result<PathBuf> {
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, text)?;
    Ok(path)
}

fn sample(ext: &str, password: Option<&str>) -> Result<Sample> {
    let dir = tempfile::tempdir()?;
    let docs = dir.path().join("source/docs");
    for (name, text) in [
        ("a.txt", "first"),
        ("b.txt", "second"),
        ("sub/c.txt", "third"),
    ] {
        write(docs.join(name), text)?;
    }
    let mut job = Job::default();
    if let Some(password) = password {
        job.set_password(password.into())?;
    }
    let archive = dir.path().join("archives/Photos").with_extension(ext);
    fs::create_dir(archive.parent().unwrap())?;
    create(&archive, &[docs], &job)?;
    open(dir, archive, password)
}

fn open(dir: tempfile::TempDir, archive: PathBuf, password: Option<&str>) -> Result<Sample> {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
    finish(&mut app, &ctx);
    if app.password_prompt.is_some() {
        enter(&mut app, &ctx, password.unwrap());
    }
    assert_eq!(app.archive.as_ref(), Some(&archive), "{:?}", app.error);
    settled(&mut app, &ctx);
    Ok(Sample {
        dir,
        before: fs::read(&archive)?,
        archive,
        ctx,
        app,
    })
}

impl Sample {
    fn select(&mut self, names: &[&str]) {
        let rows = self.app.visible_rows.iter().copied();
        let tree = &self.app.tree;
        self.app.selected = rows
            .filter(|&i| names.contains(&tree.entry(&self.app.rows, i).name.as_str()))
            .collect();
        assert_eq!(self.app.selected.len(), names.len(), "{names:?}");
    }

    fn unfold(&mut self, name: &str) {
        let rows = self.app.visible_rows.iter();
        let tree = &self.app.tree;
        let id = *rows
            .clone()
            .find(|&&i| tree.entry(&self.app.rows, i).name == name)
            .unwrap();
        self.app.toggle_branch(id);
    }

    fn selected(&self) -> Vec<&str> {
        let ids = self.app.selected.iter();
        ids.map(|&i| self.app.tree.entry(&self.app.rows, i).name.as_str())
            .collect()
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.app.rows.iter().map(|e| e.name.clone()).collect();
        names.sort();
        names
    }

    fn save(&mut self) {
        click(&mut self.app, &self.ctx, "Save changes");
        finish(&mut self.app, &self.ctx);
        assert!(self.app.editor.is_none() && self.app.unsaved.is_none());
    }

    /// The files beside the archive, and that the list shows what is in it.
    fn check(&self, files: usize) -> Result {
        assert_eq!(self.app.error, None);
        assert_eq!(self.app.archive.as_ref(), Some(&self.archive));
        let mut job = Job::default();
        if let Some(secret) = &self.app.secret {
            job.set_password(secret.to_string())?;
        }
        let mut names: Vec<_> = list(&self.archive, &job)?
            .into_iter()
            .map(|e| e.name)
            .collect();
        names.sort();
        assert_eq!(self.names(), names);
        assert_eq!(fs::read_dir(self.archive.parent().unwrap())?.count(), files);
        Ok(())
    }

    /// Wait for the new archive without telling the window about it.
    fn written(&self) {
        let limit = std::time::Instant::now() + Duration::from_secs(60);
        while fs::read(&self.archive).is_ok_and(|now| now == self.before) {
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn undo(&mut self) -> Result {
        click(&mut self.app, &self.ctx, "Undo");
        finish(&mut self.app, &self.ctx);
        self.check(1)?;
        assert!(self.app.undo.is_none());
        assert_eq!(self.app.message, "The last change was undone");
        assert!(fs::read(&self.archive)? == self.before);
        Ok(())
    }

    fn copy(&self) -> PathBuf {
        let name = format!(
            "Photos - before edit.{}",
            self.archive.extension().unwrap().to_str().unwrap()
        );
        self.archive.with_file_name(name)
    }

    fn contents(&self) -> Result<tempfile::TempDir> {
        let out = tempfile::tempdir()?;
        let mut job = Job::default();
        if let Some(secret) = &self.app.secret {
            job.set_password(secret.to_string())?;
        }
        extract(&self.archive, &out.path().join("out"), &job)?;
        Ok(out)
    }
}

const ALL: [&str; 5] = [
    "docs",
    "docs/a.txt",
    "docs/b.txt",
    "docs/sub",
    "docs/sub/c.txt",
];

#[test]
fn delete_rename_and_add_save_in_place_and_can_be_undone() -> Result {
    for ext in ["qfold", "zip", "7z"] {
        for password in [None, Some("correct horse")] {
            let mut s = sample(ext, password)?;
            assert_eq!(s.names(), ALL);

            s.select(&["docs/a.txt", "docs/sub"]);
            press(&mut s.app, &s.ctx, Key::Delete);
            let output = settled(&mut s.app, &s.ctx);
            for label in [
                "Delete from the archive",
                "docs/a.txt",
                "docs/sub",
                "Cancel",
            ] {
                visible_label(&output, label);
            }
            click(&mut s.app, &s.ctx, "Save changes");
            finish(&mut s.app, &s.ctx);
            if password.is_some() && ext == "zip" {
                // Its names are no secret, so this is the first question.
                let output = settled(&mut s.app, &s.ctx);
                assert!(shown(&output, "without encryption"));
                assert!(fs::read(&s.archive)? == s.before);
                enter(&mut s.app, &s.ctx, "wrong");
                assert!(fs::read(&s.archive)? == s.before && !s.copy().exists());
                enter(&mut s.app, &s.ctx, "correct horse");
            }
            assert!(s.app.password_prompt.is_none());
            assert_eq!(s.app.secret.is_some(), password.is_some());
            assert_eq!(s.app.archive_protected, password.is_some());
            s.check(2)?;
            assert_eq!(s.names(), ["docs", "docs/b.txt"]);
            assert_eq!(s.app.message, "Deleted 2 items from the archive");
            assert!(fs::read(s.copy())? == s.before);
            s.undo()?;
            assert_eq!(s.names(), ALL);
            if password.is_some() {
                continue; // The rest is the same, and each password takes time.
            }

            s.select(&["docs/a.txt"]);
            press(&mut s.app, &s.ctx, Key::F2);
            settled(&mut s.app, &s.ctx);
            // The name without its ending is selected, so typing replaces it.
            frame(&mut s.app, &s.ctx, vec![Event::Text("beach".into())]);
            press(&mut s.app, &s.ctx, Key::Enter);
            finish(&mut s.app, &s.ctx);
            s.check(2)?;
            assert_eq!(s.app.message, "Renamed to beach.txt");
            assert_eq!(s.selected(), ["docs/beach.txt"]);
            let out = s.contents()?;
            assert_eq!(fs::read(out.path().join("out/docs/beach.txt"))?, b"first");
            s.undo()?;
            assert_eq!(s.selected(), ["docs/a.txt"]);

            let new = write(s.dir.path().join("new.txt"), "fourth")?;
            let at = visible_label(&settled(&mut s.app, &s.ctx), "sub");
            let output = drag(&mut s.app, &s.ctx, at, std::slice::from_ref(&new), false);
            visible_label(&output, "Drop to add to docs/sub");
            assert!(s.app.editor.is_none());
            drag(&mut s.app, &s.ctx, at, &[new], true);
            let output = settled(&mut s.app, &s.ctx);
            for label in ["Add files", "new.txt", "Add to", "sub", "Photos."] {
                assert!(shown(&output, label), "{label}");
            }
            s.save();
            s.check(2)?;
            assert_eq!(s.app.message, "Added new.txt to the archive");
            // The new file is in sight and selected.
            assert_eq!(s.selected(), ["docs/sub/new.txt"]);
            visible_label(&settled(&mut s.app, &s.ctx), "new.txt");
            let out = s.contents()?;
            assert_eq!(
                fs::read(out.path().join("out/docs/sub/new.txt"))?,
                b"fourth"
            );
            s.undo()?;
        }
    }
    Ok(())
}

#[test]
fn another_kind_of_change_waits_until_this_one_is_saved() -> Result {
    const NOTE: &str = "Save this change before you choose another.";
    let mut s = sample("qfold", None)?;
    s.select(&["docs/a.txt"]);
    s.app.open_editor(Change::Add, false, "docs".into());
    let new = write(s.dir.path().join("new.txt"), "new")?;
    s.app.editor.as_mut().unwrap().add(vec![new]);
    assert!(shown(&settled(&mut s.app, &s.ctx), NOTE));
    click(&mut s.app, &s.ctx, "Rename");
    let editor = s.app.editor.as_mut().unwrap();
    assert!(editor.mode == Change::Add && editor.ready());
    // Nothing is lost without the file.
    editor.additions.clear();
    assert!(!shown(&settled(&mut s.app, &s.ctx), NOTE));
    click(&mut s.app, &s.ctx, "Rename");
    let editor = s.app.editor.as_mut().unwrap();
    assert!(editor.mode == Change::Rename);
    editor.name = "renamed.txt".into();
    click(&mut s.app, &s.ctx, "Delete");
    let editor = s.app.editor.as_mut().unwrap();
    assert!(editor.mode == Change::Rename);
    editor.name = "a.txt".into();
    click(&mut s.app, &s.ctx, "Delete");
    assert!(s.app.editor.as_ref().unwrap().mode == Change::Remove);
    Ok(())
}

#[test]
fn a_new_archive_leaves_the_open_one_alone() -> Result {
    for ext in ["qfold", "zip", "7z"] {
        for mode in [Change::Add, Change::Rename, Change::Remove] {
            let mut s = sample(ext, None)?;
            s.select(&["docs/a.txt"]);
            s.app.open_editor(mode, true, "docs".into());
            let mut editor = s.app.editor.take().unwrap();
            editor.add(vec![write(s.dir.path().join("new.txt"), "new")?]);
            editor.name = "renamed.txt".into();
            assert!(editor.ready());
            let output = s.archive.with_file_name("copy").with_extension(ext);
            s.app.save_edit(&s.ctx, editor, Some(output.clone()));
            finish(&mut s.app, &s.ctx);
            assert_eq!(s.app.error, None);
            assert!(s.app.archive.is_none() && s.app.undo.is_none());
            assert!(fs::read(&s.archive)? == s.before);
            assert_eq!(fs::read_dir(s.archive.parent().unwrap())?.count(), 2);
            let names: Vec<_> = list(&output, &Job::default())?
                .into_iter()
                .map(|e| e.name)
                .collect();
            let has = |name: &str| names.iter().any(|n| n == name);
            assert_eq!(has("docs/new.txt"), mode == Change::Add);
            assert_eq!(has("docs/renamed.txt"), mode == Change::Rename);
            assert_eq!(has("docs/a.txt"), mode == Change::Add);
        }
    }
    Ok(())
}

#[test]
fn a_name_that_exists_needs_a_choice() -> Result {
    for ext in ["qfold", "zip", "7z"] {
        for replace in [true, false] {
            let mut s = sample(ext, None)?;
            // The folder has one file more, one less and one with new contents.
            let docs = s.dir.path().join("other/docs");
            write(docs.join("A.txt"), "changed")?;
            write(docs.join("sub/new.txt"), "new")?;
            let below = pos2(500., 400.);
            drag(&mut s.app, &s.ctx, below, &[docs], true);
            let output = settled(&mut s.app, &s.ctx);
            assert!(shown(&output, "already in the archive"));
            let editor = s.app.editor.as_ref().unwrap();
            assert!(editor.target.is_empty() && !editor.ready());
            // Neither the button nor Enter goes on without an answer.
            click(&mut s.app, &s.ctx, "Save changes");
            press(&mut s.app, &s.ctx, Key::Enter);
            assert!(s.app.running.is_none() && s.app.editor.is_some());
            click(
                &mut s.app,
                &s.ctx,
                if replace { "Replace" } else { "Keep both" },
            );
            s.save();
            s.check(2)?;
            let out = s.contents()?;
            let out = out.path().join("out");
            let read = |name: &str| fs::read_to_string(out.join(name)).unwrap_or_default();
            let (first, added) = if replace {
                assert_eq!(s.names().len(), 6, "{:?}", s.names());
                ("changed", "docs/sub/new.txt")
            } else {
                assert_eq!(s.selected(), ["docs (2)"]);
                assert_eq!(read("docs (2)/A.txt"), "changed");
                ("first", "docs (2)/sub/new.txt")
            };
            let name = if replace { "docs/A.txt" } else { "docs/a.txt" };
            assert_eq!(read(name), first);
            assert_eq!(read(added), "new");
            assert_eq!(read("docs/b.txt"), "second");
            assert_eq!(read("docs/sub/c.txt"), "third");
            s.undo()?;
        }
    }
    Ok(())
}

#[test]
fn added_names_never_meet_by_accident() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let rows: Vec<_> = [
        ("docs/a.txt", false),
        ("docs/a (2).txt", false),
        ("x", true),
    ]
    .map(|(name, dir)| Entry {
        name: name.into(),
        dir,
        size: 0,
    })
    .into();
    let one = write(root.join("one/a.txt"), "1")?;
    let two = write(root.join("two/A.txt"), "2")?;
    let file = write(root.join("three/x"), "a file with the name of a folder")?;
    let folder = root.join("four/docs");
    fs::create_dir_all(&folder)?;
    let job = Job::default();
    let place = |to: &str, paths: &[&PathBuf], replace| {
        let paths: Vec<_> = paths.iter().map(|&p| p.clone()).collect();
        in_place::additions(&rows, to, &paths, &[], replace, &job)
    };
    let (edits, show) = place("docs", &[&one, &two], false)?;
    assert_eq!(show, ["docs/a (3).txt", "docs/A (4).txt"]);
    assert!(edits.remove.is_empty());
    let (edits, show) = place("docs", &[&one, &two], true)?;
    assert_eq!(show, ["docs/a.txt", "docs/A (3).txt"]);
    assert_eq!(edits.remove, ["docs/a.txt"]);
    // A file never takes the place of a folder.
    let (edits, show) = place("", &[&file], true)?;
    assert_eq!(show, ["x (2)"]);
    assert!(edits.remove.is_empty());
    // This folder has no entry of its own.
    let (edits, show) = place("", &[&folder], true)?;
    assert_eq!(show, ["docs"]);
    assert_eq!(edits.folders, [(folder.clone(), "docs".to_owned())]);
    assert_eq!(place("", &[&folder], false)?.1, ["docs (2)"]);
    job.cancel();
    let error = place("", &[&folder], true).err().unwrap();
    assert_eq!(error.to_string(), "Cancelled");
    Ok(())
}

#[test]
fn the_undo_copy_goes_when_it_is_no_longer_needed() -> Result {
    let delete = |s: &mut Sample, name: &str| {
        s.select(&[name]);
        press(&mut s.app, &s.ctx, Key::Delete);
        s.save();
    };
    // The next edit has its own copy.
    let mut s = sample("qfold", None)?;
    delete(&mut s, "docs/a.txt");
    let first = fs::read(&s.archive)?;
    delete(&mut s, "docs/b.txt");
    s.check(2)?;
    s.before = first;
    s.undo()?;
    assert_eq!(
        s.names(),
        ["docs", "docs/b.txt", "docs/sub", "docs/sub/c.txt"]
    );

    // A cancelled edit and reading the archive again keep it.
    delete(&mut s, "docs/b.txt");
    let changes = Edits {
        remove: vec!["docs/sub".into()],
        ..Edits::default()
    };
    s.app
        .save_in_place(&s.ctx, changes, |_, _, _| panic!("cancelled"));
    s.app.running.as_ref().unwrap().job.cancel();
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.message, "Cancelled");
    s.check(2)?;
    s.app.start(&s.ctx, Task::Open(s.archive.clone()));
    finish(&mut s.app, &s.ctx);
    s.check(2)?;
    assert!(s.app.undo.is_some());
    s.app.up();
    assert!(s.app.undo.is_none() && s.app.archive.is_none());
    assert_eq!(fs::read_dir(s.archive.parent().unwrap())?.count(), 1);

    // Another archive, and closing the app.
    let mut s = sample("zip", None)?;
    let other = s.dir.path().join("other.zip");
    fs::copy(&s.archive, &other)?;
    delete(&mut s, "docs/a.txt");
    assert!(s.copy().exists());
    s.app.start(&s.ctx, Task::Open(other));
    finish(&mut s.app, &s.ctx);
    assert!(!s.copy().exists());
    let mut s = sample("zip", None)?;
    delete(&mut s, "docs/a.txt");
    assert!(s.copy().exists());
    s.app.shutdown();
    assert!(!s.copy().exists());

    // A file that someone else put there stays, before and after.
    let mut s = sample("zip", None)?;
    let copy = s.copy();
    fs::write(&copy, "mine")?;
    delete(&mut s, "docs/a.txt");
    s.check(3)?;
    let second = copy.with_file_name("Photos - before edit 2.zip");
    fs::write(&second, "also mine")?;
    s.app.up();
    assert_eq!(fs::read(copy)?, b"mine");
    assert_eq!(fs::read(second)?, b"also mine");
    Ok(())
}

#[test]
fn closing_during_an_edit_leaves_one_archive() -> Result {
    for early in [true, false] {
        let mut s = sample("qfold", None)?;
        let changes = Edits {
            remove: vec!["docs/a.txt".into()],
            ..Edits::default()
        };
        s.app.save_in_place(&s.ctx, changes, |_, _, _| {});
        if !early {
            // Done, but the window has not seen it yet.
            s.written();
        }
        s.app.shutdown();
        assert_eq!(fs::read_dir(s.archive.parent().unwrap())?.count(), 1);
        let left = list(&s.archive, &Job::default())?.len();
        assert!(left == 5 || left == 4);
        assert!(early || left == 4);
    }
    Ok(())
}

#[test]
fn a_changed_or_protected_archive_is_left_alone() -> Result {
    let mut s = sample("zip", None)?;
    s.select(&["docs/a.txt"]);
    press(&mut s.app, &s.ctx, Key::Delete);
    let mut other = s.before.clone();
    other.push(0);
    fs::write(&s.archive, &other)?;
    click(&mut s.app, &s.ctx, "Save changes");
    finish(&mut s.app, &s.ctx);
    let error = s.app.error.take().unwrap();
    assert!(error.contains("has changed since it was opened"), "{error}");
    // The prepared change was for another archive.
    assert!(s.app.editor.is_none() && s.app.undo.is_none());
    assert!(fs::read(&s.archive)? == other);

    let mut s = sample("qfold", None)?;
    let normal = fs::metadata(&s.archive)?.permissions();
    let mut locked = normal.clone();
    locked.set_readonly(true);
    fs::set_permissions(&s.archive, locked)?;
    s.select(&["docs/a.txt"]);
    press(&mut s.app, &s.ctx, Key::Delete);
    click(&mut s.app, &s.ctx, "Save changes");
    finish(&mut s.app, &s.ctx);
    let error = s.app.error.clone().unwrap();
    assert!(error.contains("write-protected"), "{error}");
    assert!(shown(&settled(&mut s.app, &s.ctx), "Operation stopped"));
    click(&mut s.app, &s.ctx, "Close");
    // Everything is still there and can go into a new archive.
    let output = settled(&mut s.app, &s.ctx);
    assert!(shown(&output, "could not be changed"));
    visible_label(&output, "docs/a.txt");
    let editor = s.app.editor.take().unwrap();
    let new = s.archive.with_file_name("new.qfold");
    s.app.save_edit(&s.ctx, editor, Some(new.clone()));
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.error, None);
    assert_eq!(list(&new, &Job::default())?.len(), 4);
    assert!(fs::read(&s.archive)? == s.before);
    fs::set_permissions(&s.archive, normal)?;
    Ok(())
}

/// Deny new files in a folder and run something.
#[cfg(windows)]
fn read_only(folder: &Path, run: impl FnOnce()) {
    let icacls = |args: [&str; 2]| {
        let done = std::process::Command::new("icacls")
            .arg(folder)
            .args(args)
            .output();
        assert!(done.unwrap().status.success());
    };
    icacls(["/deny", "*S-1-1-0:(WD,AD)"]);
    run();
    icacls(["/remove:d", "*S-1-1-0"]);
}

#[cfg(windows)]
#[test]
fn a_read_only_folder_offers_a_new_archive_elsewhere() -> Result {
    let mut s = sample("7z", None)?;
    s.select(&["docs/a.txt"]);
    press(&mut s.app, &s.ctx, Key::Delete);
    settled(&mut s.app, &s.ctx);
    let folder = s.archive.parent().unwrap().to_owned();
    read_only(&folder, || {
        click(&mut s.app, &s.ctx, "Save changes");
        finish(&mut s.app, &s.ctx);
    });
    let error = s.app.error.take().unwrap();
    assert!(error.contains("Cannot create files in"), "{error}");
    let editor = s.app.editor.take().unwrap();
    let new = s.dir.path().join("elsewhere.7z");
    s.app.save_edit(&s.ctx, editor, Some(new.clone()));
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.error, None);
    assert_eq!(list(&new, &Job::default())?.len(), 4);
    assert!(fs::read(&s.archive)? == s.before);
    assert_eq!(fs::read_dir(folder)?.count(), 1);
    Ok(())
}

/// A ZIP of stored files and nothing else, as many programs write it.
fn plain_zip(files: &[(&str, &str)]) -> Vec<u8> {
    let crc = |data: &[u8]| {
        !data.iter().fold(!0u32, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
            })
        })
    };
    let (mut data, mut directory) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let offset = data.len() as u32;
        let mut common = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0x5a];
        common.extend(crc(text.as_bytes()).to_le_bytes());
        common.extend((text.len() as u32).to_le_bytes());
        common.extend((text.len() as u32).to_le_bytes());
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        data.extend(b"PK\x03\x04");
        data.extend(&common);
        data.extend(name.as_bytes());
        data.extend(text.as_bytes());
        directory.extend(b"PK\x01\x02\x14\0");
        directory.extend(&common);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let start = data.len() as u32;
    let count = (files.len() as u16).to_le_bytes();
    data.extend(&directory);
    data.extend(b"PK\x05\x06\0\0\0\0");
    data.extend([count, count].concat());
    data.extend((directory.len() as u32).to_le_bytes());
    data.extend(start.to_le_bytes());
    data.extend([0, 0]);
    data
}

#[test]
fn folders_without_an_entry_can_be_changed_too() -> Result {
    let start = || {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("archives/Photos.zip");
        fs::create_dir(archive.parent().unwrap())?;
        let files = [
            ("trip/day one/a.txt", "a"),
            ("trip/b.txt", "b"),
            ("c.txt", "c"),
        ];
        fs::write(&archive, plain_zip(&files))?;
        let s = open(dir, archive, None)?;
        assert_eq!(s.app.rows.len(), 3);
        Ok::<_, anyhow::Error>(s)
    };
    let mut s = start()?;
    click(&mut s.app, &s.ctx, "trip");
    assert_eq!(s.selected(), ["trip"]);
    press(&mut s.app, &s.ctx, Key::Delete);
    assert!(shown(
        &settled(&mut s.app, &s.ctx),
        "with everything in them"
    ));
    s.save();
    s.check(2)?;
    assert_eq!(s.names(), ["c.txt"]);
    s.undo()?;

    let mut s = start()?;
    s.unfold("trip");
    s.select(&["trip/day one"]);
    press(&mut s.app, &s.ctx, Key::F2);
    settled(&mut s.app, &s.ctx);
    frame(&mut s.app, &s.ctx, vec![Event::Text("day two".into())]);
    press(&mut s.app, &s.ctx, Key::Enter);
    finish(&mut s.app, &s.ctx);
    s.check(2)?;
    assert_eq!(s.selected(), ["trip/day two"]);
    assert!(s.names().contains(&"trip/day two/a.txt".into()));

    // An indexed archive can lose such an entry too. Its contents stand for it.
    s.app.archive_indexed = true;
    s.app.rows.retain(|e| !e.dir);
    s.app.cached_query = None;
    s.app.tree = Tree::default();
    s.app.refresh_rows();
    s.unfold("trip");
    s.select(&["trip/day two"]);
    let Task::ExtractSelected(_, _, names) = s.app.extract_task(s.archive.clone(), "output".into())
    else {
        panic!()
    };
    assert_eq!(names, ["trip/day two/a.txt"]);
    Ok(())
}

#[test]
fn keys_only_work_on_the_list() -> Result {
    let mut s = sample("zip", None)?;
    s.select(&["docs/a.txt"]);
    let pos = visible_label(&settled(&mut s.app, &s.ctx), "Filter by name");
    for pressed in [true, false] {
        let button = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&mut s.app, &s.ctx, vec![Event::PointerMoved(pos), button]);
    }
    for key in [Key::Delete, Key::F2] {
        press(&mut s.app, &s.ctx, key);
        assert!(s.app.editor.is_none());
    }
    s.ctx.memory_mut(|m| m.stop_text_input());
    // Something else than a text field, reached with Tab, is no obstacle.
    s.select(&["docs/a.txt"]);
    press(&mut s.app, &s.ctx, Key::Tab);
    settled(&mut s.app, &s.ctx);
    assert!(s.ctx.wants_keyboard_input());
    press(&mut s.app, &s.ctx, Key::F2);
    assert!(s.app.editor.take().is_some());
    s.ctx.memory_mut(|m| m.stop_text_input());
    let blocked: [fn(&mut App); 4] = [
        |app| app.about = true,
        |app| app.selected.clear(),
        |app| app.archive = Some("other.rar".into()),
        |app| app.archive = Some("other.jar".into()),
    ];
    for block in blocked {
        let (selected, archive) = (s.app.selected.clone(), s.app.archive.clone());
        // They work without the obstacle.
        settled(&mut s.app, &s.ctx);
        press(&mut s.app, &s.ctx, Key::Delete);
        assert!(s.app.editor.take().is_some());
        settled(&mut s.app, &s.ctx);
        block(&mut s.app);
        for key in [Key::Delete, Key::F2] {
            press(&mut s.app, &s.ctx, key);
            assert!(s.app.editor.is_none());
        }
        s.app.about = false;
        (s.app.selected, s.app.archive) = (selected, archive);
    }
    // Several entries cannot get one name.
    s.select(&["docs/a.txt", "docs/b.txt"]);
    press(&mut s.app, &s.ctx, Key::F2);
    assert!(s.app.editor.is_none());
    press(&mut s.app, &s.ctx, Key::Delete);
    assert!(s.app.editor.is_some());
    Ok(())
}

#[test]
fn the_menu_of_a_row_selects_it_and_opens_the_right_change() -> Result {
    let mut s = sample("qfold", None)?;
    s.select(&["docs/a.txt"]);
    for (label, title) in [
        ("Rename…", "New name"),
        ("Delete…", "Delete from the archive"),
        ("Add files…", "Choose files…"),
    ] {
        let pos = visible_label(&settled(&mut s.app, &s.ctx), "sub");
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&mut s.app, &s.ctx, vec![Event::PointerMoved(pos), button]);
        }
        assert_eq!(s.selected(), ["docs/sub"]);
        click(&mut s.app, &s.ctx, label);
        visible_label(&settled(&mut s.app, &s.ctx), title);
        let editor = s.app.editor.take().unwrap();
        assert!(editor.mode != Change::Add || editor.target == "docs/sub");
    }
    Ok(())
}

#[test]
fn folders_stay_unfolded_and_the_selection_survives() -> Result {
    let mut s = sample("qfold", None)?;
    s.unfold("docs/sub");
    s.select(&["docs/b.txt", "docs/sub/c.txt"]);
    let changes = Edits {
        remove: vec!["docs/a.txt".into()],
        rename: vec![("docs/sub".into(), "docs/moved".into())],
        ..Edits::default()
    };
    s.app.save_in_place(&s.ctx, changes, |app, _, summary| {
        // The archive was read again before this.
        assert_eq!(app.rows.len(), summary.count);
        app.message = format!("Updated {} files", summary.count);
    });
    finish(&mut s.app, &s.ctx);
    s.check(2)?;
    assert_eq!(s.app.message, "Updated 4 files");
    let mut selected = s.selected();
    selected.sort();
    assert_eq!(selected, ["docs/b.txt", "docs/moved/c.txt"]);
    visible_label(&settled(&mut s.app, &s.ctx), "c.txt");
    s.undo()?;
    let mut selected = s.selected();
    selected.sort();
    assert_eq!(selected, ["docs/b.txt", "docs/sub/c.txt"]);
    // Folded folders stay folded, also the only one at the top.
    s.unfold("docs");
    s.app.selected.clear();
    let changes = Edits {
        remove: vec!["docs/a.txt".into()],
        ..Edits::default()
    };
    s.app.save_in_place(&s.ctx, changes, |_, _, _| {});
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.visible_rows.len(), 1);
    // A filter stays. What it hides is not selected.
    s.app.search = "b.txt".into();
    s.app.refresh_rows();
    s.select(&["docs/b.txt"]);
    let changes = Edits {
        rename: vec![("docs/b.txt".into(), "docs/x.txt".into())],
        ..Edits::default()
    };
    s.app.save_in_place(&s.ctx, changes, |_, _, _| {});
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.search, "b.txt");
    assert!(s.app.visible_rows.is_empty() && s.app.selected.is_empty());
    Ok(())
}

#[test]
fn a_late_cancel_still_shows_the_new_archive() -> Result {
    let mut s = sample("qfold", None)?;
    let changes = Edits {
        remove: vec!["docs/a.txt".into()],
        ..Edits::default()
    };
    s.app.save_in_place(&s.ctx, changes, |_, _, _| {});
    let job = s.app.running.as_ref().unwrap().job.clone();
    s.written();
    job.cancelled.store(true, Relaxed);
    finish(&mut s.app, &s.ctx);
    s.check(2)?;
    assert_eq!(s.names().len(), 4);
    assert!(s.app.undo.is_some());
    // The same without luck about the moment.
    let job = Job::default();
    job.cancel();
    assert!(list(&s.archive, &job).is_err());
    assert_eq!(in_place::list_written(&s.archive, &job)?.0.len(), 4);
    Ok(())
}

#[test]
fn names_are_checked_while_typing() -> Result {
    let mut s = sample("zip", None)?;
    s.select(&["docs/a.txt"]);
    s.app.open_editor(Change::Rename, true, String::new());
    for (name, folder, ready) in [
        ("a.txt", "docs", false),
        ("A.txt", "docs", true),
        ("B.TXT", "docs", false),
        ("sub", "docs", false),
        ("b.txt", "", true),
        ("b.txt", " docs \\ sub/ ", true),
        ("c.txt", "docs/sub", false),
        ("", "docs", false),
        ("x/y", "docs", false),
        ("x?", "docs", false),
        ("x", "docs:", false),
    ] {
        let editor = s.app.editor.as_mut().unwrap();
        (editor.name, editor.folder) = (name.into(), folder.into());
        editor.changed = true;
        settled(&mut s.app, &s.ctx);
        let editor = s.app.editor.as_ref().unwrap();
        assert_eq!(editor.ready(), ready, "{folder} {name}");
    }
    // An archive needs an entry.
    s.app.editor = None;
    s.select(&["docs"]);
    s.app.open_editor(Change::Remove, true, String::new());
    assert!(shown(&settled(&mut s.app, &s.ctx), "cannot be empty"));
    assert!(!s.app.editor.as_ref().unwrap().ready());
    Ok(())
}

#[test]
fn every_change_fits_the_minimum_window() -> Result {
    let mut s = sample("zip", None)?;
    let long = "A very long name of a file that goes on and on until nobody can read it any more";
    let records = quarkfold_engine::recovery::beside(&s.archive);
    quarkfold_engine::recovery::create(&s.archive, &records, &Job::default())?;
    for dark in [true, false] {
        s.app.dark = dark;
        theme::apply(&s.ctx, dark);
        for mode in [Change::Add, Change::Rename, Change::Remove] {
            for direct in [true, false] {
                s.select(&["docs/a.txt"]);
                s.app.open_editor(mode, direct, format!("docs/{long}"));
                let editor = s.app.editor.as_mut().unwrap();
                let names = (0..30).map(|i| s.dir.path().join(format!("{i} {long}")));
                editor.add(names.chain([s.dir.path().join("docs")]).collect());
                let output = settled(&mut s.app, &s.ctx);
                for label in ["Save changes", "Save as new archive…", "Cancel"] {
                    visible_label(&output, label);
                }
                s.app.editor.as_mut().unwrap().target.clear();
                s.app.editor.as_mut().unwrap().changed = true;
                settled(&mut s.app, &s.ctx);
                if mode == Change::Add {
                    assert!(!s.app.editor.as_ref().unwrap().ready());
                }
                s.app.editor = None;
            }
        }
    }
    Ok(())
}

/// Files in the folder of the archive.
fn beside(s: &Sample) -> Vec<String> {
    let folder = fs::read_dir(s.archive.parent().unwrap()).unwrap();
    let mut names: Vec<_> = folder.map(|file| filename(&file.unwrap().path())).collect();
    names.sort();
    names
}

fn delete(s: &mut Sample, name: &str) {
    s.select(&[name]);
    press(&mut s.app, &s.ctx, Key::Delete);
    s.save();
}

/// Open a plain ZIP with these files.
fn open_zip(files: &[(&str, &str)]) -> Result<Sample> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("archives/Photos.zip");
    fs::create_dir(archive.parent().unwrap())?;
    fs::write(&archive, plain_zip(files))?;
    open(dir, archive, None)
}

#[test]
fn an_archive_never_goes_into_itself() -> Result {
    let below = pos2(500., 400.);
    let note = "The open archive and its previous version are left out.";
    for ext in ["qfold", "zip"] {
        let mut s = sample(ext, None)?;
        let folder = s.archive.parent().unwrap().to_owned();
        write(folder.join("more/a.jpg"), "first")?;
        // The folder is new at first. Then the archive has it already.
        for text in ["second", "third", "fourth"] {
            write(folder.join("more/a.jpg"), text)?;
            let known = s.names().contains(&"archives".into());
            drag(
                &mut s.app,
                &s.ctx,
                below,
                std::slice::from_ref(&folder),
                true,
            );
            visible_label(&settled(&mut s.app, &s.ctx), note);
            if known {
                click(&mut s.app, &s.ctx, "Replace");
            }
            s.save();
            s.check(3)?;
            let mut names = ALL.map(String::from).to_vec();
            names.extend(["archives", "archives/more", "archives/more/a.jpg"].map(String::from));
            names.sort();
            assert_eq!(s.names(), names);
            let out = s.contents()?;
            let read = fs::read_to_string(out.path().join("out/archives/more/a.jpg"))?;
            assert_eq!(read, text);
        }
        // The archive itself and its previous version.
        drag(&mut s.app, &s.ctx, below, &[s.archive.clone()], true);
        visible_label(&settled(&mut s.app, &s.ctx), note);
        assert!(!s.app.editor.as_ref().unwrap().ready());
        let copy = s.copy();
        assert!(copy.exists());
        drag(&mut s.app, &s.ctx, below, &[copy], true);
        assert!(!s.app.editor.as_ref().unwrap().ready());
        // Other files can come along.
        let other = write(folder.join("other.txt"), "other")?;
        drag(&mut s.app, &s.ctx, below, &[s.archive.clone(), other], true);
        s.save();
        assert!(s.names().contains(&"other.txt".into()));
        assert!(!s.names().iter().any(|name| name.contains("Photos")));
    }
    Ok(())
}

#[test]
fn repair_files_of_the_archive_never_go_into_it() -> Result {
    let mut s = sample("zip", None)?;
    let folder = s.archive.parent().unwrap().to_owned();
    let records = quarkfold_engine::recovery::beside(&s.archive);
    quarkfold_engine::recovery::create(&s.archive, &records, &Job::default())?;
    write(folder.join("other.qfr"), "other")?;
    delete(&mut s, "docs/a.txt");
    assert_eq!(beside(&s).len(), 5);
    drag(&mut s.app, &s.ctx, pos2(500., 400.), &[folder], true);
    let note = "The open archive, its previous version and their repair files are left out.";
    visible_label(&settled(&mut s.app, &s.ctx), note);
    s.save();
    let added = s.names().into_iter().filter(|n| n.starts_with("archives"));
    assert!(added.eq(["archives", "archives/other.qfr"]));
    Ok(())
}

#[test]
fn the_previous_version_stays_if_the_edited_one_is_gone_or_changed() -> Result {
    for changed in [false, true] {
        let mut s = sample("zip", None)?;
        delete(&mut s, "docs/a.txt");
        if changed {
            fs::write(&s.archive, "rubbish")?;
        } else {
            fs::remove_file(&s.archive)?;
        }
        s.app.up();
        assert!(fs::read(s.copy())? == s.before);
        let output = settled(&mut s.app, &s.ctx);
        assert!(shown(
            &output,
            "The previous version was kept as Photos - before edit.zip"
        ));
        s.app.shutdown();
        assert!(s.copy().exists());
    }

    // Reading the changed archive again leaves the one that could be undone.
    let mut s = sample("zip", None)?;
    delete(&mut s, "docs/a.txt");
    let other = plain_zip(&[("x", "x"), ("y", "y")]);
    fs::write(&s.archive, &other)?;
    s.app.start(&s.ctx, Task::Open(s.archive.clone()));
    finish(&mut s.app, &s.ctx);
    let output = settled(&mut s.app, &s.ctx);
    assert!(shown(&output, "was kept as Photos - before edit.zip"));
    assert!(!shown(&output, "Undo"));
    assert!(fs::read(s.copy())? == s.before);
    // The next edit has its own copy and leaves this one alone.
    delete(&mut s, "x");
    s.app.up();
    assert_eq!(beside(&s), ["Photos - before edit.zip", "Photos.zip"]);
    assert!(fs::read(s.copy())? == s.before);
    Ok(())
}

#[test]
fn a_previous_version_that_was_opened_stays() -> Result {
    let mut s = sample("zip", None)?;
    delete(&mut s, "docs/a.txt");
    let copy = s.copy();
    s.app.start(&s.ctx, Task::Open(copy.clone()));
    finish(&mut s.app, &s.ctx);
    assert_eq!(s.app.archive.as_ref(), Some(&copy));
    assert_eq!(s.names(), ALL);
    s.app.shutdown();
    assert!(fs::read(copy)? == s.before);
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_previous_version_in_use_goes_later() -> Result {
    use std::os::windows::fs::OpenOptionsExt;
    // Others may read and write the file, but not remove it.
    let hold = |path: PathBuf| fs::File::options().read(true).share_mode(3).open(path);
    let mut s = sample("zip", None)?;
    delete(&mut s, "docs/a.txt");
    let held = hold(s.copy())?;
    s.app.up();
    let output = settled(&mut s.app, &s.ctx);
    assert!(shown(&output, "Photos - before edit.zip is in use"));
    drop(held);
    s.app.shutdown();
    assert_eq!(beside(&s), ["Photos.zip"]);

    // The same if the next edit is the reason.
    let mut s = sample("zip", None)?;
    delete(&mut s, "docs/a.txt");
    let held = hold(s.copy())?;
    delete(&mut s, "docs/b.txt");
    assert_eq!(beside(&s).len(), 3);
    drop(held);
    s.app.up();
    assert_eq!(beside(&s), ["Photos.zip"]);
    assert_eq!(s.app.message, "Ready");
    Ok(())
}

#[test]
fn closing_during_the_next_edit_leaves_one_archive() -> Result {
    let mut s = sample("qfold", None)?;
    delete(&mut s, "docs/a.txt");
    s.before = fs::read(&s.archive)?;
    let changes = Edits {
        remove: vec!["docs/b.txt".into()],
        ..Edits::default()
    };
    s.app.save_in_place(&s.ctx, changes, |_, _, _| {});
    s.written();
    s.app.shutdown();
    assert_eq!(beside(&s), ["Photos.qfold"]);
    Ok(())
}

#[test]
fn what_is_taken_out_of_the_selection_is_not_deleted() -> Result {
    let command = Modifiers::CTRL | Modifiers::COMMAND;
    let all = |s: &mut Sample| {
        let mut input = compact_input(1.);
        input.modifiers = command;
        input.events.push(Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: command,
        });
        let _ = s.ctx.run(input, |ctx| s.app.panels(ctx));
    };
    let take_out = |s: &mut Sample, label: &str| {
        let pos = visible_label(&settled(&mut s.app, &s.ctx), label);
        for pressed in [true, false] {
            let mut input = compact_input(1.);
            input.modifiers = command;
            input.events.push(Event::PointerMoved(pos));
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: command,
            });
            let _ = s.ctx.run(input, |ctx| s.app.panels(ctx));
        }
    };
    let files = [
        ("keep/photo.jpg", "a"),
        ("keep/more/b.jpg", "b"),
        ("keeper", "c"),
        ("junk.txt", "d"),
    ];
    for folders in [false, true] {
        let start = || {
            if !folders {
                return open_zip(&files);
            }
            let dir = tempfile::tempdir()?;
            let source = dir.path().join("source");
            for (name, text) in files {
                write(source.join(name), text)?;
            }
            let archive = dir.path().join("archives/Photos.qfold");
            fs::create_dir(archive.parent().unwrap())?;
            let inputs = ["keep", "keeper", "junk.txt"].map(|name| source.join(name));
            create(&archive, &inputs, &Job::default())?;
            open(dir, archive, None)
        };
        // A folded folder goes with everything in it.
        let mut s = start()?;
        all(&mut s);
        take_out(&mut s, "keep");
        assert_eq!(s.selected().len(), 2, "{:?}", s.selected());
        press(&mut s.app, &s.ctx, Key::Delete);
        s.save();
        let left = |s: &Sample| {
            let files = s.app.rows.iter().filter(|e| !e.dir);
            let mut names: Vec<_> = files.map(|e| e.name.clone()).collect();
            names.sort();
            names
        };
        assert_eq!(left(&s), ["keep/more/b.jpg", "keep/photo.jpg"]);

        // A file goes with the folders that would take it along.
        let mut s = start()?;
        s.unfold("keep");
        all(&mut s);
        take_out(&mut s, "photo.jpg");
        press(&mut s.app, &s.ctx, Key::Delete);
        s.save();
        assert_eq!(left(&s), ["keep/photo.jpg"]);
    }
    Ok(())
}

/// Drives that keep such names apart refuse the edit.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn folders_that_differ_only_in_case_stay_apart() -> Result {
    let files = [("Trip/a.txt", "a"), ("trip/b.txt", "b"), ("c", "c")];
    for (folder, other) in [("Trip", "trip/b.txt"), ("trip", "Trip/a.txt")] {
        let mut s = open_zip(&files)?;
        delete(&mut s, folder);
        let names = s.names();
        assert!(names.contains(&other.into()), "{names:?}");
        assert!(!names.iter().any(|n| n.starts_with(&format!("{folder}/"))));
    }
    Ok(())
}

#[test]
fn the_undo_link_says_what_it_takes_back() -> Result {
    let mut s = sample("qfold", None)?;
    delete(&mut s, "docs/a.txt");
    visible_label(&settled(&mut s.app, &s.ctx), "Undo");
    let out = s.dir.path().join("out");
    s.app
        .start(&s.ctx, Task::Extract(s.archive.clone(), out.clone()));
    finish(&mut s.app, &s.ctx);
    let output = settled(&mut s.app, &s.ctx);
    visible_label(&output, "Show files");
    visible_label(&output, "Undo last change");
    // The line is fullest with a selection.
    s.select(&["docs/b.txt"]);
    // In every language, nothing in the status line runs into something else.
    for code in ["ar", "de", "es", "fr", "en"] {
        locale::set_language(&s.ctx, code);
        let output = settled(&mut s.app, &s.ctx);
        // What the clip hides, such as the sidebar list, is left out.
        let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
            Shape::Text(t) => {
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                Some(rect.intersect(shape.clip_rect))
            }
            _ => None,
        });
        let line: Vec<_> = texts
            .filter(|rect| rect.is_positive() && rect.center().y > 431.)
            .collect();
        assert!(line.len() >= 4, "{code}");
        for (i, a) in line.iter().enumerate() {
            for b in &line[i + 1..] {
                assert!(!a.shrink(0.5).intersects(*b), "{code} {a} {b}");
            }
        }
    }
    click(&mut s.app, &s.ctx, "Undo last change");
    finish(&mut s.app, &s.ctx);
    s.check(1)?;
    assert!(fs::read(&s.archive)? == s.before);
    Ok(())
}

#[test]
fn closing_the_password_prompt_keeps_the_prepared_change() -> Result {
    for new in [false, true] {
        let mut s = sample("zip", Some("correct horse"))?;
        let file = write(s.dir.path().join("new.txt"), "new")?;
        s.app.open_editor(Change::Add, true, "docs".into());
        let mut editor = s.app.editor.take().unwrap();
        editor.add(vec![file]);
        let output = new.then(|| s.archive.with_file_name("new.zip"));
        s.app.save_edit(&s.ctx, editor, output);
        finish(&mut s.app, &s.ctx);
        assert!(s.app.password_prompt.is_some());
        click(&mut s.app, &s.ctx, "Cancel");
        let output = settled(&mut s.app, &s.ctx);
        visible_label(&output, "new.txt");
        assert!(!shown(&output, "could not be changed"));
        assert!(s.app.editor.as_ref().unwrap().ready());
        assert_eq!(beside(&s), ["Photos.zip"]);
    }
    Ok(())
}
