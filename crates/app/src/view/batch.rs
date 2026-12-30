//! Extract several archives, one after another, each into a new folder of its
//! own. One archive that fails or is skipped does not stop the others. Extract
//! here uses the same list, also for a single archive.
use super::outcome::{Outcome, archive_row, list, result_row};
use super::*;
use quarkfold_engine::naming::{archive_stem, fitted};

/// The archives and where they go, then what became of each one.
#[derive(Default)]
pub(crate) struct Batch {
    pub(crate) archives: Vec<PathBuf>,
    /// The chosen folder. Without one, each archive is extracted where it is.
    pub(super) target: Option<PathBuf>,
    started: bool,
    /// Extract here: no questions before it starts, and no window at the end if
    /// all went well.
    here: bool,
    /// In the order of the archives. What is missing at the end never started.
    pub(super) results: Vec<Outcome>,
    links: LinkPolicy,
    /// Folder and choice for links of each archive, once some of them run again.
    choices: Vec<Choice>,
    /// The last password that worked, for the archives that follow.
    pub(super) password: Option<Zeroizing<String>>,
    /// What was entered for this archive, before it is known to be right.
    entered: Option<Zeroizing<String>>,
}

type Choice = (Option<PathBuf>, LinkPolicy);

impl Batch {
    /// Extract here, right before it starts.
    pub(super) fn here(archives: Vec<PathBuf>, links: LinkPolicy) -> Self {
        Self {
            archives: whole_sets(archives),
            started: true,
            here: true,
            links,
            ..Self::default()
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        !self.archives.is_empty()
    }

    /// The folder view shows something else. A run that is under way goes on.
    pub(crate) fn reset(&mut self) {}

    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    /// The folder that receives all the new folders, if there is only one.
    fn place(&self) -> Option<&Path> {
        self.target.as_deref().or_else(|| {
            let first = self.archives.first()?.parent()?;
            let same = |path: &PathBuf| path.parent() == Some(first);
            self.archives.iter().all(same).then_some(first)
        })
    }

    /// The folder that holds everything that was extracted, if there is only one.
    /// The archives of one run can go to different places.
    fn placed(&self) -> Option<&Path> {
        let first = self.folders().next()?.parent()?;
        let mut others = self.folders();
        others
            .all(|path| path.parent() == Some(first))
            .then_some(first)
    }

    /// Whether an archive could work with another choice. Not after Cancel.
    fn repeats(&self, failed: fn(&str) -> bool) -> bool {
        self.here
            && self.results.len() == self.archives.len()
            && self.results.iter().any(|result| result.failed(failed))
    }

    fn choice(&self, at: usize) -> Choice {
        let first = || (self.target.clone(), self.links);
        self.choices.get(at).cloned().unwrap_or_else(first)
    }

    fn folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.results.iter().filter_map(|result| match result {
            Outcome::Extracted { folder, .. } => Some(folder),
            _ => None,
        })
    }

    /// Every archive with its result. What needs attention comes first, because
    /// nobody looks for it below a hundred good ones.
    fn report(&self) -> Vec<(&Path, Option<&Outcome>)> {
        let results = self.results.iter().map(Some).chain(std::iter::repeat(None));
        let archives = self.archives.iter().map(PathBuf::as_path);
        let mut rows = archives.zip(results).collect::<Vec<_>>();
        rows.sort_by_key(|(_, result)| match result {
            Some(Outcome::Failed(_)) => 0,
            Some(Outcome::Skipped) => 1,
            Some(Outcome::Cancelled) => 2,
            None => 3,
            Some(Outcome::Extracted { .. }) => 4,
        });
        rows
    }

    fn title(&self) -> &'static str {
        let cancelled = |r: &Outcome| matches!(r, Outcome::Cancelled);
        if self.results.len() < self.archives.len() || self.results.iter().any(cancelled) {
            return "Extraction cancelled";
        }
        let single = self.archives.len() == 1;
        match self.folders().count() {
            0 if single => "The archive was not extracted",
            1 if single => "Archive extracted",
            0 => "No archives were extracted",
            n if n < self.archives.len() => "Some archives were not extracted",
            _ => "All archives extracted",
        }
    }
}

impl Outcome {
    fn failed(&self, reason: fn(&str) -> bool) -> bool {
        matches!(self, Self::Failed(error) if reason(error))
    }
}

/// The set and the number of a split RAR file such as `photos.part02.rar`.
fn volume(path: &Path) -> Option<(&Path, &str, u32)> {
    let (stem, ext) = path.file_name()?.to_str()?.rsplit_once('.')?;
    let (name, part) = stem.rsplit_once('.')?;
    let (word, number) = part.split_at_checked(4)?;
    let split = ext.eq_ignore_ascii_case("rar") && word.eq_ignore_ascii_case("part");
    let number = number.parse().ok().filter(|_| split)?;
    Some((path.parent()?, name, number))
}

/// The first file of a split set stands for the whole set.
fn whole_sets(mut archives: Vec<PathBuf>) -> Vec<PathBuf> {
    let all = archives.clone();
    archives.retain(|path| {
        volume(path).is_none_or(|(folder, name, number)| {
            let first = Some((folder, name, 1));
            number == 1 || !all.iter().any(|other| volume(other) == first)
        })
    });
    archives
}

