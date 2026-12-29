//! Session-only queue for archive creation. Waiting jobs keep paths and
//! settings, never passwords. The foreground browser remains independent.
use super::completion::Report;
use super::*;
use std::{collections::VecDeque, sync::atomic::Ordering::Relaxed};

struct Waiting {
    inputs: Vec<PathBuf>,
    path: PathBuf,
    job: Job,
    protected: bool,
}

enum Outcome {
    Created,
    Cancelled,
    Failed,
}
// Do not retain a finished Job. It may still hold a password and stale counters.
struct Retry {
    inputs: Vec<PathBuf>,
    options: quarkfold_engine::Options,
    checkpoint: Option<PathBuf>,
    protected: bool,
}
struct Record {
    retry: Option<Retry>,
    report: Option<Report>,
    path: PathBuf,
    outcome: Outcome,
    detail: String,
}

#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Hidden,
    Jobs,
    Details,
}

#[derive(Default, PartialEq)]
enum Close {
    #[default]
    Open,
    Confirming,
    Cancelling,
}

#[derive(Default)]
pub(crate) struct Queue {
    pub(super) active: Option<Running>,
    waiting: VecDeque<Waiting>,
    history: VecDeque<Record>,
    page: Page,
    pub(super) prompting: bool,
    close: Close,
    hold: bool,
}

impl Queue {
    pub(crate) fn showing(&self) -> bool {
        self.page != Page::Hidden || self.close != Close::Open
    }

    pub(crate) fn busy(&self) -> bool {
        self.active.is_some() || !self.waiting.is_empty() || self.prompting
    }

    pub(super) fn reserved(&self, path: &Path) -> bool {
        let same = |other: &Path| {
            if cfg!(windows) {
                path.as_os_str().eq_ignore_ascii_case(other.as_os_str())
            } else {
                path == other
            }
        };
        self.active
            .as_ref()
            .and_then(|r| r.archive.as_deref())
            .is_some_and(same)
            || self.waiting.iter().any(|w| same(&w.path))
    }

    pub(crate) fn enqueue(
        &mut self,
        inputs: Vec<PathBuf>,
        path: PathBuf,
        job: Job,
        protected: bool,
    ) -> Result<(), String> {
        debug_assert!(!job.has_password());
        if self.reserved(&path) {
            return Err(format!(
                "Already creating {}. Choose a different destination.",
                path.display()
            ));
        }
        self.waiting.push_back(Waiting {
            inputs,
            path,
            job,
            protected,
        });
        Ok(())
    }

    fn record(&mut self, path: PathBuf, outcome: Outcome, detail: String) {
        self.history.push_front(Record {
            path,
            outcome,
            detail,
            retry: None,
            report: None,
        });
        self.history.truncate(50);
    }

    pub(crate) fn record_attempt(&mut self, r: Running, reason: String) {
        let path = r.archive.expect("creation has a destination");
        let cancelled = r.job.cancelled.load(Relaxed);
        let (outcome, detail) = if cancelled {
            (Outcome::Cancelled, "Creation cancelled".to_string())
        } else {
            (Outcome::Failed, reason)
        };
        self.record(path, outcome, detail);
        self.history[0].retry = Some(Retry {
            inputs: r.creation_inputs,
            options: r.job.options,
            checkpoint: r.job.checkpoint_path().map(Path::to_owned),
            protected: r.job.has_password(),
        });
    }

    fn retry(&mut self, index: usize) -> anyhow::Result<()> {
        let record = &self.history[index];
        let retry = record
            .retry
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Already retried"))?;
        let path = record.path.clone();
        anyhow::ensure!(!self.reserved(&path), "Already creating {}", path.display());
        anyhow::ensure!(
            !path.try_exists()?,
            "{} already exists. Move it or use Add to choose a new name.",
            path.display()
        );
        let mut job = Job::default();
        job.track_items();
        job.wait_for_space();
        job.options = retry.options;
        if let Some(cache) = &retry.checkpoint {
            job.use_checkpoints(cache)?;
        }
        let retry = self.history[index].retry.take().unwrap();
        self.waiting.push_back(Waiting {
            inputs: retry.inputs,
            path,
            job,
            protected: retry.protected,
        });
        Ok(())
    }

