//! Keys and mouse buttons of the main window, and the places to go back to.
use super::*;

/// How many places can be reached in each direction.
const MOST: usize = 50;

#[derive(Default)]
pub(crate) struct Keys {
    back: Vec<Visit>,
    forward: Vec<Visit>,
    here: Option<Visit>,
    /// The place that is being opened, and whether that is a step forward.
    going: Option<(Visit, bool)>,
    /// Says which places were gone, once the step has ended.
    skipped: Option<String>,
    /// The entry that the arrow keys start from. Sorting keeps it.
    pub(super) cursor: Option<usize>,
    /// How many rows Page Up and Page Down move.
    pub(super) page: usize,
    /// Tab has left the list, which is the last stop in the window.
    pub(super) onward: bool,
}

/// A folder or an open archive. Never saved, and never with a password.
struct Visit {
    /// For an archive the folder that Up leads to.
    folder: PathBuf,
    archive: Option<PathBuf>,
    /// The name of the selected row. Its number can change.
    selected: Option<String>,
}

impl Visit {
    fn same(&self, other: &Self) -> bool {
        self.archive == other.archive && (self.archive.is_some() || self.folder == other.folder)
    }

    fn path(&self) -> &Path {
        self.archive.as_deref().unwrap_or(&self.folder)
    }

    fn exists(&self) -> bool {
        match &self.archive {
            Some(archive) => archive.is_file(),
            None => fs::read_dir(&self.folder).is_ok(),
        }
    }
}

/// The field that filters the list.
pub(super) fn filter_id() -> Id {
    Id::new("filter-by-name")
}

/// The whole list. Its rows never have the focus themselves.
pub(super) fn list_id() -> Id {
    Id::new("file-list")
}

/// Whether the keys belong to the list and not to a button or a text field.
pub(super) fn list_has_keys(ctx: &Context) -> bool {
    let focused = ctx.memory(|m| m.focused());
    focused.is_none_or(|id| id == list_id())
}

/// The previous or the next place: `Some(true)` is a step forward.
fn step_pressed(ctx: &Context) -> Option<bool> {
    let mac = ctx.os() == os::OperatingSystem::Mac;
    let pressed = |button, arrow, bracket| {
        ctx.input_mut(|i| {
            i.pointer.button_pressed(button)
                || i.consume_key(Modifiers::ALT, arrow)
                || (mac && i.consume_key(Modifiers::COMMAND, bracket))
        })
    };
    if pressed(PointerButton::Extra1, Key::ArrowLeft, Key::OpenBracket) {
        Some(false)
    } else {
        pressed(PointerButton::Extra2, Key::ArrowRight, Key::CloseBracket).then_some(true)
    }
}

