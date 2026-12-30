//! Save an edit under the name of the open archive, show the archive again as
//! it was and offer Undo. Until then the previous archive waits beside it.
use super::*;
use anyhow::{Context as _, Result, ensure};
use quarkfold_engine::{Edits, FileStamp, Summary, fold, list_with_index};
use std::{
    collections::{BTreeMap, HashSet},
    sync::atomic::Ordering::Relaxed,
};

type Stamp = Option<(u64, std::time::SystemTime)>;
type Listing = (Vec<Entry>, bool, Stamp);
/// Old and new names.
type Renames = Vec<(String, String)>;

/// A previous version of an archive that QuarkFold has to remove.
pub(crate) type OldCopy = (PathBuf, FileStamp);

/// The archive from before the last edit. Its file goes away with this value,
/// unless the edited archive is gone or was changed by another program.
pub(crate) struct Undo {
    archive: PathBuf,
    copy: PathBuf,
    /// The files as the edit left them. Another program may change both.
    copied: FileStamp,
    edited: FileStamp,
    /// The copy of the edit before, until the window has seen this one.
    older: Option<OldCopy>,
    renames: Renames,
    /// The status line of this edit.
    message: String,
}

impl Undo {
    pub(super) fn copy(&self) -> &Path {
        &self.copy
    }

    /// Whether the archive is still the one that the edit made.
    pub(crate) fn fits(&self) -> bool {
        is(&self.archive, self.edited)
    }
}

impl Drop for Undo {
    fn drop(&mut self) {
        if self.fits() {
            let copy = Some((self.copy.clone(), self.copied));
            for copy in copy.iter().chain(&self.older) {
                remove(copy);
            }
        }
    }
}

fn is(path: &Path, stamp: FileStamp) -> bool {
    FileStamp::of(path).is_ok_and(|now| now == stamp)
}

/// Whether the copy is gone. After Undo there is no such file, and another one
/// is not ours.
fn remove((copy, stamp): &OldCopy) -> bool {
    quarkfold_engine::discard_backup(copy, stamp).is_ok()
}

/// The same path for every way to write it.
pub(super) fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// What to show after an edit.
#[derive(Clone)]
pub(super) struct After {
    pub(super) message: String,
    /// Entries to select, or nothing to keep the selection.
    pub(super) show: Vec<String>,
    pub(super) done: fn(&mut App, &Context, Summary),
}

/// A free name such as `Photos - before edit.qfold`.
fn copy_name(archive: &Path) -> Result<PathBuf> {
    let part = |part: Option<&std::ffi::OsStr>| {
        let part = part.context("Missing archive name")?;
        Ok::<_, anyhow::Error>(part.to_string_lossy().into_owned())
    };
    let (stem, extension) = (part(archive.file_stem())?, part(archive.extension())?);
    // The recovery records of the copy have the same name with `.qfr`.
    let beside = quarkfold_engine::recovery::beside;
    // Windows and macOS count characters, other systems count bytes.
    let length = |name: &str| {
        if cfg!(any(windows, target_os = "macos")) {
            name.encode_utf16().count()
        } else {
            name.len()
        }
    };
    Ok((1..)
        .map(|n| {
            let number = if n > 1 {
                format!(" {n}")
            } else {
                String::new()
            };
            let end = format!(" - before edit{number}.{extension}");
            let mut name = stem.clone();
            while length(&name) + length(&end) > 251 && name.pop().is_some() {}
            archive.with_file_name(name + &end)
        })
        .find(|path| path.symlink_metadata().is_err() && beside(path).symlink_metadata().is_err())
        .expect("an unused number"))
}

/// List an archive that was just written. The edit is done, so Cancel comes
/// too late and must not keep the window from showing it.
pub(super) fn list_written(archive: &Path, job: &Job) -> Result<Listing> {
    let stamp = App::archive_stamp(archive);
    loop {
        job.cancelled.store(false, Relaxed);
        match list_with_index(archive, job) {
            Ok((rows, indexed)) => return Ok((rows, indexed, stamp)),
            Err(_) if job.cancelled.load(Relaxed) => {}
            Err(error) => return Err(error),
        }
    }
}

