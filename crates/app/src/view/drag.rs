//! Drag files out of the open archive into another program.
use super::*;

#[derive(Default)]
pub(crate) struct Drag {}

impl Drag {
    /// Whether the rows can be dragged.
    pub(super) fn ready(&self) -> bool {
        false
    }

    /// The archive is left. Returns what the user has to know about copies that
    /// could not be removed.
    pub(crate) fn leave(&mut self) -> Option<String> {
        None
    }

    /// The app closes.
    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// Before the window sees the input. Files of our own drag do not count as
    /// dropped files.
    pub(crate) fn drag_input(&mut self, _: &mut RawInput) {}

    /// Every frame, for the answers of our own drag.
    pub(super) fn drag_poll(&mut self, _: &Context) {}

    /// The mouse moves away with this row, which need not be selected.
    pub(super) fn drag_out(&mut self, _: &Context, _row: usize) {}
}
