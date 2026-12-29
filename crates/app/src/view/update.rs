//! Bring a backup up to date with the folder it was made from. The comparison
//! runs in a worker of this window and only reads. Saving is an edit in place.
use super::*;
use quarkfold_engine::{Changes, Summary};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    mem,
    sync::{Arc, mpsc},
};

#[derive(Default)]
pub(crate) struct Update {
    pub(super) open: bool,
    folder: Option<PathBuf>,
    step: Step,
    worker: Option<Worker>,
    /// Also remove from the backup what is gone from the folder.
    remove: bool,
    /// The folder changed between the preview and saving.
    outdated: bool,
    saving: Option<Saved>,
    /// The folder of each archive, for this session only.
    folders: HashMap<PathBuf, PathBuf>,
    /// Whether the open archive can be updated. Reading that once is enough.
    updatable: Option<bool>,
    /// Stands in for `App::save_in_place` where that has to fail.
    #[cfg(test)]
    save: Option<fn(&mut App, &Context, quarkfold_engine::Edits, SaveDone)>,
}

type SaveDone = fn(&mut App, &Context, Summary);

#[derive(Default)]
enum Step {
    #[default]
    Choose,
    Stopped(String),
    /// What changed, and which list is shown.
    Ready(Box<Found>, usize),
    Done(Saved),
}

#[derive(Default)]
struct Found {
    changes: Changes,
    /// The archive paths that are folders. The lists end them with a slash.
    folders: HashSet<String>,
    /// These go even without the tick: a file has the name of their folder now.
    displaced: Vec<String>,
    /// No file of the backup is in the folder, so it is probably another one.
    foreign: bool,
}

struct Saved {
    new: usize,
    changed: usize,
    removed: usize,
    before: u64,
    after: u64,
}

struct Worker {
    job: Arc<Job>,
    rx: mpsc::Receiver<anyhow::Result<Found>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.job.cancel();
    }
}

impl Update {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The open archive was left or read again, which also ends a save.
    pub(crate) fn reset(&mut self) {
        *self = Self {
            folders: mem::take(&mut self.folders),
            saving: self.saving.take(),
            #[cfg(test)]
            save: self.save,
            ..Self::default()
        };
    }

    /// The app is closing. Stop workers and remove temporary files.
    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    fn hide(&mut self) {
        self.saving = None;
        self.reset();
    }
}

const INSIDE: &str = "The backup is inside the folder it was made from. Move it to another folder and open it there.";

/// How many names a note lists.
const NOTED: usize = 10;

/// Whether QuarkFold keeps an earlier version of this archive under that name.
fn earlier_version(archive: &Path, name: &str) -> bool {
    let stem = archive.file_stem().unwrap_or_default().to_string_lossy();
    name.strip_prefix(&*stem)
        .is_some_and(|rest| rest.starts_with(" - before edit"))
        && Path::new(name).extension() == archive.extension()
}

/// The names at the top of the archive.
fn tops(rows: &[Entry]) -> BTreeSet<&str> {
    let top = |row: &'_ Entry| row.name.find('/').unwrap_or(row.name.len());
    rows.iter().map(|row| &row.name[..top(row)]).collect()
}

impl Found {
    fn new(mut changes: Changes, rows: &[Entry]) -> Self {
        let edits = changes.edits(false);
        let mut folders: HashSet<_> = rows.iter().filter(|r| r.dir).map(|r| &r.name).collect();
        let renamed = edits.rename.iter();
        let renamed: Vec<_> = renamed.filter(|(from, _)| folders.contains(from)).collect();
        folders.extend(renamed.into_iter().map(|(_, to)| to));
        folders.extend(edits.folders.iter().map(|(_, name)| name));
        for (_, file) in &edits.add_as {
            folders.remove(file);
        }
        // A folder without an entry of its own is only known by the new file.
        let files = edits.add_as.iter().map(|(_, name)| name);
        let replaced: HashSet<_> = edits
            .remove
            .iter()
            .chain(files)
            .map(String::as_str)
            .collect();
        let (displaced, changed) = mem::take(&mut changes.changed)
            .into_iter()
            .partition(|name| {
                let mut parents = name.match_indices('/').map(|(at, _)| &name[..at]);
                parents.any(|parent| replaced.contains(parent))
            });
        changes.changed = changed;
        let removed: HashSet<_> = changes.removed.iter().collect();
        let mut files = rows.iter().filter(|r| !r.dir).peekable();
        let foreign = files.peek().is_some() && files.all(|r| removed.contains(&r.name));
        Self {
            folders: folders.into_iter().cloned().collect(),
            changes,
            displaced,
            foreign,
        }
    }
}

fn compare(
    archive: &Path,
    rows: &[Entry],
    stamp: Option<(u64, std::time::SystemTime)>,
    folder: PathBuf,
    job: &Job,
) -> anyhow::Result<Found> {
    anyhow::ensure!(
        stamp.is_some() && App::archive_stamp(archive) == stamp,
        "{} has changed since it was opened. Open it again.",
        archive.display()
    );
    // Say this now, not after someone has checked a long list.
    anyhow::ensure!(
        !fs::metadata(archive)?.permissions().readonly(),
        "{} is write-protected. Remove the protection or save a new archive.",
        archive.display()
    );
    anyhow::ensure!(
        folder.is_dir(),
        "{} was not found. Check that its drive is connected.",
        folder.display()
    );
    let tops = tops(rows);
    if tops.len() > 1
        && let Some(top) = tops
            .iter()
            .find(|top| fs::symlink_metadata(folder.join(top)).is_err())
    {
        anyhow::bail!(
            "{top} is in the backup, but not in {}. Choose the folder that holds everything in this backup. If it was deleted, remove it from the backup with Edit archive first.",
            folder.display()
        );
    }
    let mut changes = quarkfold_engine::changes(archive, &[folder], job).map_err(|error| {
        // The engine means the archive, which nobody chose here.
        if error.to_string() == "Choose an output outside the input folder" {
            anyhow::anyhow!(INSIDE)
        } else {
            error
        }
    })?;
    changes
        .not_compared
        .retain(|name| !earlier_version(archive, name));
    // Windows can show a deleted file for a moment longer, so try this only
    // once the folder has been read.
    if let Some(parent) = archive.parent() {
        use anyhow::Context as _;
        tempfile::tempfile_in(parent)
            .with_context(|| format!("Cannot create files in {}", parent.display()))?;
    }
    Ok(Found::new(changes, rows))
}

