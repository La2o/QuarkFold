use eframe::egui;
use quarkfold_engine::{self as engine, Entry, Job, Measurement, Recommendation, Summary};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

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
    Recovery(PathBuf, PathBuf),
    Repair(PathBuf, PathBuf, PathBuf),
    Bench(Vec<PathBuf>),
    Save(Arc<engine::VerifiedArchives>, PathBuf),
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
}
pub struct Running {
    pub label: &'static str,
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
            | Task::Recovery(path, _)
            | Task::Repair(path, ..)
            | Task::Join(_, path)
            | Task::Create(_, path)
            | Task::Edit(_, path, _)
            | Task::Extract(path, _)
            | Task::ExtractSelected(path, ..)
            | Task::Save(_, path) => Some(path.clone()),
            Task::Bench(_) | Task::Analyze(_) | Task::Preview(..) | Task::ComparePresets(..) => {
                None
            }
        };
        let label = match task {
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
                        let summary = engine::edit(path, out, changes, &active).map_err(|e| {
                            if e.is::<engine::PasswordRequired>() || e.is::<engine::PasswordRejected>() {
                                anyhow::anyhow!("Use quarkfold edit --password for encrypted archives. No copy was saved.")
                            } else {
                                e
                            }
                        })?;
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
                    Task::Recovery(path, records) => {
                        engine::recovery::create(path, records, &active)?;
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
                })
            };
            // Preserve the requested operation (including its extraction target),
            // but never hand the old job or its password back to the prompt.
            let result = match run() {
                Err(e)
                    if ((!active.has_password() && e.is::<engine::PasswordRequired>())
                        || (active.has_password() && e.is::<engine::PasswordRejected>()))
                        && matches!(
                            task,
                            Task::Open(_)
                                | Task::OpenMember(_)
                                | Task::Test(_)
                                | Task::Extract(..)
                                | Task::ExtractSelected(..)
                        )
                        && !active.cancelled.load(std::sync::atomic::Ordering::Relaxed) =>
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
            roots,
        }
    }
}
