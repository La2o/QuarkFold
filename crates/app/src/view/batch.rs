//! Extract several archives into folders of their own. Not ready yet.
use super::*;

#[derive(Default)]
pub(crate) struct Batch {
    /// Turns the Extract button on for several archives.
    pub(super) ready: bool,
    pub(super) archives: Vec<PathBuf>,
}

impl Batch {
    pub(crate) fn is_open(&self) -> bool {
        !self.archives.is_empty()
    }

    /// The folder view shows something else. A run that is under way goes on.
    pub(crate) fn reset(&mut self) {}

    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// The selected rows, if there are several and all of them are archives.
    pub(super) fn batch_inputs(&self) -> Vec<PathBuf> {
        let archives = |&i: &usize| {
            let row = &self.rows[i];
            let path = self.folder.join(&row.name);
            (!row.dir && Format::detect(&path).is_ok()).then_some(path)
        };
        if !self.batch.ready || self.archive.is_some() || self.selected.len() < 2 {
            return Vec::new();
        }
        self.selected
            .iter()
            .map(archives)
            .collect::<Option<_>>()
            .unwrap_or_default()
    }

    pub(super) fn open_batch(&mut self, archives: Vec<PathBuf>) {
        self.batch.archives = archives;
    }

    pub(super) fn batch_dialog(&mut self, _: &Context, _: Palette) {
        self.batch.close();
    }
}
