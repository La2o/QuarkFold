//! Extract here: next to the archive, without asking for a folder. Also the
//! small window that Explorer opens for it.
use super::*;

#[derive(Default)]
pub(crate) struct Here {}

impl Here {
    pub(crate) fn is_open(&self) -> bool {
        false
    }

    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// Draws the small window in place of the main one, if this is one. It has to
    /// call `update_jobs` itself.
    pub(crate) fn small_window(&mut self, _: &Context) -> bool {
        false
    }

    /// In the toolbar, beside Extract all.
    pub(super) fn here_button(&mut self, _: &Context, _: &mut Ui, _: Palette) {}

    /// In the windows for an extraction. Returns whether it was pressed.
    pub(super) fn here_choice(&self, _: &mut Ui) -> bool {
        false
    }

    pub(super) fn extract_here(&mut self, _: &Context, _archives: Vec<PathBuf>) {
        // One click should not also move the archive.
        self.recycle.reset();
    }
}
