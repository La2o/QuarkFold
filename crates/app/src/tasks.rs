use eframe::egui;
use quarkfold_engine::{self as engine, Entry, Job, Measurement, Recommendation, Summary};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::Instant,
};

pub enum Task {
    Analyze(Vec<PathBuf>),
    Open(PathBuf),
    Create(Vec<PathBuf>, PathBuf),
    Extract(PathBuf, PathBuf),
    Test(PathBuf),
    Bench(Vec<PathBuf>),
    Save(Arc<engine::VerifiedArchives>, PathBuf),
}
pub enum Done {
    Analyzed(Recommendation),
    Open(PathBuf, Vec<Entry>),
    Created(PathBuf, Summary),
    Extracted(PathBuf, Summary),
    Tested(Summary),
    Bench(Vec<Measurement>, Arc<engine::VerifiedArchives>),
}
pub struct Running {
    pub label: &'static str,
    pub job: Arc<Job>,
    pub rx: Receiver<anyhow::Result<Done>>,
    pub started: Instant,
}
impl Running {
    pub fn start(ctx: &egui::Context, task: Task, job: Job) -> Self {
        let label = match task {
            Task::Analyze(_) => "QuarkFold Auto · Analyzing files",
            Task::Open(_) => "Reading archive",
            Task::Create(..) => "Creating archive",
            Task::Extract(..) => "Extracting",
            Task::Test(_) => "Testing archive",
            Task::Save(..) => "Saving verified archive",
            Task::Bench(_) => "Benchmarking formats",
        };
        let (tx, rx) = mpsc::channel();
        let job = Arc::new(job);
        let active = job.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let run = || -> anyhow::Result<Done> {
                Ok(match task {
                    Task::Analyze(paths) => Done::Analyzed(engine::recommend(&paths, &active)?),
                    Task::Open(path) => {
                        let rows = engine::list(&path, &active)?;
                        Done::Open(path, rows)
                    }
                    Task::Create(paths, out) => {
                        let s = engine::create(&out, &paths, &active)?;
                        Done::Created(out, s)
                    }
                    Task::Extract(path, out) => {
                        let s = engine::extract(&path, &out, &active)?;
                        Done::Extracted(out, s)
                    }
                    Task::Test(path) => Done::Tested(engine::test(&path, &active)?),
                    Task::Bench(paths) => {
                        let (results, winner) = engine::compare_and_keep(&paths, &active)?;
                        Done::Bench(results, Arc::new(winner))
                    }
                    Task::Save(archive, out) => {
                        let summary = archive.save(&out, &active)?;
                        Done::Created(out, summary)
                    }
                })
            };
            let _ = tx.send(run());
            wake.request_repaint();
        });
        Self {
            label,
            job,
            rx,
            started: Instant::now(),
        }
    }
}