fn same(a: &Changes, b: &Changes) -> bool {
    a.added == b.added
        && a.changed == b.changed
        && a.removed == b.removed
        && a.unchanged == b.unchanged
        && a.skipped_links == b.skipped_links
        && a.not_compared == b.not_compared
}

/// Text that can take several lines, from the right in Arabic.
fn paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let text = rtl::wrap(ui, text, FontId::proportional(size));
    let side = Flow::new(ui.ctx()).align().x();
    ui.with_layout(Layout::top_down(side), |ui| {
        ui.label(RichText::new(text).size(size).color(color));
    });
}

/// One line, with the first names of a list below the mouse.
fn note<T>(ui: &mut Ui, label: &str, value: &str, names: &[T], show: fn(&T) -> String, c: Palette) {
    let small = |text: &str| RichText::new(text).size(13.).color(c.amber);
    let line = |ui: &mut Ui| {
        ui.spacing_mut().interact_size.y = 18.;
        rtl::row(ui, |ui| {
            ui.label(small(tr(ui.ctx(), label)).strong());
            ui.add(Label::new(small(value)).truncate());
        })
    };
    ui.scope(line).inner.response.on_hover_ui(|ui| {
        for name in names.iter().take(NOTED) {
            ui.label(show(name));
        }
        if names.len() > NOTED {
            let more = (names.len() - NOTED).to_string();
            ui.label(locale::render(ui.ctx(), "{0} more items", &[&more]));
        }
    });
}

fn preview(ui: &mut Ui, found: &Found, tab: &mut usize, remove: &mut bool, c: Palette) {
    let ctx = &ui.ctx().clone();
    let changes = &found.changes;
    if found.foreign {
        let text = "None of the files in this backup are in this folder. Is it the right one?";
        paragraph(ui, tr(ctx, text), 14., c.amber);
        ui.add_space(4.);
    }
    let lists = [&changes.added, &changes.changed, &changes.removed];
    rtl::wrapped(ui, |ui| {
        let groups = [("New", c.green), ("Changed", c.blue), ("Deleted", c.amber)];
        super::compare::tabs(ui, &groups, &lists.map(Vec::len), tab);
        let unchanged = format!("{}  {}", tr(ctx, "Unchanged"), changes.unchanged);
        ui.colored_label(c.muted, unchanged);
    });
    let rows = lists[*tab];
    if !changes.is_empty(true) {
        frame(c.paper, 7, c.line).corner_radius(7.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.;
            ScrollArea::vertical()
                .id_salt(("backup-changes", *tab))
                .max_height((ctx.content_rect().height() - 390.).clamp(80., 240.))
                .show_rows(ui, 20., rows.len(), |ui, range| {
                    for name in &rows[range] {
                        let end = if found.folders.contains(name) {
                            "/"
                        } else {
                            ""
                        };
                        let name = format!("{name}{end}");
                        rtl::row(ui, |ui| {
                            ui.add(Label::new(&name).truncate()).on_hover_text(name);
                        });
                    }
                });
        });
    }
    if changes.is_empty(false) && !found.foreign {
        ui.add_space(4.);
        // Notes below name what was left out.
        let whole = changes.skipped_links.is_empty() && changes.not_compared.is_empty();
        let (text, color) = if !whole {
            let text = "Nothing new or changed was found in the compared files.";
            (text, c.ink)
        } else if changes.removed.is_empty() {
            ("The backup is up to date.", c.green)
        } else {
            let text = "There is nothing new to store. The deleted files are still in the backup.";
            (text, c.green)
        };
        paragraph(ui, tr(ctx, text), 14., color);
    }
    if !found.displaced.is_empty() {
        let names = found.displaced[..found.displaced.len().min(NOTED)].join(", ");
        let label = "Removed because a file now has the name of their folder";
        note(ui, label, &names, &found.displaced, String::clone, c);
    }
    if !changes.removed.is_empty() && !found.foreign {
        let label = tr(ctx, "Also remove deleted files from the backup");
        rtl::row(ui, |ui| ui.checkbox(remove, label));
    }
    let links = &changes.skipped_links;
    if !links.is_empty() {
        let count = links.len().to_string();
        let show = |path: &PathBuf| path.display().to_string();
        note(ui, "Links that are not stored", &count, links, show, c);
    }
    let others = &changes.not_compared;
    if !others.is_empty() {
        let names = others[..others.len().min(NOTED)].join(", ");
        note(
            ui,
            "Not part of this backup",
            &names,
            others,
            String::clone,
            c,
        );
    }
    let rule = tr(ctx, "Files with the same size and date count as unchanged.");
    paragraph(ui, rule, 13., c.muted);
}