fn renamed(name: &str, renames: &[(String, String)]) -> String {
    let name = name.trim_end_matches('/');
    renames
        .iter()
        .find_map(|(from, to)| {
            let rest = name.strip_prefix(from.trim_end_matches('/'))?;
            (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
        })
        .unwrap_or_else(|| name.to_owned())
}

pub(super) fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// How many of these paths, all in one folder, the archive has already.
pub(super) fn taken<'a>(rows: impl Iterator<Item = &'a Entry>, paths: &[String]) -> usize {
    let wanted: HashSet<_> = paths.iter().map(|path| fold(path)).collect();
    let depth = paths.first().map_or(0, |path| path.matches('/').count());
    let mut found = HashSet::new();
    for row in rows {
        let name = fold(&row.name);
        // A folder can exist only as a part of longer names.
        let end = name.match_indices('/').nth(depth).map(|(n, _)| n);
        if let Some(path) = wanted.get(&name[..end.unwrap_or(name.len())]) {
            found.insert(path);
        }
    }
    found.len()
}

/// Finds entries as the engine compares them, and folders without an entry.
struct Names<'a> {
    old: BTreeMap<String, &'a Entry>,
    new: HashSet<String>,
}

impl Names<'_> {
    /// The name as the archive spells it, and whether it is a folder.
    fn find(&self, path: &str) -> Option<(String, bool)> {
        let key = fold(path);
        if let Some(entry) = self.old.get(&key) {
            return Some((entry.name.trim_end_matches('/').to_owned(), entry.dir));
        }
        let below = key + "/";
        let (name, entry) = self.old.range(below.clone()..).next()?;
        let depth = path.matches('/').count();
        let end = entry.name.match_indices('/').nth(depth)?.0;
        name.starts_with(&below)
            .then(|| (entry.name[..end].to_owned(), true))
    }

    /// The name itself or, if it is taken, one with a number.
    fn free(&mut self, folder: &str, name: &str, dir: bool) -> String {
        let (stem, end) = match name.rsplit_once('.') {
            Some((stem, end)) if !dir && !stem.is_empty() => (stem, format!(".{end}")),
            _ => (name, String::new()),
        };
        let path = std::iter::once(join(folder, name))
            .chain((2..).map(|n| join(folder, &format!("{stem} ({n}){end}"))))
            .find(|path| !self.new.contains(&fold(path)) && self.find(path).is_none())
            .expect("an unused number");
        self.new.insert(fold(&path));
        path
    }
}

/// The edit that puts files and folders into a folder of the archive, and the
/// paths they get there. With `replace`, files with the same names give way,
/// and folders with the same names are joined. The files in `own` are left out.
pub(super) fn additions(
    rows: &[Entry],
    folder: &str,
    paths: &[PathBuf],
    own: &[PathBuf],
    replace: bool,
    job: &Job,
) -> Result<(Edits, Vec<String>)> {
    let mut names = Names {
        old: rows
            .iter()
            .map(|row| (fold(row.name.trim_end_matches('/')), row))
            .collect(),
        new: HashSet::new(),
    };
    let mut edits = Edits::default();
    let mut show = Vec::new();
    let mut stack: Vec<_> = paths
        .iter()
        .rev()
        .map(|path| (path.clone(), real(path), folder.to_owned(), true))
        .collect();
    while let Some((path, place, folder, top)) = stack.pop() {
        ensure!(!job.cancelled.load(Relaxed), "Cancelled");
        if own.contains(&place) {
            continue;
        }
        let name = path
            .file_name()
            .context("Choose an item below the drive root")?
            .to_str()
            .context("Filename is not UTF-8")?;
        let dir = path
            .symlink_metadata()
            .with_context(|| path.display().to_string())?
            .is_dir();
        let wanted = join(&folder, name);
        let old = names
            .find(&wanted)
            .filter(|(_, old)| replace && *old == dir && !names.new.contains(&fold(&wanted)));
        // The engine takes a folder as a whole, so this one goes in by parts.
        let split = dir && own.iter().any(|file| file.starts_with(&place));
        let old = match old {
            None if split => Some((names.free(&folder, name, dir), true)),
            old => old,
        };
        let target = match old {
            Some((old, true)) => {
                let mut children = Vec::new();
                for child in
                    fs::read_dir(&path).with_context(|| format!("Scanning {}", path.display()))?
                {
                    children.push(child?.path());
                }
                children.sort_unstable_by(|a, b| b.cmp(a));
                stack.extend(children.into_iter().map(|path| {
                    let place = place.join(path.file_name().unwrap_or_default());
                    (path, place, old.clone(), false)
                }));
                edits.folders.push((path, old.clone()));
                old
            }
            Some((old, false)) => {
                edits.remove.push(old);
                names.new.insert(fold(&wanted));
                edits.add_as.push((path, wanted.clone()));
                wanted
            }
            None => {
                let target = names.free(&folder, name, dir);
                edits.add_as.push((path, target.clone()));
                target
            }
        };
        if top {
            show.push(target);
        }
    }
    Ok((edits, show))
}

