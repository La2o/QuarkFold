//! Compare the engine's validated archive listings without extracting any files.
use super::*;
use quarkfold_engine::NameEncoding;
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
};

#[derive(Default)]
pub(crate) struct Compare {
    folder: Option<PathBuf>,
    paths: [Option<PathBuf>; 2],
    worker: Option<Worker>,
    result: Option<anyhow::Result<Report>>,
    /// The open archive and how its names were read.
    pub(super) names: Option<(PathBuf, NameEncoding)>,
}

struct Worker {
    /// One for each archive, because their names can differ in alphabet.
    jobs: Arc<[Job; 2]>,
    rx: mpsc::Receiver<anyhow::Result<Report>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs.iter().for_each(Job::cancel);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Folder,
    File(u64),
}

impl Item {
    fn describe(self, ctx: &Context) -> String {
        match self {
            Self::Folder => tr(ctx, "Folder").to_owned(),
            Self::File(n) if n < 1 << 20 => format!("{n} B"),
            Self::File(n) => size(n),
        }
    }
}

fn indexed(entry: Entry) -> (String, Item) {
    (
        entry.name,
        if entry.dir {
            Item::Folder
        } else {
            Item::File(entry.size)
        },
    )
}

struct Difference {
    path: String,
    before: Option<Item>,
    after: Option<Item>,
}

impl Difference {
    fn sizes(&self, ctx: &Context) -> String {
        match (self.before, self.after) {
            (Some(a), Some(b)) if a != b => {
                let (from, to) = (a.describe(ctx), b.describe(ctx));
                // Avoid showing a change as “1.0 MiB → 1.0 MiB” after rounding.
                if from == to
                    && let (Item::File(old), Item::File(new)) = (a, b)
                {
                    return format!("{old} B → {new} B");
                }
                format!("{from} → {to}")
            }
            (Some(a), _) | (_, Some(a)) => a.describe(ctx),
            _ => unreachable!(),
        }
    }
}

/// One button for each group of paths, with its size. Empty groups are disabled.
pub(super) fn tabs(
    ui: &mut Ui,
    groups: &[(&str, Color32)],
    counts: &[usize],
    selected: &mut usize,
) {
    ui.spacing_mut().button_padding = vec2(7., 5.);
    for (i, (&(label, color), &n)) in groups.iter().zip(counts).enumerate() {
        let text = format!("{}  {n}", tr(ui.ctx(), label));
        let active = n > 0 && i == *selected;
        let ink = if active { Color32::WHITE } else { color };
        let button = Button::new(RichText::new(text).color(ink)).selected(active);
        if ui.add_enabled(n > 0, button).clicked() {
            *selected = i;
        }
    }
}

#[derive(Default)]
struct Report {
    groups: [Vec<Difference>; 4],
    selected: usize,
}

impl Report {
    // A size match alone cannot prove that two files have the same contents.
    // Paths are case-sensitive and compared exactly, including their parents.
    fn read(earlier: &Path, later: &Path, jobs: &[Job; 2]) -> anyhow::Result<Self> {
        let left = quarkfold_engine::list(earlier, &jobs[0])?;
        let right = quarkfold_engine::list(later, &jobs[1])?;
        Self::compare(left, right, &jobs[1])
    }

    fn compare(left: Vec<Entry>, mut right: Vec<Entry>, job: &Job) -> anyhow::Result<Self> {
        anyhow::ensure!(!job.cancelled.load(Relaxed), "Cancelled");
        let mut left: BTreeMap<_, _> = left.into_iter().map(indexed).collect();
        anyhow::ensure!(!job.cancelled.load(Relaxed), "Cancelled");
        right.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        let mut report = Self::default();
        for (path, item) in right.into_iter().map(indexed) {
            anyhow::ensure!(!job.cancelled.load(Relaxed), "Cancelled");
            let before = left.remove(&path);
            let group = match before {
                None => 0,
                Some(previous) if previous != item => 1,
                Some(Item::Folder) => continue,
                Some(Item::File(_)) => 3,
            };
            report.groups[group].push(Difference {
                path,
                before,
                after: Some(item),
            });
        }
        for (path, item) in left {
            anyhow::ensure!(!job.cancelled.load(Relaxed), "Cancelled");
            report.groups[2].push(Difference {
                path,
                before: Some(item),
                after: None,
            });
        }
        report.selected = report
            .groups
            .iter()
            .position(|group| !group.is_empty())
            .unwrap_or(0);
        Ok(report)
    }

