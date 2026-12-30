#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod drives;
mod estimate;
mod icons;
#[cfg(test)]
mod indexed_tests;
mod launch;
mod locale;
mod messages;
mod naming;
mod open_member;
use locale::tr;
use naming::extraction_name;
#[cfg(windows)]
mod placement;
mod shell;
mod staging;
mod tasks;
mod theme;
mod updates;
mod vault;
mod view;

use eframe::egui::*;
use quarkfold_engine::{Entry, Format, Job, LinkPolicy, Measurement, Preset, Recommendation};
use rfd::FileDialog;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::TryRecvError,
    time::Duration,
};
use tasks::*;

use theme::{ACCENT, Palette};
use zeroize::Zeroizing;

fn size(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut x = n as f64 / 1024.;
    for unit in ["KiB", "MiB", "GiB", "TiB"] {
        if x < 1024. {
            return format!("{x:.1} {unit}");
        }
        x /= 1024.;
    }
    format!("{x:.1} PiB")
}
fn ratio(packed: u64, original: u64) -> String {
    if original == 0 {
        return "—".into();
    }
    let percent = packed as f64 / original as f64 * 100.;
    if packed > 0 && percent < 0.1 {
        "<0.1%".into()
    } else {
        format!("{percent:.1}%")
    }
}

#[test]
fn ratio_means_archive_bytes_per_input_byte() {
    assert_eq!(ratio(16, 100), "16.0%");
    assert_eq!(ratio(2, 1), "200.0%");
    assert_eq!(ratio(12, 0), "—");
    assert_eq!(ratio(12, 1000000), "<0.1%");
}

fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .into_owned()
}
fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn hybrid_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("q6lab"))
}

struct App {
    updates: updates::Updates,
    about: bool,
    dark: bool,
    drives: Vec<PathBuf>,
    folder: PathBuf,
    archive: Option<PathBuf>,
    archive_stamp: Option<(u64, std::time::SystemTime)>,
    archive_indexed: bool,
    archive_protected: bool,
    /// The password of the open archive. Forgotten when that archive is left.
    secret: Option<Zeroizing<String>>,
    batch: view::Batch,
    update: view::Update,
    repack: view::Repack,
    member_preview: view::MemberPreview,
    names: view::Names,
    keys: view::Keys,
    here: view::Here,
    repair: view::Repair,
    blocked: view::Blocked,
    recycle: view::Recycle,
    separate: view::Separate,
    vault: view::Vault,
    checksums: view::Checksums,
    find: view::Find,
    drag: view::Drag,
    member_prompt: Option<Member>,
    editor: Option<view::Editor>,
    /// The editor of the change that is being saved, in case that fails.
    unsaved: Option<view::Editor>,
    /// The archive from before the last change. Gone when the archive is left.
    undo: Option<view::Undo>,
    /// Older ones that another program kept in use.
    old_copies: Vec<view::OldCopy>,
    /// The folder of the archive under files that are held over the window.
    drop_into: Option<String>,
    rows: Vec<Entry>,
    last_row_click: Option<(usize, Pos2, f64)>,
    tree: view::Tree,
    selected: BTreeSet<usize>,
    search: String,
    cached_query: Option<String>,
    sort: Option<(view::Column, bool)>,
    visible_rows: Vec<usize>,
    /// A position in `visible_rows` to bring into view.
    scroll_to: Option<usize>,
    recent: Vec<PathBuf>,
    message: String,
    error: Option<String>,
    passed: Option<(PathBuf, quarkfold_engine::Summary, String)>,
    running: Option<Running>,
    queue: view::Queue,
    completion: view::Completion,
    compare: view::Compare,
    saved: Option<view::Saved>,
    space: Option<view::Space>,
    restore: Option<view::Restore>,
    picker: Option<view::Picker>,
    pending: Vec<PathBuf>,
    extract_prompt: Option<PathBuf>,
    links: LinkPolicy,
    skipped: Vec<PathBuf>,
    format: Option<Format>,
    thorough: bool,
    memory_mib: usize,
    protect: bool,
    checkpoint: Option<PathBuf>,
    password_prompt: Option<view::PasswordPrompt>,
    recommendation: Option<Recommendation>,
    preview: Option<quarkfold_engine::Preview>,
    preset_preview: Option<view::PresetPreview>,
    custom_level: Option<u32>,
    preset: Preset,
    benchmark_preset: Preset,
    max_cpu: bool,
    available_threads: usize,
    benchmark_inputs: Vec<PathBuf>,
    extended: bool,
    result_sort: usize,
    parts_dialog: bool,
    tool_tab: view::ToolTab,
    part_mib: u64,
    results: Vec<Measurement>,
    winner: Option<std::sync::Arc<quarkfold_engine::VerifiedArchives>>,
    logo: TextureHandle,
    destination: Option<PathBuf>,
    anchor: Option<usize>,
    #[cfg(windows)]
    placement: Option<placement::Placement>,
}

