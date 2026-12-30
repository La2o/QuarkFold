//! Create a separate archive for each selected item. The queue makes them one
//! after another, as one group.
use super::*;
use quarkfold_engine::naming::fitted;
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct Separate {
    /// For the archives that are being created. Off for every new selection.
    on: bool,
}

impl Separate {
    /// Whether the window for a new archive makes several.
    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// The window for a new archive was closed.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The path as Windows compares it: capitals make no difference, also outside
/// a to z. Only the system knows which letters belong together on its disks.
#[cfg(windows)]
pub(super) fn folded(path: &Path) -> Vec<u16> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::Globalization::{LCMAP_UPPERCASE, LCMapStringEx};
    let name = path.as_os_str().encode_wide().collect::<Vec<_>>();
    let mut upper = name.clone();
    let length = name.len() as i32;
    // SAFETY: both buffers have this length and live for the call. The empty
    // locale is the invariant one. If the call fails, the name stays as it is.
    unsafe {
        LCMapStringEx(
            windows_sys::core::w!(""),
            LCMAP_UPPERCASE,
            name.as_ptr(),
            length,
            upper.as_mut_ptr(),
            length,
            ptr::null(),
            ptr::null(),
            0,
        );
    }
    upper
}

/// Close to what Windows does, for a drive that comes from there. A letter
/// without a single capital, such as ß or ᾠ, is compared as a small one.
#[cfg(not(windows))]
pub(super) fn folded(path: &Path) -> String {
    let fold = |c: char| {
        let single = c.to_uppercase().len() == 1;
        let folded = if single {
            c.to_uppercase().next()
        } else {
            c.to_lowercase().next()
        };
        folded.unwrap_or(c)
    };
    path.to_string_lossy().chars().map(fold).collect()
}

/// A free path in `folder` for the archive of each item. `taken` knows the names
/// on the disk and in the queue. Those given here count too, on every system
/// without regard to capitals, because the folder can be on a foreign drive.
pub(super) fn plan_names(
    items: &[PathBuf],
    folder: &Path,
    ending: &str,
    taken: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut given = HashSet::new();
    let free = |item: &PathBuf| {
        let mut number = 1;
        loop {
            let end = match number {
                1 => format!(".{ending}"),
                n => format!(" ({n}).{ending}"),
            };
            // The repair data of a long name needs room for its own ending.
            let name = fitted(&filename(item), &(end + ".qfr"));
            let path = folder.join(name.strip_suffix(".qfr").unwrap_or(&name));
            if !given.contains(&folded(&path)) && !taken(&path) {
                given.insert(folded(&path));
                return path;
            }
            number += 1;
        }
    };
    items.iter().map(free).collect()
}

/// The selected folder that `folder` is in. Its archive would then contain
/// archives of this group.
fn around<'a>(items: &'a [PathBuf], folder: &Path) -> Option<&'a PathBuf> {
    let folder = folder.canonicalize().ok()?;
    items.iter().find(|item| {
        // Links are not followed, so nothing below them gets into an archive.
        item.symlink_metadata().is_ok_and(|meta| meta.is_dir())
            && item
                .canonicalize()
                .is_ok_and(|item| folder.starts_with(item))
    })
}

