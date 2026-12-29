//! Checksums in File tools and in the menu of a row.
use super::*;

#[derive(Default)]
pub(crate) struct Checksums {}

impl Checksums {
    /// The name of the tab in File tools. Without one there is no tab.
    pub(super) fn tab(&self) -> Option<&'static str> {
        None
    }

    /// Whether the menu of a row has an entry for them.
    pub(super) fn in_menu(&self) -> bool {
        false
    }

    /// File tools or the app was closed.
    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

/// In the menu of a row. Returns whether it was chosen.
pub(super) fn menu_entry(_: &mut Ui) -> bool {
    false
}

impl App {
    /// The tab, below the tabs of File tools.
    pub(super) fn checksum_tools(&mut self, _: &Context, _: &mut Ui, _: Palette) {}

    /// The entry of the menu was chosen. The selection includes the row.
    pub(super) fn open_checksums(&mut self, _: &Context) {}
}