impl App {
    /// Change the open archive under its own name, keep it open and offer Undo.
    /// `done` runs after the archive was read again.
    pub(super) fn save_in_place(
        &mut self,
        ctx: &Context,
        changes: Edits,
        done: fn(&mut App, &Context, Summary),
    ) {
        self.unsaved = None;
        let after = After {
            message: "Archive saved".into(),
            show: Vec::new(),
            done,
        };
        self.save_open(ctx, changes, after);
    }

    pub(super) fn save_open(&mut self, ctx: &Context, changes: Edits, after: After) {
        let (Some(archive), stamp) = (self.archive.clone(), self.archive_stamp) else {
            return;
        };
        let task = Task::Edit(archive.clone(), archive.clone(), Edits::default());
        let options = self.job_for(&task).options;
        let path = archive.clone();
        let last = self.undo.as_ref();
        let last = last.map(|undo| (undo.edited, (undo.copy.clone(), undo.copied)));
        let mut work = Work::new("Saving changes", archive, move |job| {
            let before = FileStamp::of(&path).with_context(|| path.display().to_string())?;
            ensure!(
                stamp.is_some() && App::archive_stamp(&path) == stamp,
                "{} has changed since it was opened. Open it again.",
                path.display()
            );
            let copy = copy_name(&path)?;
            let summary = quarkfold_engine::edit_in_place(&path, &copy, &changes, &before, job)?;
            let repair_data = job.repair_data();
            // Dropped with the result if the app closes before it gets here.
            let last = last.clone().filter(|(edited, _)| *edited == before);
            let mut undo = Undo {
                archive: path.clone(),
                copied: before,
                edited: FileStamp::of(&path)?,
                copy,
                older: last.map(|(_, copy)| copy),
                renames: changes.rename.clone(),
                message: String::new(),
            };
            let listing = list_written(&path, job);
            let after = after.clone();
            Ok(Box::new(move |app, ctx, _| {
                undo.older = None;
                app.drop_undo(Some(undo.copied));
                match listing {
                    Ok(listing) => {
                        app.show_again(listing, &undo.renames, &after.show);
                        app.undo = Some(undo);
                        app.message = after.message;
                        (after.done)(app, ctx, summary);
                        app.repair_renewed(repair_data);
                        if let Some(undo) = &mut app.undo {
                            undo.message.clone_from(&app.message);
                        }
                    }
                    Err(error) => {
                        // Something is wrong, so the previous archive stays.
                        std::mem::forget(undo);
                        app.browse(app.folder.clone());
                        app.report_stopped(
                            ctx,
                            Stopped::Failed {
                                error,
                                cancelled: false,
                            },
                        );
                    }
                }
            }))
        });
        work.options = options;
        work.waits = true;
        work.action = "Save changes";
        work.warning = self
            .editing()
            .map(|format| edit::protected_notice(format, true));
        work.stopped = App::edit_stopped;
        self.start(ctx, Task::Module(Box::new(work)));
    }

    /// The archive is left. Returns what the user has to know about the copy.
    pub(crate) fn leave_undo(&mut self) -> Option<String> {
        let undo = self.undo.as_ref();
        let now = undo.and_then(|undo| FileStamp::of(&undo.archive).ok());
        self.drop_undo(now)
    }

    /// `now`: the archive, or what it was before the next edit.
    fn drop_undo(&mut self, now: Option<FileStamp>) -> Option<String> {
        if let Some(undo) = self.undo.take()
            && is(&undo.copy, undo.copied)
        {
            // Without the edited archive, this can be the last good one.
            if now != Some(undo.edited) {
                let name = filename(&undo.copy);
                return Some(format!("The previous version was kept as {name}"));
            }
            self.old_copies.push((undo.copy.clone(), undo.copied));
        }
        // Another program, such as a virus scanner, can keep a file in use.
        self.old_copies.retain(|copy| !remove(copy));
        let (copy, _) = self.old_copies.last()?;
        let name = filename(copy);
        Some(format!(
            "{name} is in use. QuarkFold will try again to remove it."
        ))
    }

    /// The user opens a previous version. From now on it is a normal archive.
    pub(crate) fn keep_copy(&mut self, path: &Path) {
        let path = real(path);
        self.old_copies.retain(|(copy, _)| real(copy) != path);
        if self
            .undo
            .as_ref()
            .is_some_and(|undo| real(&undo.copy) == path)
        {
            std::mem::forget(self.undo.take());
        }
    }