    fn cancel_waiting(&mut self, index: usize) {
        if let Some(item) = self.waiting.remove(index) {
            self.record(
                item.path,
                Outcome::Cancelled,
                "Removed before starting".into(),
            );
        }
    }

    /// The password of a new archive was entered. Only a group of archives may
    /// keep it, for its other members. Waiting jobs have none.
    pub(super) fn password_entered(&mut self, _: &Task, _: &Zeroizing<String>) {}

    pub(super) fn cancel_prompt(&mut self, task: Task) {
        self.prompting = false;
        if let Task::Create(_, path) = task {
            self.record(path, Outcome::Cancelled, "Password prompt cancelled".into());
        }
    }

    pub(crate) fn testing(&mut self, path: &Path) {
        // A failed or cancelled re-test must not leave a previous success
        // visible. Paths can be reused during the same session.
        for record in self.history.iter_mut().filter(|r| r.path == path) {
            if let Some(report) = &mut record.report {
                report.tested(None);
            }
        }
    }

    pub(crate) fn tested(&mut self, path: &Path, summary: quarkfold_engine::Summary) {
        if let Some(report) = self
            .history
            .iter_mut()
            .find(|record| record.path == path)
            .and_then(|record| record.report.as_mut())
        {
            report.tested(Some(summary));
        }
    }

