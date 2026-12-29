//! Convert the open archive and show the space it saves. The new archive is
//! finished and tested before its size is shown, and saving only copies it.
use super::*;
use quarkfold_engine::Repacked;
use std::sync::Arc;

const LINKED: &str = "TAR symbolic link ";

pub(crate) struct Repack {
    pub(super) open: bool,
    format: Format,
    preset: Preset,
    links: LinkPolicy,
    notice: Option<Notice>,
    /// Holds the temporary files. They go when this is dropped.
    result: Option<Arc<Repacked>>,
    skipped: Vec<PathBuf>,
}

impl Default for Repack {
    fn default() -> Self {
        Self {
            open: false,
            format: Format::Qf,
            preset: Format::Qf.default_preset(),
            links: LinkPolicy::Reject,
            notice: None,
            result: None,
            skipped: Vec::new(),
        }
    }
}

/// How the last attempt ended, if it did not get what was asked for.
enum Notice {
    Cancelled,
    Links,
    Space { needed: u64, free: u64 },
    Failed(String),
}

#[derive(Debug)]
struct NoSpace {
    needed: u64,
    free: u64,
}

impl std::fmt::Display for NoSpace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("There is not enough free space.")
    }
}

impl std::error::Error for NoSpace {}

impl Notice {
    fn new(reason: Stopped, links: LinkPolicy) -> Self {
        let error = match reason {
            Stopped::Cancelled | Stopped::NoPassword => return Self::Cancelled,
            Stopped::Failed { error, .. } => error,
        };
        if let Some(&NoSpace { needed, free }) = error.downcast_ref() {
            return Self::Space { needed, free };
        }
        // Other archives with links cannot be opened in the first place.
        if links == LinkPolicy::Reject && error.root_cause().to_string().starts_with(LINKED) {
            return Self::Links;
        }
        Self::Failed(format!("{error:#}"))
    }

    fn show(&self, ui: &mut Ui, title: &str, c: Palette) {
        let ctx = &ui.ctx().clone();
        let (title, text) = match self {
            Self::Cancelled => ("Cancelled", tr(ctx, "Nothing was saved.").to_owned()),
            Self::Links => (
                "This archive contains links",
                tr(
                    ctx,
                    "The new archive cannot keep them. QuarkFold can leave them out and show you which ones.",
                )
                .to_owned(),
            ),
            Self::Space { needed, free } => (
                "There is not enough free space.",
                locale::render(
                    ctx,
                    "Needed for temporary files: {0}. Free: {1} ({2}).",
                    &[&size(*needed), &size(*free), &temporary()],
                ),
            ),
            Self::Failed(error) => (title, messages::translate(ctx, error)),
        };
        frame(c.paper, 9, c.amber).corner_radius(7.).show(ui, |ui| {
            ui.set_width(ui.available_width());
            paragraph(ui, tr(ctx, title), 14., c.amber);
            paragraph(ui, &text, 13., c.ink);
        });
        ui.add_space(6.);
    }
}

/// The drive of the temporary folder, or the folder where there are no drives.
fn temporary() -> String {
    let folder = std::env::temp_dir();
    match folder.components().next() {
        Some(std::path::Component::Prefix(drive)) => {
            drive.as_os_str().to_string_lossy().into_owned()
        }
        _ => folder.display().to_string(),
    }
}

fn paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    ui.scope(|ui| {
        // Lines of text need less room than rows with buttons.
        ui.spacing_mut().interact_size.y = size + 3.;
        rtl::row(ui, |ui| {
            let text = rtl::wrap(ui, text, font.clone());
            ui.add(Label::new(RichText::new(text).font(font).color(color)).wrap());
        });
    });
}

/// The part above the buttons. `below` is the height of what follows it.
fn scrolling(ui: &mut Ui, below: f32, contents: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        // The usual bar only shows under the pointer. Without one, a list that
        // is cut off between two lines looks complete.
        ui.spacing_mut().scroll = style::ScrollStyle {
            bar_width: 4.,
            foreground_color: true,
            ..style::ScrollStyle::solid()
        };
        ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 195. - below).max(120.))
            .auto_shrink([false, true])
            .show(ui, contents);
    });
}

/// Looks like the buttons for the compression below it.
fn format_choice(ui: &mut Ui, selected: &mut Format, format: Format, c: Palette) {
    let active = *selected == format;
    let (ink, fill, line) = if active {
        (c.blue, c.pale, c.blue)
    } else {
        (c.ink, c.paper, c.line)
    };
    let button = Button::new(RichText::new(format!(".{}", format.ext())).color(ink))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, line))
        .corner_radius(7.);
    if ui.add_sized([96., 32.], button).clicked() {
        *selected = format;
    }
}