/// How much space the files need at least. Reading a compressed TAR for its
/// sizes takes as long as extracting it, so there the archive has to do.
fn space_needed(archive: &Path, format: Format, job: &Job) -> u64 {
    let quick = matches!(
        format,
        Format::Zip | Format::Seven | Format::Rar | Format::Cab
    ) || quarkfold_engine::is_indexed(archive);
    let rows = quick.then(|| quarkfold_engine::list(archive, job));
    match rows {
        Some(Ok(rows)) => rows.iter().fold(0, |n, e| n.saturating_add(e.size)),
        // The extraction reports what is wrong, or asks for the password.
        _ => fs::metadata(archive).map_or(0, |meta| meta.len()),
    }
}

/// The name of the new folder. It gets a number from the second attempt on.
fn folder_name(archive: &Path, format: Format, number: u32) -> String {
    let name = extraction_name(&filename(archive), format);
    let ending = " - extracted";
    let (stem, mut end) = match name.strip_suffix(ending) {
        Some(stem) => (stem, ending.to_owned()),
        None => (&*name, String::new()),
    };
    if number > 1 {
        end += &format!(" ({number})");
    }
    fitted(stem, &end)
}

/// Extract below `parent`. A name that is taken gets a number. Without `here`,
/// there is always a new folder.
fn extract_beside(archive: &Path, parent: &Path, here: bool, job: &Job) -> anyhow::Result<PathBuf> {
    let format = Format::detect(archive)?;
    // Another folder would not help here, so tell it from the errors below.
    fs::File::open(archive)
        .map_err(|e| anyhow::anyhow!("Cannot open {}: {e}", archive.display()))?;
    if let Some(free) = restore::available(parent) {
        anyhow::ensure!(
            space_needed(archive, format, job) <= free,
            "There is not enough free space."
        );
    }
    if here {
        let name = filename(archive);
        let name = archive_stem(&name, format).unwrap_or("Extracted");
        return Ok(quarkfold_engine::extract_here(archive, parent, name, job)?.1);
    }
    let taken = |path: &Path| fs::symlink_metadata(path).is_ok();
    let mut number = 1;
    let mut output = parent.join(folder_name(archive, format, number));
    loop {
        while taken(&output) {
            number += 1;
            output = parent.join(folder_name(archive, format, number));
        }
        match quarkfold_engine::extract(archive, &output, job) {
            Ok(_) => return Ok(output),
            // Another program took the name in the meantime. The engine leaves
            // that folder alone, so go on with the next number.
            Err(_) if taken(&output) => (),
            Err(error) => return Err(error),
        }
    }
}

impl App {
    /// The selected rows, if there are several and all of them are archives.
    pub(super) fn batch_inputs(&self) -> Vec<PathBuf> {
        let archives = |&i: &usize| {
            let row = &self.rows[i];
            let path = self.folder.join(&row.name);
            (!row.dir && Format::detect(&path).is_ok()).then_some(path)
        };
        if self.archive.is_some() || self.selected.len() < 2 {
            return Vec::new();
        }
        self.selected
            .iter()
            .map(archives)
            .collect::<Option<_>>()
            .unwrap_or_default()
    }

    pub(crate) fn open_batch(&mut self, archives: Vec<PathBuf>) {
        self.recycle.reset();
        let mut archives = whole_sets(archives);
        if archives.len() == 1 {
            self.extract_prompt = archives.pop();
        } else {
            self.batch.archives = archives;
        }
    }

    pub(super) fn batch_dialog(&mut self, ctx: &Context, c: Palette) {
        // Nothing runs while this is called, so a run that started has ended.
        if self.batch.started {
            self.batch_report(ctx, c);
        } else {
            self.batch_choices(ctx, c);
        }
    }

