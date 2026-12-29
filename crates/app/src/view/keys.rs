//! Keys and mouse buttons of the main window, and the places to go back to.
use super::*;

#[derive(Default)]
pub(crate) struct Keys {}

/// The field that filters the list.
pub(super) fn filter_id() -> Id {
    Id::new("filter-by-name")
}

impl App {
    /// Called while no window is open and nothing runs in front.
    pub(crate) fn window_keys(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.open_dialog(ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::Backspace)) && !ctx.wants_keyboard_input() {
            self.up();
        }
    }

    /// Before the list changes, with the old place and its selection still there.
    /// Also when the same place is read again.
    pub(crate) fn place_left(&mut self) {
        let _ = &self.keys;
    }

    /// A folder or an archive was read and is shown now.
    pub(crate) fn place_shown(&mut self) {}
}
