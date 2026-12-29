//! Create a separate archive for each selected item.
use super::*;

#[derive(Default)]
pub(crate) struct Separate {}

impl Separate {
    /// Whether the window for a new archive makes several.
    pub(super) fn is_on(&self) -> bool {
        false
    }

    /// The window for a new archive was closed.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// In the window for a new archive.
    pub(super) fn separate_option(&mut self, _: &mut Ui, _: Palette) {}

    /// The main button was pressed while this is on. Asks for a folder, takes
    /// the inputs from `pending` and puts the jobs into the queue.
    pub(super) fn create_separately(&mut self, _: &Context, _: Format) {}
}