    fn show(&mut self, ui: &mut Ui, c: Palette) {
        let categories = [
            ("Added", c.green),
            ("Changed", c.blue),
            ("Removed", c.amber),
            ("Unverified", c.muted),
        ];
        rtl::wrapped(ui, |ui| {
            let counts = self.groups.each_ref().map(Vec::len);
            tabs(ui, &categories, &counts, &mut self.selected);
        });
        if self.groups[..3].iter().all(Vec::is_empty) {
            ui.label(tr(ui.ctx(), "No differences in names, types or sizes."));
        }
        let rows = &self.groups[self.selected];
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 20.;
            ScrollArea::vertical()
                .id_salt(("backup-differences", self.selected))
                .max_height(125.)
                .show_rows(ui, 20., rows.len(), |ui, range| {
                    for i in range {
                        let row = &rows[i];
                        rtl::row(ui, |ui| {
                            let sizes = row.sizes(ui.ctx());
                            let available = ui.available_width();
                            ui.add_sized(
                                [available - 225., 20.],
                                Label::new(row.path.as_str())
                                    .truncate()
                                    .halign(Flow::new(ui.ctx()).align().x()),
                            )
                            .on_hover_text(row.path.as_str());
                            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                                let response = ui.add(
                                    Label::new(RichText::new(sizes).color(c.muted)).truncate(),
                                );
                                if let (Some(Item::File(a)), Some(Item::File(b))) =
                                    (row.before, row.after)
                                {
                                    response.on_hover_text(format!("{a} B → {b} B"));
                                }
                            });
                        });
                    }
                });
        });
    }
}

impl Compare {
    pub(crate) fn open(&mut self, folder: &Path, first: Option<PathBuf>) {
        *self = Self {
            folder: Some(folder.to_owned()),
            paths: [first, None],
            ..Default::default()
        };
    }

    pub(crate) fn is_open(&self) -> bool {
        self.folder.is_some()
    }

