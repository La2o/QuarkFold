//! Creation receipts contain measurements only. Passwords and input lists
//! stay with the worker. Background receipts live in the queue's history.
use super::*;
use quarkfold_engine::{
    Preview, Summary,
    recovery::{self, RepairData},
};
use std::collections::VecDeque;

#[derive(Default)]
pub(crate) struct Completion {
    plans: VecDeque<(PathBuf, Preview)>,
    visible: Option<(PathBuf, Report)>,
    /// Why archives have no repair data, though it was asked for.
    unprotected: VecDeque<(PathBuf, String)>,
}

#[derive(Clone, Copy)]
pub(super) struct Report {
    actual: Summary,
    elapsed: Duration,
    estimate: Option<Preview>,
    passed: bool,
    repair: Option<Repaired>,
}

#[derive(Clone, Copy)]
enum Repaired {
    Saved(u64),
    Failed,
}

impl Completion {
    pub(crate) fn plan(&mut self, path: &Path, estimate: Option<Preview>) {
        // A cancelled job may leave an estimate behind. A fresh request
        // always replaces it, even when the user did not run Estimate.
        self.plans.retain(|(p, _)| p != path);
        if let Some(p) = estimate {
            self.plans.push_front((path.to_owned(), p));
            self.plans.truncate(50);
        }
    }

    pub(super) fn report(
        &mut self,
        path: &Path,
        actual: Summary,
        elapsed: Duration,
        job: &Job,
    ) -> Report {
        let estimate = self
            .plans
            .iter()
            .position(|(p, _)| p == path)
            .and_then(|index| self.plans.remove(index))
            .map(|(_, p)| p)
            .filter(|p| p.bytes == actual.bytes);
        self.unprotected.retain(|(p, _)| p != path);
        let repair = job.repair_data().map(|data| match data {
            RepairData::Saved(bytes) => Repaired::Saved(bytes),
            RepairData::Failed(reason) => {
                self.unprotected.push_front((path.to_owned(), reason));
                self.unprotected.truncate(50);
                Repaired::Failed
            }
        });
        Report {
            actual,
            elapsed,
            estimate,
            passed: false,
            repair,
        }
    }

    pub(crate) fn finished(&mut self, path: &Path, actual: Summary, elapsed: Duration, job: &Job) {
        let report = self.report(path, actual, elapsed, job);
        self.open(path.to_owned(), report);
    }

    pub(super) fn open(&mut self, path: PathBuf, report: Report) {
        self.visible = Some((path, report));
    }

    pub(crate) fn showing(&self) -> bool {
        self.visible.is_some()
    }
}

impl Report {
    pub(super) fn tested(&mut self, checked: Option<Summary>) {
        self.passed = checked == Some(self.actual);
    }

