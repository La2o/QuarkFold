use eframe::egui;
use quarkfold_engine::{self as engine, Entry, Job, Measurement, Recommendation, Summary};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct Member {
    pub archive: PathBuf,
    pub name: String,
    pub size: u64,
    pub stamp: (u64, std::time::SystemTime),
    pub confirmed: bool,
}

pub enum Task {
    Analyze(Vec<PathBuf>),
    Preview(Vec<PathBuf>, engine::Format),
    ComparePresets(Vec<PathBuf>, engine::Format),
    Open(PathBuf),
    OpenLocal(PathBuf),
    OpenMember(Member),
    Create(Vec<PathBuf>, PathBuf),
    Edit(PathBuf, PathBuf, engine::Edits),
    Extract(PathBuf, PathBuf),
    ExtractSelected(PathBuf, PathBuf, Vec<String>),
    Test(PathBuf),
    Split(PathBuf, PathBuf, u64),
    Join(PathBuf, PathBuf),
    Recovery(PathBuf, PathBuf, engine::recovery::Amount),
    Repair(PathBuf, PathBuf, PathBuf),
    Bench(Vec<PathBuf>),
    Save(Arc<engine::VerifiedArchives>, PathBuf),
    /// For the modules of the window.
    Module(Box<Work>),
}

impl Task {
    /// The existing archive that this task reads and may need a password for.
    pub fn reads(&self) -> Option<&Path> {
        match self {
            Self::OpenMember(member) => Some(&member.archive),
            Self::Module(work) => Some(&work.archive),
            Self::Open(path)
            | Self::Test(path)
            | Self::Edit(path, ..)
            | Self::Extract(path, _)
            | Self::ExtractSelected(path, ..) => Some(path),
            _ => None,
        }
    }
}

/// Hands a result to the module that asked for it, on the window's thread. The
/// last value says that Cancel was pressed, but too late to stop the work.
pub type Reply = Box<dyn FnOnce(&mut crate::App, &egui::Context, bool) + Send>;

type Run = Box<dyn Fn(&Job) -> anyhow::Result<Reply> + Send>;

/// Why a task ended without a result.
pub enum Stopped {
    /// Also if a password prompt with a `decline` button was closed.
    Cancelled,
    /// The password prompt was closed without a password. If it has a `decline`
    /// button, that one was pressed.
    NoPassword,
    /// `cancelled`: Cancel was pressed as well.
    Failed {
        error: anyhow::Error,
        cancelled: bool,
    },
}

/// A task that belongs to one view module. It runs in the foreground like any
/// other, with the progress window, pause, cancel and the password prompt.
pub struct Work {
    pub label: &'static str,
    /// Shown behind the label, for example which of several archives this is.
    pub detail: String,
    /// Shown while running, and the archive that a password is asked for.
    pub archive: PathBuf,
    pub options: engine::Options,
    /// Runs again from the start after a password was entered.
    pub run: Run,
    pub stopped: fn(&mut crate::App, &egui::Context, Stopped),
    /// Tried once if the archive needs a password, before asking for one.
    pub password: Option<Zeroizing<String>>,
    /// Receives a password entered for this work.
    pub entered: Option<fn(&mut crate::App, Zeroizing<String>)>,
    /// The main button of the password prompt, one for going on without the
    /// password if that makes sense, and its note if it needs another one.
    pub action: &'static str,
    pub decline: Option<&'static str>,
    pub note: Option<&'static str>,
    /// What to know before entering the password.
    pub warning: Option<&'static str>,
    /// Whether a full disk makes it wait. The app can show that anywhere.
    pub waits: bool,
}

impl Work {
    pub fn new(
        label: &'static str,
        archive: PathBuf,
        run: impl Fn(&Job) -> anyhow::Result<Reply> + Send + 'static,
    ) -> Self {
        Self {
            label,
            detail: String::new(),
            archive,
            options: Default::default(),
            run: Box::new(run),
            stopped: crate::App::report_stopped,
            password: None,
            entered: None,
            action: "Continue",
            decline: None,
            note: None,
            warning: None,
            waits: false,
        }
    }
}