impl Saved {
    fn show(&self, ui: &mut Ui, archive: &Path, c: Palette) {
        rtl::row(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
            draw(ui.painter(), rect.center(), Icon::Test, 28., c.green);
            let title = tr(ui.ctx(), "Backup updated");
            ui.label(RichText::new(title).size(20.).strong());
        });
        ui.add_space(8.);
        rtl::row(ui, |ui| {
            ui.add(Label::new(RichText::new(filename(archive)).strong()).truncate())
                .on_hover_text(archive.display().to_string());
        });
        ui.add_space(4.);
        // The numbers of the list before saving.
        let mut rows = [
            ("New", self.new),
            ("Changed", self.changed),
            ("Removed", self.removed),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(label, count)| (label, count.to_string()))
        .collect::<Vec<_>>();
        rows.push(("Archive size", size(self.after)));
        if self.after != self.before {
            let label = if self.after > self.before {
                "Larger by"
            } else {
                "Smaller by"
            };
            rows.push((label, size(self.after.abs_diff(self.before))));
        }
        for (label, value) in rows {
            rtl::row(ui, |ui| {
                ui.colored_label(c.muted, tr(ui.ctx(), label));
                ui.with_layout(rtl::trailing(ui.ctx()), |ui| ui.strong(value));
            });
        }
    }
}

impl App {
    /// Drawn in the address row, next to Edit archive.
    pub(super) fn update_button(&mut self, ui: &mut Ui) {
        let Some(path) = self.archive.as_deref() else {
            return;
        };
        if edit::editable(path).is_none() {
            return;
        }
        // The version inside a protected archive is only known to the engine.
        let updatable = *self.update.updatable.get_or_insert_with(|| {
            self.archive_indexed && (self.archive_protected || quarkfold_engine::is_v6(path))
        });
        if ui
            .add_enabled(updatable, Button::new(tr(ui.ctx(), "Update…")))
            .on_hover_text(tr(
                ui.ctx(),
                "Store the new and changed files of a folder in this backup",
            ))
            .on_disabled_hover_text(tr(
                ui.ctx(),
                "Only current .qfold archives can be updated. Create a new archive instead.",
            ))
            .clicked()
        {
            let known = self.update.folders.get(path).cloned();
            self.update.hide();
            self.update.open = true;
            if let Some(folder) = known {
                self.compare_folder(ui.ctx(), folder);
            }
        }
    }

    fn compare_folder(&mut self, ctx: &Context, folder: PathBuf) {
        self.update.step = Step::Choose;
        self.update.remove = false;
        self.update.outdated = false;
        self.update.folder = Some(folder);
        self.find_changes(ctx);
    }

    fn find_changes(&mut self, ctx: &Context) {
        let (Some(archive), Some(folder)) = (self.archive.clone(), self.update.folder.clone())
        else {
            return;
        };
        let stamp = self.archive_stamp;
        let rows = self.rows.clone();
        let started = self.reading_job().and_then(|mut job| {
            // Nothing is written yet, and the preview names the links.
            job.options.links = LinkPolicy::Skip;
            let job = Arc::new(job);
            let active = job.clone();
            let (tx, rx) = mpsc::channel();
            let wake = ctx.clone();
            std::thread::Builder::new().spawn(move || {
                let _ = tx.send(compare(&archive, &rows, stamp, folder, &active));
                wake.request_repaint();
            })?;
            Ok(Worker { job, rx })
        });
        match started {
            Ok(worker) => self.update.worker = Some(worker),
            Err(error) => self.update.step = Step::Stopped(format!("{error:#}")),
        }
    }