/// One archive with a bar that shows its size next to the other one.
fn size_row(ui: &mut Ui, label: &str, format: &str, bytes: u64, largest: u64, color: Color32) {
    let c = Palette::new(ui.visuals().dark_mode);
    rtl::row(ui, |ui| {
        ui.label(tr(ui.ctx(), label));
        ui.colored_label(c.muted, format);
        ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
            ui.label(RichText::new(size(bytes)).size(15.).strong());
        });
    });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.), Sense::hover());
    ui.painter().rect_filled(rect, 4., c.line);
    let share = bytes as f32 / largest.max(1) as f32;
    let mut bar = rect;
    bar.set_width((rect.width() * share).max(4.));
    let bar = Flow::new(ui.ctx()).rect(rect, bar);
    ui.painter().rect_filled(bar, 4., color);
}

/// The ending of the archive's name, as in `.tar.gz`.
fn ending(archive: &Path) -> String {
    Format::detect(archive).map_or_else(|_| String::new(), |format| format!(".{}", format.ext()))
}

impl Repack {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The open archive was left or read again.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// The app is closing. Stop workers and remove temporary files.
    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    fn choices(&mut self, ui: &mut Ui, bytes: u64, c: Palette) {
        let ctx = &ui.ctx().clone();
        if let Some(notice) = &self.notice {
            notice.show(ui, "The archive could not be repacked", c);
        }
        rtl::row(ui, |ui| {
            ui.strong(tr(ctx, "Present size"));
            ui.label(size(bytes));
        });
        ui.add_space(4.);
        rtl::row(ui, |ui| {
            ui.strong(tr(ctx, "New format"));
            for format in [Format::Qf, Format::Seven] {
                format_choice(ui, &mut self.format, format, c);
            }
        });
        let hint = if self.format == Format::Qf {
            "To open this archive, use QuarkFold 0.5.0 or newer."
        } else {
            "Makes small archives. The other person needs an app that opens 7z."
        };
        paragraph(ui, tr(ctx, hint), 13., c.muted);
        ui.add_space(4.);
        rtl::row(ui, |ui| ui.strong(tr(ctx, "Compression")));
        dialogs::preset_selector(ui, &mut self.preset, c, false);
        let hint = match self.preset {
            Preset::Fast => "Finishes sooner, but the archive may be larger.",
            Preset::Balanced => "A good balance between speed and file size.",
            Preset::Small => "Tries more ways to shrink files. Saving and opening can take longer.",
        };
        paragraph(ui, tr(ctx, hint), 13., c.muted);
        // After a first try it is known, and the notice needs the room.
        if self.notice.is_none() {
            ui.add_space(6.);
            ui.separator();
            ui.add_space(2.);
            let note = "QuarkFold builds the new archive in temporary storage and shows its real size. You then decide whether to save it.";
            paragraph(ui, tr(ctx, note), 13., c.muted);
        }
    }
}

const UNPROTECTED: &str = "While QuarkFold works, the unpacked files are not encrypted. The new archive gets the same password.";

impl App {
    /// Drawn in the address row, next to Edit archive. An empty archive has
    /// nothing to repack.
    pub(super) fn repack_button(&mut self, ui: &mut Ui) {
        let Some(archive) = &self.archive else {
            return;
        };
        // Other programs expect a certain layout or a signature in these.
        let package = archive.extension().is_some_and(|ext| {
            let mut packages = Format::PACKAGES.iter();
            packages.any(|(package, _)| ext.eq_ignore_ascii_case(package))
        });
        if !package
            && !self.rows.is_empty()
            && ui
                .button(tr(ui.ctx(), "Repack…"))
                .on_hover_text(tr(ui.ctx(), "See how much space a new archive would save"))
                .clicked()
        {
            self.repack = Repack {
                open: true,
                ..Repack::default()
            };
        }
    }