impl App {
    /// Called while no window is open and nothing runs in front.
    pub(crate) fn window_keys(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.keys.onward) {
            ctx.memory_mut(|m| m.move_focus(FocusDirection::Next));
        }
        self.step_ended();
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.open_dialog(ctx);
        }
        // That or a dropped file can have started a task.
        if !self.browser_ready() || Popup::is_any_open(ctx) {
            return;
        }
        // Esc in the filter only leaves the field and keeps the selection.
        let filter = ctx.read_response(filter_id());
        if filter.is_some_and(|field| field.lost_focus()) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }
        let focused = ctx.memory(|m| m.focused());
        if focused.is_some_and(|id| TextEdit::load_state(ctx, id).is_some()) {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(filter_id()));
            return;
        }
        if let Some(forward) = step_pressed(ctx) {
            // The arrow must not move the focus to another button as well.
            ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
            return self.step(ctx, forward);
        }
        if ctx.input(|i| i.key_pressed(Key::Backspace)) {
            return self.up();
        }
        if list_has_keys(ctx) {
            if focused.is_some() && !ctx.input(|i| i.key_pressed(Key::Tab)) {
                ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
            }
            self.list_keys(ctx);
        }
    }

    fn list_keys(&mut self, ctx: &Context) {
        use Key::*;
        self.refresh_rows();
        if self.visible_rows.is_empty() {
            return;
        }
        // A slow frame can bring several presses.
        let mut keys = Vec::new();
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                let Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                let taken = match key {
                    ArrowUp | ArrowDown | Home | End | PageUp | PageDown => {
                        modifiers.is_none() || modifiers.shift_only()
                    }
                    ArrowLeft | ArrowRight | Enter => modifiers.is_none(),
                    _ => false,
                };
                if taken {
                    keys.push((*key, modifiers.shift, *repeat));
                }
                !taken
            });
        });
        for (key, extend, repeat) in keys {
            let last = self.visible_rows.len() - 1;
            // Shift goes on from a folder that it could not select.
            let passing = self.keys.cursor;
            let passing = passing.filter(|&id| extend && !self.can_select(id));
            let at = passing.and_then(|id| self.position(id));
            let at = at.or_else(|| self.current_row());
            let page = self.keys.page.max(1);
            let row = match key {
                ArrowLeft | ArrowRight => {
                    let open = (key == ArrowRight) != locale::rtl(ctx);
                    if let Some(id) = self.marked()
                        && self.unfolds(id)
                        && self.tree.open(id) != open
                    {
                        self.toggle_branch(id);
                    }
                    continue;
                }
                Enter => {
                    // Holding the key must not open a file again and again.
                    if let Some(id) = self.marked()
                        && !repeat
                    {
                        return self.activate(ctx, id);
                    }
                    continue;
                }
                ArrowUp => at.map_or(last, |at| at.saturating_sub(1)),
                ArrowDown => at.map_or(0, |at| at + 1),
                PageUp => at.map_or(0, |at| at.saturating_sub(page)),
                PageDown => at.map_or(0, |at| at + page),
                Home => 0,
                _ => last,
            };
            self.go_to(row.min(last), extend);
        }
    }

    /// Down or Enter in the filter goes to the first hit. Called after the field
    /// was drawn, with the rows for its text.
    pub(super) fn leave_filter(&mut self, ctx: &Context) {
        if self.visible_rows.is_empty() || !self.browser_ready() || self.queue.showing() {
            return;
        }
        let field = ctx.read_response(filter_id());
        let left = field.is_some_and(|field| field.lost_focus());
        let inside = ctx.memory(|m| m.has_focus(filter_id()));
        let pressed =
            |key| ctx.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, key));
        if (inside && pressed(Key::ArrowDown)) || (left && pressed(Key::Enter)) {
            ctx.memory_mut(|m| m.request_focus(list_id()));
            self.go_to(0, false);
        }
    }

    /// Select this row, or everything from the start of the selection to it.
    fn go_to(&mut self, row: usize, extend: bool) {
        let start = if extend {
            self.anchor.or_else(|| self.current_row()).unwrap_or(row)
        } else {
            row
        };
        let range = &self.visible_rows[start.min(row)..=start.max(row)];
        let range = range.iter().copied();
        self.selected = range.filter(|&id| self.can_select(id)).collect();
        self.anchor = Some(start);
        self.keys.cursor = Some(self.visible_rows[row]);
        self.scroll_to = Some(row);
    }

    fn can_select(&self, id: usize) -> bool {
        id < self.rows.len() || self.folders_selectable()
    }

    fn position(&self, id: usize) -> Option<usize> {
        self.visible_rows.iter().position(|&i| i == id)
    }

    /// The position that the arrow keys start from.
    fn current_row(&self) -> Option<usize> {
        if self.selected.len() == 1 {
            return self.position(*self.selected.first()?);
        }
        let selected = || {
            let mut rows = self.visible_rows.iter();
            rows.position(|id| self.selected.contains(id))
        };
        let cursor = self.keys.cursor;
        cursor.and_then(|id| self.position(id)).or_else(selected)
    }

    /// The same, if the list marks that row.
    pub(super) fn marked_row(&self) -> Option<usize> {
        self.current_row().filter(|&row| {
            let id = self.visible_rows[row];
            self.selected.contains(&id) || !self.can_select(id)
        })
    }

    /// The entry of the only row that is marked in the list. A folder that
    /// cannot be selected can still be opened and closed.
    fn marked(&self) -> Option<usize> {
        let id = self.visible_rows[self.current_row()?];
        let marked = if self.selected.is_empty() {
            !self.can_select(id)
        } else {
            self.selected.len() == 1
        };
        marked.then_some(id)
    }

    /// Before the list changes, with the old place and its selection still there.
    /// Also when the same place is read again.
    pub(crate) fn place_left(&mut self) {
        let id = self.marked_row().map(|row| self.visible_rows[row]);
        let name = id.and_then(|id| self.tree.name(&self.rows, id));
        if let Some(here) = &mut self.keys.here {
            here.selected = name.map(str::to_owned);
        }
        self.keys.cursor = None;
    }

    /// A folder or an archive was read and is shown now.
    pub(crate) fn place_shown(&mut self) {
        let mut now = Visit {
            folder: self.folder.clone(),
            archive: self.archive.clone(),
            selected: None,
        };
        let going = self.keys.going.take();
        let going = going.filter(|(visit, _)| visit.same(&now));
        if let Some((visit, _)) = &going {
            if visit.folder.is_dir() {
                self.folder.clone_from(&visit.folder);
                now.folder.clone_from(&visit.folder);
            }
            if let Some(name) = &visit.selected {
                self.select_name(name);
            }
        }
        let keys = &mut self.keys;
        let Some(before) = keys.here.replace(now) else {
            return;
        };
        if keys.here.as_ref().is_some_and(|here| here.same(&before)) {
            return;
        }
        let list = if let Some((_, false)) = going {
            &mut keys.forward
        } else {
            if going.is_none() {
                keys.forward.clear();
            }
            &mut keys.back
        };
        list.push(before);
        if list.len() > MOST {
            list.remove(0);
        }
    }

    /// Go to the previous or the next place that is still there.
    fn step(&mut self, ctx: &Context, forward: bool) {
        let mut gone = Vec::new();
        let visit = loop {
            let keys = &mut self.keys;
            let list = if forward {
                &mut keys.forward
            } else {
                &mut keys.back
            };
            let Some(visit) = list.pop() else {
                break None;
            };
            // Without the places between them, two visits can be the same.
            if keys.here.as_ref().is_some_and(|here| here.same(&visit)) {
                continue;
            }
            if visit.exists() {
                break Some(visit);
            }
            gone.push(filename(visit.path()));
        };
        let skipped = match &gone[..] {
            [] => None,
            [name] => Some(format!("Skipped {name}. It can no longer be opened.")),
            _ => Some(format!(
                "Skipped {} places that can no longer be opened.",
                gone.len()
            )),
        };
        let Some(visit) = visit else {
            if let Some(skipped) = skipped {
                self.message = skipped;
            }
            return;
        };
        let (folder, archive) = (visit.folder.clone(), visit.archive.clone());
        self.keys.skipped = skipped;
        self.keys.going = Some((visit, forward));
        if let Some(archive) = archive {
            self.start(ctx, Task::Open(archive));
        } else {
            self.browse(folder);
            self.step_ended();
        }
    }

    /// A place that did not open is not kept: the next step has to get past an
    /// archive whose password is missing.
    fn step_ended(&mut self) {
        self.keys.going = None;
        let Some(skipped) = self.keys.skipped.take() else {
            return;
        };
        let usual = ["Ready", "Viewing archive", "Cancelled"].contains(&self.message.as_str())
            || self.message.starts_with("Indexed archive");
        if usual {
            self.message = skipped;
        } else if self.message != "Stopped" {
            // What happened to the copy for Undo is more important.
            self.message = format!("{}\n{skipped}", self.message);
        }
    }

    /// Select a row by its name again and unfold the folders above it.
    fn select_name(&mut self, name: &str) {
        self.refresh_rows();
        let packed = self.archive.is_some();
        let separator = if packed {
            '/'
        } else {
            std::path::MAIN_SEPARATOR
        };
        let name = name.trim_end_matches('/');
        for (end, _) in name.match_indices(separator) {
            if let Some(row) = self.row_named(&name[..end])
                && let id = self.visible_rows[row]
                && self.unfolds(id)
                && !self.tree.open(id)
            {
                self.toggle_branch(id);
            }
        }
        if let Some(row) = self.row_named(name) {
            self.go_to(row, false);
        }
    }

    fn row_named(&self, name: &str) -> Option<usize> {
        self.visible_rows.iter().position(|&id| {
            let row = self.tree.name(&self.rows, id);
            row.is_some_and(|row| row.trim_end_matches('/') == name)
        })
    }
}

#[cfg(test)]
mod tests;
