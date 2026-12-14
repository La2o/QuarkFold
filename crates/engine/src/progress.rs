use super::*;
use std::sync::Mutex;

/// Optional desktop status. CLI jobs skip this lock and all filename copies.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub phase: &'static str,
    pub format: Option<Format>,
    pub items: usize,
    pub active: Vec<(usize, String)>,
}

impl Job {
    pub fn track_items(&mut self) {
        self.progress = Some(Mutex::default());
    }

    pub fn progress(&self) -> Option<Progress> {
        Some(self.progress.as_ref()?.lock().ok()?.clone())
    }

    fn update(&self, f: impl FnOnce(&mut Progress)) {
        if let Some(progress) = &self.progress
            && let Ok(mut p) = progress.lock()
        {
            f(&mut p);
        }
    }

    pub(super) fn begin(&self, phase: &'static str, format: Format) {
        self.done.store(0, Relaxed);
        self.total.store(0, Relaxed);
        self.update(|p| {
            *p = Progress {
                phase,
                format: Some(format),
                ..Progress::default()
            }
        });
    }

    pub(super) fn phase(&self, phase: &'static str, items: usize) {
        self.update(|p| {
            p.phase = phase;
            p.items = items;
            p.active.clear();
        });
    }

    pub(super) fn item(&self, index: usize, name: &str) {
        self.update(|p| {
            p.active.truncate(1);
            if let Some((i, s)) = p.active.first_mut() {
                *i = index + 1;
                name.clone_into(s);
            } else {
                p.active.push((index + 1, name.to_owned()));
            }
        });
    }

    pub(super) fn parallel_item(&self, index: usize, name: &str) {
        self.update(|p| p.active.push((index + 1, name.to_owned())));
    }

    pub(super) fn finished_item(&self, index: usize) {
        self.update(|p| p.active.retain(|(i, _)| *i != index + 1));
    }
}

#[test]
fn zip_progress_keeps_showing_unfinished_files() {
    let mut job = Job::default();
    job.track_items();
    job.begin("Archiving", Zip);
    job.phase("Archiving", 3);
    job.parallel_item(0, "first");
    job.parallel_item(1, "second");
    job.finished_item(1);
    let p = job.progress().unwrap();
    assert_eq!(p.active, [(1, "first".into())]);
    assert_eq!(p.items, 3);
    job.phase("Writing archive", 3);
    assert!(job.progress().unwrap().active.is_empty());
}