impl App {
    fn new(ctx: &Context) -> Self {
        let mut app = Self::with_args(ctx, std::env::args_os().skip(1).map(PathBuf::from));
        app.updates.start(ctx, false);
        std::thread::spawn(open_member::cleanup);
        app
    }
    fn with_args(ctx: &Context, args: impl Iterator<Item = PathBuf>) -> Self {
        theme::initialize(ctx);
        locale::initialize(ctx);
        let dark = ctx.theme() == Theme::Dark;
        let icon = launch::app_icon();
        let image = ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let mut app = Self {
            #[cfg(windows)]
            placement: None,
            updates: Default::default(),
            about: false,
            winner: None,
            logo: ctx.load_texture("QuarkFold", image, TextureOptions::LINEAR),
            dark,
            drives: drives::roots(),
            folder: home(),
            archive: None,
            archive_stamp: None,
            archive_indexed: false,
            archive_protected: false,
            secret: None,
            batch: Default::default(),
            update: Default::default(),
            repack: Default::default(),
            member_preview: Default::default(),
            names: Default::default(),
            keys: Default::default(),
            here: Default::default(),
            repair: Default::default(),
            blocked: Default::default(),
            recycle: Default::default(),
            separate: Default::default(),
            vault: Default::default(),
            checksums: Default::default(),
            find: Default::default(),
            drag: Default::default(),
            member_prompt: None,
            editor: None,
            unsaved: None,
            undo: None,
            old_copies: Vec::new(),
            drop_into: None,
            rows: vec![],
            last_row_click: None,
            tree: Default::default(),
            selected: BTreeSet::new(),
            search: String::new(),
            cached_query: None,
            sort: None,
            visible_rows: Vec::new(),
            scroll_to: None,
            recent: vec![],
            message: "Ready".into(),
            error: None,
            passed: None,
            running: None,
            queue: Default::default(),
            completion: Default::default(),
            compare: Default::default(),
            saved: None,
            space: None,
            restore: None,
            picker: None,
            pending: vec![],
            extract_prompt: None,
            links: LinkPolicy::Reject,
            skipped: Vec::new(),
            format: Some(Format::Qf),
            thorough: false,
            memory_mib: 0,
            protect: false,
            checkpoint: None,
            password_prompt: None,
            recommendation: None,
            preview: None,
            preset_preview: None,
            custom_level: None,
            preset: Format::Qf.default_preset(),
            benchmark_preset: Preset::Balanced,
            max_cpu: false,
            available_threads: quarkfold_engine::Options::max_threads(),
            benchmark_inputs: vec![],
            extended: false,
            result_sort: 0,
            parts_dialog: false,
            tool_tab: Default::default(),
            part_mib: 100,
            results: vec![],
            destination: None,
            anchor: None,
        };
        if let Err(e) = app.launch(ctx, args) {
            app.browse(home());
            app.error = Some(format!("{e:#}"));
        }
        app
    }
    fn reset(&mut self) {
        self.last_row_click = None;
        self.member_prompt = None;
        self.selected.clear();
        self.search.clear();
        self.cached_query = None;
        self.visible_rows.clear();
        self.tree = Default::default();
        self.anchor = None;
        self.destination = None;
        self.space = None;
        self.secret = None;
        self.unsaved = None;
        self.scroll_to = None;
        self.batch.reset();
        self.update.reset();
        self.repack.reset();
        self.member_preview.reset();
        self.find.reset();
    }
    fn directory(dir: &Path, prefix: &Path) -> std::io::Result<Vec<Entry>> {
        let read = fs::read_dir(dir)?;
        let mut rows = Vec::new();
        for file in read.flatten() {
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            let Ok(meta) = file.metadata() else { continue };
            rows.push(Entry {
                name: prefix.join(name).to_string_lossy().into_owned(),
                dir: meta.is_dir(),
                size: if meta.is_file() { meta.len() } else { 0 },
            });
        }
        rows.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
        Ok(rows)
    }
    fn browse(&mut self, dir: PathBuf) {
        let rows = match Self::directory(&dir, Path::new("")) {
            Ok(rows) => rows,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        self.place_left();
        self.reset();
        self.folder = dir;
        self.archive = None;
        self.names.reset();
        let notice = self.leave_undo().or(self.drag.leave());
        self.archive_stamp = None;
        self.archive_indexed = false;
        self.archive_protected = false;
        self.rows = rows;
        self.message = notice.unwrap_or_else(|| "Ready".into());
        self.place_shown();
    }
    /// Returns what the user has to know about a copy for Undo.
    fn show_archive(
        &mut self,
        path: PathBuf,
        rows: Vec<Entry>,
        indexed: bool,
        protected: bool,
    ) -> Option<String> {
        let stamp = Self::archive_stamp(&path);
        // Reading the same file again does not leave the archive. Some
        // ZIP files list their names without the password.
        let same = self.archive.as_ref() == Some(&path);
        let secret = self
            .secret
            .take()
            .filter(|_| same && self.archive_stamp == stamp);
        self.keep_copy(&path);
        // Undo cannot bring back what another program has changed.
        let stays = same && self.undo.as_ref().is_none_or(view::Undo::fits);
        let mut notice = if stays { None } else { self.leave_undo() };
        if !same {
            self.names.reset();
            notice = notice.or(self.drag.leave());
        }
        self.place_left();
        self.reset();
        self.remember(&path);
        self.rows = rows;
        self.archive_stamp = stamp;
        self.archive = Some(path);
        self.archive_indexed = indexed;
        self.archive_protected = protected || secret.is_some();
        self.secret = secret;
        self.place_shown();
        notice
    }
    fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(6);
    }
    fn job_for(&self, task: &Task) -> Job {
        let mut job = Job::default();
        job.track_items();
        view::wait_for_space(&mut job, task);
        if let Task::Module(work) = task {
            job.options = work.options;
        }
        // Every job has to find the same names as the list.
        if let Some(archive) = task.reads() {
            job.options.names = self.names_for(task, archive);
        }
        if matches!(task, Task::Module(_)) {
            return job;
        }
        if matches!(task, Task::Create(..)) {
            job.options.repair = self.repair.amount();
        }
        if self.max_cpu
            && matches!(
                task,
                Task::Create(..)
                    | Task::Preview(..)
                    | Task::ComparePresets(..)
                    | Task::Edit(..)
                    | Task::Bench(_)
            )
        {
            job.options.threads = self.available_threads;
        }
        job.options.preset = if matches!(task, Task::Bench(_)) {
            self.benchmark_preset
        } else if let Task::Edit(_, path, _) = task {
            Format::for_creation(path)
                .map(Format::default_preset)
                .unwrap_or_default()
        } else {
            self.preset
        };
        let output = match task {
            Task::Create(_, path) => Format::for_creation(path).ok(),
            Task::Preview(_, format) => Some(*format),
            _ => None,
        };
        if output == self.format {
            job.options.custom_level = output.zip(self.custom_level);
        }
        job.options.extended_benchmark = self.extended && matches!(task, Task::Bench(_));
        // Let the engine choose the current QFold writer. Only apply matching
        // settings to QFold operations that expose this option.
        job.options.thorough = self.thorough
            && match task {
                Task::Create(_, path) => {
                    self.format == Some(Format::Qf)
                        && Format::for_creation(path).ok() == Some(Format::Qf)
                }
                Task::Preview(_, Format::Qf) | Task::ComparePresets(_, Format::Qf) => {
                    self.format == Some(Format::Qf)
                }
                Task::Bench(_) => true,
                _ => false,
            };
        job.options.links = match task {
            Task::Create(..)
            | Task::Preview(..)
            | Task::ComparePresets(..)
            | Task::Extract(..)
            | Task::ExtractSelected(..) => self.links,
            Task::Analyze(_) | Task::Bench(_) if self.links == LinkPolicy::Skip => LinkPolicy::Skip,
            _ => LinkPolicy::Reject,
        };
        job.options.memory_mib = self.memory_mib;
        job
    }
    /// The password to try before asking. An archive only gets it after the
    /// engine has refused to read it without one.
    fn known_password(&self, task: &Task) -> Option<Zeroizing<String>> {
        if let Task::Module(work) = task
            && work.password.is_some()
        {
            return work.password.clone();
        }
        self.secret
            .clone()
            .filter(|_| task.reads().is_some() && task.reads() == self.archive.as_deref())
    }
    /// A job for a module's own worker that only reads the open archive.
    /// Never write an archive with it: it would get the password unasked.
    fn reading_job(&self) -> anyhow::Result<Job> {
        let mut job = Job::default();
        job.options.memory_mib = self.memory_mib;
        if let Some(archive) = &self.archive {
            job.options.names = self.names_encoding(archive);
        }
        if let Some(secret) = &self.secret {
            job.set_password(secret.to_string())?;
        }
        Ok(job)
    }
    fn keep_password(&mut self, path: Option<&Path>, password: Option<&Zeroizing<String>>) {
        if let Some(password) = password
            && path.is_some()
            && path == self.archive.as_deref()
        {
            self.secret = Some(password.clone());
            self.archive_protected = true;
        }
    }
    fn report_stopped(&mut self, _: &Context, reason: Stopped) {
        match reason {
            Stopped::Cancelled | Stopped::NoPassword => self.message = "Cancelled".into(),
            Stopped::Failed { error, .. } => {
                self.message = "Stopped".into();
                self.error = Some(format!("{error:#}"));
            }
        }
    }
    /// A task that waited for a password will not run.
    fn give_up(&mut self, ctx: &Context, task: &Task, reason: Stopped) {
        let stopped = match task {
            Task::Module(work) => work.stopped,
            Task::Edit(..) => Self::edit_stopped,
            _ => Self::report_stopped,
        };
        stopped(self, ctx, reason);
        let whole = matches!(task, Task::Extract(..));
        if whole || matches!(task, Task::ExtractSelected(..)) {
            let ended = view::Extraction {
                archive: task.reads().map(Path::to_owned),
                whole,
                cancelled: true,
                failed: false,
                links: 0,
            };
            self.recycle_after(ctx, ended);
        }
    }
    /// What a new archive needs besides the settings from `job_for`. The error
    /// is for the window.
    fn prepare_creation(&self, task: &Task, job: &mut Job) -> Result<(), String> {
        if self.protect
            && !matches!(task, Task::Create(_, path)
            if self.format.is_some_and(|f| f.supports_password() && Format::detect(path).ok() == Some(f)))
        {
            return Err("Choose a format that supports password protection.".into());
        }
        if !self.protect
            && self.format == Some(Format::Qf)
            && matches!(task, Task::Create(_, path) if Format::for_creation(path).ok() == Some(Format::Qf))
            && let Some(path) = &self.checkpoint
            && let Err(e) = job.use_checkpoints(path)
        {
            return Err(format!(
                "Cannot use checkpoint folder {}. {e:#}",
                path.display()
            ));
        }
        Ok(())
    }
    /// Run a task again with a password that nobody had to type for it. The job
    /// already has it.
    fn start_known(&mut self, ctx: &Context, task: Task, job: Job, password: Zeroizing<String>) {
        let mut run = Running::start(ctx, task, job);
        run.password = Some(password);
        run.remembered = true;
        self.running = Some(run);
    }
    fn start(&mut self, ctx: &Context, task: Task) {
        if self.running.is_some() || self.password_prompt.is_some() || self.member_prompt.is_some()
        {
            return;
        }
        let mut job = self.job_for(&task);
        if matches!(
            task,
            Task::Preview(..) | Task::ComparePresets(..) | Task::OpenLocal(_)
        ) {
            if matches!(task, Task::Preview(..)) {
                self.preview = None;
            }
            self.running = Some(Running::start(ctx, task, job));
            return;
        }
        self.destination = None;
        if let Err(reason) = self.prepare_creation(&task, &mut job) {
            self.error = Some(reason);
            return;
        }
        if self.queue.busy()
            && let Task::Create(files, out) = task
        {
            match self.queue.enqueue(files, out.clone(), job, self.protect) {
                Ok(()) => self.completion.plan(&out, self.preview),
                Err(reason) => self.error = Some(reason),
            }
            ctx.request_repaint();
            return;
        }
        if let Task::Create(_, out) = &task {
            self.completion.plan(out, self.preview);
        }
        if let Task::Test(path) = &task {
            self.queue.testing(path);
        }
        if self.protect
            || (self.archive_protected
                && matches!(task, Task::OpenMember(_))
                && self.known_password(&task).is_none())
        {
            self.ask_password(ctx, task, job, false);
            return;
        }
        self.running = Some(Running::start(ctx, task, job));
    }
    /// Try what is remembered, or ask. A new archive always gets a question.
    fn ask_password(&mut self, ctx: &Context, task: Task, job: Job, retry: bool) {
        let waiting = if task.reads().is_some() {
            self.find_password(ctx, task, job, retry)
        } else {
            Some((task, job))
        };
        if let Some((task, job)) = waiting {
            self.password_prompt = Some(view::PasswordPrompt::new(task, job, retry));
        }
    }
    fn poll(&mut self, ctx: &Context) {
        self.poll_queue(ctx);
        let Some(r) = &self.running else { return };
        let result = match r.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Archive worker stopped")),
            Ok(result) => result,
        };
        let duration = format!("{:.2} s", r.elapsed().as_secs_f32());
        let protected = r.job.has_password();
        let cancelled = r.job.cancelled.load(std::sync::atomic::Ordering::Relaxed);
        let links = r.job.options.links;
        if matches!(
            result,
            Ok(Done::Created(..) | Done::Extracted(..) | Done::Bench(..))
        ) {
            self.skipped = r.job.skipped_links();
        }
        if let Ok(Done::Created(path, summary)) = &result
            && r.creating
        {
            self.completion
                .finished(path, *summary, r.elapsed(), &r.job);
        }
        let mut finished = self.running.take().unwrap();
        let (reads, stopped, remembered) =
            (finished.reads.take(), finished.stopped, finished.remembered);
        let compact = finished.compact;
        let password = finished.password.take();
        let (job, restores) = (finished.job.clone(), finished.restores);
        let ended = view::Extraction {
            archive: reads.clone().filter(|_| finished.extracts),
            whole: finished.whole,
            cancelled,
            failed: result.is_err(),
            links: job.skipped_links().len(),
        };
        let asks = matches!(result, Ok(Done::PasswordNeeded(..)));
        if let Some(archive) = &reads
            && !asks
        {
            if let Err(error) = &result
                && restores
                && !cancelled
            {
                self.repair_failed(archive, error);
            }
            if let Some(password) = &password
                && result.is_ok()
            {
                // A chosen file can be empty, and then any password fits.
                let proven = restores && (finished.whole || !finished.extracts);
                self.password_worked(archive, password, proven);
            }
        }
        if let Ok(Done::PasswordNeeded(_, retry)) = result {
            if retry && reads == self.archive {
                self.secret = None;
            }
        } else if result.is_ok() {
            // Old ZIP encryption lets some wrong passwords pass at first. They
            // fail later, like a damaged file.
            self.keep_password(reads.as_deref(), password.as_ref());
        }
        if finished.creating
            && let Err(e) = &result
        {
            self.queue.record_attempt(finished, format!("{e:#}"));
        }
        match result {
            Ok(Done::PasswordNeeded(task, retry)) => {
                if cancelled {
                    self.give_up(ctx, &task, Stopped::Cancelled);
                    return;
                }
                let mut job = self.job_for(&task);
                job.options.links = links;
                if !retry
                    && let Some(known) = self.known_password(&task)
                    && job.set_password(known.to_string()).is_ok()
                {
                    self.start_known(ctx, task, job, known);
                } else {
                    // Do not blame the user for a password that nobody typed.
                    let retry = retry && !remembered;
                    self.ask_password(ctx, task, job, retry);
                }
            }
            Ok(Done::Module(reply)) => reply(self, ctx, cancelled),
            Ok(Done::Previewed(result)) => self.preview = (!cancelled).then_some(result),
            Ok(Done::Presets(result)) => self.preset_preview = (!cancelled).then_some(result),
            Ok(Done::Analyzed(choice)) => self.recommendation = Some(choice),
            // A user-requested cancellation is a normal result. Preserve
            // unrelated errors if a write failure raced the Cancel click.
            Err(e) if cancelled && e.root_cause().to_string() == "Cancelled" => {
                stopped(self, ctx, Stopped::Cancelled);
            }
            Err(error) => stopped(self, ctx, Stopped::Failed { error, cancelled }),
            Ok(Done::ConfirmMember(member)) => {
                if cancelled {
                    self.message = "Cancelled".into();
                } else {
                    self.member_prompt = Some(member);
                }
            }
            Ok(Done::OpenedMember) => {
                self.message = "Opened a temporary copy. Edits will not change the archive.".into();
            }
            Ok(Done::OpenedLocal) => {
                self.message = "File opened in the default app.".into();
            }
            Ok(Done::Open(p, rows, indexed)) => {
                let notice = self.show_archive(p, rows, indexed, protected);
                self.keep_password(reads.as_deref(), password.as_ref());
                self.message = if let Some(notice) = notice {
                    notice
                } else if indexed {
                    "Indexed archive   ·   Select items to extract".into()
                } else if self.extracts_entries() {
                    "Viewing archive   ·   Select items to extract".into()
                } else {
                    "Viewing archive".into()
                };
            }
            Ok(Done::Created(p, s)) => {
                self.results.clear();
                self.winner = None;
                self.remember(&p);
                self.reveal(&p);
                self.message = format!(
                    "Created {}   ·   {} to {}   ·   Ratio {}   ·   {duration}",
                    filename(&p),
                    size(s.bytes),
                    size(s.packed),
                    ratio(s.packed, s.bytes)
                );
            }
            Ok(Done::Extracted(p, s)) => {
                self.message = format!("Extracted {} items in {duration}", s.count);
                self.destination = Some(p);
            }
            Ok(Done::Parts(path, count, joined)) => {
                self.reveal(&path);
                self.message = if joined {
                    format!("Verified and joined {count} parts in {duration}")
                } else {
                    format!("Saved {count} parts and SHA256SUMS in {duration}")
                };
            }
            Ok(Done::Recovery(path)) => {
                self.reveal(&path);
                self.message = format!(
                    "Saved recovery records to {} in {duration}",
                    filename(&path)
                );
            }
            Ok(Done::Repaired(path, count)) => {
                self.reveal(&path);
                let name = filename(&path);
                self.message = if count == 1 {
                    format!("Saved {name}   ·   Repaired {count} chunk in {duration}")
                } else {
                    format!("Saved {name}   ·   Repaired {count} chunks in {duration}")
                };
            }
            Ok(Done::Tested(_, _)) if cancelled => self.message = "Cancelled".into(),
            Ok(Done::Tested(path, s)) => {
                self.queue.tested(&path, s);
                self.message = format!("Test passed   ·   {} entries   ·   {duration}", s.count);
                self.passed = Some((path, s, duration));
            }
            Ok(Done::Bench(results, winner)) => {
                self.winner = Some(winner);
                self.results = results;
                self.message = "Benchmark complete".into();
            }
        }
        if let Some(archive) = &reads
            && !asks
        {
            self.names_read(ctx, archive, &job);
        }
        if ended.archive.is_some() && !asks {
            self.recycle_after(ctx, ended);
        }
        // The next piece of a module's work stays in the small window too.
        if let Some(next) = &mut self.running {
            next.compact |= compact;
        }
    }
    fn reveal(&mut self, path: &Path) {
        self.browse(path.parent().unwrap_or(&self.folder).to_owned());
        let name = filename(path);
        if let Some(i) = self.rows.iter().position(|e| e.name == name) {
            self.selected.insert(i);
        }
    }
    fn inputs(&self) -> Vec<PathBuf> {
        if self.archive.is_some() {
            return Vec::new();
        }
        let roots: BTreeSet<_> = self
            .selected
            .iter()
            .map(|&i| Path::new(&self.rows[i].name))
            .collect();
        self.selected
            .iter()
            .map(|&i| Path::new(&self.rows[i].name))
            .filter(|p| !p.ancestors().skip(1).any(|a| roots.contains(a)))
            .map(|p| self.folder.join(p))
            .collect()
    }
    fn active(&self) -> Option<PathBuf> {
        self.tool_input()
            .filter(|path| Format::detect(path).is_ok())
    }
    fn tool_input(&self) -> Option<PathBuf> {
        self.archive.clone().or_else(|| {
            if self.selected.len() != 1 {
                return None;
            }
            let row = &self.rows[*self.selected.first()?];
            (!row.dir).then(|| self.folder.join(&row.name))
        })
    }
    fn up(&mut self) {
        if self.archive.is_some() {
            self.browse(self.folder.clone());
        } else if let Some(p) = self.folder.parent() {
            self.browse(p.to_owned());
        }
    }
    fn open_dialog(&mut self, ctx: &Context) {
        if let Some(p) = FileDialog::new()
            .set_directory(&self.folder)
            .set_title(locale::native(ctx, "Open archive"))
            .pick_file()
        {
            self.start(ctx, Task::Open(p));
        }
    }
    /// Whether single entries can be selected, to extract or change only them.
    fn selectable(&self) -> bool {
        self.archive.is_none() || self.extracts_entries() || self.editing().is_some()
    }
    /// Whether that includes a folder that has no entry of its own.
    fn folders_selectable(&self) -> bool {
        self.extracts_entries() || self.editing().is_some()
    }
    /// Whether single entries of the open archive can be extracted. Only older
    /// QFold files without an index cannot do that.
    fn extracts_entries(&self) -> bool {
        let archive = self.archive.as_deref();
        archive.is_some_and(|path| view::supports_member(path, self.archive_indexed))
    }
    fn extracting_selection(&self) -> bool {
        self.extracts_entries() && !self.selected.is_empty()
    }
    fn extract_task(&self, archive: PathBuf, output: PathBuf) -> Task {
        if self.extracting_selection() && self.archive.as_ref() == Some(&archive) {
            // The archive needs no entry for a folder, its contents are enough.
            let selected = self.selected.iter();
            let names = selected.map(|&i| self.tree.entry(&self.rows, i).name.clone());
            Task::ExtractSelected(archive, output, names.collect())
        } else {
            Task::Extract(archive, output)
        }
    }
    fn extract_dialog(&mut self, ctx: &Context, p: PathBuf) {
        let Ok(f) = Format::detect(&p) else { return };
        let name = filename(&p);
        let title = if self.extracting_selection() && self.archive.as_ref() == Some(&p) {
            "Extract selected items into a new folder"
        } else {
            "Extract into a new folder"
        };
        if let Some(out) = FileDialog::new()
            .set_directory(p.parent().unwrap_or(&self.folder))
            .set_title(locale::native(ctx, title))
            .set_file_name(extraction_name(&name, f))
            .save_file()
        {
            self.begin_restore(ctx, p, out);
        }
    }
    fn can_update(&self) -> bool {
        self.browser_ready() && !self.queue.busy() && !self.queue.showing()
    }

    fn browser_ready(&self) -> bool {
        self.running.is_none()
            && self.password_prompt.is_none()
            && self.member_prompt.is_none()
            && self.editor.is_none()
            && self.picker.is_none()
            && self.saved.is_none()
            && self.space.is_none()
            && self.restore.is_none()
            && self.preset_preview.is_none()
            && !self.compare.is_open()
            && !self.batch.is_open()
            && !self.update.is_open()
            && !self.repack.is_open()
            && !self.names.is_open()
            && !self.here.is_open()
            && !self.repair.is_open()
            && !self.vault.is_open()
            && !self.completion.showing()
            && self.pending.is_empty()
            && self.extract_prompt.is_none()
            && self.benchmark_inputs.is_empty()
            && !self.parts_dialog
            && !self.about
            && self.passed.is_none()
            && self.error.is_none()
            && self.skipped.is_empty()
            && self.results.is_empty()
    }

    fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    fn add(&mut self) {
        self.recommendation = None;
        self.pending = self.inputs();
        if self.pending.is_empty() {
            self.picker = Some(view::Picker::new(self.folder.clone()));
        }
    }
}

