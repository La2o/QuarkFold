use super::*;
use std::sync::Mutex;

/// Optional desktop status. CLI jobs skip this lock and all filename copies.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub phase: &'static str,
    pub format: Option<Format>,
    pub items: usize,
    // Logical offset and size of a serial operation. Concurrent batches
    // share one total and cannot report file progress by subtraction.
    file_range: Option<(u64, u64)>,
    // Item, finished bytes and size of a file that several threads work on.
    file_part: Option<(usize, u64, u64)>,
    /// High-water mark of the staged archive. None outside archive creation.
    pub archive_bytes: Option<u64>,
    /// Compressed input bytes read and file size for sequential TAR streams.
    /// The ordinary counters continue to track decompressed bytes.
    pub stream: Option<(u64, u64)>,
    pub active: Vec<(usize, String)>,
}

impl Progress {
    pub fn file_progress(&self, processed: u64) -> Option<(u64, u64)> {
        if let Some((item, done, size)) = self.file_part
            && self.active.first().is_some_and(|(first, _)| *first == item)
        {
            return Some((done, size));
        }
        let (start, size) = self.file_range?;
        Some((processed.saturating_sub(start).min(size), size))
    }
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
            (p.file_range, p.file_part) = (None, None);
        });
    }

    pub(super) fn archive_bytes(&self, size: u64) {
        self.update(|p| p.archive_bytes = Some(size));
    }

    pub(super) fn stream_progress(&self, read: u64, size: u64) {
        self.update(|p| p.stream = Some((read, size)));
    }

    pub(super) fn item(&self, index: usize, name: &str) {
        self.file_item(index, name, 0);
    }

    pub(super) fn file_item(&self, index: usize, name: &str, size: u64) {
        self.update(|p| {
            p.file_range = (size > 0).then(|| (self.done.load(Relaxed), size));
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
        self.update(|p| {
            p.file_range = None;
            p.active.push((index + 1, name.to_owned()));
        });
    }

    /// Finished bytes of a file that was started as a parallel item.
    pub(super) fn file_part(&self, index: usize, done: u64, size: u64) {
        self.update(|p| p.file_part = Some((index + 1, done, size)));
    }

    pub(super) fn finished_item(&self, index: usize) {
        self.update(|p| p.active.retain(|(i, _)| *i != index + 1));
    }
}

#[test]
fn serial_file_progress_is_local_to_each_entry() {
    let mut job = Job::default();
    job.track_items();
    job.begin("Archiving", Zip);
    job.done.store(41 << 30, Relaxed);
    job.file_item(71, "large", 64 << 30);
    let p = job.progress().unwrap();
    assert_eq!(p.file_progress(47 << 30), Some((6 << 30, 64 << 30)));
    assert_eq!(p.file_progress(107 << 30), Some((64 << 30, 64 << 30)));
    job.parallel_item(72, "other");
    assert_eq!(job.progress().unwrap().file_progress(47 << 30), None);
    job.file_item(73, "next", 100);
    job.phase("Saving archive", 74);
    assert_eq!(job.progress().unwrap().file_progress(47 << 30), None);
}

#[test]
fn a_file_in_pieces_shows_only_its_own_bytes() {
    let mut job = Job::default();
    job.track_items();
    job.begin("Archiving", Zip);
    job.phase("Archiving", 2);
    job.parallel_item(0, "first");
    job.parallel_item(1, "second");
    let shown = || job.progress().unwrap().file_progress(90);
    assert_eq!(shown(), None);
    job.file_part(0, 20, 50);
    assert_eq!(shown(), Some((20, 50)));
    job.finished_item(0);
    assert_eq!(shown(), None);
    job.file_part(1, 10, 40);
    assert_eq!(shown(), Some((10, 40)));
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