    /// Nothing was changed. The edit can be tried again or saved elsewhere,
    /// unless the user has cancelled the work itself.
    pub(crate) fn edit_stopped(&mut self, ctx: &Context, reason: Stopped) {
        let mut editor = self.unsaved.take();
        // An edit of an archive that has changed may no longer fit it.
        let same = |app: &App| {
            let stamp = app.archive.as_deref().and_then(App::archive_stamp);
            stamp.is_some() && stamp == app.archive_stamp
        };
        if !matches!(reason, Stopped::Cancelled) && same(self) {
            if let Some(editor) = &mut editor {
                editor.failed &= matches!(reason, Stopped::Failed { .. });
            }
            self.editor = editor;
        }
        self.report_stopped(ctx, reason);
    }

    /// Show the open archive after a change, with the same folders unfolded.
    fn show_again(&mut self, (rows, indexed, stamp): Listing, renames: &Renames, show: &[String]) {
        let Some(archive) = self.archive.clone() else {
            return;
        };
        let mut unfold: HashSet<_> = self
            .tree
            .unfolded(&self.rows)
            .map(|name| renamed(name, renames))
            .collect();
        let selected: HashSet<_> = if show.is_empty() {
            let names = self.selected.iter();
            names
                .map(|&i| renamed(&self.tree.entry(&self.rows, i).name, renames))
                .collect()
        } else {
            for name in show {
                let folders = name.match_indices('/').map(|(n, _)| name[..n].to_owned());
                unfold.extend(folders);
            }
            show.iter().cloned().collect()
        };
        let search = std::mem::take(&mut self.search);
        // The archive has the same password as before.
        let (secret, protected) = (self.secret.take(), self.archive_protected);
        self.show_archive(archive, rows, indexed, protected);
        self.secret = secret;
        self.archive_stamp = stamp;
        self.search = search;
        self.tree.unfold = Some(unfold);
        self.refresh_rows();
        // Only what can be seen. A renamed file may not match the search.
        for (row, &i) in self.visible_rows.iter().enumerate() {
            let name = &self.tree.entry(&self.rows, i).name;
            if selected.contains(name.trim_end_matches('/')) {
                self.selected.insert(i);
                if !show.is_empty() {
                    self.scroll_to.get_or_insert(row);
                }
            }
        }
    }

    /// Beside a message about something else, "Undo" would seem to mean that.
    fn undo_label(&self) -> Option<&'static str> {
        let undo = self.undo.as_ref()?;
        Some(if undo.message == self.message {
            "Undo"
        } else {
            "Undo last change"
        })
    }

    pub(super) fn undo_width(&self, ui: &Ui) -> f32 {
        let Some(label) = self.undo_label() else {
            return 0.;
        };
        let text = tr(ui.ctx(), label).to_owned();
        let font = TextStyle::Body.resolve(ui.style());
        let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
        galley.size().x + ui.spacing().item_spacing.x
    }

    /// Drawn in the status line while the last change can be taken back.
    pub(super) fn undo_link(&mut self, ui: &mut Ui) {
        if let Some(label) = self.undo_label()
            && ui
                .link(tr(ui.ctx(), label))
                .on_hover_text(tr(
                    ui.ctx(),
                    "Bring back the archive from before the last change. Possible until you leave it.",
                ))
                .clicked()
        {
            self.undo_last(ui.ctx());
        }
    }

    pub(super) fn undo_last(&mut self, ctx: &Context) {
        let Some(undo) = &self.undo else {
            return;
        };
        let (path, copy, edited) = (undo.archive.clone(), undo.copy.clone(), undo.edited);
        let work = Work::new("Undoing the last change", path.clone(), move |job| {
            // First, because it can ask for a password and start again.
            let (rows, indexed) = list_with_index(&copy, job)?;
            let kept = quarkfold_engine::undo_edit(&path, &copy, &edited)?;
            let listing = (rows, indexed, App::archive_stamp(&path));
            Ok(Box::new(move |app, _, _| {
                if let Some(undo) = app.undo.take() {
                    let back = undo.renames.iter().cloned().map(|(old, new)| (new, old));
                    app.show_again(listing, &back.collect(), &[]);
                    app.message = match kept {
                        None => "The last change was undone".into(),
                        // Another file has its name by now.
                        Some(records) => format!(
                            "Undone, but the repair file was kept as {}",
                            filename(&records)
                        ),
                    };
                }
            }))
        });
        self.start(ctx, Task::Module(Box::new(work)));
    }
}