    fn poll_changes(&mut self, ctx: &Context) {
        let Some(worker) = &self.update.worker else {
            return;
        };
        let result = match worker.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Comparison stopped")),
            Ok(result) => result,
        };
        let update = &mut self.update;
        update.worker = None;
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                update.step = Step::Stopped(format!("{error:#}"));
                return;
            }
        };
        if let (Some(archive), Some(folder)) = (&self.archive, &update.folder)
            && !found.foreign
        {
            update.folders.insert(archive.clone(), folder.clone());
        }
        // The button looks a second time, right before saving.
        let mut save = false;
        if let Step::Ready(seen, _) = &update.step {
            save = same(&seen.changes, &found.changes);
            update.outdated = !save;
        }
        // The tick was for the files of an earlier list.
        update.remove &= save;
        let changes = &found.changes;
        let first = [&changes.added, &changes.changed, &changes.removed]
            .iter()
            .position(|names| !names.is_empty());
        update.step = Step::Ready(Box::new(found), first.unwrap_or(0));
        if save {
            self.save_update(ctx);
        }
    }

    fn save_update(&mut self, ctx: &Context) {
        let Step::Ready(found, _) = &self.update.step else {
            return;
        };
        let changes = &found.changes;
        let remove = self.update.remove;
        let edits = changes.edits(remove);
        self.update.saving = Some(Saved {
            new: changes.added.len(),
            changed: changes.changed.len(),
            removed: found.displaced.len() + if remove { changes.removed.len() } else { 0 },
            before: self.archive_stamp.map_or(0, |stamp| stamp.0),
            after: 0,
        });
        let done: SaveDone = |app, _, summary| {
            app.message = "Backup updated".into();
            if let Some(mut saved) = app.update.saving.take() {
                saved.after = app.archive_stamp.map_or(summary.packed, |stamp| stamp.0);
                app.update.open = true;
                app.update.step = Step::Done(saved);
            }
        };
        #[cfg(test)]
        if let Some(save) = self.update.save {
            return save(self, ctx, edits, done);
        }
        self.save_in_place(ctx, edits, done);
    }

    pub(super) fn update_dialog(&mut self, ctx: &Context, c: Palette) {
        // This window is back without a result: saving was cancelled or failed.
        self.update.saving = None;
        self.poll_changes(ctx);
        let Some(archive) = self.archive.clone() else {
            self.update.hide();
            return;
        };
        let working = self.update.worker.is_some();
        // Saving can have started just now. Its own window follows.
        let busy = working || self.running.is_some();
        let mut choose = false;
        let mut again = false;
        let mut close = false;
        let update = &mut self.update;
        let response = dialog(ctx, "update-backup", c).show(ctx, |ui| {
            if let Step::Done(saved) = &update.step {
                ui.set_width(388.);
                saved.show(ui, &archive, c);
                action_row(ui, |ui| close = primary(ui, "OK"));
                close |= ctx.input(|i| i.key_pressed(Key::Enter));
                return;
            }
            ui.set_width(560.);
            dialog_title(ui, Icon::Refresh, "Update backup", c);
            selection(ui, std::slice::from_ref(&archive), c);
            if let Some(folder) = &update.folder {
                rtl::row(ui, |ui| {
                    ui.colored_label(c.muted, tr(ctx, "Folder"));
                    ui.with_layout(rtl::trailing(ctx), |ui| {
                        let button = Button::new(tr(ctx, "Change folder…"));
                        choose = ui.add_enabled(!busy, button).clicked();
                        ui.with_layout(Flow::new(ctx).layout(), |ui| {
                            let path = folder.display().to_string();
                            ui.add(Label::new(&path).truncate())
                                .on_hover_text(path);
                        });
                    });
                });
                ui.add_space(5.);
            }
            let mut ready = None;
            match &mut update.step {
                Step::Ready(found, tab) => {
                    if update.outdated {
                        let text = "The folder has changed in the meantime. This is the new list.";
                        paragraph(ui, tr(ctx, text), 14., c.amber);
                        ui.add_space(4.);
                    }
                    ui.add_enabled_ui(!busy, |ui| {
                        preview(ui, found, tab, &mut update.remove, c);
                    });
                    let changes = &found.changes;
                    ready = Some((changes.is_empty(true), changes.is_empty(update.remove)));
                }
                _ if working => {
                    rtl::row(ui, |ui| {
                        ui.spinner();
                        ui.label(tr(ctx, "Looking for new and changed files…"));
                    });
                }
                Step::Stopped(error) => {
                    paragraph(ui, tr(ctx, "The backup was not changed."), 14., c.ink);
                    paragraph(ui, &messages::status(ctx, error), 14., c.amber);
                }
                _ => {
                    let text = if tops(&self.rows).len() > 1 {
                        "This backup was made from several files and folders. Choose the folder that contains all of them. QuarkFold then shows what is new or changed before it saves anything."
                    } else {
                        "Choose the folder that this backup was made from. QuarkFold then shows what is new or changed before it saves anything."
                    };
                    paragraph(ui, tr(ctx, text), 14., c.ink);
                }
            }
            action_row(ui, |ui| match ready {
                Some((true, _)) => close = primary(ui, "Close"),
                Some((false, nothing)) => {
                    again = ui
                        .add_enabled_ui(!busy && !nothing, |ui| primary(ui, "Update backup"))
                        .inner;
                    close = ui.button(tr(ctx, "Cancel")).clicked();
                    if working {
                        ui.spinner();
                    }
                }
                None if working => close = ui.button(tr(ctx, "Cancel")).clicked(),
                None => {
                    if matches!(update.step, Step::Stopped(_)) {
                        again = primary(ui, "Retry");
                        close = ui.button(tr(ctx, "Close")).clicked();
                    } else {
                        choose = primary(ui, "Choose folder…");
                        close = ui.button(tr(ctx, "Cancel")).clicked();
                    }
                }
            });
        });
        if self.running.is_some() {
            return;
        }
        if close || response.should_close() {
            if working {
                self.message = "Cancelled".into();
            }
            self.update.hide();
        } else if again {
            self.find_changes(ctx);
        } else if choose
            && let Some(folder) = FileDialog::new()
                .set_title(locale::native(ctx, "Choose folder…"))
                .set_directory(
                    self.update
                        .folder
                        .as_deref()
                        .or(archive.parent())
                        .unwrap_or(&self.folder),
                )
                .pick_folder()
        {
            self.compare_folder(ctx, folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::secret_tests::{click, enter, finish, frame, offered, settled, shown};
    use super::*;
    use quarkfold_engine::{Edits, create, extract, list};
    use std::collections::BTreeMap;

    type Result<T = ()> = anyhow::Result<T>;

    fn undo_copy(archive: &Path) -> PathBuf {
        let stem = archive.file_stem().unwrap().to_str().unwrap();
        archive.with_file_name(format!("{stem} - before edit.qfold"))
    }

    struct Sample {
        dir: tempfile::TempDir,
        folder: PathBuf,
        archive: PathBuf,
        ctx: Context,
        app: App,
    }

    /// A folder, its backup and the app that shows the backup.
    fn sample(password: Option<&str>) -> Result<Sample> {
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("docs");
        fs::create_dir_all(folder.join("sub"))?;
        for name in ["keep.txt", "edit.txt", "gone.txt", "sub/deep.txt"] {
            fs::write(folder.join(name), format!("first {name}"))?;
        }
        let archive = dir.path().join("backup.qfold");
        let mut job = Job::default();
        if let Some(password) = password {
            job.set_password(password.into())?;
        }
        create(&archive, std::slice::from_ref(&folder), &job)?;
        let ctx = Context::default();
        let app = open(&ctx, &archive, password);
        Ok(Sample {
            dir,
            folder,
            archive,
            ctx,
            app,
        })
    }

    fn open(ctx: &Context, archive: &Path, password: Option<&str>) -> App {
        let mut app = App::with_args(ctx, std::iter::once(archive.to_owned()));
        finish(&mut app, ctx);
        if let Some(password) = password {
            enter(&mut app, ctx, password);
        }
        assert_eq!(app.archive.as_deref(), Some(archive), "{:?}", app.error);
        app
    }

    impl Sample {
        /// Add, change and delete one file each.
        fn work(&self) -> Result {
            fs::write(self.folder.join("sub/new.txt"), "new")?;
            fs::write(self.folder.join("edit.txt"), "a longer second text")?;
            fs::remove_file(self.folder.join("gone.txt"))?;
            Ok(())
        }

        /// What the folder button does after the system's window.
        fn choose(&mut self, folder: &Path) {
            click(&mut self.app, &self.ctx, "Update…");
            self.app.compare_folder(&self.ctx, folder.to_owned());
            self.wait();
        }

        fn wait(&mut self) {
            let limit = std::time::Instant::now() + Duration::from_secs(120);
            while self.app.update.worker.is_some() || self.app.running.is_some() {
                assert!(std::time::Instant::now() < limit, "no end");
                frame(&mut self.app, &self.ctx, vec![]);
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        fn save(&mut self) {
            press(&mut self.app, &self.ctx, "Update backup");
            self.wait();
        }

        fn shows(&mut self, text: &str) -> bool {
            shown(&settled(&mut self.app, &self.ctx), text)
        }

        fn lists(&self) -> [Vec<String>; 3] {
            let changes = match &self.app.update.step {
                Step::Ready(found, _) => &found.changes,
                Step::Stopped(error) => panic!("no preview: {error}"),
                _ => panic!("no preview"),
            };
            let sorted = |names: &Vec<String>| {
                let mut names = names.clone();
                names.sort_unstable();
                names
            };
            [&changes.added, &changes.changed, &changes.removed].map(sorted)
        }

        fn contents(&self) -> Result<BTreeMap<String, Option<Vec<u8>>>> {
            let out = self.dir.path().join("out");
            if out.exists() {
                fs::remove_dir_all(&out)?;
            }
            extract(&self.archive, &out, &self.app.reading_job()?)?;
            tree(&out.join("docs"))
        }
    }

    fn tree(root: &Path) -> Result<BTreeMap<String, Option<Vec<u8>>>> {
        let mut found = BTreeMap::new();
        let mut folders = vec![root.to_owned()];
        while let Some(folder) = folders.pop() {
            for item in fs::read_dir(folder)? {
                let path = item?.path();
                let name = path.strip_prefix(root)?.display().to_string();
                let bytes = if path.is_dir() {
                    folders.push(path);
                    None
                } else {
                    Some(fs::read(path)?)
                };
                found.insert(name, bytes);
            }
        }
        Ok(found)
    }

    /// Click a button whose text is also the title of the window.
    fn press(app: &mut App, ctx: &Context, label: &str) {
        let output = settled(app, ctx);
        let pos = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                }
                _ => None,
            })
            .next_back()
            .unwrap_or_else(|| panic!("missing {label}"));
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(app, ctx, vec![Event::PointerMoved(pos), button]);
        }
    }

    #[test]
    fn an_update_stores_changes_and_keeps_deleted_files_unless_ticked() -> Result {
        for remove in [false, true] {
            let mut s = sample(None)?;
            s.work()?;
            let folder = s.folder.clone();
            s.choose(&folder);
            assert_eq!(
                s.lists(),
                [["docs/sub/new.txt"], ["docs/edit.txt"], ["docs/gone.txt"]]
                    .map(|names| names.map(str::to_owned).to_vec())
            );
            assert!(s.shows("docs/sub/new.txt"));
            click(&mut s.app, &s.ctx, "Deleted  1");
            assert!(s.shows("docs/gone.txt"));
            assert!(!s.app.update.remove);
            if remove {
                click(
                    &mut s.app,
                    &s.ctx,
                    "Also remove deleted files from the backup",
                );
            }
            let before = fs::metadata(&s.archive)?.len();
            s.save();
            assert!(s.app.error.is_none(), "{:?}", s.app.error);
            let Step::Done(saved) = &s.app.update.step else {
                panic!("no result");
            };
            let counts = (saved.new, saved.changed, saved.removed);
            assert_eq!(counts, (1, 1, usize::from(remove)));
            assert_eq!(saved.before, before);
            assert_eq!(saved.after, fs::metadata(&s.archive)?.len());
            assert_eq!(s.app.message, "Backup updated");
            for text in ["Backup updated", "New", "Changed", "Archive size"] {
                assert!(s.shows(text), "{text}");
            }
            assert_eq!(s.shows("Removed"), remove);
            click(&mut s.app, &s.ctx, "OK");
            assert!(s.app.browser_ready());

            let mut expected = tree(&s.folder)?;
            if !remove {
                expected.insert("gone.txt".into(), Some(b"first gone.txt".to_vec()));
            }
            assert_eq!(s.contents()?, expected);

            // The folder is known now, and the backup has everything.
            click(&mut s.app, &s.ctx, "Update…");
            s.wait();
            assert!(s.shows("Files with the same size and date"));
            assert_eq!(s.shows("The backup is up to date."), remove);
            assert_eq!(s.shows("There is nothing new to store."), !remove);
            if !remove {
                assert_eq!(s.lists()[2], ["docs/gone.txt"]);
                s.save();
                assert!(matches!(s.app.update.step, Step::Ready(..)));
            }
        }
        Ok(())
    }

    #[test]
    fn an_unchanged_backup_is_not_touched() -> Result {
        let mut s = sample(None)?;
        let before = (fs::read(&s.archive)?, App::archive_stamp(&s.archive));
        let folder = s.folder.clone();
        s.choose(&folder);
        assert!(s.shows("The backup is up to date."));
        assert!(s.shows("Unchanged  6"));
        click(&mut s.app, &s.ctx, "Close");
        assert!(s.app.browser_ready());
        let after = (fs::read(&s.archive)?, App::archive_stamp(&s.archive));
        assert!(before == after);
        // Nothing stays in the folder of the archive either.
        assert_eq!(fs::read_dir(s.dir.path())?.count(), 2);
        Ok(())
    }

    #[test]
    fn a_missing_or_wrong_folder_is_never_read_as_deleted_files() -> Result {
        let mut s = sample(None)?;
        let before = fs::read(&s.archive)?;
        let empty = s.dir.path().join("empty");
        fs::create_dir(&empty)?;
        for (folder, text) in [
            (s.dir.path().join("unplugged"), "unplugged was not found."),
            (empty, "Check that its drive is connected"),
            (s.dir.path().to_owned(), "contains one called docs"),
        ] {
            s.choose(&folder);
            let Step::Stopped(error) = &s.app.update.step else {
                panic!("{} was accepted", folder.display());
            };
            assert!(error.contains(text), "{error}");
            assert!(s.shows("The backup was not changed."));
            assert!(s.app.update.folders.is_empty());
            click(&mut s.app, &s.ctx, "Close");
        }
        assert_eq!(fs::read(&s.archive)?, before);

        // A drive that comes back needs one click.
        let folder = s.folder.clone();
        let away = s.dir.path().join("away");
        fs::rename(&folder, &away)?;
        s.choose(&folder);
        assert!(matches!(s.app.update.step, Step::Stopped(_)));
        fs::rename(&away, &folder)?;
        click(&mut s.app, &s.ctx, "Retry");
        s.wait();
        assert!(s.shows("The backup is up to date."));
        Ok(())
    }

    #[test]
    fn an_unrelated_folder_is_questioned_and_removes_nothing() -> Result {
        let mut s = sample(None)?;
        let other = s.dir.path().join("Pictures");
        fs::create_dir(&other)?;
        fs::write(other.join("cat.jpg"), "cat")?;
        s.choose(&other);
        assert!(s.shows("None of the files in this backup are in this folder."));
        assert!(!s.shows("Also remove deleted files"));
        assert!(s.app.update.folders.is_empty());
        s.save();
        let contents = s.contents()?;
        for name in tree(&s.folder)?.keys() {
            assert!(contents.contains_key(name), "{name}");
        }
        // One file that is still there is enough.
        fs::write(other.join("keep.txt"), "other")?;
        click(&mut s.app, &s.ctx, "OK");
        s.choose(&other);
        assert!(!s.shows("None of the files"));
        assert!(s.shows("Also remove deleted files"));
        Ok(())
    }

    #[test]
    fn the_result_repeats_the_numbers_of_the_list() -> Result {
        let mut s = sample(None)?;
        fs::create_dir_all(s.folder.join("a/b"))?;
        fs::write(s.folder.join("a/b/one.txt"), "one")?;
        fs::remove_dir_all(s.folder.join("sub"))?;
        fs::rename(s.folder.join("edit.txt"), s.folder.join("EDIT.txt"))?;
        let folder = s.folder.clone();
        s.choose(&folder);
        for text in ["New  3", "Changed  1", "Deleted  2", "Unchanged  3"] {
            assert!(s.shows(text), "{text}");
        }
        let output = settled(&mut s.app, &s.ctx);
        for name in ["docs/a/", "docs/a/b/", "docs/a/b/one.txt"] {
            visible_label(&output, name);
        }
        click(&mut s.app, &s.ctx, "Deleted  2");
        visible_label(&settled(&mut s.app, &s.ctx), "docs/sub/");
        s.app.update.remove = true;
        s.save();
        let Step::Done(saved) = &s.app.update.step else {
            panic!("no result");
        };
        assert_eq!((saved.new, saved.changed, saved.removed), (3, 1, 2));
        assert_eq!(s.contents()?, tree(&folder)?);

        // Only a name changed: no line with a zero.
        click(&mut s.app, &s.ctx, "OK");
        fs::rename(folder.join("a"), folder.join("A"))?;
        s.choose(&folder);
        visible_label(&settled(&mut s.app, &s.ctx), "docs/A/");
        s.save();
        assert!(s.shows("Changed"));
        assert!(!s.shows("New") && !s.shows("Removed"));
        assert_eq!(s.contents()?, tree(&folder)?);
        Ok(())
    }

    #[test]
    fn a_file_in_place_of_a_folder_names_what_goes() -> Result {
        let mut s = sample(None)?;
        fs::remove_dir_all(s.folder.join("sub"))?;
        fs::write(s.folder.join("sub"), "a file now")?;
        let folder = s.folder.clone();
        s.choose(&folder);
        assert_eq!(s.lists()[1], ["docs/sub"]);
        let output = settled(&mut s.app, &s.ctx);
        visible_label(&output, "docs/sub");
        visible_label(&output, "docs/sub/deep.txt");
        assert!(s.shows("Removed because a file now has the name of their folder"));
        s.save();
        let Step::Done(saved) = &s.app.update.step else {
            panic!("no result");
        };
        assert_eq!((saved.new, saved.changed, saved.removed), (0, 1, 1));
        assert_eq!(s.contents()?, tree(&folder)?);

        // An edited archive can lack an entry for the folder.
        let edits = Edits {
            add_as: vec![(folder.join("keep.txt"), "docs/loose/note.txt".into())],
            ..Edits::default()
        };
        let edited = s.dir.path().join("edited.qfold");
        quarkfold_engine::edit(&s.archive, &edited, &edits, &Job::default())?;
        s.app = open(&s.ctx, &edited, None);
        fs::write(folder.join("loose"), "a file")?;
        s.choose(&folder);
        assert_eq!(s.lists()[..2], [vec!["docs/loose".to_owned()], vec![]]);
        visible_label(&settled(&mut s.app, &s.ctx), "docs/loose/note.txt");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_another_program_holds_is_named() -> Result {
        use std::os::windows::fs::OpenOptionsExt;
        let mut s = sample(None)?;
        s.work()?;
        let before = fs::read(&s.archive)?;
        let _held = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(s.folder.join("edit.txt"))?;
        let folder = s.folder.clone();
        s.choose(&folder);
        s.save();
        let error = s.app.error.take().unwrap();
        assert!(error.contains("edit.txt"), "{error}");
        assert!(fs::read(&s.archive)? == before);
        Ok(())
    }

    #[test]
    fn the_archive_name_starts_in_full_beside_the_buttons() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let name = "Documents of the whole family from 2026.qfold";
        app.archive = Some(name.into());
        app.archive_indexed = true;
        app.archive_protected = true;
        for code in ["en", "ar", "es", "fr", "de"] {
            locale::set_language(&ctx, code);
            visible_label(&settled(&mut app, &ctx), name);
        }
    }

    #[test]
    fn a_change_after_the_preview_is_shown_before_saving() -> Result {
        let mut s = sample(None)?;
        s.work()?;
        let before = fs::read(&s.archive)?;
        let folder = s.folder.clone();
        s.choose(&folder);
        s.app.update.remove = true;
        fs::remove_file(folder.join("keep.txt"))?;
        s.save();
        assert_eq!(fs::read(&s.archive)?, before);
        assert!(s.shows("The folder has changed in the meantime."));
        assert_eq!(s.lists()[2], ["docs/gone.txt", "docs/keep.txt"]);
        assert!(!s.app.update.remove, "the tick was for the earlier list");
        s.save();
        assert!(matches!(s.app.update.step, Step::Done(_)));
        assert!(s.contents()?.contains_key("keep.txt"));
        Ok(())
    }

    #[test]
    fn a_protected_backup_stays_protected_and_asks_once() -> Result {
        let mut s = sample(Some("correct horse"))?;
        s.work()?;
        let folder = s.folder.clone();
        s.choose(&folder);
        s.save();
        assert!(s.app.password_prompt.is_none());
        assert!(matches!(s.app.update.step, Step::Done(_)));
        let error = list(&s.archive, &Job::default()).unwrap_err();
        assert!(error.is::<quarkfold_engine::PasswordRequired>());
        assert_eq!(s.contents()?, {
            let mut expected = tree(&s.folder)?;
            expected.insert("gone.txt".into(), Some(b"first gone.txt".to_vec()));
            expected
        });
        Ok(())
    }

    #[test]
    fn a_backup_inside_its_own_folder_has_to_move_first() -> Result {
        let mut s = sample(None)?;
        let inside = s.folder.join("backup.qfold");
        fs::rename(&s.archive, &inside)?;
        s.app = open(&s.ctx, &inside, None);
        let folder = s.folder.clone();
        s.choose(&folder);
        assert!(s.shows("Move it to another folder"));
        Ok(())
    }

    #[test]
    fn several_entries_at_the_top_name_what_is_not_compared() -> Result {
        let mut s = sample(None)?;
        let other = s.dir.path().join("notes.txt");
        fs::write(&other, "notes")?;
        fs::remove_file(&s.archive)?;
        create(
            &s.archive,
            &[s.folder.clone(), other.clone()],
            &Job::default(),
        )?;
        s.app = open(&s.ctx, &s.archive, None);
        fs::write(undo_copy(&s.archive), "earlier")?;
        fs::write(s.dir.path().join("diary.txt"), "never stored")?;
        let parent = s.dir.path().to_owned();
        s.choose(&parent);
        assert!(s.shows("Nothing new or changed was found in the compared files."));
        assert!(!s.shows("The backup is up to date."));
        click(&mut s.app, &s.ctx, "Close");
        fs::write(&other, "more notes")?;
        s.choose(&parent);
        assert_eq!(s.lists()[1], ["notes.txt"]);
        let output = settled(&mut s.app, &s.ctx);
        visible_label(&output, "Not part of this backup");
        visible_label(&output, "diary.txt");
        press(&mut s.app, &s.ctx, "Cancel");
        fs::remove_file(&other)?;
        s.choose(&parent);
        let Step::Stopped(error) = &s.app.update.step else {
            panic!("a missing entry was accepted");
        };
        assert!(error.starts_with("notes.txt is in the backup"), "{error}");
        assert!(error.contains("Edit archive"), "{error}");
        click(&mut s.app, &s.ctx, "Close");
        s.app.update.folders.clear();
        click(&mut s.app, &s.ctx, "Update…");
        assert!(s.shows("Choose the folder that contains all of them."));
        Ok(())
    }

    #[test]
    fn an_update_can_be_undone() -> Result {
        for password in [None, Some("secret")] {
            let mut s = sample(password)?;
            let (before, bytes) = (s.contents()?, fs::read(&s.archive)?);
            s.work()?;
            let folder = s.folder.clone();
            s.choose(&folder);
            click(
                &mut s.app,
                &s.ctx,
                "Also remove deleted files from the backup",
            );
            s.save();
            assert!(s.shows("Backup updated"), "{:?}", s.app.error);
            assert_eq!(s.contents()?, tree(&folder)?);
            assert_eq!(fs::read(undo_copy(&s.archive))?, bytes);
            press(&mut s.app, &s.ctx, "OK");

            click(&mut s.app, &s.ctx, "Undo");
            s.wait();
            assert!(s.app.error.is_none(), "{:?}", s.app.error);
            assert_eq!(fs::read(&s.archive)?, bytes);
            assert!(!undo_copy(&s.archive).exists());
            assert_eq!(s.contents()?, before);

            // The same folder shows the same changes again.
            click(&mut s.app, &s.ctx, "Update…");
            s.wait();
            let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
            let lists = [
                names(&["docs/sub/new.txt"]),
                names(&["docs/edit.txt"]),
                names(&["docs/gone.txt"]),
            ];
            assert_eq!(s.lists(), lists);
        }
        Ok(())
    }

    #[test]
    fn cancelled_and_failed_saves_return_to_the_list() -> Result {
        let mut s = sample(None)?;
        s.work()?;
        let folder = s.folder.clone();
        s.choose(&folder);
        for (save, error) in [
            (
                (|app, _, _, _| app.message = "Cancelled".into())
                    as fn(&mut App, &Context, Edits, SaveDone),
                false,
            ),
            (|app, _, _, _| app.error = Some("disk full".into()), true),
        ] {
            s.app.update.save = Some(save);
            s.save();
            assert_eq!(s.app.error.take().is_some(), error);
            assert!(s.shows("docs/sub/new.txt"));
            assert!(s.app.update.saving.is_none());
        }

        // Closing the window stops the comparison.
        s.app.find_changes(&s.ctx);
        let job = s.app.update.worker.as_ref().unwrap().job.clone();
        s.app.update.close();
        assert!(job.cancelled.load(std::sync::atomic::Ordering::Relaxed));
        assert!(s.app.browser_ready());

        // Another program wrote to the archive.
        let mut changed = fs::read(&s.archive)?;
        changed.push(0);
        fs::write(&s.archive, changed)?;
        s.choose(&folder);
        assert!(s.shows("has changed since it was opened"));
        Ok(())
    }

    #[test]
    fn a_write_protected_backup_is_explained_before_the_list() -> Result {
        let mut s = sample(None)?;
        s.work()?;
        let mut rights = fs::metadata(&s.archive)?.permissions();
        rights.set_readonly(true);
        fs::set_permissions(&s.archive, rights.clone())?;
        let folder = s.folder.clone();
        s.choose(&folder);
        assert!(s.shows("is write-protected"));
        #[allow(clippy::permissions_set_readonly_false)] // A temporary file.
        rights.set_readonly(false);
        fs::set_permissions(&s.archive, rights)?;
        Ok(())
    }

    #[test]
    fn only_current_qfold_archives_offer_an_update() -> Result {
        let mut s = sample(None)?;
        let folder = s.folder.clone();
        for (ext, visible) in [("zip", true), ("7z", true), ("tar", false)] {
            let archive = s.dir.path().join("other").with_extension(ext);
            create(&archive, std::slice::from_ref(&folder), &Job::default())?;
            let mut app = open(&s.ctx, &archive, None);
            assert_eq!(offered(&mut app, &s.ctx, "Update…"), visible, "{ext}");
            if visible {
                click(&mut app, &s.ctx, "Update…");
                assert!(!app.update.is_open(), "{ext}");
            }
        }
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let old = crates.join("engine/tests/fixtures/qfold/v5.qfold");
        let mut app = open(&s.ctx, &old, None);
        click(&mut app, &s.ctx, "Update…");
        assert!(!app.update.is_open());
        app.browse(s.dir.path().to_owned());
        assert!(!offered(&mut app, &s.ctx, "Update…"));
        click(&mut s.app, &s.ctx, "Update…");
        assert!(s.app.update.is_open());
        assert!(s.shows("Choose the folder that this backup was made from."));
        Ok(())
    }

    #[test]
    fn every_state_fits_the_minimum_window() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let long = "a long name ".repeat(20);
        app.archive = Some(PathBuf::from(&long).with_extension("qfold"));
        app.archive_indexed = true;
        app.archive_protected = true;
        let mut found = Box::<Found>::default();
        let changes = &mut found.changes;
        let names = |n| (0..n).map(|i| format!("{long}/{i}")).collect::<Vec<_>>();
        changes.added = names(1000);
        changes.changed = names(120_000);
        changes.removed = names(30);
        changes.skipped_links = names(12).into_iter().map(PathBuf::from).collect();
        changes.not_compared = names(12);
        found.displaced = names(12);
        for code in ["en", "ar", "es", "fr", "de"] {
            locale::set_language(&ctx, code);
            for dark in [true, false] {
                app.dark = dark;
                theme::apply(&ctx, dark);
                app.update.open = true;
                app.update.folder = None;
                app.update.step = Step::Choose;
                let output = settled(&mut app, &ctx);
                for label in ["More", "Update backup", "Choose folder…", "Cancel"] {
                    visible_label(&output, tr(&ctx, label));
                }
                app.update.folder = Some(PathBuf::from(&long));
                app.update.step = Step::Stopped(format!(
                    "{long} is a link. Choose the file or folder it points to."
                ));
                let output = settled(&mut app, &ctx);
                for label in ["Update backup", "Change folder…", "Retry", "Close"] {
                    visible_label(&output, tr(&ctx, label));
                }
                app.update.outdated = true;
                app.update.step = Step::Ready(mem::take(&mut found), 1);
                let output = settled(&mut app, &ctx);
                for label in [
                    "Update backup",
                    "Change folder…",
                    "Also remove deleted files from the backup",
                    "Links that are not stored",
                    "Not part of this backup",
                    "Removed because a file now has the name of their folder",
                    "Files with the same size and date count as unchanged.",
                    "Cancel",
                ] {
                    visible_label(&output, tr(&ctx, label));
                }
                let Step::Ready(back, _) = mem::take(&mut app.update.step) else {
                    unreachable!()
                };
                found = back;
                app.update.outdated = false;
                app.update.step = Step::Done(Saved {
                    new: 9,
                    changed: 3,
                    removed: 3,
                    before: 5 << 20,
                    after: 7 << 20,
                });
                let output = settled(&mut app, &ctx);
                for label in ["Backup updated", "Removed", "Larger by", "OK"] {
                    visible_label(&output, tr(&ctx, label));
                }
            }
        }
    }
}