    fn details(&self, ui: &mut Ui, path: &Path, reason: Option<&str>, c: Palette) {
        let Summary { bytes, packed, .. } = self.actual;
        let (change, color) = if packed > bytes {
            ("Larger by", c.amber)
        } else {
            ("Space saved", c.green)
        };
        let difference = bytes.abs_diff(packed);
        let saved = if bytes == 0 {
            size(difference)
        } else {
            format!("{} · {}", size(difference), ratio(difference, bytes))
        };
        let speed = if self.elapsed.is_zero() {
            "—".into()
        } else {
            format!(
                "{:.2} MiB/s",
                bytes as f64 / 1048576. / self.elapsed.as_secs_f64()
            )
        };
        frame(c.paper, 12, c.line).show(ui, |ui| {
            rtl::columns(ui, 3, |cols| {
                for (col, (title, value, color)) in cols.iter_mut().zip([
                    ("Original size", size(bytes), c.ink),
                    (change, saved, color),
                    ("Speed", speed, c.ink),
                ]) {
                    col.colored_label(c.muted, tr(col.ctx(), title));
                    col.label(RichText::new(value).strong().color(color));
                }
            });
        });
        ui.add_space(8.);
        let elapsed = if self.elapsed.as_secs() >= 60 {
            crate::estimate::remaining(self.elapsed.as_secs())
        } else if self.elapsed.as_secs() == 0 {
            format!("{:.2} ms", self.elapsed.as_secs_f64() * 1000.)
        } else {
            format!("{:.2} s", self.elapsed.as_secs_f64())
        };
        Grid::new("creation-comparison")
            .spacing(vec2(22., 7.))
            .show(ui, |ui| {
                if self.estimate.is_some() {
                    ui.label("");
                    ui.colored_label(c.muted, tr(ui.ctx(), "Actual"));
                    ui.colored_label(c.muted, tr(ui.ctx(), "Estimate"));
                    ui.end_row();
                }
                ui.label(tr(ui.ctx(), "Archive size"));
                ui.strong(size(packed)).on_hover_text(format!("{packed} B"));
                if let Some(p) = self.estimate {
                    ui.colored_label(c.muted, range(p.packed, size));
                }
                ui.end_row();
                ui.label(tr(ui.ctx(), "Creation time"));
                ui.strong(elapsed);
                if let Some(p) = self.estimate {
                    ui.colored_label(c.muted, range(p.seconds, crate::estimate::remaining));
                }
                ui.end_row();
                if let Some(repair) = self.repair {
                    ui.label(tr(ui.ctx(), "Repair data"));
                    match repair {
                        Repaired::Saved(bytes) => ui
                            .strong(size(bytes))
                            .on_hover_text(filename(&recovery::beside(path))),
                        Repaired::Failed => ui.colored_label(c.amber, tr(ui.ctx(), "Not saved")),
                    };
                    ui.end_row();
                }
            });
        if let Some(reason) = reason {
            ui.add_space(4.);
            let text = messages::translate(ui.ctx(), reason);
            edit::note(ui, &text, 13., c.muted);
        }
        ui.add_space(8.);
        rtl::row(ui, |ui| {
            ui.colored_label(c.muted, tr(ui.ctx(), "Verification"));
            if self.passed {
                ui.colored_label(c.green, tr(ui.ctx(), "Test passed"));
            } else {
                ui.colored_label(c.amber, tr(ui.ctx(), "Not verified"));
            }
        });
    }
}

fn range((low, high): (u64, u64), format: fn(u64) -> String) -> String {
    let (low, high) = (format(low), format(high));
    if low == high {
        low
    } else {
        format!("{low} – {high}")
    }
}

impl App {
    pub(super) fn completion_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some((path, report)) = &self.completion.visible else {
            return;
        };
        enum Action {
            Close,
            Open,
            Test,
        }
        let response = dialog(ctx, "archive-created", c).show(ctx, |ui| {
            ui.set_width(520.);
            dialog_title(ui, Icon::Box, "Archive created", c);
            ui.add(Label::new(RichText::new(filename(path)).strong()).truncate())
                .on_hover_text(path.display().to_string());
            ui.add_space(8.);
            let reasons = &self.completion.unprotected;
            let reason = reasons.iter().find(|(p, _)| p == path);
            report.details(ui, path, reason.map(|(_, reason)| &**reason), c);
            let mut action = None;
            action_row(ui, |ui| {
                if primary(ui, "Close") {
                    action = Some(Action::Close);
                }
                if ui.button(tr(ctx, "Open folder")).clicked() {
                    action = Some(Action::Open);
                }
                if ui.button(tr(ctx, "Test archive")).clicked() {
                    action = Some(Action::Test);
                }
            });
            action
        });
        if response.inner.is_none() && !response.should_close() {
            return;
        }
        let (path, _) = self.completion.visible.take().unwrap();
        match response.inner {
            Some(Action::Test) => self.start(ctx, Task::Test(path)),
            Some(Action::Open) => {
                if let Err(err) = open_folder(&path) {
                    self.error = Some(err.to_string());
                }
            }
            _ => {}
        }
    }
}