    fn start(&mut self, ctx: &Context, earlier: PathBuf, later: PathBuf) {
        self.result = None;
        let (tx, rx) = mpsc::channel();
        let jobs = [&earlier, &later].map(|path| {
            let mut job = Job::default();
            if let Some((archive, names)) = &self.names
                && archive == path
            {
                job.options.names = *names;
            }
            job
        });
        let jobs = Arc::new(jobs);
        let active = Arc::clone(&jobs);
        let wake = ctx.clone();
        let thread = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(Report::read(&earlier, &later, &active));
            wake.request_repaint();
        });
        match thread {
            Ok(_) => self.worker = Some(Worker { jobs, rx }),
            Err(error) => self.result = Some(Err(error.into())),
        }
    }

    fn poll(&mut self) {
        let Some(worker) = &self.worker else { return };
        self.result = Some(match worker.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Comparison stopped")),
        });
        self.worker = None;
    }

    fn choose(&mut self, ui: &mut Ui, folder: &Path) {
        rtl::columns(ui, 2, |cols| {
            for (i, key) in ["Earlier archive", "Later archive"].into_iter().enumerate() {
                let col = &mut cols[i];
                let title = tr(col.ctx(), key);
                col.strong(title);
                let path = self.paths[i].as_deref();
                let label = path
                    .map(filename)
                    .unwrap_or_else(|| tr(col.ctx(), "Choose archive…").to_owned());
                let mut button =
                    col.add_sized([col.available_width(), 32.], Button::new(label).truncate());
                if let Some(p) = path {
                    button = button.on_hover_text(p.display().to_string());
                }
                if button.clicked()
                    && let Some(p) = FileDialog::new()
                        .set_title(locale::native(col.ctx(), key))
                        .set_directory(path.and_then(Path::parent).unwrap_or(folder))
                        .pick_file()
                {
                    if let Some(parent) = p.parent() {
                        self.folder = Some(parent.to_owned());
                    }
                    self.paths[i] = Some(p);
                    self.result = None;
                }
            }
        });
    }

    pub(crate) fn show(&mut self, ctx: &Context, c: Palette) {
        self.poll();
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let busy = self.worker.is_some();
        let mut close = false;
        let response = dialog(ctx, "backup-compare", c).show(ctx, |ui| {
            ui.set_width(615.);
            dialog_title(ui, Icon::Parts, "Compare backups", c);
            ui.add_enabled_ui(!busy, |ui| self.choose(ui, &folder));
            ui.add_space(5.);
            let notice = tr(
                ctx,
                "Only names, types and sizes are compared. Changes within same-size files may go undetected.",
            );
            ui.colored_label(c.muted, notice);
            ui.add_space(5.);
            let ready = self.paths.iter().all(Option::is_some);
            let same = ready && self.paths[0] == self.paths[1];
            if same {
                ui.colored_label(c.amber, tr(ctx, "Choose two different archives."));
            } else if busy {
                rtl::row(ui, |ui| {
                    ui.spinner();
                    ui.label(tr(ctx, "Comparing backups…"));
                });
                ctx.request_repaint_after(Duration::from_millis(120));
            } else if let Some(result) = &mut self.result {
                match result {
                    Ok(report) => report.show(ui, c),
                    Err(e) => {
                        let msg = if e.is::<quarkfold_engine::PasswordRequired>()
                            || e.is::<quarkfold_engine::PasswordRejected>()
                        {
                            tr(ctx, "Comparison requires two archives that open without a password.")
                                .to_owned()
                        } else {
                            let error = messages::translate(ctx, &format!("{e:#}"));
                            let heading = tr(ctx, "Comparison stopped");
                            if locale::rtl(ctx) {
                                format!("{error} · {heading}")
                            } else {
                                format!("{heading} · {error}")
                            }
                        };
                        let line = rtl::short(ui, &msg, TextStyle::Body.resolve(ui.style()));
                        ui.add(Label::new(RichText::new(line).color(c.amber)).truncate())
                            .on_hover_text(msg);
                    }
                }
            }
            action_row(ui, |ui| {
                if ui.add_enabled_ui(ready && !same && !busy, |ui| primary(ui, "Compare")).inner
                    && let [Some(a), Some(b)] = self.paths.clone()
                {
                    self.start(ctx, a, b);
                }
                if ui.add_enabled(ready && !busy, Button::new(tr(ctx, "Swap"))).clicked() {
                    self.paths.swap(0, 1);
                    self.result = None;
                }
                close = ui.button(tr(ctx, if busy { "Cancel" } else { "Close" })).clicked();
            });
        });
        if close || response.should_close() {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, size: u64, dir: bool) -> Entry {
        Entry {
            name: path.to_owned(),
            size,
            dir,
        }
    }

    #[test]
    fn distinguishes_names_types_and_sizes_but_not_same_size_edits() {
        let earlier = vec![
            entry("old/doc.txt", 20, false),
            entry("doc.txt", 99, false),
            entry("folder", 0, true),
            entry("empty", 0, true),
            entry("img.jpg", 500, false),
        ];
        let later = vec![
            entry("folder", 0, true),
            entry("new/doc.txt", 20, false),
            entry("img.jpg", 500, false),
            entry("empty", 0, false),
            entry("doc.txt", 100, false),
        ];
        let report = Report::compare(earlier, later, &Job::default()).unwrap();
        let [added, changed, removed, unverified] = report.groups;
        assert_eq!(
            (added.len(), changed.len(), removed.len(), unverified.len()),
            (1, 2, 1, 1)
        );
        assert_eq!(added[0].path, "new/doc.txt");
        assert_eq!(changed[0].path, "doc.txt");
        assert_eq!(changed[0].before, Some(Item::File(99)));
        assert_eq!(changed[0].after, Some(Item::File(100)));
        assert_eq!(changed[1].before, Some(Item::Folder));
        assert_eq!(changed[1].after, Some(Item::File(0)));
        assert_eq!(removed[0].path, "old/doc.txt");
        assert_eq!(unverified[0].path, "img.jpg");
    }

    #[test]
    fn one_byte_difference_survives_size_rounding() {
        let row = Difference {
            path: "example".into(),
            before: Some(Item::File(1 << 20)),
            after: Some(Item::File((1 << 20) + 1)),
        };
        assert_eq!(row.sizes(&Context::default()), "1048576 B → 1048577 B");
    }

    #[test]
    fn same_size_files_are_unverified_even_when_nothing_else_changed() {
        let files = vec![entry("data.bin", 42, false)];
        let report = Report::compare(files.clone(), files.clone(), &Job::default()).unwrap();
        assert_eq!(report.selected, 3);
        assert_eq!(report.groups[3].len(), 1);
        let job = Job::default();
        job.cancel();
        assert!(Report::compare(files, vec![], &job).is_err());
    }

    #[test]
    fn the_chosen_alphabet_is_for_the_open_archive_only() -> anyhow::Result<()> {
        use super::super::secret_tests::{click, finish};
        const DOS: NameEncoding = NameEncoding::Fixed("cp866");
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("letter.txt");
        fs::write(&file, "words")?;
        let [archive, other] = ["open.zip", "other.zip"].map(|name| dir.path().join(name));
        quarkfold_engine::create(&archive, &[file], &Job::default())?;
        fs::copy(&archive, &other)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        app.names.chosen = DOS;
        // The link in the side panel is out of sight in the smallest window.
        let mut draw = |events| {
            let mut input = compact_input(1.);
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.)));
            input.events = events;
            ctx.run(input, |ctx| app.panels(ctx))
        };
        draw(vec![]);
        let output = draw(vec![]);
        let link = output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.text() == "Compare backups" => {
                Some(t.galley.rect.translate(t.pos.to_vec2()).center())
            }
            _ => None,
        });
        let pos = link.expect("no link for the comparison");
        for pressed in [true, false] {
            draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        assert_eq!(app.compare.paths[0].as_ref(), Some(&archive));
        app.compare.paths[1] = Some(other);
        for expected in [[DOS, NameEncoding::Auto], [NameEncoding::Auto, DOS]] {
            click(&mut app, &ctx, "Compare");
            let worker = app.compare.worker.take().expect("comparison started");
            assert_eq!(
                worker.jobs.each_ref().map(|job| job.options.names),
                expected
            );
            app.compare.paths.swap(0, 1);
        }
        Ok(())
    }

    #[test]
    fn a_long_error_keeps_its_heading_in_arabic() {
        let ctx = Context::default();
        locale::initialize(&ctx);
        locale::set_arabic(&ctx, true);
        let mut compare = Compare::default();
        compare.open(Path::new("."), Some("a.zip".into()));
        compare.paths[1] = Some("b.zip".into());
        compare.result = Some(Err(anyhow::anyhow!(
            "Cannot read {}",
            "long name ".repeat(9)
        )));
        let mut render = || {
            ctx.run(compact_input(1.), |ctx| {
                compare.show(ctx, Palette::new(false))
            })
        };
        let _ = render();
        let _ = render();
        assert!(rtl::shows_start(&render(), tr(&ctx, "Comparison stopped")));
    }

    #[test]
    fn large_comparison_keeps_actions_visible_on_compact_windows() {
        for dark in [false, true] {
            let ctx = Context::default();
            theme::apply(&ctx, dark);
            let mut compare = Compare::default();
            compare.open(Path::new("."), Some("before.zip".into()));
            compare.paths[1] = Some("after.zip".into());
            let files = (0..1000)
                .map(|i| entry(&format!("folder/{i}"), 200, false))
                .collect();
            compare.result = Some(Report::compare(vec![], files, &Job::default()));
            for _ in 0..3 {
                let _ = ctx.run(compact_input(1.), |ctx| {
                    compare.show(ctx, Palette::new(dark))
                });
            }
            let out = ctx.run(compact_input(1.), |ctx| {
                compare.show(ctx, Palette::new(dark))
            });
            for label in ["Compare backups", "Compare", "Close"] {
                visible_label(&out, label);
            }
        }
    }
}