    fn finish(&mut self, ctx: &Context, completion: &mut Completion) -> Option<PathBuf> {
        let r = self.active.as_ref()?;
        let result = match r.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
                return None;
            }
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Archive worker stopped")),
            Ok(result) => result,
        };
        let r = self.active.take()?;
        let elapsed = r.elapsed();
        if self.page == Page::Details {
            self.page = Page::Jobs;
        }
        let reason = match result {
            Ok(Done::Created(path, s)) => {
                let stats = format!(
                    "{} to {}   ·   Ratio {}   ·   {:.2} s",
                    size(s.bytes),
                    size(s.packed),
                    ratio(s.packed, s.bytes),
                    elapsed.as_secs_f32()
                );
                let skipped = r.job.skipped_links();
                let detail = if skipped.is_empty() {
                    stats
                } else {
                    // Keep background history bounded even on very large trees.
                    let mut report = format!("Skipped {} links · {stats}", skipped.len());
                    for path in skipped.iter().take(20) {
                        report.push('\n');
                        report.push_str(&path.to_string_lossy());
                    }
                    if skipped.len() > 20 {
                        report.push('\n');
                        report.push_str("Showing the first 20 skipped links.");
                    }
                    report
                };
                self.record(path.clone(), Outcome::Created, detail);
                self.history[0].report = Some(completion.report(&path, s, elapsed, &r.job));
                return Some(path);
            }
            Err(e) => format!("{e:#}"),
            _ => "Unexpected archive result".into(),
        };
        self.record_attempt(r, reason);
        None
    }

    pub(super) fn panel(&mut self, ctx: &Context, c: Palette) {
        if !self.busy() && self.history.is_empty() {
            return;
        }
        TopBottomPanel::bottom("creation-status")
            .show_separator_line(false)
            .exact_height(46.)
            .frame(frame(c.surface, 7, c.line))
            .show(ctx, |ui| {
                rtl::centered(ui, |ui| {
                    let waiting = self.waiting.len();
                    let title = if waiting == 0 {
                        tr(ctx, "Jobs").to_owned()
                    } else {
                        locale::render(ctx, "Jobs   ·   {0} waiting", &[&waiting.to_string()])
                    };
                    if ui.button(title).clicked() {
                        self.page = Page::Jobs;
                    }
                    if let Some(r) = &mut self.active {
                        let paused = r.job.is_paused();
                        let cancelling = r.job.cancelled.load(Relaxed);
                        let color = if paused || cancelling {
                            c.amber
                        } else {
                            c.blue
                        };
                        let total = r.job.total.load(Relaxed);
                        let done = r.job.done.load(Relaxed);
                        // Sample even while the dashboard is closed, so opening it
                        // mid-job doesn't restart the estimate.
                        let p = r.job.progress().unwrap_or_default();
                        let (processed, length) = p.stream.unwrap_or((done, total));
                        r.estimate
                            .observe(p.phase, p.format, length, processed, r.elapsed());
                        let phase = if cancelling {
                            "Cancelling…"
                        } else if paused {
                            "Paused"
                        } else {
                            "Creating"
                        };
                        ui.colored_label(color, tr(ctx, phase));
                        let name = r.archive.as_deref().map(filename).unwrap_or_default();
                        let width = (ui.available_width() - 475.).max(64.);
                        ui.allocate_ui(vec2(width, 24.), |ui| {
                            ui.add(Label::new(&name).truncate()).on_hover_text(&name);
                        });
                        let fraction = if total == 0 {
                            0.
                        } else {
                            (done as f32 / total as f32).min(1.)
                        };
                        ui.add(
                            ProgressBar::new(fraction)
                                .desired_width(102.)
                                .desired_height(7.)
                                .fill(color),
                        );
                        ui.label(if total == 0 {
                            "—".to_owned()
                        } else {
                            format!("{}%", (fraction * 100.) as u32)
                        });
                        ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                            if ui.button(tr(ui.ctx(), "Details")).clicked() {
                                self.page = Page::Details;
                            }
                            pause_button(ui, r);
                            compact::toggle(ui, r);
                        });
                    } else if self.hold && waiting != 0 {
                        ui.colored_label(c.amber, tr(ui.ctx(), "Queue paused"));
                        if self.page == Page::Hidden
                            && ui.button(tr(ui.ctx(), "Resume queue")).clicked()
                        {
                            self.hold = false;
                            ctx.request_repaint();
                        }
                    } else if self.prompting || waiting != 0 {
                        ui.colored_label(c.amber, tr(ui.ctx(), "Waiting to start"));
                    } else if let Some(last) = self.history.front() {
                        let (label, color) = last.outcome.label(c);
                        ui.colored_label(color, tr(ui.ctx(), label));
                        let detail = messages::translate(ctx, &last.detail);
                        let line = detail.replace('\n', " ");
                        ui.add(
                            Label::new(format!("{}   ·   {line}", filename(&last.path))).truncate(),
                        )
                        .on_hover_text(detail);
                    }
                });
            });
        if let Some(r) = &mut self.active {
            compact::show(ctx, r, c);
        }
    }
}

