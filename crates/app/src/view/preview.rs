//! Show pictures and text of the open archive beside the list. Not ready yet.
use super::*;

#[derive(Default)]
pub(crate) struct MemberPreview;

impl MemberPreview {
    /// The open archive was left or read again.
    pub(crate) fn reset(&mut self) {
        *self = Self;
    }

    /// The app is closing. Stop the worker.
    pub(crate) fn close(&mut self) {
        *self = Self;
    }
}

impl App {
    /// Drawn in the address row, next to Edit archive.
    pub(super) fn preview_button(&mut self, _: &mut Ui) {}

    /// Drawn before the list, which takes the space that is left.
    pub(super) fn preview_panel(&mut self, _: &Context, _: Palette) {}
}
