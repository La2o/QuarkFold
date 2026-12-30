//! Extract here: next to the archive, without asking for a folder. Also the
//! small window that Explorer opens for it. The work and its results are those
//! of `batch.rs`.
use super::*;

/// The size of the small window. The largest question and the list of results
/// have to fit.
pub(crate) const SMALL: Vec2 = vec2(620., 420.);

#[derive(Default)]
pub(crate) struct Here {
    /// This is the small window. It closes when there is nothing left to show.
    window: bool,
}

impl Here {
    pub(crate) fn is_open(&self) -> bool {
        self.window
    }

    /// The batch ends the work and wipes the password.
    pub(super) fn close(&mut self) {}
}

/// Whether an archive was refused because of a link that can be left out.
pub(super) fn link(error: &str) -> bool {
    [
        "TAR symbolic link ",
        "Unsupported TAR hard link ",
        "Unsupported ZIP link ",
        "Unsupported 7Z link ",
        "Unsupported RAR link ",
    ]
    .iter()
    // Such as "link or special entry", which cannot be left out.
    .any(|text| matches!(error.split_once(text), Some((_, name)) if !name.starts_with("or ")))
}

/// Whether the folder is at fault: no access, no space or no download marks.
pub(super) fn folder(error: &str) -> bool {
    // Denied, write-protected, full twice, too large for the drive, over quota.
    #[cfg(windows)]
    const CODES: &[u32] = &[5, 19, 39, 112, 223, 1295];
    #[cfg(target_os = "linux")]
    const CODES: &[u32] = &[1, 13, 27, 28, 30, 122];
    #[cfg(not(any(windows, target_os = "linux")))]
    const CODES: &[u32] = &[1, 13, 27, 28, 30, 69];
    // The 7Z library prints the system error as data.
    let system = |code| {
        error.contains(&format!("(os error {code})"))
            || error.contains(&format!("Os {{ code: {code},"))
    };
    let unreadable = error.starts_with("Cannot open ");
    error.contains("There is not enough free space.")
        || error.contains("Cannot preserve the Windows download mark")
        || (!unreadable && CODES.iter().any(system))
}

/// Below the results: what could still work. Returns which one was pressed.
pub(super) fn choices(ui: &mut Ui, links: bool, folders: bool) -> (bool, bool) {
    if !links && !folders {
        return (false, false);
    }
    ui.add_space(4.);
    let button = |ui: &mut Ui, shown, text, hint| {
        let ctx = ui.ctx().clone();
        shown
            && ui
                .button(tr(&ctx, text))
                .on_hover_text(tr(&ctx, hint))
                .clicked()
    };
    rtl::wrapped(ui, |ui| {
        let links = button(
            ui,
            links,
            "Extract without links",
            "Leaves out the links in these archives and lists them.",
        );
        let folders = button(
            ui,
            folders,
            "Choose another folder…",
            "Extracts the archives that failed because of their folder.",
        );
        (links, folders)
    })
    .inner
}