fn open_folder(archive: &Path) -> std::io::Result<()> {
    // Only hand the containing directory to the system file manager.
    let mut folder = std::path::absolute(archive)?;
    if !folder.pop() || !folder.is_dir() {
        return Err(std::io::ErrorKind::NotADirectory.into());
    }
    #[cfg(windows)]
    let program =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?)
            .join("explorer.exe");
    #[cfg(target_os = "macos")]
    let program = "/usr/bin/open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    let mut child = std::process::Command::new(program).arg(folder).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMARY: Summary = Summary {
        count: 2,
        bytes: 8192,
        packed: 2048,
    };
    const PLAN: Preview = Preview {
        bytes: 8192,
        sampled: 4096,
        packed: (1024, 3072),
        seconds: (1, 2),
    };

    #[test]
    fn estimates_follow_destinations_and_tests_require_matching_results() {
        let mut completion = Completion::default();
        let path = Path::new("created.qfold");
        completion.plan(path, Some(PLAN));
        let other = completion.report(
            Path::new("other.zip"),
            SUMMARY,
            Duration::ZERO,
            &Job::default(),
        );
        assert!(other.estimate.is_none());
        let mut report = completion.report(path, SUMMARY, Duration::from_secs(1), &Job::default());
        assert!(report.estimate.is_some());
        assert!(!report.passed && !completion.showing());
        report.tested(Some(Summary {
            packed: 999,
            ..SUMMARY
        }));
        assert!(!report.passed);
        report.tested(Some(SUMMARY));
        assert!(report.passed);
        report.tested(None);
        assert!(!report.passed);
        completion.plan(path, Some(PLAN));
        completion.finished(
            path,
            Summary {
                bytes: 4096,
                ..SUMMARY
            },
            Duration::from_secs(1),
            &Job::default(),
        );
        assert!(completion.visible.unwrap().1.estimate.is_none());
    }

    #[test]
    fn creation_receipt_uses_final_file_length_before_an_explicit_test() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("notes.txt");
        let archive = temp.path().join("notes.zip");
        fs::write(&file, [42; 8192])?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(temp.path().to_owned()));
        app.preview = Some(PLAN);
        app.start(&ctx, Task::Create(vec![file], archive.clone()));
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while app.running.is_some() {
            anyhow::ensure!(std::time::Instant::now() < deadline, "creation timed out");
            std::thread::sleep(Duration::from_millis(2));
            app.poll(&ctx);
        }
        assert!(!app.browser_ready());
        let (path, report) = app.completion.visible.take().expect("missing receipt");
        assert_eq!(path, archive);
        assert_eq!(report.actual.packed, fs::metadata(&path)?.len());
        assert!(report.estimate.is_some());
        assert!(!report.passed && app.passed.is_none());
        Ok(())
    }

    #[test]
    fn the_receipt_says_what_became_of_the_repair_data() -> anyhow::Result<()> {
        use super::secret_tests::{settled, shown};
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("notes.txt");
        fs::write(&file, [42; 8192])?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(temp.path().to_owned()));
        for amount in [None, Some(recovery::Amount::Normal)] {
            let archive = temp.path().join(format!("{}.zip", amount.is_some()));
            let mut job = Job::default();
            job.options.repair = amount;
            let made = quarkfold_engine::create(&archive, std::slice::from_ref(&file), &job)?;
            app.completion
                .finished(&archive, made, Duration::ZERO, &job);
            let output = settled(&mut app, &ctx);
            assert_eq!(shown(&output, "Repair data"), amount.is_some());
            if amount.is_some() {
                let bytes = fs::metadata(recovery::beside(&archive))?.len();
                visible_label(&output, &size(bytes));
            }
        }
        // The report of a job in the background is opened later.
        let path = temp.path().join("true.zip");
        let mut report = app.completion.visible.take().unwrap().1;
        report.repair = Some(Repaired::Failed);
        let reason = (path.clone(), "The disk is full".to_owned());
        app.completion.unprotected.push_front(reason);
        app.completion.open(path, report);
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Not saved");
        assert!(shown(&output, "The disk is full"));
        Ok(())
    }

    #[test]
    fn summary_fits_the_minimum_window_in_both_themes() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let path = PathBuf::from("long-name".repeat(100));
        app.completion.plan(&path, Some(PLAN));
        app.completion
            .finished(&path, SUMMARY, Duration::from_millis(50), &Job::default());
        app.completion.visible.as_mut().unwrap().1.repair = Some(Repaired::Saved(3072));
        for dark in [false, true] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            let mut draw = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
            let _ = draw();
            let _ = draw();
            let output = draw();
            for label in [
                "Archive created",
                "Repair data",
                "3.0 KiB",
                "Actual",
                "Estimate",
                "2.0 KiB",
                "50.00 ms",
                "Not verified",
                "Open folder",
                "Test archive",
                "Close",
            ] {
                visible_label(&output, label);
            }
        }
    }
}
