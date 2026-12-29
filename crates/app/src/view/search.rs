//! Search for text inside the files of the open archive.
use super::*;

#[derive(Default)]
pub(crate) struct Find {}

impl Find {
    /// Another folder or archive is shown, or this one was read again.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// The hint in the filter field.
    pub(super) fn hint(&self) -> &'static str {
        "Filter by name"
    }

    /// Shown in the place of an empty list while the filter field has text.
    pub(super) fn nothing(&self) -> &'static str {
        "No matching files"
    }

    /// Room for `find_switch` in the address row.
    pub(super) fn switch_width(&self) -> f32 {
        0.
    }

    /// Room for `find_status` in the status line.
    pub(super) fn status_width(&self, _: &Ui) -> f32 {
        0.
    }

    /// A line of text from this file, shown behind its name in the list.
    pub(super) fn row_note(&self, _name: &str) -> Option<&str> {
        None
    }
}

impl App {
    /// Names or contents, in front of the filter field.
    pub(super) fn find_switch(&mut self, _: &mut Ui, _: Palette) {}

    /// After the filter field was drawn, to notice Enter.
    pub(super) fn find_field(&mut self, _: &Context, _: &Response) {}

    pub(super) fn find_status(&mut self, _: &mut Ui, _: Palette) {}
}