pub enum Done {
    PasswordNeeded(Task, bool),
    Analyzed(Recommendation),
    Previewed(engine::Preview),
    Presets(crate::view::PresetPreview),
    Open(PathBuf, Vec<Entry>, bool),
    ConfirmMember(Member),
    OpenedMember,
    OpenedLocal,
    Created(PathBuf, Summary),
    Extracted(PathBuf, Summary),
    Tested(PathBuf, Summary),
    Parts(PathBuf, usize, bool),
    Recovery(PathBuf),
    Repaired(PathBuf, usize),
    Bench(Vec<Measurement>, Arc<engine::VerifiedArchives>),
    Module(Reply),
}
pub struct Running {
    pub label: &'static str,
    pub detail: String,
    pub job: Arc<Job>,
    pub rx: Receiver<anyhow::Result<Done>>,
    started: Instant,
    paused_at: Option<Instant>,
    paused_for: Duration,
    pub creating: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    pub opening_member: bool,
    pub compact: bool,
    pub estimate: crate::estimate::Estimate,
    pub activity: crate::estimate::Activity,
    pub archive: Option<PathBuf>,
    pub creation_inputs: Vec<PathBuf>,
    pub reads: Option<PathBuf>,
    /// Extracts into a folder, and everything in the archive.
    pub extracts: bool,
    pub whole: bool,
    /// Extracts or tests, so that success proves the contents.
    pub restores: bool,
    /// The password of this run, and whether it was tried without asking.
    pub password: Option<Zeroizing<String>>,
    pub remembered: bool,
    pub stopped: fn(&mut crate::App, &egui::Context, Stopped),
    roots: HashMap<String, PathBuf>,
}
impl Running {
    pub fn elapsed(&self) -> Duration {
        self.paused_at
            .unwrap_or_else(Instant::now)
            .saturating_duration_since(self.started)
            .saturating_sub(self.paused_for)
    }

    pub fn toggle_pause(&mut self) {
        if let Some(since) = self.paused_at.take() {
            self.paused_for += since.elapsed();
            self.job.resume();
        } else {
            self.paused_at = Some(Instant::now());
            self.job.pause();
        }
    }