    pub(super) fn repack_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(archive) = self.archive.clone() else {
            self.repack.close();
            return;
        };
        if let Some(result) = self.repack.result.clone() {
            self.repack_result(ctx, &archive, &result, c);
            return;
        }
        let bytes = self.archive_stamp.map_or(0, |(bytes, _)| bytes);
        let mut check = false;
        let mut cancel = false;
        let response = dialog(ctx, "repack", c).show(ctx, |ui| {
            ui.set_width(480.);
            dialog_title(ui, Icon::Box, "Repack archive", c);
            selection(ui, std::slice::from_ref(&archive), c);
            // The warning must stay in sight, also with a long notice.
            let below = if self.archive_protected { 44. } else { 0. };
            scrolling(ui, below, |ui| self.repack.choices(ui, bytes, c));
            if self.archive_protected {
                ui.separator();
                paragraph(ui, tr(ctx, UNPROTECTED), 13., c.amber);
            }
            let links = matches!(self.repack.notice, Some(Notice::Links));
            action_row(ui, |ui| {
                check = primary(
                    ui,
                    if links {
                        "Leave links out"
                    } else {
                        "Check savings"
                    },
                );
                cancel = ui.button(tr(ctx, "Cancel")).clicked();
            });
            if check && links {
                self.repack.links = LinkPolicy::Skip;
            }
        });
        if check {
            self.check_savings(ctx, archive);
        } else if cancel || response.should_close() {
            self.repack.close();
        }
    }

    fn check_savings(&mut self, ctx: &Context, archive: PathBuf) {
        self.repack.notice = None;
        // The unpacked files and the new archive exist at the same time.
        let unpacked = self
            .rows
            .iter()
            .fold(0u64, |n, row| n.saturating_add(row.size));
        let stamp = self.archive_stamp;
        let format = self.repack.format;
        let path = archive.clone();
        let mut work = Work::new("Checking savings", archive, move |job| {
            let now = App::archive_stamp(&path);
            anyhow::ensure!(
                now.is_some() && now == stamp,
                "{} has changed since it was opened. Open it again.",
                filename(&path)
            );
            let needed = unpacked.saturating_add(now.map_or(0, |(bytes, _)| bytes));
            if let Some(free) = restore::available(&std::env::temp_dir())
                && free < needed
            {
                return Err(NoSpace { needed, free }.into());
            }
            let result = quarkfold_engine::repack(&path, format, job)?;
            let skipped = job.skipped_links();
            Ok(Box::new(move |app, _, cancelled| {
                if cancelled {
                    app.repack.notice = Some(Notice::Cancelled);
                } else {
                    app.repack.result = Some(Arc::new(result));
                    app.repack.skipped = skipped;
                }
            }))
        });
        work.options.preset = self.repack.preset;
        work.options.links = self.repack.links;
        work.options.memory_mib = self.memory_mib;
        if self.max_cpu {
            work.options.threads = self.available_threads;
        }
        // Some ZIP files only ask now.
        work.note = Some(UNPROTECTED);
        work.stopped = Self::repack_stopped;
        self.start(ctx, Task::Module(Box::new(work)));
    }

    fn repack_stopped(&mut self, _: &Context, reason: Stopped) {
        self.repack.notice = Some(Notice::new(reason, self.repack.links));
    }

    fn repack_result(&mut self, ctx: &Context, archive: &Path, new: &Repacked, c: Palette) {
        let (before, after) = (new.before, new.summary.packed);
        let smaller = after < before;
        let mut save = false;
        let mut discard = false;
        let mut show_links = false;
        dialog(ctx, "repacked", c).show(ctx, |ui| {
            ui.set_width(480.);
            let title = if smaller {
                "The new archive is smaller"
            } else {
                "Keep the present archive"
            };
            dialog_title(ui, Icon::Box, title, c);
            selection(ui, &[archive.to_owned()], c);
            scrolling(ui, 0., |ui| {
                if let Some(notice) = &self.repack.notice {
                    notice.show(ui, "The new archive was not saved", c);
                }
                let largest = before.max(after);
                let color = if smaller { c.green } else { c.amber };
                size_row(ui, "Now", &ending(archive), before, largest, c.blue);
                ui.add_space(4.);
                let format = format!(".{}", new.format.ext());
                size_row(ui, "New", &format, after, largest, color);
                ui.add_space(6.);
                let change = [size(before.abs_diff(after)), ratio(before.abs_diff(after), before)];
                let change = change.each_ref().map(String::as_str);
                let text = match after.cmp(&before) {
                    std::cmp::Ordering::Less => locale::render(ctx, "{0} smaller ({1})", &change),
                    std::cmp::Ordering::Equal => tr(ctx, "Same size").to_owned(),
                    std::cmp::Ordering::Greater => locale::render(ctx, "{0} larger ({1})", &change),
                };
                paragraph(ui, &text, 18., color);
                let note = if smaller {
                    "The new archive is finished and tested, but not saved yet. The present archive stays as it is."
                } else {
                    "Repacking saves no space with these settings."
                };
                paragraph(ui, tr(ctx, note), 13., c.muted);
                if !new.lost.is_empty() {
                    ui.add_space(6.);
                    rtl::row(ui, |ui| ui.strong(tr(ctx, "The new archive does not keep")));
                    for lost in &new.lost {
                        let links = self.repack.skipped.len();
                        if lost == "Links" && links > 0 {
                            let text = if links == 1 {
                                tr(ctx, "1 link skipped").to_owned()
                            } else {
                                locale::render(ctx, "{0} links skipped", &[&links.to_string()])
                            };
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = 16.;
                                rtl::row(ui, |ui| {
                                    let text = RichText::new(text).size(13.).color(c.blue);
                                    show_links = ui.link(text).clicked();
                                });
                            });
                        } else {
                            paragraph(ui, tr(ctx, lost), 13., c.muted);
                        }
                    }
                }
            });
            action_row(ui, |ui| {
                if smaller {
                    save = primary(ui, "Save as new archive…");
                    discard = ui.button(tr(ctx, "Discard")).clicked();
                } else {
                    discard = primary(ui, "Discard");
                    save = ui.button(tr(ctx, "Save as new archive…")).clicked();
                }
            });
        });
        // Making the archive can take long. A click next to the window or Esc
        // must not throw it away.
        if show_links {
            self.skipped = self.repack.skipped.clone();
        } else if discard {
            self.repack.close();
            self.message = "New archive discarded. Nothing was changed.".into();
        } else if save {
            let ext = new.format.ext();
            let output = FileDialog::new()
                .set_title(locale::native(ctx, "Save as new archive…"))
                .set_directory(archive.parent().unwrap_or(&self.folder))
                .set_file_name(suggested(archive, new.format))
                .add_filter(locale::native(ctx, "Archive"), &[ext])
                .save_file();
            if let Some(output) = output {
                self.save_repacked(ctx, output);
            }
        }
    }

    fn save_repacked(&mut self, ctx: &Context, mut output: PathBuf) {
        let Some(result) = &self.repack.result else {
            return;
        };
        self.repack.notice = None;
        if Format::for_creation(&output).ok() != Some(result.format) {
            output
                .as_mut_os_string()
                .push(format!(".{}", result.format.ext()));
        }
        if fs::symlink_metadata(&output).is_ok() || self.queue.reserved(&output) {
            self.repack.notice = Some(Notice::Failed("Choose a new filename. This location already exists or is reserved for another job.".into()));
            return;
        }
        // Only a run holds the archive as well. The app can then close as soon
        // as the run has ended, and the temporary files are gone.
        let result = Arc::downgrade(result);
        let path = output.clone();
        let mut work = Work::new("Saving archive", output, move |job| {
            let Some(result) = result.upgrade() else {
                anyhow::bail!("Cancelled");
            };
            result.save(&path, job)?;
            let path = path.clone();
            Ok(Box::new(move |app, _, _| {
                app.repack.close();
                app.remember(&path);
                app.reveal(&path);
                app.message = "New archive saved. The previous one is unchanged.".into();
            }))
        });
        work.stopped = Self::repack_stopped;
        self.start(ctx, Task::Module(Box::new(work)));
    }
}