fn dashboard(ui: &mut Ui, r: &mut Running, c: Palette) -> bool {
    let p = r.job.progress().unwrap_or_default();
    let (done, total) = p
        .stream
        .unwrap_or_else(|| (r.job.done.load(Relaxed), r.job.total.load(Relaxed)));
    let paused = r.job.is_paused();
    let cancelling = r.job.cancelled.load(Relaxed);
    let color = if paused || cancelling {
        c.amber
    } else {
        c.blue
    };
    let fraction = if total == 0 {
        0.
    } else {
        (done as f64 / total as f64).min(1.)
    };
    let elapsed = r.elapsed();
    let estimate = r.estimate.observe(p.phase, p.format, total, done, elapsed);
    let (speed, left) = compact::metrics(ui.ctx(), paused || cancelling, done, total, estimate);
    let mut details = false;
    Frame::new()
        .inner_margin(12)
        .fill(c.paper)
        .corner_radius(9.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            rtl::row(ui, |ui| {
                let state = if cancelling {
                    "Cancelling…"
                } else if paused {
                    "Paused"
                } else if p.phase.is_empty() {
                    "Starting…"
                } else {
                    p.phase
                };
                ui.colored_label(color, tr(ui.ctx(), state));
                if let Some(path) = &r.archive {
                    ui.add(Label::new(RichText::new(filename(path)).strong()).truncate())
                        .on_hover_text(path.display().to_string());
                }
            });
            ui.add(
                ProgressBar::new(fraction as f32)
                    .desired_height(7.)
                    .fill(color),
            );
            disk::space_wait(ui, &r.job, c);
            rtl::columns(ui, 4, |cols| {
                let percent = if total == 0 {
                    "—".to_string()
                } else {
                    format!("{}%", (fraction * 100.).floor() as u32)
                };
                for (col, (title, value, ink)) in cols.iter_mut().zip([
                    ("Processed", percent, c.ink),
                    ("Speed", speed, c.ink),
                    ("Phase ETA", left, color),
                    (
                        "Elapsed",
                        crate::estimate::remaining(elapsed.as_secs()),
                        c.ink,
                    ),
                ]) {
                    col.label(RichText::new(tr(col.ctx(), title)).size(12.).color(c.muted));
                    col.add(
                        Label::new(RichText::new(&value).size(15.).strong().color(ink)).truncate(),
                    )
                    .on_hover_text(value);
                }
            });
            ui.add_space(4.);
            rtl::row(ui, |ui| {
                pause_button(ui, r);
                if ui
                    .add_enabled(!cancelling, Button::new(tr(ui.ctx(), "Cancel")))
                    .clicked()
                {
                    r.job.cancel();
                }
                details = ui.button(tr(ui.ctx(), "Details")).clicked();
                compact::toggle(ui, r);
                let info = if total == 0 {
                    size(done)
                } else {
                    locale::render(ui.ctx(), "{0} of {1}", &[&size(done), &size(total)])
                };
                let info = if let Some((_, name)) = p.active.first() {
                    format!("{info}   ·   {name}")
                } else {
                    info
                };
                ui.add(Label::new(RichText::new(&info).size(13.).color(c.muted)).truncate())
                    .on_hover_text(info);
            });
        });
    details
}

pub(super) fn pause_button(ui: &mut Ui, r: &mut Running) {
    let title = if r.job.is_paused() { "Resume" } else { "Pause" };
    if ui
        .add_enabled(
            !r.job.cancelled.load(Relaxed),
            Button::new(tr(ui.ctx(), title)),
        )
        .on_hover_text(tr(
            ui.ctx(),
            "Pause at the next processing boundary. Keep the app open to resume.",
        ))
        .clicked()
    {
        r.toggle_pause();
        ui.ctx().request_repaint();
    }
}

impl Outcome {
    fn label(&self, c: Palette) -> (&'static str, Color32) {
        match self {
            Self::Created => ("Created", c.green),
            Self::Cancelled => ("Cancelled", c.muted),
            Self::Failed => ("Failed", c.amber),
        }
    }
}