    // The engine reports archive-relative paths. Keep the selected roots so
    // a user can distinguish same-named folders located on different drives.
    pub fn source_path(&self, name: &str) -> PathBuf {
        let (root, relative) = name.split_once('/').unwrap_or((name, ""));
        match self.roots.get(root) {
            Some(path) if relative.is_empty() => path.clone(),
            Some(path) => path.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR)),
            None => PathBuf::from(name),
        }
    }

    pub fn start(ctx: &egui::Context, task: Task, job: Job) -> Self {
        let creating = matches!(task, Task::Create(..));
        let opening_member = matches!(task, Task::OpenMember(_) | Task::OpenLocal(_));
        let creation_inputs = match &task {
            Task::Create(inputs, _) => inputs.clone(),
            _ => Vec::new(),
        };
        let roots = match &task {
            Task::Create(inputs, _)
            | Task::Preview(inputs, _)
            | Task::ComparePresets(inputs, _)
            | Task::Analyze(inputs)
            | Task::Bench(inputs) => inputs
                .iter()
                .filter_map(|p| Some((p.file_name()?.to_str()?.to_owned(), p.clone())))
                .collect(),
            _ => HashMap::new(),
        };
        let archive = match &task {
            Task::OpenMember(member) => Some(member.archive.clone()),
            Task::OpenLocal(path) => Some(path.clone()),
            Task::Open(path)
            | Task::Test(path)
            | Task::Split(path, ..)
            | Task::Recovery(path, ..)
            | Task::Repair(path, ..)
            | Task::Join(_, path)
            | Task::Create(_, path)
            | Task::Edit(_, path, _)
            | Task::Extract(path, _)
            | Task::ExtractSelected(path, ..)
            | Task::Save(_, path) => Some(path.clone()),
            Task::Module(work) => Some(work.archive.clone()),
            Task::Bench(_) | Task::Analyze(_) | Task::Preview(..) | Task::ComparePresets(..) => {
                None
            }
        };
        let reads = task.reads().map(Path::to_owned);
        let whole = matches!(task, Task::Extract(..));
        let extracts = whole || matches!(task, Task::ExtractSelected(..));
        let restores = extracts || matches!(task, Task::Test(_));
        let (detail, stopped) = match &task {
            Task::Module(work) => (work.detail.clone(), work.stopped),
            Task::Edit(..) => (String::new(), crate::App::edit_stopped as _),
            _ => (String::new(), crate::App::report_stopped as _),
        };
        let label = match &task {
            Task::Preview(..) => "Estimating size and time",
            Task::ComparePresets(..) => "Comparing presets",
            Task::Analyze(_) => "QuarkFold Auto · Analyzing files",
            Task::Open(_) => "Reading archive",
            Task::OpenMember(_) | Task::OpenLocal(_) => "Opening file…",
            Task::Create(..) => "Creating archive",
            Task::Edit(..) => "Saving edited archive",
            Task::Extract(..) => "Extracting",
            Task::ExtractSelected(..) => "Extracting selected items",
            Task::Test(_) => "Testing archive",
            Task::Split(..) => "Splitting file",
            Task::Join(..) => "Verifying and joining parts",
            Task::Recovery(..) => "Creating recovery records",
            Task::Repair(..) => "Repairing a new copy",
            Task::Save(..) => "Saving verified archive",
            Task::Bench(_) => "Benchmarking formats",
            Task::Module(work) => work.label,
        };
        let (tx, rx) = mpsc::channel();
        let job = Arc::new(job);
        let active = job.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let run = || -> anyhow::Result<Done> {
                Ok(match &task {
                    Task::Preview(paths, format) => {
                        Done::Previewed(engine::preview(paths, *format, &active)?)
                    }
                    Task::ComparePresets(paths, format) => {
                        Done::Presets(crate::view::presets::run(paths, *format, &active)?)
                    }
                    Task::Analyze(paths) => Done::Analyzed(engine::recommend(paths, &active)?),
                    Task::Open(path) => {
                        let (rows, indexed) = engine::list_with_index(path, &active)?;
                        Done::Open(path.clone(), rows, indexed)
                    }
                    Task::OpenLocal(path) => {
                        crate::open_member::open_local(path, &active)?;
                        Done::OpenedLocal
                    }
                    Task::OpenMember(member) => {
                        // Recheck on every attempt, including after confirmation or a
                        // password prompt. Filesystem and origin probes stay off the UI.
                        anyhow::ensure!(
                            crate::App::archive_stamp(&member.archive) == Some(member.stamp),
                            crate::view::ARCHIVE_CHANGED
                        );
                        if !member.confirmed && crate::open_member::web_origin(&member.archive) {
                            Done::ConfirmMember(member.clone())
                        } else {
                            crate::open_member::open(
                                &member.archive,
                                &member.name,
                                member.size,
                                &active,
                            )?;
                            Done::OpenedMember
                        }
                    }
                    Task::Create(paths, out) => {
                        let s = engine::create(out, paths, &active)?;
                        Done::Created(out.clone(), s)
                    }
                    Task::Edit(path, out, changes) => {
                        let summary = engine::edit(path, out, changes, &active)?;
                        Done::Created(out.clone(), summary)
                    }
                    Task::Extract(path, out) => {
                        let s = engine::extract(path, out, &active)?;
                        Done::Extracted(out.clone(), s)
                    }
                    Task::ExtractSelected(path, out, names) => {
                        let s = engine::extract_selected(path, out, names, &active)?;
                        Done::Extracted(out.clone(), s)
                    }
                    Task::Test(path) => Done::Tested(path.clone(), engine::test(path, &active)?),
                    Task::Split(path, folder, bytes) => {
                        let count = engine::volumes::split(path, folder, *bytes, &active)?;
                        Done::Parts(folder.clone(), count, false)
                    }
                    Task::Join(folder, path) => {
                        let count = engine::volumes::join(folder, path, &active)?;
                        Done::Parts(path.clone(), count, true)
                    }
                    Task::Recovery(path, records, amount) => {
                        engine::recovery::create_with(path, records, *amount, &active)?;
                        Done::Recovery(records.clone())
                    }
                    Task::Repair(path, records, out) => {
                        let count = engine::recovery::repair(path, records, out, &active)?;
                        Done::Repaired(out.clone(), count)
                    }
                    Task::Bench(paths) => {
                        let (results, winner) = engine::compare_and_keep(paths, &active)?;
                        Done::Bench(results, Arc::new(winner))
                    }
                    Task::Save(archive, out) => {
                        let summary = archive.save(out, &active)?;
                        Done::Created(out.clone(), summary)
                    }
                    Task::Module(work) => Done::Module((work.run)(&active)?),
                })
            };
            // Preserve the requested operation (including its extraction target),
            // but never hand the old job or its password back to the prompt.
            let result = match run() {
                Err(e)
                    if ((!active.has_password() && e.is::<engine::PasswordRequired>())
                        || (active.has_password() && e.is::<engine::PasswordRejected>()))
                        && task.reads().is_some() =>
                {
                    Ok(Done::PasswordNeeded(task, active.has_password()))
                }
                other => other,
            };
            let _ = tx.send(result);
            wake.request_repaint();
        });
        Self {
            label,
            detail,
            job,
            rx,
            started: Instant::now(),
            paused_at: None,
            paused_for: Duration::ZERO,
            creating,
            opening_member,
            compact: false,
            estimate: Default::default(),
            activity: Default::default(),
            archive,
            creation_inputs,
            reads,
            extracts,
            whole,
            restores,
            password: None,
            remembered: false,
            stopped,
            roots,
        }
    }
}