#[test]
fn comparing_presets_preserves_creation_settings_without_using_a_manual_level() -> anyhow::Result<()>
{
    let ctx = Context::default();
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("input.txt");
    fs::write(&input, b"archive me")?;
    let mut app = App::with_args(&ctx, [PathBuf::from("--create"), input.clone()].into_iter());
    app.format = Some(Format::Zip);
    app.protect = true;
    app.custom_level = Some(9);
    app.max_cpu = true;
    app.memory_mib = 256;
    app.links = LinkPolicy::Skip;
    app.start(&ctx, Task::ComparePresets(app.pending.clone(), Format::Zip));
    let worker = app.running.as_ref().expect("comparison runs immediately");
    assert!(!worker.job.has_password());
    assert_eq!(worker.job.options.threads, app.available_threads);
    assert_eq!(worker.job.options.memory_mib, app.memory_mib);
    assert_eq!(worker.job.options.links, app.links);
    assert_eq!(worker.job.options.custom_level, None);
    let start = std::time::Instant::now();
    while app.running.is_some() {
        anyhow::ensure!(
            start.elapsed() < Duration::from_secs(15),
            "comparison timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
        app.poll(&ctx);
    }
    assert!(app.preset_preview.is_some(), "{:?}", app.error);
    assert!(app.password_prompt.is_none() && app.protect);
    assert_eq!(app.pending, [input]);
    assert_eq!(app.custom_level, Some(9));
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

impl eframe::App for App {
    // Persist only native window geometry. Dialog state, paths and user
    // input should never be restored from a previous archive session.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    #[cfg(windows)]
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        placement::save(storage, self.placement);
    }

    fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
        Palette::new(self.dark).line.to_normalized_gamma_f32()
    }

    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        self.drag_input(input);
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.small_window(ctx) {
            return;
        }
        #[cfg(windows)]
        if let Some(bounds) = placement::capture(_frame) {
            self.placement = Some(bounds);
        }
        self.dark = ctx.theme() == Theme::Dark;
        if self.update_jobs(ctx) {
            return;
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        if self.can_update() && self.updates.install_when_ready(ctx) {
            return;
        }
        if ctx.input(|i| {
            i.viewport().focused == Some(true)
                && i.events
                    .iter()
                    .any(|e| matches!(e, Event::WindowFocused(true)))
        }) {
            self.drives = drives::roots();
        }
        if self.browser_ready() && !self.queue.showing() {
            let mut dropped = view::dropped_files(ctx);
            if self.takes_files() {
                dropped.clear(); // They go into the open archive.
            }
            if dropped.len() == 1 && dropped[0].is_file() && Format::detect(&dropped[0]).is_ok() {
                self.start(ctx, Task::Open(dropped[0].clone()));
            } else if !dropped.is_empty() {
                self.recommendation = None;
                self.pending = dropped;
            }
            self.window_keys(ctx);
        }
        self.panels(ctx);
        self.dialogs(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "QuarkFold",
        launch::options(),
        Box::new(|cc| Ok(Box::new(launch::app(cc)))),
    )
}
