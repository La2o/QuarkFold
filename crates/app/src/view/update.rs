//! Bring an archive up to date with the folder it was made from. Not ready yet.
use super::*;

#[derive(Default)]
pub(crate) struct Update {
    pub(super) open: bool,
}

impl Update {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The open archive was left or read again.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// The app is closing. Stop workers and remove temporary files.
    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// Drawn in the address row, next to Edit archive.
    pub(super) fn update_button(&mut self, _: &mut Ui) {}

    pub(super) fn update_dialog(&mut self, _: &Context, _: Palette) {
        self.update.close();
    }
}