impl App {
    /// Draws the small window in place of the main one, if this is one.
    pub(crate) fn small_window(&mut self, ctx: &Context) -> bool {
        if !self.here.window {
            return false;
        }
        self.dark = ctx.theme() == Theme::Dark;
        if self.update_jobs(ctx) {
            return true;
        }
        let c = Palette::new(self.dark);
        CentralPanel::default()
            .frame(Frame::new().fill(c.surface))
            .show(ctx, |_| ());
        self.dialogs(ctx);
        let busy = self.running.is_some()
            || self.password_prompt.is_some()
            || self.batch.is_open()
            || self.error.is_some()
            || !self.skipped.is_empty();
        if !busy {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        true
    }

    /// Turns this window into the small one, for these archives or an error.
    pub(crate) fn open_small(&mut self, ctx: &Context, archives: anyhow::Result<Vec<PathBuf>>) {
        self.here.window = true;
        match archives {
            Ok(archives) => self.extract_here(ctx, archives),
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    /// In the toolbar, beside Extract all.
    pub(super) fn here_button(&mut self, ctx: &Context, ui: &mut Ui, c: Palette) {
        // It takes the whole archive, so it has no place beside Extract selected.
        if self.extracting_selection() {
            return;
        }
        let archives = match self.active() {
            Some(archive) => vec![archive],
            None => self.batch_inputs(),
        };
        let pressed = ui.scope(|ui| {
            toolbar(
                ui,
                Icon::Extract,
                "Extract here",
                c.blue,
                !archives.is_empty(),
            )
        });
        pressed.response.on_hover_text(tr(ctx, HINT));
        if pressed.inner {
            // An earlier choice must not apply to this archive unseen.
            self.links = LinkPolicy::Reject;
            self.extract_here(ctx, archives);
        }
    }

    /// In the windows for an extraction. Returns whether it was pressed.
    pub(super) fn here_choice(&self, ui: &mut Ui) -> bool {
        ui.button(tr(ui.ctx(), "Extract here"))
            .on_hover_text(tr(ui.ctx(), HINT))
            .clicked()
    }

    /// Starts at once, with the choice for links of the window it comes from.
    pub(super) fn extract_here(&mut self, ctx: &Context, archives: Vec<PathBuf>) {
        // One click should not also move the archive.
        self.recycle.reset();
        let links = std::mem::replace(&mut self.links, LinkPolicy::Reject);
        self.batch = Batch::here(archives, links);
        self.extract_next(ctx);
        if self.running.is_none() {
            self.batch.close(); // It was refused.
        }
    }

    /// The window is gone. Show what is new in the folder that is open.
    pub(super) fn extracted_here(&mut self, made: &[PathBuf]) {
        if self.here.window {
            return;
        }
        let new = made.iter().filter(|p| p.parent() == Some(&self.folder));
        let new = new.cloned().collect::<Vec<_>>();
        if self.archive.is_none() && !new.is_empty() {
            let message = std::mem::take(&mut self.message);
            self.show_extracted(&new);
            self.message = message;
        } else {
            self.destination = made[0].parent().map(Path::to_owned);
        }
    }

    pub(super) fn choose_elsewhere(&mut self, ctx: &Context) {
        let present = self.batch.archives.first().and_then(|path| path.parent());
        if let Some(folder) = FileDialog::new()
            .set_directory(present.unwrap_or(&self.folder))
            .set_title(locale::native(ctx, "Choose another folder…"))
            .pick_folder()
        {
            self.extract_elsewhere(ctx, folder);
        }
    }

    fn extract_elsewhere(&mut self, ctx: &Context, target: PathBuf) {
        self.repeat(ctx, folder, |(folder, _)| *folder = Some(target.clone()));
    }
}

const HINT: &str = "Puts the files next to the archive. Nothing is overwritten.";

#[cfg(test)]
mod tests {
    use super::super::{
        batch::tests::{HUGE, huge, linked, names, pack},
        outcome::Outcome,
        secret_tests::{click, enter, finish, settled, shown},
    };
    use super::*;

    fn browsing(ctx: &Context, dir: &Path) -> App {
        App::with_args(ctx, std::iter::once(dir.to_owned()))
    }

    fn small(ctx: &Context, archives: &[PathBuf]) -> App {
        let verb = std::iter::once(PathBuf::from("--extract-here"));
        App::with_args(ctx, verb.chain(archives.iter().cloned()))
    }

    /// A frame of the small window. Returns whether it closes.
    fn draw(app: &mut App, ctx: &Context, events: Vec<Event>) -> (FullOutput, bool) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SMALL)),
            events,
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| assert!(app.small_window(ctx)));
        let commands = &output.viewport_output[&ViewportId::ROOT].commands;
        let closes = commands.contains(&ViewportCommand::Close);
        (output, closes)
    }

    fn still(app: &mut App, ctx: &Context) -> FullOutput {
        for _ in 0..3 {
            draw(app, ctx, vec![]);
        }
        draw(app, ctx, vec![]).0
    }

    fn center(output: &FullOutput, label: &str) -> Pos2 {
        let window = Rect::from_min_size(Pos2::ZERO, SMALL);
        let at = visible_label(output, label);
        assert!(window.contains(at), "{label} is outside");
        at
    }

    /// Press a button of the small window. Returns whether that closes it.
    fn press(app: &mut App, ctx: &Context, label: &str) -> bool {
        let pos = center(&still(app, ctx), label);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(app, ctx, vec![Event::PointerMoved(pos), button(true)]);
        draw(app, ctx, vec![button(false)]).1
    }

    fn select(app: &mut App, archives: &[&str]) {
        app.clear_selection();
        for name in archives {
            let at = app.rows.iter().position(|row| row.name == *name);
            app.selected.insert(at.expect(name));
        }
    }

    #[test]
    fn one_click_in_the_toolbar_puts_the_files_beside_the_archives() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, text) in [("a.zip", "one"), ("b.7z", "two"), ("c.tar.gz", "three")] {
            pack(dir.path(), name, text, "")?;
        }
        let ctx = Context::default();
        let mut app = browsing(&ctx, dir.path());
        select(&mut app, &["a.zip"]);
        click(&mut app, &ctx, "Extract here");
        finish(&mut app, &ctx);
        assert_eq!(fs::read_to_string(dir.path().join("file.txt"))?, "one");
        assert!(app.browser_ready(), "no window at the end");
        assert_eq!(app.message, "Archive extracted");
        let selected = |app: &App| {
            let rows = app.selected.iter().map(|&i| app.rows[i].name.clone());
            rows.collect::<Vec<_>>()
        };
        assert_eq!(selected(&app), ["file.txt"]);

        select(&mut app, &["b.7z", "c.tar.gz"]);
        click(&mut app, &ctx, "Extract here");
        finish(&mut app, &ctx);
        assert_eq!(fs::read_to_string(dir.path().join("file.txt"))?, "one");
        let text = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(text("file (2).txt"), "two");
        assert_eq!(text("file (3).txt"), "three");
        assert_eq!(app.message, "All archives extracted");
        assert_eq!(selected(&app), ["file (2).txt", "file (3).txt"]);
        // The archives stay, also with the Recycle Bin option.
        assert_eq!(names(dir.path()).len(), 6);
        assert!(app.recycle.started.is_none() && app.recycle.ended.is_empty());

        // An open archive stays open, and the status line offers the files.
        app.start(&ctx, Task::Open(dir.path().join("a.zip")));
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "Extract here");
        finish(&mut app, &ctx);
        assert!(app.archive.is_some());
        assert_eq!(app.destination.as_deref(), Some(dir.path()));
        assert_eq!(text("file (4).txt"), "one");
        Ok(())
    }

    #[test]
    fn the_windows_for_an_extraction_offer_it_and_keep_the_choice_for_links() -> anyhow::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let tar = linked(dir.path(), "a.tar")?;
        let zip = pack(dir.path(), "b.zip", "two", "")?;
        let ctx = Context::default();
        let mut app = browsing(&ctx, dir.path());
        app.extract_prompt = Some(tar);
        click(&mut app, &ctx, "Skip and report");
        press_window(&mut app, &ctx);
        assert_eq!(app.links, LinkPolicy::Reject);
        finish(&mut app, &ctx);
        // What was left out is worth a look, so the list stays.
        let output = settled(&mut app, &ctx);
        for label in ["Archive extracted", "1 link skipped", "Show files"] {
            visible_label(&output, label);
        }
        assert!(!shown(&output, "Extract without links"));
        click(&mut app, &ctx, "Close");

        app.begin_restore(&ctx, zip, dir.path().join("elsewhere"));
        // The window grows once the archive and the free space are known.
        let start = std::time::Instant::now();
        let ready = |output: &FullOutput| {
            ["Space needed", "Available"].map(|label| shown(output, label)) == [true; 2]
        };
        while !ready(&settled(&mut app, &ctx)) {
            assert!(start.elapsed() < Duration::from_secs(60), "no preview");
        }
        press_window(&mut app, &ctx);
        assert!(app.restore.is_none());
        finish(&mut app, &ctx);
        assert!(app.browser_ready());
        assert_eq!(names(dir.path()), ["a", "a.tar", "b.zip", "file.txt"]);
        Ok(())
    }

    /// The button of the window, not the one of the toolbar behind it.
    fn press_window(app: &mut App, ctx: &Context) {
        let mut output = settled(app, ctx);
        let toolbar = visible_label(&output, "Extract here");
        output.shapes.retain(
            |s| !matches!(&s.shape, Shape::Text(t) if t.galley.text() == "Extract here" && t.pos.y < toolbar.y + 9.),
        );
        let pos = visible_label(&output, "Extract here");
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            super::super::secret_tests::frame(app, ctx, vec![Event::PointerMoved(pos), button]);
        }
    }

    #[test]
    fn the_small_window_closes_by_itself() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = [("a.zip", "one"), ("b.7z", "two")]
            .map(|(name, text)| pack(dir.path(), name, text, "").unwrap());
        let ctx = Context::default();
        let mut app = small(&ctx, &archives);
        assert!(!draw(&mut app, &ctx, vec![]).1 || app.running.is_none());
        finish(&mut app, &ctx);
        assert!(draw(&mut app, &ctx, vec![]).1);
        assert!(!app.batch.is_open() && app.error.is_none());
        assert_eq!(
            names(dir.path()),
            ["a.zip", "b.7z", "file (2).txt", "file.txt"]
        );

        // An error has to be read first.
        let mut app = small(&ctx, &[dir.path().join("file.txt")]);
        let output = still(&mut app, &ctx);
        center(&output, "Operation stopped");
        assert!(!draw(&mut app, &ctx, vec![]).1);
        assert!(press(&mut app, &ctx, "Close"));
        Ok(())
    }

    #[test]
    fn progress_can_be_paused_and_cancelled_in_the_small_window() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let first = pack(dir.path(), "a.zip", "one", "")?;
        let large = pack(dir.path(), "b.zip", &"0123456789".repeat(6_000_000), "")?;
        let last = pack(dir.path(), "c.zip", "three", "")?;
        let ctx = Context::default();
        let mut app = small(&ctx, &[first, large, last]);
        while app.batch.results.is_empty() {
            app.poll(&ctx);
        }
        app.running.as_mut().unwrap().toggle_pause();
        let output = still(&mut app, &ctx);
        for label in ["2 / 3   ·   b.zip", "Resume", "Cancel"] {
            center(&output, label);
        }
        press(&mut app, &ctx, "Resume");
        assert!(!app.running.as_ref().unwrap().job.is_paused());
        app.running.as_ref().unwrap().job.pause();
        press(&mut app, &ctx, "Cancel");
        finish(&mut app, &ctx);
        assert_eq!(names(dir.path()), ["a.zip", "b.zip", "c.zip", "file.txt"]);
        let output = still(&mut app, &ctx);
        for label in ["Extraction cancelled", "Cancelled", "Not started"] {
            center(&output, label);
        }
        assert!(!shown(&output, "Show files"), "there is no list to show");
        assert!(press(&mut app, &ctx, "Close"));
        Ok(())
    }

    #[test]
    fn passwords_are_tried_again_and_wiped_with_the_window() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = [
            ("a.zip", "one"),
            ("b.7z", "one"),
            ("c.qfold", "two"),
            ("d.zip", "one"),
            ("e.zip", "three"),
            ("f.zip", ""),
        ]
        .map(|(name, password)| pack(dir.path(), name, name, password).unwrap());
        let ctx = Context::default();
        let mut app = small(&ctx, &archives);
        finish(&mut app, &ctx);
        let output = still(&mut app, &ctx);
        for label in ["Password required", "a.zip", "Skip this archive", "Cancel"] {
            center(&output, label);
        }
        enter(&mut app, &ctx, "one");
        assert_eq!(app.batch.results.len(), 2);
        center(&still(&mut app, &ctx), "c.qfold");
        press(&mut app, &ctx, "Skip this archive");
        finish(&mut app, &ctx);
        // The fourth opened with the first password. Cancel at the fifth.
        assert_eq!(app.batch.results.len(), 4);
        center(&still(&mut app, &ctx), "e.zip");
        assert!(!press(&mut app, &ctx, "Cancel"), "the list comes first");
        assert!(matches!(
            app.batch.results[2..],
            [
                Outcome::Skipped,
                Outcome::Extracted { .. },
                Outcome::Cancelled
            ]
        ));
        let files = names(dir.path());
        let files = files.iter().filter(|name| name.ends_with(".txt"));
        assert_eq!(files.count(), 3, "nothing of the last ones");
        center(&still(&mut app, &ctx), "3 of 6 archives extracted");
        assert_eq!(app.batch.password.as_deref().map(|p| &**p), Some("one"));
        assert!(press(&mut app, &ctx, "Close"));
        assert!(app.batch.password.is_none() && !app.batch.is_open());

        // For a single archive, Cancel is enough.
        let mut app = small(&ctx, &archives[..1]);
        finish(&mut app, &ctx);
        assert!(!shown(&still(&mut app, &ctx), "Skip this archive"));
        enter(&mut app, &ctx, "one");
        assert!(app.batch.password.is_none(), "all went well");
        assert!(draw(&mut app, &ctx, vec![]).1);
        Ok(())
    }

    #[test]
    fn links_are_refused_until_the_user_leaves_them_out() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let good = pack(dir.path(), "a.zip", "one", "")?;
        let tar = linked(dir.path(), "b.tar")?;
        let bad = pack(dir.path(), "c.qfold", "three", "")?;
        let mut bytes = fs::read(&bad)?;
        let end = bytes.len() - 20;
        bytes[end..].fill(0);
        fs::write(&bad, bytes)?;
        let ctx = Context::default();
        let mut app = small(&ctx, &[good, tar.clone(), bad.clone()]);
        finish(&mut app, &ctx);
        let before = ["a.zip", "b.tar", "c.qfold", "file.txt"];
        assert_eq!(names(dir.path()), before);
        let output = still(&mut app, &ctx);
        for label in ["1 of 3 archives extracted", "Extract without links"] {
            center(&output, label);
        }
        assert!(!shown(&output, "Choose another folder"));
        press(&mut app, &ctx, "Extract without links");
        finish(&mut app, &ctx);
        // Only that archive ran again, and the damaged one is still in the list.
        assert_eq!(
            names(dir.path()),
            ["a.zip", "b", "b.tar", "c.qfold", "file.txt"]
        );
        assert_eq!(app.batch.archives[1..], [bad, tar]);
        let output = still(&mut app, &ctx);
        for label in ["2 of 3 archives extracted", "1 link skipped", "Failed"] {
            center(&output, label);
        }
        assert!(!shown(&output, "Extract without links"));
        press(&mut app, &ctx, "1 link skipped");
        center(&still(&mut app, &ctx), "Skipped links");
        assert!(!press(&mut app, &ctx, "Close"), "back to the list");
        assert!(press(&mut app, &ctx, "Close"));
        Ok(())
    }

    #[test]
    fn another_folder_takes_only_what_had_no_place() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        if restore::available(dir.path()).is_none_or(|free| free >= HUGE) {
            return Ok(()); // This drive has room for it.
        }
        let target = dir.path().join("target");
        fs::create_dir(&target)?;
        let archives = [huge(dir.path())?, pack(dir.path(), "b.zip", "two", "")?];
        let ctx = Context::default();
        let mut app = small(&ctx, &archives);
        finish(&mut app, &ctx);
        let before = ["b.zip", "file.txt", "huge.zip", "target"];
        assert_eq!(names(dir.path()), before);
        let output = still(&mut app, &ctx);
        center(&output, "Choose another folder…");
        assert!(!shown(&output, "Extract without links"));
        // The other folder has room for this one.
        pack(dir.path(), "new.zip", "three", "")?;
        fs::rename(dir.path().join("new.zip"), &archives[0])?;
        app.extract_elsewhere(&ctx, target.clone());
        finish(&mut app, &ctx);
        assert_eq!(names(dir.path()), before);
        assert_eq!(names(&target), ["file.txt"]);
        assert!(draw(&mut app, &ctx, vec![]).1, "all is well in the end");
        Ok(())
    }

    /// One archive has a link, the other one no room.
    fn link_and_no_room(ctx: &Context, dir: &Path) -> anyhow::Result<Option<(App, [PathBuf; 3])>> {
        if restore::available(dir).is_none_or(|free| free >= HUGE) {
            return Ok(None); // This drive has room for it.
        }
        let (home, target) = (dir.join("home"), dir.join("target"));
        fs::create_dir(&home)?;
        fs::create_dir(&target)?;
        let large = huge(&home)?;
        let mut app = small(ctx, &[linked(&home, "a.tar")?, large.clone()]);
        finish(&mut app, ctx);
        let output = still(&mut app, ctx);
        center(&output, "Extract without links");
        center(&output, "Choose another folder…");
        Ok(Some((app, [home, target, large])))
    }

    #[test]
    fn another_folder_is_only_for_the_archives_that_need_it() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let Some((mut app, [home, target, large])) = link_and_no_room(&ctx, dir.path())? else {
            return Ok(());
        };
        fs::rename(pack(&home, "new.zip", "three", "")?, large)?;
        app.extract_elsewhere(&ctx, target.clone());
        finish(&mut app, &ctx);
        press(&mut app, &ctx, "Extract without links");
        finish(&mut app, &ctx);
        assert_eq!(names(&home), ["a", "a.tar", "huge.zip"]);
        assert_eq!(names(&target), ["file.txt"]);
        Ok(())
    }

    #[test]
    fn links_are_left_out_only_where_the_user_said_so() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let Some((mut app, [home, target, large])) = link_and_no_room(&ctx, dir.path())? else {
            return Ok(());
        };
        press(&mut app, &ctx, "Extract without links");
        finish(&mut app, &ctx);
        // In the other folder it turns out that this one has a link, too.
        fs::rename(linked(&home, "b.tar")?, &large)?;
        let archive = large.with_file_name("huge.tar");
        fs::rename(&large, &archive)?;
        assert_eq!(app.batch.archives[0], large);
        app.batch.archives[0] = archive;
        app.extract_elsewhere(&ctx, target.clone());
        finish(&mut app, &ctx);
        assert!(names(&target).is_empty());
        press(&mut app, &ctx, "Extract without links");
        finish(&mut app, &ctx);
        // It still goes to the folder that was chosen for it.
        assert_eq!(names(&home), ["a", "a.tar", "huge.tar"]);
        assert_eq!(names(&target), ["huge"]);
        Ok(())
    }

    #[test]
    fn an_archive_that_cannot_be_read_needs_no_other_folder() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // Windows denies opening a folder like a file.
        let archive = dir.path().join("a.zip");
        fs::create_dir(&archive)?;
        let ctx = Context::default();
        let mut app = small(&ctx, &[pack(dir.path(), "b.zip", "two", "")?]);
        finish(&mut app, &ctx);
        app.extract_here(&ctx, vec![archive.clone()]);
        finish(&mut app, &ctx);
        let output = still(&mut app, &ctx);
        center(&output, "The archive was not extracted");
        assert!(!shown(&output, "Choose another folder"));
        #[cfg(windows)]
        assert!(shown(
            &output,
            &format!("Cannot open {}", archive.display())
        ));
        Ok(())
    }

    #[test]
    fn only_a_real_link_can_be_left_out() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // The same TAR with a pipe in place of the link.
        let pipe = linked(dir.path(), "pipe.tar")?;
        let mut bytes = fs::read(&pipe)?;
        bytes[156] = b'6';
        bytes[148..156].fill(b' ');
        let sum = bytes[..512].iter().map(|&b| u32::from(b)).sum::<u32>();
        bytes[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        fs::write(&pipe, bytes)?;
        // RAR 4: a file with a password and 16 bytes of data.
        let rar = dir.path().join("locked.rar");
        let mut bytes = b"Rar!\x1a\x07\0\xcf\x90\x73\0\0\x0d\0\0\0\0\0\0\0".to_vec();
        bytes.extend(
            b"\x1f\xddt\x04\x80*\0\x10\0\0\0\x0c\0\0\0\x02m\xc2\xb4\x03\0\0oW\x1d0\x0a\0 \0\0\0secret.txt",
        );
        bytes.extend(b"0123456789abcdef\xc4\x3d\x7b\0\x40\x07\0");
        fs::write(&rar, bytes)?;
        let ctx = Context::default();
        let mut app = small(&ctx, &[pipe, rar]);
        finish(&mut app, &ctx);
        let output = still(&mut app, &ctx);
        center(&output, "No archives were extracted");
        for reason in [
            "Unsupported TAR link or special",
            "Unsupported RAR link or enc",
        ] {
            assert!(shown(&output, reason), "{reason}");
        }
        assert!(!shown(&output, "Extract without links"));
        for (error, expected) in [
            ("TAR symbolic link \"a\". Choose Skip", true),
            ("Unsupported TAR hard link \"a\"", true),
            ("Unsupported ZIP link \"a\"", true),
            ("Other(\"Unsupported 7Z link \\\"a\\\"\")", true),
            ("Unsupported RAR link \"a\"", true),
            ("Unsupported 7Z link or anti-item \"a\"", false),
        ] {
            assert_eq!(link(error), expected, "{error}");
        }
        Ok(())
    }

    #[test]
    fn closing_the_results_shows_what_was_extracted() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        pack(dir.path(), "a.zip", "one", "")?;
        linked(dir.path(), "b.tar")?;
        let ctx = Context::default();
        let mut app = browsing(&ctx, dir.path());
        select(&mut app, &["a.zip", "b.tar"]);
        click(&mut app, &ctx, "Extract here");
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "Close");
        let rows = app.rows.iter().map(|row| row.name.as_str());
        assert_eq!(rows.collect::<Vec<_>>(), ["a.zip", "b.tar", "file.txt"]);
        assert_eq!(app.selected, [2].into());
        assert_eq!(app.message, "Some archives were not extracted");
        assert_eq!(app.destination.as_deref(), Some(dir.path()));
        Ok(())
    }

    #[test]
    fn a_folder_problem_is_told_from_a_bad_archive() {
        for (error, expected) in [
            ("There is not enough free space.", true),
            ("Restoring a: denied (os error 5)", cfg!(windows)),
            ("Restoring a: denied (os error 13)", cfg!(unix)),
            (
                "Io(Os { code: 112, kind: StorageFull, message: \"\" }, \"\")",
                cfg!(windows),
            ),
            (
                "Restoring a: Cannot preserve the Windows download mark. Choose an NTFS destination: x",
                true,
            ),
            ("Restoring a: Invalid checksum", false),
            ("(os error 50)", false),
        ] {
            assert_eq!(folder(error), expected, "{error}");
        }
    }

    #[test]
    fn no_write_access_names_the_folder_as_the_problem() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.zip", "one", "")?;
        // A drive or a share can disappear, too.
        let ctx = Context::default();
        let mut app = small(&ctx, std::slice::from_ref(&archive));
        finish(&mut app, &ctx);
        app.batch = Batch::here(vec![archive], LinkPolicy::Reject);
        let denied = std::io::Error::from_raw_os_error(if cfg!(windows) { 5 } else { 13 });
        app.batch.results = vec![Outcome::Failed(format!(
            "{:#}",
            anyhow::Error::from(denied)
        ))];
        let output = still(&mut app, &ctx);
        for label in ["The archive was not extracted", "Choose another folder…"] {
            center(&output, label);
        }
        Ok(())
    }

    #[test]
    fn closing_the_small_window_stops_the_work() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let large = pack(dir.path(), "b.zip", &"0123456789".repeat(6_000_000), "")?;
        let ctx = Context::default();
        let mut app = small(&ctx, &[large]);
        app.running.as_mut().unwrap().toggle_pause();
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SMALL)),
            ..Default::default()
        };
        let window = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        window.events.push(ViewportEvent::Close);
        let output = ctx.run(input, |ctx| assert!(app.small_window(ctx)));
        let commands = &output.viewport_output[&ViewportId::ROOT].commands;
        assert!(commands.contains(&ViewportCommand::CancelClose));
        press(&mut app, &ctx, "Cancel jobs and exit");
        let start = std::time::Instant::now();
        while !draw(&mut app, &ctx, vec![]).1 {
            assert!(start.elapsed() < Duration::from_secs(60), "still open");
            std::thread::sleep(Duration::from_millis(3));
        }
        assert_eq!(names(dir.path()), ["b.zip"]);
        Ok(())
    }

    #[test]
    fn the_toolbar_has_it_in_every_language_and_width() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        pack(dir.path(), "a.zip", "one", "")?;
        let ctx = Context::default();
        let mut app = browsing(&ctx, dir.path());
        select(&mut app, &["a.zip"]);
        for code in ["en", "ar", "es", "fr", "de"] {
            locale::set_language(&ctx, code);
            for width in (830..1500).step_by(10).chain([989, 1079]) {
                let mut draw = || {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            vec2(width as f32, 480.),
                        )),
                        ..Default::default()
                    };
                    ctx.run(input, |ctx| app.panels(ctx))
                };
                draw();
                let output = draw();
                let label = |key: &str| {
                    let text = tr(&ctx, key);
                    output.shapes.iter().find_map(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == text && t.pos.y < 68. => {
                            Some(t.galley.rect.translate(t.pos.to_vec2()))
                        }
                        _ => None,
                    })
                };
                // The frame of the theme button is the last thing in the row.
                let theme = output.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Rect(r) if r.rect.height() == 36. && r.rect.top() < 40. => Some(r.rect),
                    _ => None,
                });
                let (tools, theme) = (label("File tools").unwrap(), theme.unwrap());
                let apart = if locale::rtl(&ctx) {
                    theme.right() <= tools.left()
                } else {
                    tools.right() <= theme.left()
                };
                let here = label("Extract here");
                assert!(apart && here.is_some(), "{code} at {width}");
                let creator = label("Created by La2o");
                assert!(creator.is_some() || width < 990, "{code} at {width}");
            }
        }
        Ok(())
    }

    #[test]
    fn the_small_window_holds_every_view_in_all_languages() {
        let ctx = Context::default();
        for code in ["en", "ar", "es", "fr", "de"] {
            for dark in [true, false] {
                let mut app = App::with_args(&ctx, std::iter::empty());
                app.here.window = true;
                locale::set_language(&ctx, code);
                ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
                theme::apply(&ctx, dark);
                let long = "a-long-name-".repeat(12);
                let archives = (0..5).map(|i| format!("{i}/{long}.zip").into());
                app.batch = Batch::here(archives.collect(), LinkPolicy::Reject);
                app.batch.results = vec![
                    Outcome::Extracted {
                        folder: long.clone().into(),
                        links: vec!["a".into(), "b".into()],
                    },
                    Outcome::Skipped,
                    Outcome::Failed(format!("TAR symbolic link {long:?}")),
                    Outcome::Failed("There is not enough free space.".into()),
                    Outcome::Failed("Invalid checksum".into()),
                ];
                let output = still(&mut app, &ctx);
                for key in [
                    "Some archives were not extracted",
                    "Extract without links",
                    "Choose another folder…",
                    "Close",
                ] {
                    center(&output, tr(&ctx, key));
                }
                // The window has a shadow, so its frame comes as a pair.
                let shapes = output.shapes.iter().flat_map(|s| match &s.shape {
                    Shape::Vec(shapes) => &shapes[..],
                    shape => std::slice::from_ref(shape),
                });
                let mut frames = shapes.filter_map(|shape| match shape {
                    Shape::Rect(r) if r.corner_radius == 15.into() && r.blur_width == 0. => {
                        Some(r.rect)
                    }
                    _ => None,
                });
                let frame = frames.next();
                let window = Rect::from_min_size(Pos2::ZERO, SMALL);
                assert!(window.contains_rect(frame.unwrap()), "{code} {frame:?}");
                app.batch.close();
            }
        }
    }
}
