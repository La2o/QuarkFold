//! Convert the open archive and show the space it saves. Not ready yet.
use super::*;

#[derive(Default)]
pub(crate) struct Repack {
    pub(super) open: bool,
}

impl Repack {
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
    pub(super) fn repack_button(&mut self, _: &mut Ui) {}

    pub(super) fn repack_dialog(&mut self, _: &Context, _: Palette) {
        self.repack.close();
    }
}