impl App {
    // Check the window request *before* polling. Otherwise a waiting job
    // can start on the frame that opened the close confirmation.
    pub(crate) fn update_jobs(&mut self, ctx: &Context) -> bool {
        if self.queue.close == Close::Cancelling {
            for slot in [&mut self.running, &mut self.queue.active] {
                if let Some(r) = slot
                    && !matches!(r.rx.try_recv(), Err(TryRecvError::Empty))
                {
                    *slot = None;
                }
            }
            if self.running.is_none() && self.queue.active.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                if ctx.input(|i| i.viewport().close_requested()) {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                let c = Palette::new(self.dark);
                dialog(ctx, "closing", c).show(ctx, |ui| {
                    rtl::row(ui, |ui| {
                        ui.spinner();
                        ui.label(tr(ui.ctx(), "Stopping work and cleaning up…"));
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return true;
        }
        if (self.queue.busy() || self.running.is_some())
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.queue.close = Close::Confirming;
        }
        self.poll(ctx);
        self.recycle_poll(ctx);
        self.drag_poll(ctx);
        false
    }

    fn cancel_all(&mut self) {
        self.queue.close = Close::Cancelling;
        self.queue.waiting.clear();
        self.queue.prompting = false;
        self.password_prompt = None;
        self.secret = None;
        self.unsaved = None;
        self.leave_undo();
        self.batch.close();
        self.update.close();
        self.repack.close();
        self.member_preview.close();
        self.here.close();
        self.repair.close();
        self.recycle.close();
        self.vault.close();
        self.checksums.close();
        self.find.reset();
        self.drag.close();
        for r in self.running.iter().chain(&self.queue.active) {
            r.job.cancel();
        }
    }

    // Some native exits bypass the close-request event. Signal both
    // workers before waiting for either to drop its temporary files.
    pub(crate) fn shutdown(&mut self) {
        self.cancel_all();
        for r in self
            .running
            .take()
            .into_iter()
            .chain(self.queue.active.take())
        {
            let _ = r.rx.recv();
        }
    }

    pub(super) fn close_dialog(&mut self, ctx: &Context, c: Palette) -> bool {
        if self.queue.close != Close::Confirming {
            return false;
        }
        let response = dialog(ctx, "close-background-jobs", c).show(ctx, |ui| {
            ui.set_width(404.);
            dialog_title(ui, Icon::Box, "Close QuarkFold?", c);
            ui.label(tr(ui.ctx(),"Closing the app cancels work in progress and discards the waiting list. Completed archives stay on disk."));
            action_row(ui, |ui| {
                if primary(ui, "Keep open") {
                    self.queue.close = Close::Open;
                }
                if ui.button(tr(ui.ctx(),"Cancel jobs and exit")).clicked() {
                    self.cancel_all();
                    ctx.request_repaint();
                }
            });
        });
        if response.should_close() && self.queue.close == Close::Confirming {
            self.queue.close = Close::Open;
        }
        true
    }

    pub(crate) fn poll_queue(&mut self, ctx: &Context) {
        if let Some(path) = self.queue.finish(ctx, &mut self.completion) {
            self.remember(&path);
        }
        if self.queue.waiting.is_empty() {
            self.queue.hold = false;
        }
        if self.queue.active.is_some()
            || self.queue.hold
            || self.queue.prompting
            || self.queue.waiting.is_empty()
            || self.queue.close != Close::Open
        {
            return;
        }
        if self.queue.waiting[0].protected && !self.browser_ready() {
            return;
        }
        let item = self.queue.waiting.pop_front().unwrap();
        let task = Task::Create(item.inputs, item.path);
        let job = item.job;
        if item.protected {
            self.queue.prompting = true;
            self.password_prompt = Some(PasswordPrompt::new(task, job, false));
        } else {
            self.queue.active = Some(Running::start(ctx, task, job));
        }
        ctx.request_repaint();
    }

    pub(super) fn queue_dialog(&mut self, ctx: &Context, c: Palette) {
        let q = &mut self.queue;
        if q.page == Page::Details
            && let Some(r) = &mut q.active
        {
            let response = dialog(ctx, "background-detail", c)
                .show(ctx, |ui| progress(ui, r, c, "Back to jobs"));
            if response.inner || response.should_close() {
                q.page = Page::Jobs;
            }
            return;
        }
        let mut reveal = None;
        let mut summary = None;
        let mut retry = None;
        let response = dialog(ctx, "background-jobs", c).show(ctx, |ui| {
            ui.set_width(572.);
            rtl::row(ui, |ui| {
                dialog_title(ui, Icon::Box, "Archive queue", c);
                ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                    if !q.waiting.is_empty() {
                        let label = if q.hold { "Resume queue" } else { "Hold next jobs" };
                        if ui.button(tr(ui.ctx(),label)).on_hover_text(tr(ui.ctx(), "Let the current archive finish and hold subsequent jobs.")).clicked() {
                            q.hold = !q.hold;
                            ctx.request_repaint();
                        }
                    }
                    ui.colored_label(if q.hold { c.amber } else { c.muted },
                        locale::render(ctx, if q.hold { "{0} on hold" } else { "{0} waiting" }, &[&q.waiting.len().to_string()]));
                });
            });
            if let Some(r) = &mut q.active {
                if dashboard(ui, r, c) {
                    q.page = Page::Details;
                }
            } else if q.hold {
                ui.colored_label(c.amber, tr(ui.ctx(),"Queue paused. Resume to start the next archive."));
            } else {
                ui.colored_label(c.muted, tr(ui.ctx(),"Use Add to start another archive. History lasts until you close QuarkFold."));
            }
            let mut remove = None;
            ScrollArea::vertical()
                .id_salt("jobs-list")
                .auto_shrink([false, true])
                .max_height((ctx.content_rect().height() - if q.active.is_some() { 345. } else { 205. }).max(76.))
                .show(ui, |ui| {
                    if !q.waiting.is_empty() {
                        section(ui, "WAITING");
                    }
                    for (i, item) in q.waiting.iter().enumerate() {
                        rtl::row(ui, |ui| {
                            ui.colored_label(c.muted, format!("{}.", i + 1));
                            if ui.small_button(tr(ui.ctx(),"Remove")).clicked() {
                                remove = Some(i);
                            }
                            if item.protected {
                                ui.colored_label(c.amber, tr(ui.ctx(),"Password"));
                            }
                            ui.add(Label::new(filename(&item.path)).truncate())
                                .on_hover_text(item.path.display().to_string());
                        });
                    }
                    if !q.history.is_empty() {
                        section(ui, "RECENT JOBS");
                    }
                    for (i, record) in q.history.iter().enumerate() {
                        rtl::row(ui, |ui| {
                            let (label, color) = record.outcome.label(c);
                            ui.colored_label(color,tr(ui.ctx(),label));
                            if matches!(record.outcome, Outcome::Created)
                                && ui.small_button(tr(ui.ctx(),"Show file")).clicked()
                            {
                                reveal = Some(record.path.clone());
                            }
                            if let Some(report) = record.report
                                && ui.small_button(tr(ui.ctx(),"Summary")).clicked()
                            {
                                summary = Some((record.path.clone(), report));
                            }
                            if record.retry.is_some() && ui.small_button(tr(ui.ctx(),"Retry"))
                                .on_hover_text(tr(ui.ctx(), "Queue a new attempt with the same settings and current source files. Protected jobs ask for a password again."))
                                .clicked() {
                                retry = Some(i);
                            }
                            ui.add(Label::new(filename(&record.path)).truncate())
                                .on_hover_text(record.path.display().to_string());
                        });
                        let detail = messages::translate(ctx, &record.detail);
                        let detail = rtl::wrap(ui, &detail, FontId::proportional(13.));
                        ui.add(Label::new(RichText::new(detail).size(13.).color(c.muted)).wrap());
                        ui.separator();
                    }
                });
            if let Some(index) = remove {
                q.cancel_waiting(index);
            }
            action_row(ui, |ui| {
                if primary(ui, "Close") {
                    q.page = Page::Hidden;
                }
                if !q.history.is_empty()
                    && ui
                        .button(tr(ui.ctx(),"Clear history"))
                        .on_hover_text(tr(ui.ctx(), "Leave completed files on disk"))
                        .clicked()
                {
                    q.history.clear();
                    if !q.busy() {
                        q.page = Page::Hidden;
                    }
                }
            });
        });
        if let Some(index) = retry {
            if let Err(e) = q.retry(index) {
                self.error = Some(format!("{e:#}"));
            }
            ctx.request_repaint();
        }
        if response.should_close() || reveal.is_some() || summary.is_some() {
            q.page = Page::Hidden;
        }
        if let Some((path, report)) = summary {
            self.completion.open(path, report);
        }
        if let Some(path) = reveal {
            self.reveal(&path);
        }
    }
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod close_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn drain(app: &mut App, ctx: &Context) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while app.queue.busy() {
            assert!(Instant::now() < deadline, "queue did not finish");
            app.poll(ctx);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn queue_captures_settings_and_continues_after_errors_and_cancellation() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let file = root.join("input.bin");
        fs::write(&file, [7; 65536])?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let first = root.join("first.qfold");
        let task = Task::Create(vec![file.clone()], first.clone());
        let job = app.job_for(&task);
        job.pause();
        app.queue.active = Some(Running::start(&ctx, task, job));
        let output = root.join("ok.qfold");
        app.start(
            &ctx,
            Task::Create(vec![file.clone()], root.join("removed.zip")),
        );
        app.start(
            &ctx,
            Task::Create(vec![root.join("missing")], root.join("failed.zip")),
        );
        app.thorough = true;
        app.start(&ctx, Task::Create(vec![file.clone()], output.clone()));
        app.start(&ctx, Task::Create(vec![file.clone()], output.clone()));
        assert!(app.error.take().unwrap().contains("Already creating"));
        assert_eq!(app.queue.waiting.len(), 3);
        app.thorough = false;
        assert!(app.queue.waiting[2].job.options.thorough);
        app.queue.cancel_waiting(0);
        app.poll(&ctx);
        assert_eq!(app.queue.waiting.len(), 2);
        assert!(!output.exists());
        app.browse(root.to_path_buf());
        app.search = "keep this filter".into();
        app.queue.active.as_ref().unwrap().job.cancel();
        drain(&mut app, &ctx);
        assert!(!first.exists() && !root.join("removed.zip").exists());
        assert_eq!(app.search, "keep this filter");
        assert_eq!(app.recent.first(), Some(&output));
        assert_eq!(&fs::read(&output)?[..8], b"QFAR\r\n\x1a\x06");
        assert!(matches!(app.queue.history[0].outcome, Outcome::Created));
        assert!(app.queue.history[0].report.is_some());
        assert!(!app.completion.showing());
        assert!(matches!(app.queue.history[1].outcome, Outcome::Failed));
        assert!(matches!(app.queue.history[2].outcome, Outcome::Cancelled));
        assert!(matches!(app.queue.history[3].outcome, Outcome::Cancelled));
        assert!(app.error.is_none());
        Ok(())
    }

    #[test]
    fn password_prompt_blocks_later_creations_and_never_writes_plaintext() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let input = tmp.path().join("sample");
        fs::write(&input, "hello")?;
        let path = tmp.path().join("protected.qfold");
        app.queue
            .enqueue(vec![input.clone()], path.clone(), Job::default(), true)
            .unwrap();
        let later = tmp.path().join("later.zip");
        app.start(&ctx, Task::Create(vec![input.clone()], later.clone()));
        app.about = true;
        app.poll(&ctx);
        assert!(app.password_prompt.is_none());
        app.about = false;
        app.poll(&ctx);
        app.poll(&ctx);
        assert!(app.password_prompt.is_some() && app.queue.prompting);
        assert!(app.queue.active.is_none() && !later.exists());
        app.password_prompt = None;
        app.queue
            .cancel_prompt(Task::Create(vec![input], path.clone()));
        drain(&mut app, &ctx);
        assert!(!path.exists() && later.is_file());
        Ok(())
    }

    #[test]
    fn checkpoints_are_opt_in_for_unprotected_v6_only() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let input = tmp.path().join("sample");
        let data = b"repeat this line over and over".repeat(9000);
        fs::write(&input, &data)?;
        let cache = tmp.path().join("checkpoints");
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.checkpoint = Some(cache.clone());
        for (name, reused) in [
            ("other.zip", 0),
            ("fresh.qfold", 0),
            ("retry.qfold", data.len() as u64),
        ] {
            app.start(
                &ctx,
                Task::Create(vec![input.clone()], tmp.path().join(name)),
            );
            let r = app.running.take().unwrap();
            assert!(matches!(
                r.rx.recv_timeout(Duration::from_secs(20))??,
                Done::Created(..)
            ));
            assert_eq!(r.job.reused_bytes(), reused);
            assert_eq!(cache.exists(), name.ends_with(".qfold"));
        }
        // Also for a job that somebody else puts into the queue.
        app.format = Some(Format::Qf);
        let task = Task::Create(vec![input], tmp.path().join("next.qfold"));
        let mut job = app.job_for(&task);
        app.prepare_creation(&task, &mut job).unwrap();
        assert!(job.checkpoint_path().is_some());
        app.protect = true;
        let _ = ctx.run(Default::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| app.checkpoint_option(ui, Palette::new(false)));
        });
        assert!(app.checkpoint.is_none());
        Ok(())
    }

    #[test]
    fn job_controls_fit_in_both_themes_at_minimum_size() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let input = tmp.path().join("input");
        fs::write(&input, [5; 65536])?;
        let task = Task::Create(
            vec![input.clone()],
            tmp.path().join("long-name-".repeat(10) + ".zip"),
        );
        let job = app.job_for(&task);
        let mut r = Running::start(&ctx, task, job);
        r.toggle_pause();
        let held = r.elapsed();
        assert!(r.job.is_paused());
        app.queue.active = Some(r);
        app.start(&ctx, Task::Create(vec![input], tmp.path().join("next.zip")));
        for dark in [true, false] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            for (page, labels) in [
                (Page::Hidden, ["Resume", "Details", "Paused"]),
                (Page::Jobs, ["Cancel", "Remove", "Close"]),
                (Page::Details, ["Back to jobs", "Resume", "Cancel"]),
            ] {
                app.queue.page = page;
                assert!(!app.can_update(), "a paused queue must block installation");
                // Keep the same context as the native window moves between monitors.
                for scale in [1., 1.25, 1.5, 2., 1.] {
                    let mut render = || {
                        ctx.run(compact_input(scale), |ctx| {
                            app.panels(ctx);
                            app.dialogs(ctx);
                        })
                    };
                    let _ = render();
                    let output = render();
                    assert_eq!(output.pixels_per_point, scale);
                    if app.queue.page == Page::Jobs {
                        for label in ["Speed", "Phase ETA", "Elapsed", "Hold next jobs"] {
                            visible_label(&output, label);
                        }
                    }
                    for label in labels {
                        visible_label(&output, label);
                    }
                }
            }
        }
        let r = app.queue.active.as_mut().unwrap();
        assert_eq!(held, r.elapsed());
        r.toggle_pause();
        assert!(!r.job.is_paused());
        drain(&mut app, &ctx);
        assert_eq!(app.queue.history.len(), 2);
        Ok(())
    }
}