/// A free name next to the archive, so that saving needs no typing.
fn suggested(archive: &Path, format: Format) -> String {
    let name = filename(archive);
    let name =
        Format::detect(archive).map_or_else(|_| String::new(), |f| extraction_name(&name, f));
    let stem = name.strip_suffix(" - extracted").unwrap_or("Archive");
    let ext = format.ext();
    let mut names = std::iter::once(format!("{stem}.{ext}"))
        .chain(std::iter::once(format!("{stem} - repacked.{ext}")))
        .chain((2..).map(|n| format!("{stem} - repacked ({n}).{ext}")));
    let taken = |name: &String| fs::symlink_metadata(archive.with_file_name(name)).is_ok();
    names.find(|name| !taken(name)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::super::secret_tests::{click, enter, finish, settled, shown};
    use super::*;
    use quarkfold_engine::{PasswordRequired, create, extract, list};

    const PASSWORD: &str = "correct horse";

    /// Text that is not in any other archive of the tests and packs well.
    fn text(dir: &Path) -> Vec<u8> {
        format!("{} one line of a long letter\n", dir.display())
            .repeat(3000)
            .into_bytes()
    }

    fn letters(dir: &Path) -> anyhow::Result<PathBuf> {
        let folder = dir.join("Letters");
        fs::create_dir_all(folder.join("old"))?;
        fs::write(folder.join("a.txt"), text(dir))?;
        fs::write(folder.join("old/b.txt"), b"short")?;
        Ok(folder)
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

    fn check(app: &mut App, ctx: &Context) {
        click(app, ctx, "Repack…");
        assert!(app.repack.is_open() && !app.browser_ready());
        click(app, ctx, "Check savings");
        assert!(app.running.is_some(), "nothing was started");
        finish(app, ctx);
    }

    /// Temporary folders with this new archive. Other tests have their own.
    fn rooms(new: &[u8]) -> usize {
        let Ok(folders) = fs::read_dir(std::env::temp_dir()) else {
            return 0;
        };
        folders
            .flatten()
            .filter(|folder| {
                folder
                    .file_name()
                    .to_string_lossy()
                    .starts_with("quarkfold-edit-")
                    && ["qfold", "7z"].iter().any(|ext| {
                        let path = folder.path().join(format!("archive.{ext}"));
                        fs::metadata(&path).is_ok_and(|meta| meta.len() == new.len() as u64)
                            && fs::read(path).is_ok_and(|bytes| bytes == new)
                    })
            })
            .count()
    }

    fn made(app: &App, dir: &Path) -> anyhow::Result<Vec<u8>> {
        let result = app.repack.result.as_ref().expect("a finished archive");
        let copy = dir.join("copy").with_extension(result.format.ext());
        result.save(&copy, &Job::default())?;
        let bytes = fs::read(&copy)?;
        fs::remove_file(copy)?;
        Ok(bytes)
    }

    fn unpacked(archive: &Path, job: &Job) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
        let room = tempfile::tempdir()?;
        let out = room.path().join("out");
        extract(archive, &out, job)?;
        let mut files = Vec::new();
        for entry in list(archive, job)? {
            if !entry.dir {
                files.push((entry.name.clone(), fs::read(out.join(&entry.name))?));
            }
        }
        files.sort();
        Ok(files)
    }

    #[test]
    fn the_shown_sizes_are_those_of_the_saved_archive() -> anyhow::Result<()> {
        for (index, format) in [Format::Qf, Format::Seven].into_iter().enumerate() {
            let dir = tempfile::tempdir()?;
            let archive = dir.path().join("Letters.tar");
            create(&archive, &[letters(dir.path())?], &Job::default())?;
            let original = fs::read(&archive)?;
            let ctx = Context::default();
            let mut app = open(&ctx, &archive);
            click(&mut app, &ctx, "Repack…");
            let output = settled(&mut app, &ctx);
            assert!(shown(&output, &size(original.len() as u64)));
            assert!(!shown(&output, "not encrypted"));
            click(&mut app, &ctx, [".qfold", ".7z"][index]);
            click(&mut app, &ctx, "Fast");
            click(&mut app, &ctx, "Check savings");
            let run = app.running.as_ref().unwrap();
            assert_eq!(run.job.options.preset, Preset::Fast);
            finish(&mut app, &ctx);
            let new = made(&app, dir.path())?;
            assert_eq!(rooms(&new), 1);

            let output = settled(&mut app, &ctx);
            let (before, after) = (original.len() as u64, new.len() as u64);
            visible_label(&output, "The new archive is smaller");
            visible_label(&output, &size(before));
            visible_label(&output, &size(after));
            let change = format!(
                "{} smaller ({})",
                size(before - after),
                ratio(before - after, before)
            );
            visible_label(&output, &change);

            let saved = dir.path().join("Smaller").with_extension(format.ext());
            app.save_repacked(&ctx, saved.with_extension(""));
            finish(&mut app, &ctx);
            // Without the right ending the name gets it.
            assert_eq!(fs::read(&saved)?, new, "{:?}", app.error);
            assert_eq!(rooms(&new), 0);
            assert!(!app.repack.is_open() && app.archive.is_none());
            assert_eq!(app.inputs(), std::slice::from_ref(&saved));
            assert_eq!(app.recent.first(), Some(&saved));
            assert_eq!(
                unpacked(&saved, &Job::default())?,
                unpacked(&archive, &Job::default())?
            );
            assert_eq!(fs::read(&archive)?, original);
        }
        Ok(())
    }

    #[test]
    fn a_rar_and_a_write_protected_archive_can_be_repacked() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("old.rar");
        fs::write(&archive, RAR)?;
        let mut rights = fs::metadata(&archive)?.permissions();
        rights.set_readonly(true);
        fs::set_permissions(&archive, rights.clone())?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        check(&mut app, &ctx);
        // So little text grows in any format with an index.
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Keep the present archive");
        assert!(shown(&output, " larger ("));
        let saved = dir.path().join("old.qfold");
        app.save_repacked(&ctx, saved.clone());
        finish(&mut app, &ctx);
        assert_eq!(
            unpacked(&saved, &Job::default())?,
            [("sub/file".into(), b"content".to_vec())]
        );
        #[allow(clippy::permissions_set_readonly_false)] // Removed with the test's folder.
        rights.set_readonly(false);
        fs::set_permissions(&archive, rights)?;
        Ok(())
    }

    #[test]
    fn an_archive_that_does_not_shrink_is_kept() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // As good as random, like a photo.
        let mut state = std::hash::DefaultHasher::new();
        let noise = (0..40_000u64).flat_map(|n| {
            use std::hash::Hasher;
            state.write_u64(n);
            state.finish().to_le_bytes()
        });
        let photo = dir.path().join("photo.jpg");
        fs::write(&photo, noise.collect::<Vec<_>>())?;
        let archive = dir.path().join("photos.qfold");
        create(&archive, &[photo], &Job::default())?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        check(&mut app, &ctx);
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Keep the present archive");
        assert!(!shown(&output, "smaller"));
        let new = made(&app, dir.path())?;
        assert_eq!(rooms(&new), 1);
        // Neither Esc nor a click next to the window discards the work.
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        super::super::secret_tests::frame(&mut app, &ctx, vec![escape]);
        assert!(app.repack.result.is_some());
        click(&mut app, &ctx, "Discard");
        assert!(app.browser_ready() && app.archive.is_some());
        assert_eq!(rooms(&new), 0);
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        Ok(())
    }

    #[test]
    fn cancelling_and_closing_leave_no_temporary_files() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("Letters.zip");
        create(&archive, &[letters(dir.path())?], &Job::default())?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        click(&mut app, &ctx, "Repack…");
        click(&mut app, &ctx, "Check savings");
        app.running.as_ref().unwrap().job.cancel();
        finish(&mut app, &ctx);
        assert!(app.repack.result.is_none());
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Cancelled");
        visible_label(&output, "Nothing was saved.");
        // Cancel can also come when the archive is just finished.
        click(&mut app, &ctx, "Check savings");
        let job = app.running.as_ref().unwrap().job.clone();
        while Arc::strong_count(&job) > 2 {
            std::thread::sleep(Duration::from_millis(2));
        }
        job.cancel();
        finish(&mut app, &ctx);
        assert!(app.repack.result.is_none());
        visible_label(&settled(&mut app, &ctx), "Cancelled");
        // The window is still there for another try.
        click(&mut app, &ctx, "Check savings");
        finish(&mut app, &ctx);
        let new = made(&app, dir.path())?;
        assert_eq!(rooms(&new), 1);

        // A name that is taken is refused and the finished archive stays.
        fs::write(dir.path().join("taken.qfold"), b"mine")?;
        app.save_repacked(&ctx, dir.path().join("taken.qfold"));
        assert!(app.running.is_none());
        assert!(shown(&settled(&mut app, &ctx), "Choose a new filename."));
        assert_eq!(fs::read(dir.path().join("taken.qfold"))?, b"mine");
        // So does one that could not be written.
        app.save_repacked(&ctx, dir.path().join("missing/new.qfold"));
        finish(&mut app, &ctx);
        visible_label(&settled(&mut app, &ctx), "The new archive was not saved");
        assert_eq!(rooms(&new), 1);

        // Closing while it is saved waits for the run, which has the last hold.
        app.save_repacked(&ctx, dir.path().join("late.qfold"));
        app.shutdown();
        assert_eq!(rooms(&new), 0);
        assert!(!app.repack.is_open());

        let mut app = open(&ctx, &archive);
        check(&mut app, &ctx);
        assert_eq!(rooms(&new), 1);
        app.shutdown();
        assert_eq!(rooms(&new), 0);
        Ok(())
    }

    #[test]
    fn a_protected_archive_stays_protected() -> anyhow::Result<()> {
        for ext in ["qfold", "7z", "zip"] {
            let dir = tempfile::tempdir()?;
            let archive = dir.path().join("locked").with_extension(ext);
            let mut job = Job::default();
            job.set_password(PASSWORD.into())?;
            create(&archive, &[letters(dir.path())?], &job)?;
            let ctx = Context::default();
            let mut app = open(&ctx, &archive);
            click(&mut app, &ctx, "Repack…");
            // A ZIP shows its names to everyone and asks later.
            let zip = ext == "zip";
            assert_eq!(shown(&settled(&mut app, &ctx), "not encrypted"), !zip);
            click(&mut app, &ctx, "Check savings");
            finish(&mut app, &ctx);
            assert_eq!(app.password_prompt.is_some(), zip);
            if zip {
                assert!(shown(&settled(&mut app, &ctx), "not encrypted"));
                enter(&mut app, &ctx, PASSWORD);
            }
            let saved = dir.path().join("new.qfold");
            app.save_repacked(&ctx, saved.clone());
            finish(&mut app, &ctx);
            let error = list(&saved, &Job::default()).unwrap_err();
            assert!(error.is::<PasswordRequired>(), "{error:#}");
            assert_eq!(unpacked(&saved, &job)?, unpacked(&archive, &job)?);
        }
        Ok(())
    }

    #[test]
    fn too_little_space_and_a_changed_archive_stop_before_any_work() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("Letters.zip");
        create(&archive, &[letters(dir.path())?], &Job::default())?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        let real = std::mem::replace(&mut app.rows[0].size, 1 << 60);
        check(&mut app, &ctx);
        assert!(app.repack.result.is_none());
        let output = settled(&mut app, &ctx);
        visible_label(&output, "There is not enough free space.");
        assert!(shown(&output, &size(1 << 60)));
        app.rows[0].size = real;
        fs::write(&archive, b"another file")?;
        click(&mut app, &ctx, "Check savings");
        finish(&mut app, &ctx);
        let output = settled(&mut app, &ctx);
        visible_label(&output, "The archive could not be repacked");
        assert!(shown(&output, "Letters.zip has changed"));
        click(&mut app, &ctx, "Cancel");
        assert!(app.browser_ready());
        Ok(())
    }

    #[test]
    fn a_damaged_archive_gives_the_reason_and_no_result() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("old.rar");
        let mut bytes = RAR.to_vec();
        let at = bytes
            .windows(7)
            .position(|part| part == b"content")
            .unwrap();
        bytes[at] ^= 1;
        fs::write(&archive, &bytes)?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        check(&mut app, &ctx);
        assert!(app.repack.result.is_none() && app.error.is_none());
        visible_label(
            &settled(&mut app, &ctx),
            "The archive could not be repacked",
        );
        assert_eq!(fs::read(&archive)?, bytes);
        Ok(())
    }

    #[test]
    fn links_are_left_out_only_after_asking() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("linked.tar");
        let mut tar = member("real.txt", b'0', "", b"content");
        tar.extend(member("alias.txt", b'2', "real.txt", b""));
        tar.extend([0; 1024]);
        fs::write(&archive, tar)?;
        let ctx = Context::default();
        let mut app = open(&ctx, &archive);
        check(&mut app, &ctx);
        assert!(app.repack.result.is_none());
        visible_label(&settled(&mut app, &ctx), "This archive contains links");
        click(&mut app, &ctx, "Leave links out");
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "1 link skipped");
        visible_label(&settled(&mut app, &ctx), "alias.txt");
        click(&mut app, &ctx, "Close");
        assert!(app.repack.result.is_some(), "the result comes back");
        Ok(())
    }

    #[test]
    fn packages_and_empty_archives_have_no_button() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let empty = dir.path().join("empty.zip");
        fs::write(&empty, [b"PK\x05\x06".as_slice(), &[0; 18]].concat())?;
        let archive = dir.path().join("Letters.tar");
        create(&archive, &[letters(dir.path())?], &Job::default())?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        assert!(!shown(&settled(&mut app, &ctx), "Repack…"));
        app = open(&ctx, &empty);
        assert!(!shown(&settled(&mut app, &ctx), "Repack…"));
        app = open(&ctx, &archive);
        for (name, offered) in [
            ("app.JAR", false),
            ("app.apk", false),
            ("comic.cbr", false),
            ("photos.zip", true),
            ("photos.cab", true),
            ("photos.tar.gz", true),
        ] {
            app.archive = Some(name.into());
            assert_eq!(
                shown(&settled(&mut app, &ctx), "Repack…"),
                offered,
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    fn suggested_names_are_free() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("photos.tar.gz");
        for name in [
            "photos.qfold",
            "photos - repacked.qfold",
            "photos - repacked (2).qfold",
        ] {
            assert_eq!(suggested(&archive, Format::Qf), name);
            fs::write(dir.path().join(name), [])?;
        }
        assert_eq!(suggested(&archive, Format::Seven), "photos.7z");
        Ok(())
    }

    #[test]
    fn both_windows_fit_the_smallest_size_in_all_languages() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("Letters.zip");
        create(&archive, &[letters(dir.path())?], &Job::default())?;
        for code in ["en", "ar", "es", "fr", "de"] {
            for dark in [false, true] {
                let ctx = Context::default();
                let mut app = open(&ctx, &archive);
                app.dark = dark;
                theme::apply(&ctx, dark);
                locale::set_language(&ctx, code);
                click(&mut app, &ctx, tr(&ctx, "Repack…"));
                app.archive_protected = true;
                app.repack.notice = Some(Notice::Links);
                let output = settled(&mut app, &ctx);
                for label in ["Repack archive", "Leave links out", "Cancel"] {
                    visible_label(&output, tr(&ctx, label));
                }
                let error = "Reading Holiday/A folder with a rather long name/Photo 0001 from the beach.jpg: Invalid QFold record";
                app.repack.notice = Some(Notice::Failed(error.into()));
                let output = settled(&mut app, &ctx);
                assert_eq!(whole(&output, Palette::new(dark).amber), 2, "{code}");
                let window = ctx.memory(|m| m.area_rect("repack")).unwrap();
                assert!(ctx.content_rect().contains_rect(window), "{code}: {window}");
                app.repack.notice = None;
                assert!(!scroll_bar(&mut app, &ctx), "{code}");
                click(&mut app, &ctx, tr(&ctx, "Check savings"));
                finish(&mut app, &ctx);
                let output = settled(&mut app, &ctx);
                for label in ["Save as new archive…", "Discard", "Now", "New"] {
                    visible_label(&output, tr(&ctx, label));
                }
                assert!(!scroll_bar(&mut app, &ctx), "{code}");
                // More than fits must not look like the whole list.
                let result = app.repack.result.as_mut().and_then(Arc::get_mut).unwrap();
                result.lost = vec!["Comments".into(); 9];
                assert!(scroll_bar(&mut app, &ctx), "{code}");
            }
        }
        Ok(())
    }

    /// Texts of this color that are not cut off.
    fn whole(output: &FullOutput, color: Color32) -> usize {
        let texts = output.shapes.iter().filter(|shape| {
            matches!(&shape.shape, Shape::Text(text)
                if text.galley.job.sections[0].format.color == color
                    && shape.clip_rect.expand(1.).contains_rect(text.visual_bounding_rect()))
        });
        texts.count()
    }

    /// Whether a scroll bar is drawn whose handle stands out from the window.
    fn scroll_bar(app: &mut App, ctx: &Context) -> bool {
        settled(app, ctx); // It slides in.
        let output = settled(app, ctx);
        let ink = Palette::new(app.dark).ink;
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, Shape::Rect(bar)
                if (bar.rect.width() - 4.).abs() < 0.1 && bar.rect.height() > 12. && bar.fill == ink)
        })
    }

    fn member(name: &str, kind: u8, target: &str, data: &[u8]) -> Vec<u8> {
        let mut block = [0u8; 512];
        let mut put =
            |at: usize, text: &str| block[at..at + text.len()].copy_from_slice(text.as_bytes());
        put(0, name);
        put(100, "0000644\0");
        put(124, &format!("{:011o}\0", data.len()));
        put(136, "14524770400\0");
        put(148, "        ");
        put(157, target);
        put(257, "ustar\x0000");
        block[156] = kind;
        let sum: u32 = block.iter().map(|&b| u32::from(b)).sum();
        block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        let mut out = block.to_vec();
        out.extend(data);
        out.resize(out.len().next_multiple_of(512), 0);
        out
    }

    /// A RAR 5 archive that stores `sub/file` with the text `content`.
    const RAR: &[u8] = b"Rar!\x1a\x07\x01\x00\xc5\x1a32\x03\x01\x00\x00\xdf\xb3\xd5(\x15\x02\x02\x07\x04\x07 \xa90\xc5\xfe\x00\x00\x08sub/filecontent\x19\xb2:5\x03\x05\x00\x00";
}