    fn batch_choices(&mut self, ctx: &Context, c: Palette) {
        let mut extract = false;
        let mut cancel = false;
        let response = dialog(ctx, "extract-several", c).show(ctx, |ui| {
            ui.set_width(500.);
            let count = self.batch.archives.len().to_string();
            let title = locale::render(ctx, "Extract {0} archives", &[&count]);
            dialog_title(ui, Icon::Extract, &title, c);
            let place = self.batch.place().map(Path::to_owned);
            list(ui, c, |ui| {
                let archives = &self.batch.archives;
                ScrollArea::vertical().max_height(112.).show_rows(
                    ui,
                    20.,
                    archives.len(),
                    |ui, range| {
                        for path in &archives[range] {
                            let folder = path.parent().filter(|_| place.is_none());
                            let folder = folder.map(filename).unwrap_or_default();
                            archive_row(ui, path, c.violet, (&folder, c.muted));
                        }
                    },
                );
            });
            ui.add_space(8.);
            rtl::row(ui, |ui| {
                ui.strong(tr(ctx, "Destination"));
                if ui.button(tr(ctx, "Change folder…")).clicked()
                    && let Some(folder) = FileDialog::new()
                        .set_directory(place.as_deref().unwrap_or(&self.folder))
                        .set_title(locale::native(ctx, "Choose destination…"))
                        .pick_folder()
                {
                    self.batch.target = Some(folder);
                }
            });
            let text = match &place {
                Some(folder) => folder.display().to_string(),
                None => tr(ctx, "Next to each archive").to_owned(),
            };
            rtl::row(ui, |ui| {
                ui.add(Label::new(RichText::new(&text).color(c.blue)).truncate())
                    .on_hover_text(&text);
            });
            rtl::row(ui, |ui| {
                let note = "Each archive gets its own new folder. Nothing is overwritten.";
                ui.label(RichText::new(tr(ctx, note)).size(13.).color(c.muted));
            });
            let formats = || {
                let archives = self.batch.archives.iter();
                archives.filter_map(|path| Format::detect(path).ok())
            };
            if formats().any(links::skippable) {
                let tar = formats()
                    .next()
                    .filter(|_| formats().all(Format::supports_links));
                self.link_options(ui, tar, true, c);
            }
            self.recycle_option(ui, &self.batch.archives.clone(), true);
            action_row(ui, |ui| {
                extract = primary(ui, "Extract");
                cancel = ui.button(tr(ctx, "Cancel")).clicked();
            });
        });
        if extract {
            self.batch.started = true;
            self.batch.links = self.links;
            self.extract_next(ctx);
        } else if cancel || response.should_close() {
            self.batch.close();
        } else {
            return;
        }
        self.links = LinkPolicy::Reject;
    }

    pub(super) fn extract_next(&mut self, ctx: &Context) {
        let at = self.batch.results.len();
        let Some(archive) = self.batch.archives.get(at).cloned() else {
            return;
        };
        let count = self.batch.archives.len();
        let here = self.batch.here;
        let detail = match count {
            1 => String::new(), // The progress window has the name as well.
            _ => format!("{} / {count}   ·   {}", at + 1, filename(&archive)),
        };
        let (target, links) = self.batch.choice(at);
        let parent = target.as_deref().or(archive.parent());
        let parent = parent.unwrap_or(&self.folder).to_owned();
        let path = archive.clone();
        if !here {
            self.recycle.begin(&archive);
        }
        let mut work = Work::new("Extracting", archive, move |job| {
            let folder = extract_beside(&path, &parent, here, job)?;
            let links = job.skipped_links();
            Ok(Box::new(move |app, ctx, cancelled| {
                app.batch.password = app.batch.entered.take().or(app.batch.password.take());
                app.extracted_one(ctx, Outcome::Extracted { folder, links }, cancelled);
            }))
        });
        work.detail = detail;
        work.options.links = links;
        work.options.memory_mib = self.memory_mib;
        work.waits = true;
        work.password = self.batch.password.clone();
        work.entered = Some(|app, password| app.batch.entered = Some(password));
        work.action = "Extract archive";
        // Beside a single archive, Cancel says the same.
        work.decline = (count > 1).then_some(if here { "Skip this archive" } else { "Skip" });
        work.note = (at + 1 < count)
            .then_some("QuarkFold also tries this password on the other selected archives.");
        work.stopped = |app, ctx, reason| {
            let (outcome, cancelled) = match reason {
                Stopped::Cancelled => (Outcome::Cancelled, true),
                Stopped::NoPassword => (Outcome::Skipped, false),
                Stopped::Failed { error, cancelled } => {
                    (Outcome::Failed(format!("{error:#}")), cancelled)
                }
            };
            app.extracted_one(ctx, outcome, cancelled);
        };
        self.start(ctx, Task::Module(Box::new(work)));
    }

    /// Note what became of an archive and go on, unless the user cancelled.
    fn extracted_one(&mut self, ctx: &Context, outcome: Outcome, cancelled: bool) {
        self.batch.entered = None;
        if !self.batch.here {
            let links = match &outcome {
                Outcome::Extracted { links, .. } => Some(links.len()),
                _ => None,
            };
            let ended = Extraction {
                archive: self.batch.archives.get(self.batch.results.len()).cloned(),
                whole: true,
                cancelled,
                failed: links.is_none(),
                links: links.unwrap_or_default(),
            };
            self.recycle_after(ctx, ended);
        }
        self.batch.results.push(outcome);
        if !cancelled && self.batch.results.len() < self.batch.archives.len() {
            self.extract_next(ctx);
            return;
        }
        self.message = self.batch.title().into();
        if !self.batch.here {
            // Extract here may still need it for another try.
            self.batch.password = None;
        } else if self.batch.results.len() == self.batch.archives.len()
            && self.batch.results.iter().all(
                |result| matches!(result, Outcome::Extracted { links, .. } if links.is_empty()),
            )
        {
            let made = self.batch.folders().cloned().collect::<Vec<_>>();
            self.batch.close();
            self.extracted_here(&made);
        }
    }