#[test]
fn history_rows_follow_the_selected_language() {
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let failed = "Source changed during compression: docs/a.txt";
    let unknown = "Something new happened: C:\\data";
    for (name, outcome, detail) in [
        ("a.zip", Outcome::Failed, failed),
        ("b.zip", Outcome::Cancelled, "Creation cancelled"),
        ("c.zip", Outcome::Failed, unknown),
    ] {
        app.queue
            .record(PathBuf::from(name), outcome, detail.into());
    }
    app.queue.page = Page::Jobs;
    for code in ["en", "fr", "ar"] {
        locale::set_language(&ctx, code);
        let mut draw = || {
            ctx.run(compact_input(1.), |ctx| {
                app.queue_dialog(ctx, Palette::new(false))
            })
        };
        let _ = draw();
        let _ = draw();
        let output = draw();
        let shown = |text: &str| {
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == text))
        };
        let expected = match code {
            "en" => [failed, "Creation cancelled"],
            "fr" => [
                "La source a changé pendant la compression : docs/a.txt",
                "Création annulée",
            ],
            _ => ["docs/a.txt :ﻂﻐﻀﻟﺍ ﺀﺎﻨﺛﺃ ﺭﺪﺼﻤﻟﺍ ﻒﻠﻤﻟﺍ ﺮﻴﻐﺗ", "ﺀﺎﺸﻧﻹﺍ ﻲﻐﻟﺃ"],
        };
        for text in expected {
            assert!(shown(text), "{code}: {text}");
        }
        assert!(shown(unknown), "{code}");
    }
}