impl App {
    /// In the window for a new archive.
    pub(super) fn separate_option(&mut self, ui: &mut Ui, c: Palette) {
        let items = Picker::roots(self.pending.clone());
        if items.len() < 2 {
            self.separate.reset();
            return;
        }
        let ctx = &ui.ctx().clone();
        let label = tr(ctx, "A separate archive for each item");
        rtl::row(ui, |ui| ui.checkbox(&mut self.separate.on, label));
        if self.separate.on {
            let format = self.format.or(self.recommendation.map(|r| r.format));
            if let Some(format) = format {
                // The folder is not known yet, so neither are taken names.
                let names = plan_names(&items[..2], Path::new(""), format.ext(), |_| false);
                let [first, second] = [&names[0], &names[1]].map(|path| filename(path));
                let example = match items.len() - 2 {
                    0 => format!("{first}, {second}"),
                    more => locale::render(
                        ctx,
                        "{0}, {1} and {2} more",
                        &[&first, &second, &more.to_string()],
                    ),
                };
                let text = RichText::new(&example).size(13.).color(c.muted);
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.y = 0.;
                    rtl::row(ui, |ui| ui.add(Label::new(text).truncate()))
                        .inner
                        .on_hover_text(example);
                });
            }
            if self.protect {
                let text = "You enter the password once. It protects all of these archives.";
                edit::note(ui, tr(ctx, text), 13., c.muted);
            }
        }
        ui.add_space(5.);
    }

    /// The main button was pressed while this is on. Asks for a folder, takes
    /// the inputs from `pending` and puts the jobs into the queue.
    pub(super) fn create_separately(&mut self, ctx: &Context, format: Format) {
        let start = self.pending.first().and_then(|path| path.parent());
        if let Some(folder) = FileDialog::new()
            .set_directory(start.unwrap_or(&self.folder))
            .set_title(locale::native(ctx, "Choose a folder for the archives"))
            .pick_folder()
        {
            self.queue_separately(ctx, format, &folder);
        }
    }

    /// All archives get into the queue, or none and an error.
    pub(super) fn queue_separately(&mut self, ctx: &Context, format: Format, folder: &Path) {
        let items = Picker::roots(self.pending.clone());
        if items.iter().any(|item| item.file_name().is_none()) {
            self.error = Some("Choose a file or folder below the drive root".into());
            return;
        }
        if let Some(item) = around(&items, folder) {
            let reason = "The archives cannot go into {0}, because it is one of the selected items. Choose another folder.";
            let item = item.display().to_string();
            self.error = Some(locale::render(ctx, reason, &[&item]));
            return;
        }
        let repair = self.repair.amount().is_some();
        let taken = |path: &Path| self.queue.taken(path, repair);
        let paths = plan_names(&items, folder, format.ext(), taken);
        let mut jobs = Vec::new();
        for (item, path) in items.into_iter().zip(paths) {
            let task = Task::Create(vec![item], path);
            let mut job = self.job_for(&task);
            if let Err(reason) = self.prepare_creation(&task, &mut job) {
                self.error = Some(reason);
                return;
            }
            if let Task::Create(inputs, path) = task {
                // An estimate for all of them says nothing about a single one.
                self.completion.plan(&path, None);
                jobs.push((inputs, path, job));
            }
        }
        self.queue
            .enqueue_group(folder.to_owned(), jobs, self.protect);
        self.pending.clear();
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::secret_tests::{click, settled, shown};
    use super::*;
    use quarkfold_engine::recovery::beside;
    use quarkfold_engine::{extract, list};
    use std::time::Instant;

    fn window(ctx: &Context, items: &[PathBuf]) -> App {
        let args = std::iter::once(PathBuf::from("--create")).chain(items.iter().cloned());
        let mut app = App::with_args(ctx, args);
        assert!(app.error.is_none(), "{:?}", app.error);
        app.format = Some(Format::Zip);
        app
    }

    fn drain(app: &mut App, ctx: &Context) {
        let limit = Instant::now() + Duration::from_secs(60);
        while app.queue.busy() {
            assert!(Instant::now() < limit, "archives did not end");
            app.poll(ctx);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    fn plan(items: &[&str], ending: &str, taken: &[&str]) -> Vec<String> {
        let items = items.iter().map(PathBuf::from).collect::<Vec<_>>();
        let taken = |path: &Path| {
            let same = |name: &&str| folded(path) == folded(&Path::new("out").join(name));
            taken.iter().any(same)
        };
        let paths = plan_names(&items, Path::new("out"), ending, taken);
        assert!(paths.iter().all(|path| path.starts_with("out")));
        paths.iter().map(|path| filename(path)).collect()
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        assert_eq!(
            plan(&["a/report.pdf", "b/report.pdf"], "qfold", &[]),
            ["report.pdf.qfold", "report.pdf (2).qfold"]
        );
        assert_eq!(
            plan(&["a/Photos", "b/photos"], "tar.gz", &["Photos.tar.gz"]),
            ["Photos (2).tar.gz", "photos (3).tar.gz"]
        );
        // Capitals make no difference on a Windows drive, also outside a to z.
        assert_eq!(
            plan(&["a/Äpfel", "b/äpfel", "c/ÄPFEL"], "zip", &[]),
            ["Äpfel.zip", "äpfel (2).zip", "ÄPFEL (3).zip"]
        );
        // The capital of the first letter is two letters outside file names.
        assert_eq!(
            plan(&["a/ᾠδή", "b/ᾨδή"], "zip", &[]),
            ["ᾠδή.zip", "ᾨδή (2).zip"]
        );
        assert_eq!(
            plan(&["a/صور", "b/صور"], "tar.zst", &[]),
            ["صور.tar.zst", "صور (2).tar.zst"]
        );
        assert_eq!(
            plan(&["a/.config", "b/.config", "c/..data"], "7z", &[]),
            [".config.7z", ".config (2).7z", "..data.7z"]
        );
        // Counting starts at the first name, and a number can be taken too.
        assert_eq!(
            plan(&["a/x", "b/x (2)", "c/x"], "zip", &[]),
            ["x.zip", "x (2).zip", "x (3).zip"]
        );
        // Straße and STRASSE are two files.
        assert_eq!(
            plan(&["a/Straße", "b/STRASSE"], "zip", &[]),
            ["Straße.zip", "STRASSE.zip"]
        );
        let long = "n".repeat(255);
        let long = plan(&[&format!("a/{long}"), &format!("b/{long}")], "zip", &[]);
        assert!(long[0].ends_with("n.zip") && long[1].ends_with("n (2).zip"));
        assert!(long.iter().all(|name| name.len() + ".qfr".len() == 255));
    }

    #[test]
    fn each_item_gets_an_archive_of_its_own() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let out = dir.path().join("out");
        let source = dir.path().join("source");
        let items = ["Photos", "Music", "letter.txt"].map(|name| source.join(name));
        for folder in [&out, &items[0], &items[1]] {
            fs::create_dir_all(folder)?;
        }
        fs::write(items[0].join("sea.jpg"), "blue")?;
        fs::write(items[1].join("song.mp3"), "la la")?;
        fs::write(&items[2], "dear reader")?;
        let ctx = Context::default();
        // A folder and something inside it count once.
        let mut selection = items.to_vec();
        selection.push(items[0].join("sea.jpg"));
        let mut app = window(&ctx, &selection);
        assert!(!app.separate.is_on());
        assert!(shown(&settled(&mut app, &ctx), "Choose destination…"));
        click(&mut app, &ctx, "A separate archive for each item");
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Choose folder…");
        visible_label(&output, "Photos.zip, Music.zip and 1 more");

        app.queue_separately(&ctx, Format::Zip, &out);
        assert!(app.error.is_none() && app.pending.is_empty());
        drain(&mut app, &ctx);
        assert_eq!(names(&out), ["Music.zip", "Photos.zip", "letter.txt.zip"]);
        for (archive, inside, text) in [
            ("Photos", "Photos/sea.jpg", "blue"),
            ("Music", "Music/song.mp3", "la la"),
            ("letter.txt", "letter.txt", "dear reader"),
        ] {
            let path = out.join(format!("{archive}.zip"));
            let files = list(&path, &Job::default())?;
            assert_eq!(files.iter().filter(|e| !e.dir).count(), 1);
            let restored = dir.path().join(format!("{archive} restored"));
            extract(&path, &restored, &Job::default())?;
            assert_eq!(fs::read_to_string(restored.join(inside))?, text);
            assert_eq!(names(&restored), [archive]);
        }
        // Only the last one is a recent archive.
        assert_eq!(app.recent, [out.join("letter.txt.zip")]);
        Ok(())
    }

    #[test]
    fn existing_and_waiting_archives_keep_their_names() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let out = dir.path().join("out");
        fs::create_dir(&out)?;
        let items = ["a/Photos", "b/Photos", "c/Letters"].map(|name| dir.path().join(name));
        for item in &items {
            fs::create_dir_all(item)?;
            fs::write(item.join("where.txt"), item.to_str().unwrap())?;
        }
        fs::write(out.join("Photos.zip"), "an older one")?;
        let letters = out.join("Letters.zip");
        fs::write(beside(&letters), "older records")?;
        let ctx = Context::default();
        let mut app = window(&ctx, &items);
        // Repair data for this archive would need the name of the older records.
        assert!(app.queue.taken(&letters, true) && !app.queue.taken(&letters, false));
        app.queue_separately(&ctx, Format::Zip, &out);
        // A second time, while the first ones are still waiting.
        app.pending = items[..2].to_vec();
        app.queue_separately(&ctx, Format::Zip, &out);
        assert!(app.error.is_none(), "{:?}", app.error);
        drain(&mut app, &ctx);
        assert_eq!(fs::read(out.join("Photos.zip"))?, b"an older one");
        assert_eq!(
            names(&out),
            [
                "Letters.zip",
                "Letters.zip.qfr",
                "Photos (2).zip",
                "Photos (3).zip",
                "Photos (4).zip",
                "Photos (5).zip",
                "Photos.zip",
            ]
        );
        for (number, item) in [(2, 0), (3, 1), (4, 0), (5, 1)] {
            let restored = dir.path().join(number.to_string());
            let path = out.join(format!("Photos ({number}).zip"));
            extract(&path, &restored, &Job::default())?;
            let text = fs::read_to_string(restored.join("Photos/where.txt"))?;
            assert_eq!(Path::new(&text), items[item]);
        }
        Ok(())
    }

    #[test]
    fn a_folder_inside_the_selection_is_refused_at_once() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let items = ["Photos", "Music"].map(|name| dir.path().join(name));
        let inside = items[1].join("Old/Archives");
        fs::create_dir_all(&items[0])?;
        fs::create_dir_all(&inside)?;
        let ctx = Context::default();
        let mut app = window(&ctx, &items);
        for folder in [&inside, &items[1]] {
            app.queue_separately(&ctx, Format::Zip, folder);
            let error = app.error.take().expect("refused");
            assert!(error.contains(items[1].to_str().unwrap()), "{error}");
            assert!(!app.queue.busy());
            // The window stays, for another folder.
            assert_eq!(app.pending, items);
        }
        assert!(names(&inside).is_empty());
        // One job that cannot be made refuses all.
        app.protect = true;
        app.format = Some(Format::Tar);
        app.queue_separately(&ctx, Format::Tar, dir.path());
        assert!(app.error.is_some() && !app.queue.busy());
        assert_eq!(app.pending, items);
        Ok(())
    }

    #[test]
    fn the_option_is_for_several_items_and_starts_switched_off() -> anyhow::Result<()> {
        let label = "A separate archive for each item";
        let dir = tempfile::tempdir()?;
        let items = ["one", "two"].map(|name| dir.path().join(name));
        for item in &items {
            fs::write(item, "text")?;
        }
        for dark in [true, false] {
            let ctx = Context::default();
            let mut app = window(&ctx, &items[..1]);
            assert!(!shown(&settled(&mut app, &ctx), label));
            app.pending = items.to_vec();
            app.dark = dark;
            theme::apply(&ctx, dark);
            click(&mut app, &ctx, label);
            app.protect = true;
            let output = settled(&mut app, &ctx);
            for text in [
                label,
                "one.zip, two.zip",
                "You enter the password once. It protects all of these archives.",
                "Choose folder…",
                "Cancel",
            ] {
                visible_label(&output, text);
            }
            // Neither of these knows about separate archives.
            app.protect = false;
            for text in ["Save job…", "Compare formats"] {
                click(&mut app, &ctx, text);
                assert!(app.saved.is_none() && app.benchmark_inputs.is_empty());
                assert_eq!(app.pending, items);
            }
            click(&mut app, &ctx, "Cancel");
            settled(&mut app, &ctx);
            assert!(!app.separate.is_on());
            app.pending = items.to_vec();
            visible_label(&settled(&mut app, &ctx), "Choose destination…");
        }
        Ok(())
    }
}