    /// Do it once more for the archives that failed for this reason, and only
    /// for them with another choice.
    pub(super) fn repeat(
        &mut self,
        ctx: &Context,
        failed: fn(&str) -> bool,
        change: impl Fn(&mut Choice),
    ) {
        let batch = &mut self.batch;
        let choices = (0..batch.archives.len()).map(|at| batch.choice(at));
        let choices = choices.collect::<Vec<_>>();
        let archives = std::mem::take(&mut batch.archives).into_iter().zip(choices);
        let (mut again, done): (Vec<_>, Vec<_>) = archives
            .zip(std::mem::take(&mut batch.results))
            .partition(|(_, result)| result.failed(failed));
        for ((_, choice), _) in &mut again {
            change(choice);
        }
        let (done, results): (Vec<_>, Vec<_>) = done.into_iter().unzip();
        batch.results = results;
        let again = again.into_iter().map(|(archive, _)| archive);
        (batch.archives, batch.choices) = done.into_iter().chain(again).unzip();
        self.extract_next(ctx);
    }

    /// Show the folder of the first one and select those that are in it.
    pub(super) fn show_extracted(&mut self, made: &[PathBuf]) {
        self.reveal(&made[0]);
        let rows = self.rows.iter().enumerate();
        let new = rows.filter(|(_, row)| made.contains(&self.folder.join(&row.name)));
        self.selected = new.map(|(i, _)| i).collect();
    }

    fn batch_report(&mut self, ctx: &Context, c: Palette) {
        let batch = &self.batch;
        let done = batch.folders().count();
        let browses = !self.here.is_open();
        let mut show = false;
        let mut close = false;
        let mut skipped = None;
        let links = batch.repeats(here::link);
        let folders = batch.repeats(here::folder);
        let mut without_links = false;
        let mut elsewhere = false;
        let response = dialog(ctx, "extracted-several", c).show(ctx, |ui| {
            ui.set_width(540.);
            dialog_title(ui, Icon::Extract, batch.title(), c);
            if done > 0 {
                rtl::row(ui, |ui| {
                    let count = [&done.to_string(), &batch.archives.len().to_string()];
                    let count = count.map(String::as_str);
                    ui.label(locale::render(ctx, "{0} of {1} archives extracted", &count));
                });
                if let Some(folder) = batch.placed() {
                    rtl::row(ui, |ui| {
                        let text = folder.display().to_string();
                        ui.add(Label::new(RichText::new(&text).color(c.blue)).truncate())
                            .on_hover_text(&text);
                    });
                }
                ui.add_space(4.);
            }
            // Everything else in the window.
            let rest = if links || folders { 295. } else { 250. };
            list(ui, c, |ui| {
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - rest).max(90.))
                    .show(ui, |ui| {
                        for (row, (path, result)) in batch.report().into_iter().enumerate() {
                            if row > 0 {
                                ui.separator();
                            }
                            let note = if batch.here {
                                None
                            } else {
                                self.recycle.note(ctx, path)
                            };
                            if let Some(links) = result_row(ui, path, result, note.as_deref(), c) {
                                skipped = Some(links.to_vec());
                            }
                        }
                    });
            });
            (without_links, elsewhere) = here::choices(ui, links, folders);
            action_row(ui, |ui| {
                if done > 0 && browses {
                    show = primary(ui, "Show files");
                    close = ui.button(tr(ctx, "Close")).clicked();
                } else {
                    close = primary(ui, "Close");
                }
            });
        });
        if let Some(links) = skipped {
            // The usual window for them comes up in front of the report.
            self.skipped = links;
        } else if show {
            let made = batch.folders().cloned().collect::<Vec<_>>();
            self.batch.close();
            self.show_extracted(&made);
        } else if without_links {
            self.repeat(ctx, here::link, |(_, links)| *links = LinkPolicy::Skip);
        } else if elsewhere {
            self.choose_elsewhere(ctx);
        } else if close || response.should_close() {
            let made = batch.folders().cloned().collect::<Vec<_>>();
            self.batch.close();
            if !made.is_empty() {
                self.extracted_here(&made);
            }
            // The status line offers them once more.
            let parent = made.first().and_then(|first| first.parent());
            self.destination = parent.map(Path::to_owned);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::secret_tests::{click, enter, finish, frame, settled, shown};
    use super::*;
    use quarkfold_engine::create;

    /// An archive that holds one file with this text.
    pub(in crate::view) fn pack(
        dir: &Path,
        name: &str,
        text: &str,
        password: &str,
    ) -> anyhow::Result<PathBuf> {
        let input = tempfile::tempdir()?;
        let file = input.path().join("file.txt");
        fs::write(&file, text)?;
        let mut job = Job::default();
        if !password.is_empty() {
            job.set_password(password.into())?;
        }
        let archive = dir.join(name);
        create(&archive, &[file], &job)?;
        Ok(archive)
    }

    /// The app with its window for these archives, right before Extract.
    fn window(ctx: &Context, dir: &Path, archives: Vec<PathBuf>) -> App {
        let mut app = App::with_args(ctx, std::iter::once(dir.to_owned()));
        app.open_batch(archives);
        app
    }

    fn text(dir: &Path, folder: &str) -> String {
        fs::read_to_string(dir.join(folder).join("file.txt")).unwrap_or_default()
    }

    pub(in crate::view) fn names(dir: &Path) -> Vec<String> {
        let mut names = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    #[test]
    fn each_archive_gets_a_folder_of_its_own() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, text) in [("a.zip", "one"), ("b.7z", "two"), ("c.tar.gz", "three")] {
            pack(dir.path(), name, text, "")?;
        }
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.selected.extend([0, 1, 2]);
        click(&mut app, &ctx, "Extract all");
        let output = settled(&mut app, &ctx);
        for label in ["Extract 3 archives", "a.zip", "b.7z", "c.tar.gz", "Cancel"] {
            visible_label(&output, label);
        }
        assert_eq!(names(dir.path()).len(), 3, "nothing starts without a click");
        click(&mut app, &ctx, "Extract");
        assert!(app.running.is_some() || !app.batch.results.is_empty());
        finish(&mut app, &ctx);
        let output = settled(&mut app, &ctx);
        for label in ["All archives extracted", "3 of 3 archives extracted"] {
            visible_label(&output, label);
        }
        assert_eq!(text(dir.path(), "a - extracted"), "one");
        assert_eq!(text(dir.path(), "b - extracted"), "two");
        assert_eq!(text(dir.path(), "c - extracted"), "three");
        assert_eq!(names(dir.path()).len(), 6, "the archives stay");
        click(&mut app, &ctx, "Show files");
        assert!(!app.batch.is_open() && app.browser_ready());
        let selected = app.selected.iter().map(|&i| app.rows[i].name.as_str());
        assert_eq!(
            selected.collect::<Vec<_>>(),
            ["a - extracted", "b - extracted", "c - extracted"]
        );
        Ok(())
    }

    #[test]
    fn a_damaged_archive_does_not_stop_the_others() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let good = pack(dir.path(), "a.zip", "one", "")?;
        let bad = pack(dir.path(), "b.qfold", "two", "")?;
        let last = pack(dir.path(), "c.zip", "three", "")?;
        let mut bytes = fs::read(&bad)?;
        let end = bytes.len() - 20;
        bytes[end..].fill(0);
        fs::write(&bad, bytes)?;
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), vec![good, bad, last]);
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        assert_eq!(text(dir.path(), "a - extracted"), "one");
        assert_eq!(text(dir.path(), "c - extracted"), "three");
        assert_eq!(names(dir.path()).len(), 5, "nothing is left of the bad one");
        let output = settled(&mut app, &ctx);
        for label in [
            "Some archives were not extracted",
            "2 of 3 archives extracted",
            "Failed",
        ] {
            visible_label(&output, label);
        }
        let Outcome::Failed(error) = &app.batch.results[1] else {
            panic!("the damaged archive passed");
        };
        assert!(shown(&output, error), "{error}");
        assert!(app.error.is_none());
        click(&mut app, &ctx, "Close");
        assert!(app.browser_ready() && !app.batch.is_open());
        assert_eq!(app.destination.as_deref(), Some(dir.path()));
        Ok(())
    }

    #[test]
    fn a_password_is_tried_on_the_archives_that_follow() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = [
            ("a.zip", "one"),
            ("b.zip", ""),
            ("c.7z", "one"),
            ("d.7z", "two"),
            ("e.qfold", "three"),
            ("f.zip", "two"),
        ]
        .map(|(name, password)| pack(dir.path(), name, name, password).unwrap());
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), archives.to_vec());
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        let output = settled(&mut app, &ctx);
        assert!(shown(&output, "also tries this password"));
        visible_label(&output, "Skip");
        enter(&mut app, &ctx, "wrong");
        assert!(app.batch.results.is_empty() && app.batch.password.is_none());
        assert!(shown(&settled(&mut app, &ctx), "Incorrect password"));
        enter(&mut app, &ctx, "one");
        // The third had the same password, so the next question is for the fourth.
        assert_eq!(app.batch.results.len(), 3);
        assert_eq!(text(dir.path(), "c - extracted"), "c.7z");
        let output = settled(&mut app, &ctx);
        visible_label(&output, "d.7z");
        assert!(!shown(&output, "Incorrect password"));
        enter(&mut app, &ctx, "two");
        visible_label(&settled(&mut app, &ctx), "e.qfold");
        enter(&mut app, &ctx, "wrong");
        click(&mut app, &ctx, "Skip");
        finish(&mut app, &ctx);
        // A wrong password does not replace the one that worked.
        assert!(app.password_prompt.is_none());
        assert_eq!(text(dir.path(), "f - extracted"), "f.zip");
        assert!(app.batch.password.is_none() && app.batch.entered.is_none());
        let output = settled(&mut app, &ctx);
        visible_label(&output, "5 of 6 archives extracted");
        assert!(matches!(app.batch.results[4], Outcome::Skipped));
        visible_label(&output, "This archive needs a password.");
        assert!(!dir.path().join("e - extracted").exists());
        Ok(())
    }

    #[test]
    fn cancelling_keeps_what_is_done_and_starts_nothing_more() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let first = pack(dir.path(), "a.zip", "one", "")?;
        let large = pack(dir.path(), "b.zip", &"0123456789".repeat(6_000_000), "")?;
        let last = pack(dir.path(), "c.zip", "three", "")?;
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), vec![first, large, last]);
        click(&mut app, &ctx, "Extract");
        if let Some(run) = &mut app.running {
            run.compact = app.batch.results.is_empty();
        }
        while app.batch.results.is_empty() {
            app.poll(&ctx);
        }
        let run = app.running.as_ref().unwrap();
        assert!(run.compact, "the small window stays for the next archive");
        assert_eq!(run.detail, "2 / 3   ·   b.zip");
        run.job.cancel();
        finish(&mut app, &ctx);
        assert_eq!(
            names(dir.path()),
            ["a - extracted", "a.zip", "b.zip", "c.zip"]
        );
        let output = settled(&mut app, &ctx);
        for label in [
            "Extraction cancelled",
            "1 of 3 archives extracted",
            "Extracted",
            "Cancelled",
            "Not started",
        ] {
            visible_label(&output, label);
        }
        Ok(())
    }

    #[test]
    fn leaving_the_password_question_ends_the_run() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = ["a.zip", "b.zip", "c.zip", "d.zip"].map(|name| {
            let password = if name == "d.zip" { "" } else { "one" };
            pack(dir.path(), name, name, password).unwrap()
        });
        for escape in [true, false] {
            let ctx = Context::default();
            let mut app = window(&ctx, dir.path(), archives.to_vec());
            click(&mut app, &ctx, "Extract");
            finish(&mut app, &ctx);
            click(&mut app, &ctx, "Skip");
            finish(&mut app, &ctx);
            visible_label(&settled(&mut app, &ctx), "b.zip");
            if escape {
                let key = Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                };
                frame(&mut app, &ctx, vec![key]);
            } else {
                click(&mut app, &ctx, "Cancel");
            }
            assert!(app.running.is_none() && app.password_prompt.is_none());
            assert!(matches!(
                app.batch.results[..],
                [Outcome::Skipped, Outcome::Cancelled]
            ));
            assert_eq!(names(dir.path()).len(), 4);
            let output = settled(&mut app, &ctx);
            for label in ["Extraction cancelled", "Cancelled", "Not started"] {
                visible_label(&output, label);
            }
        }
        Ok(())
    }

    #[test]
    fn a_late_cancel_keeps_the_archive_and_starts_nothing_more() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = ["a.zip", "b.zip"].map(|name| pack(dir.path(), name, name, "").unwrap());
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), archives.to_vec());
        click(&mut app, &ctx, "Extract");
        while text(dir.path(), "a - extracted").is_empty() {
            std::thread::sleep(Duration::from_millis(2));
        }
        app.running.as_ref().unwrap().job.cancel();
        finish(&mut app, &ctx);
        assert!(matches!(app.batch.results[..], [Outcome::Extracted { .. }]));
        assert_eq!(names(dir.path()), ["a - extracted", "a.zip", "b.zip"]);
        visible_label(&settled(&mut app, &ctx), "Extraction cancelled");
        app.batch.close();

        // The same if the archive failed right before.
        app.open_batch(archives.to_vec());
        click(&mut app, &ctx, "Extract");
        let run = app.running.take().unwrap();
        run.job.cancel();
        let error = anyhow::anyhow!("disk full");
        let cancelled = true;
        (run.stopped)(&mut app, &ctx, Stopped::Failed { error, cancelled });
        assert!(app.running.is_none());
        assert_eq!(app.batch.results.len(), 1);
        Ok(())
    }

    /// The most that the engine lets an archive claim.
    pub(in crate::view) const HUGE: u64 = 256 << 30;

    /// A ZIP of 10 bytes whose directory claims much more.
    pub(in crate::view) fn huge(dir: &Path) -> anyhow::Result<PathBuf> {
        let mut bytes = b"PK\x03\x04\x14\0\0\0\0\0\0\0\x21\0".to_vec();
        bytes.extend(b"\x77\x47\xdf\x8e\x0a\0\0\0\x0a\0\0\0\x07\0\0\0big.binxxxxxxxxxx");
        let directory = bytes.len() as u32;
        bytes.extend(b"PK\x01\x02\x2d\0\x2d\0\0\0\0\0\0\0\x21\0\x77\x47\xdf\x8e");
        bytes.extend([0xff; 8]); // The sizes are in the ZIP64 field after the name.
        bytes.extend(b"\x07\0\x14\0\0\0\0\0\0\0\0\0\x80\x01\0\0\0\0big.bin\x01\0\x10\0");
        bytes.extend(HUGE.to_le_bytes());
        bytes.extend(10u64.to_le_bytes());
        let size = bytes.len() as u32 - directory;
        bytes.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        bytes.extend([size.to_le_bytes(), directory.to_le_bytes()].concat());
        bytes.extend([0; 2]);
        let archive = dir.join("huge.zip");
        fs::write(&archive, bytes)?;
        Ok(archive)
    }

    #[test]
    fn an_archive_without_room_does_not_stop_the_others() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        if restore::available(dir.path()).is_none_or(|free| free >= HUGE) {
            return Ok(()); // This drive has room for it.
        }
        let archives = vec![huge(dir.path())?, pack(dir.path(), "b.zip", "two", "")?];
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), archives);
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        visible_label(&settled(&mut app, &ctx), "There is not enough free space.");
        assert_eq!(names(dir.path()), ["b - extracted", "b.zip", "huge.zip"]);
        Ok(())
    }

    #[test]
    fn a_folder_that_appears_during_the_work_is_left_alone() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // Many small files, so that there is time to get in between.
        let input = tempfile::tempdir()?;
        let files = (0..1000).map(|i| input.path().join(i.to_string()));
        let files = files.collect::<Vec<_>>();
        for file in &files {
            fs::write(file, "one")?;
        }
        let slow = dir.path().join("a.zip");
        create(&slow, &files, &Job::default())?;
        let last = pack(dir.path(), "b.zip", "two", "")?;
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), vec![slow, last]);
        click(&mut app, &ctx, "Extract");
        // The third name is the engine's own folder for the unfinished files.
        while names(dir.path()).len() < 3 {
            std::thread::yield_now();
        }
        let taken = dir.path().join("a - extracted");
        fs::create_dir(&taken)?;
        finish(&mut app, &ctx);
        assert_eq!(fs::read_dir(&taken)?.count(), 0);
        let next = dir.path().join("a - extracted (2)");
        assert_eq!(fs::read_dir(next)?.count(), files.len());
        assert_eq!(names(dir.path()).len(), 5);
        assert_eq!(app.batch.folders().count(), 2);
        Ok(())
    }

    #[test]
    fn a_very_long_name_is_cut_for_the_folder() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archives = [("a.zip", "zip"), ("a.7z", "7z")].map(|(name, ext)| {
            let archive = pack(dir.path(), name, ext, "").unwrap();
            let long = dir.path().join("n".repeat(250)).with_extension(ext);
            fs::rename(archive, &long).unwrap();
            long
        });
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), archives.to_vec());
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        let first = "n".repeat(243) + " - extracted";
        let second = "n".repeat(239) + " - extracted (2)";
        assert_eq!(text(dir.path(), &first), "zip");
        assert_eq!(text(dir.path(), &second), "7z");
        Ok(())
    }

    #[test]
    fn what_needs_attention_is_on_top_of_a_long_report() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let archives = (0..300).map(|i| format!("{i}.zip").into());
        app.open_batch(archives.collect());
        app.batch.started = true;
        let done = |i: usize| Outcome::Extracted {
            folder: format!("{i} - extracted").into(),
            links: vec![format!("link {i}").into()],
        };
        app.batch.results = (0..300).map(done).collect();
        app.batch.results[100] = Outcome::Skipped;
        app.batch.results[150] = Outcome::Failed("disk full".into());
        // The window fades in. Wait for its real colors.
        for _ in 0..5 {
            settled(&mut app, &ctx);
        }
        let output = settled(&mut app, &ctx);
        let labels = ["150.zip", "disk full", "100.zip", "0.zip", "1.zip"];
        let rows = labels.map(|label| visible_label(&output, label).y);
        assert!(rows.is_sorted(), "{rows:?}");
        let color = Palette::new(app.dark).muted;
        let bar = output.shapes.iter().any(|s| match &s.shape {
            Shape::Rect(r) => r.rect.width().round() == 6. && r.fill == color,
            _ => false,
        });
        assert!(bar, "nothing says that the list goes on");
        click(&mut app, &ctx, "1 link skipped");
        assert_eq!(app.skipped, [PathBuf::from("link 0")]);
    }

    #[test]
    fn a_folder_name_that_exists_gets_a_number() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let (one, two) = (dir.path().join("one"), dir.path().join("two"));
        let target = dir.path().join("target");
        for folder in [&one, &two, &target] {
            fs::create_dir(folder)?;
        }
        let old = target.join("photos - extracted");
        fs::create_dir(&old)?;
        fs::write(old.join("file.txt"), "old")?;
        // A file takes a name as well.
        fs::write(target.join("photos - extracted (3)"), "file")?;
        let archives = vec![
            pack(&one, "photos.zip", "first", "")?,
            pack(&one, "photos.7z", "second", "")?,
            pack(&two, "photos.zip", "third", "")?,
        ];
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), archives.clone());
        visible_label(&settled(&mut app, &ctx), "Next to each archive");
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        assert_eq!(text(&one, "photos - extracted"), "first");
        assert_eq!(text(&one, "photos - extracted (2)"), "second");
        assert_eq!(text(&two, "photos - extracted"), "third");
        app.batch.close();

        app.open_batch(archives);
        app.batch.target = Some(target.clone());
        assert!(!shown(&settled(&mut app, &ctx), "Next to each archive"));
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        assert_eq!(text(&target, "photos - extracted"), "old");
        assert_eq!(text(&target, "photos - extracted (2)"), "first");
        assert_eq!(text(&target, "photos - extracted (4)"), "second");
        assert_eq!(text(&target, "photos - extracted (5)"), "third");
        assert!(target.join("photos - extracted (3)").is_file());
        assert_eq!(app.batch.folders().count(), 3);
        Ok(())
    }

    /// A TAR with a symbolic link, which not every account may create on disk.
    pub(in crate::view) fn linked(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
        let mut header = [0u8; 512];
        for (at, field) in [
            (0, "shortcut"),
            (100, "0000777"),
            (108, "0000000"),
            (116, "0000000"),
            (124, "00000000000"),
            (136, "00000000000"),
            (148, "        "),
            (156, "2"),
            (157, "file.txt"),
            (257, "ustar\u{0}00"),
        ] {
            header[at..at + field.len()].copy_from_slice(field.as_bytes());
        }
        let sum = header.iter().map(|&b| u32::from(b)).sum::<u32>();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        let mut bytes = header.to_vec();
        bytes.resize(3 * 512, 0);
        let archive = dir.join(name);
        fs::write(&archive, bytes)?;
        Ok(archive)
    }

    #[test]
    fn the_link_choice_applies_to_every_archive_and_is_forgotten() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let tar = linked(dir.path(), "a.tar")?;
        let zip = pack(dir.path(), "b.zip", "two", "")?;
        let ctx = Context::default();
        let mut app = window(&ctx, dir.path(), vec![tar.clone(), zip.clone()]);
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        assert!(matches!(
            app.batch.results[..],
            [Outcome::Failed(_), Outcome::Extracted { .. }]
        ));
        app.batch.close();

        app.open_batch(vec![tar, zip]);
        click(&mut app, &ctx, "Skip and report");
        click(&mut app, &ctx, "Extract");
        assert_eq!(app.links, LinkPolicy::Reject);
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "1 link skipped");
        assert_eq!(app.skipped, [PathBuf::from("shortcut")]);
        visible_label(&settled(&mut app, &ctx), "Skipped links");
        app.skipped.clear();
        visible_label(&settled(&mut app, &ctx), "All archives extracted");

        app.batch.close();
        app.open_batch(vec!["a.zip".into(), "b.zip".into()]);
        click(&mut app, &ctx, "Skip and report");
        click(&mut app, &ctx, "Cancel");
        assert!(!app.batch.is_open());
        assert_eq!(app.links, LinkPolicy::Reject);
        Ok(())
    }

    #[test]
    fn later_files_of_a_split_set_are_no_archives_of_their_own() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        app.open_batch(paths(&["x/set.part01.rar", "x/set.part02.rar", "x/a.zip"]));
        assert_eq!(app.batch.archives, paths(&["x/set.part01.rar", "x/a.zip"]));
        app.batch.close();
        // One archive goes the usual way. Not every program pads the numbers.
        app.open_batch(paths(&["set.part1.RAR", "set.part2.RAR", "set.part10.RAR"]));
        assert!(!app.batch.is_open());
        assert_eq!(app.extract_prompt, Some("set.part1.RAR".into()));
        // Without the first file nothing is left out unseen.
        app.open_batch(paths(&["set.part2.rar", "set.part3.rar"]));
        assert_eq!(app.batch.archives.len(), 2);
    }

    #[test]
    fn sizes_come_from_the_list_if_reading_it_is_quick() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let text = "0".repeat(100_000);
        for name in ["a.zip", "a.7z", "a.qfold", "a.tar.gz"] {
            let archive = pack(dir.path(), name, &text, "")?;
            let packed = fs::metadata(&archive)?.len();
            let format = Format::detect(&archive)?;
            let expected = if format == Format::Gzip {
                packed
            } else {
                100_000
            };
            let needed = space_needed(&archive, format, &Job::default());
            assert_eq!(needed, expected, "{name}");
        }
        Ok(())
    }

    #[test]
    fn the_windows_fit_in_both_themes_and_all_languages() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        for code in ["en", "ar", "es", "fr", "de"] {
            for dark in [true, false] {
                locale::set_language(&ctx, code);
                app.dark = dark;
                theme::apply(&ctx, dark);
                let long = "a-long-name-".repeat(12);
                let archives = (0..40).map(|i| format!("{i}/{long}.zip").into());
                app.open_batch(archives.collect());
                let output = settled(&mut app, &ctx);
                for key in [
                    "Destination",
                    "Next to each archive",
                    "Each archive gets its own new folder. Nothing is overwritten.",
                    "Stop and show path",
                    "Extract",
                    "Cancel",
                ] {
                    visible_label(&output, tr(&ctx, key));
                }
                let wait = Work::new("Extracting", "a.zip".into(), |job| {
                    while !job.cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    anyhow::bail!("Cancelled")
                });
                app.start(&ctx, Task::Module(Box::new(wait)));
                app.running.as_mut().unwrap().detail = long.clone();
                let output = settled(&mut app, &ctx);
                for key in ["Extracting", "Compact view"] {
                    visible_label(&output, tr(&ctx, key));
                }
                app.running.take().unwrap().job.cancel();
                app.batch.archives.truncate(3);
                app.batch.started = true;
                app.batch.results = vec![
                    Outcome::Extracted {
                        folder: long.clone().into(),
                        links: vec!["a".into(), "b".into()],
                    },
                    Outcome::Skipped,
                    Outcome::Failed(format!("Reading {long}: Cancelled")),
                ];
                let output = settled(&mut app, &ctx);
                visible_label(&output, &locale::render(&ctx, "{0} links skipped", &["2"]));
                for key in [
                    "Some archives were not extracted",
                    "This archive needs a password.",
                    "Failed",
                    "Show files",
                    "Close",
                ] {
                    visible_label(&output, tr(&ctx, key));
                }
                app.batch.close();
            }
        }
    }
}
