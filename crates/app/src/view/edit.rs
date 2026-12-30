//! The window for changes to the open archive. Delete, Rename, the menu of a
//! row and dropped files open it with everything filled in.
use super::*;
use in_place::{After, join};
use quarkfold_engine::Edits;
use std::collections::HashSet;

pub(super) fn editable(path: &Path) -> Option<Format> {
    let ext = path.extension()?.to_str()?;
    [Format::Qf, Format::Seven, Format::Zip]
        .into_iter()
        .find(|format| ext.eq_ignore_ascii_case(format.ext()))
}

/// Where an edit of a protected archive puts its files. The app cannot tell the
/// versions of an encrypted QFold archive apart, except that the first ones
/// have no index.
pub(super) fn protected_notice(format: Format, indexed: bool) -> &'static str {
    if format == Format::Qf && indexed {
        "The password stays the same. Older QFold archives are unpacked to temporary files without encryption while saving."
    } else {
        "The password stays the same. All files are unpacked to temporary files without encryption while saving."
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    Add,
    Rename,
    Remove,
}

pub(crate) struct Editor {
    archive: PathBuf,
    format: Format,
    /// The archive is QFold v6, so the engine copies unchanged blocks.
    copies: bool,
    bytes: u64,
    /// Recovery records beside the archive that fit it.
    records: Option<String>,
    /// What to know about an edit of a protected archive.
    protected: Option<&'static str>,
    /// Exact names, also of folders that exist only as a part of longer names.
    selected: Vec<String>,
    folders: bool,
    /// Nothing would be left without the selection.
    everything: bool,
    pub(super) mode: Change,
    /// Opened for this change, so there is no choice of others.
    direct: bool,
    pub(super) additions: Vec<PathBuf>,
    /// The open archive and its previous version, which cannot be added.
    own: Vec<PathBuf>,
    left_out: bool,
    /// A folder of the archive that was pointed at, and the one to add to.
    offered: String,
    pub(super) target: String,
    /// The new name and folder of a renamed entry.
    pub(super) name: String,
    pub(super) folder: String,
    /// How many of the new paths the archive has already.
    clashes: usize,
    pub(super) replace: Option<bool>,
    /// Look for the new paths again.
    pub(super) changed: bool,
    /// The first frame, which still sees the key that opened the window.
    fresh: bool,
    /// The archive could not be changed under its own name.
    pub(super) failed: bool,
}

/// The folder and the last part of a path in an archive.
fn parts(path: &str) -> (&str, &str) {
    let path = path.trim_end_matches('/');
    path.rsplit_once('/').unwrap_or(("", path))
}

/// The folder that an entry is or lies in.
pub(super) fn folder_of(entry: &Entry) -> String {
    if entry.dir {
        entry.name.trim_end_matches('/').to_owned()
    } else {
        parts(&entry.name).0.to_owned()
    }
}

/// Text that can take several lines, from the right in Arabic.
pub(super) fn note(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.scope(|ui| {
        // The row is as high as the text, also with a single line.
        ui.spacing_mut().interact_size.y = 0.;
        rtl::row(ui, |ui| {
            let text = rtl::wrap(ui, text, FontId::proportional(size));
            ui.add(Label::new(RichText::new(text).size(size).color(color)).wrap());
        });
    });
}

fn choice(ui: &mut Ui, active: bool, text: &str, c: Palette) -> Response {
    let color = if active { c.blue } else { c.ink };
    ui.add(
        Button::new(RichText::new(text).color(color))
            .fill(if active { c.pale } else { c.paper })
            .stroke(Stroke::new(1.0_f32, if active { c.blue } else { c.line }))
            .corner_radius(7.),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

fn list(ui: &mut Ui, c: Palette, count: usize, mut row: impl FnMut(&mut Ui, usize)) {
    frame(c.paper, 7, c.line).corner_radius(7.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 20.;
        ScrollArea::vertical()
            .id_salt("edit-names")
            .max_height(if ui.ctx().content_rect().height() < 600. {
                70.
            } else {
                140.
            })
            .show_rows(ui, 20., count, |ui, range| {
                for i in range {
                    rtl::row(ui, |ui| row(ui, i));
                }
            });
    });
    ui.add_space(6.);
}

impl Editor {
    pub(super) fn new(path: &Path, format: Format, chosen: &[&Entry], rows: &[Entry]) -> Self {
        let names: HashSet<_> = chosen
            .iter()
            .map(|e| e.name.trim_end_matches('/'))
            .collect();
        let covered = |row: &Entry| {
            let name = row.name.trim_end_matches('/');
            let mut above = name.match_indices('/').map(|(n, _)| &name[..n]);
            names.contains(name) || above.any(|folder| names.contains(folder))
        };
        let (folder, name) = chosen.first().map_or(("", ""), |e| parts(&e.name));
        Self {
            archive: path.to_owned(),
            format,
            copies: quarkfold_engine::is_v6(path),
            bytes: fs::metadata(path).map_or(0, |meta| meta.len()),
            records: repair::records(path).map(|records| filename(&records)),
            protected: None,
            selected: chosen.iter().map(|e| e.name.clone()).collect(),
            folders: chosen.iter().any(|e| e.dir),
            everything: !names.is_empty() && rows.iter().all(covered),
            mode: Change::Add,
            direct: false,
            additions: vec![],
            own: vec![in_place::real(path)],
            left_out: false,
            offered: String::new(),
            target: String::new(),
            name: name.to_owned(),
            folder: folder.to_owned(),
            clashes: 0,
            replace: None,
            changed: false,
            fresh: true,
            failed: false,
        }
    }

    pub(super) fn add(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            let real = in_place::real(&path);
            self.left_out |= self.own.iter().any(|own| own.starts_with(&real));
            if !self.own.contains(&real) && !self.additions.contains(&path) {
                self.additions.push(path);
            }
        }
        self.changed = true;
    }

    fn new_path(&self) -> String {
        let folder = self.folder.replace('\\', "/");
        let folder: Vec<_> = folder.split('/').map(str::trim).collect();
        let folder: Vec<_> = folder.into_iter().filter(|part| !part.is_empty()).collect();
        join(&folder.join("/"), self.name.trim())
    }

    fn check(&mut self, rows: &[Entry]) {
        self.changed = false;
        self.clashes = match self.mode {
            Change::Add => {
                let names = self
                    .additions
                    .iter()
                    .map(|p| join(&self.target, &filename(p)));
                in_place::taken(rows.iter(), &names.collect::<Vec<_>>())
            }
            Change::Rename if self.selected.len() == 1 => {
                let old = self.selected[0].trim_end_matches('/');
                // Another spelling of the same name is not a clash with itself.
                let others = rows.iter().filter(|row| {
                    let rest = row.name.strip_prefix(old);
                    !rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                });
                in_place::taken(others, &[self.new_path()])
            }
            _ => 0,
        };
        if self.clashes == 0 {
            self.replace = None;
        }
    }

    fn unusable(&self) -> bool {
        self.name.contains(['\\', '/'])
            || self
                .new_path()
                .contains([':', '*', '?', '"', '<', '>', '|'])
    }

    pub(super) fn ready(&self) -> bool {
        match self.mode {
            Change::Add => {
                !self.additions.is_empty() && (self.clashes == 0 || self.replace.is_some())
            }
            Change::Rename => {
                self.selected.len() == 1
                    && !self.name.trim().is_empty()
                    && !self.unusable()
                    && self.clashes == 0
                    && self.new_path() != self.selected[0].trim_end_matches('/')
            }
            Change::Remove => !self.selected.is_empty() && !self.everything,
        }
    }

    /// Something was entered that another kind of change would leave behind.
    fn entered(&self) -> bool {
        match self.mode {
            Change::Add => !self.additions.is_empty(),
            Change::Rename => {
                self.selected.len() == 1
                    && self.new_path() != self.selected[0].trim_end_matches('/')
            }
            Change::Remove => false,
        }
    }

    /// The edit that renames or deletes. Additions need a look at the disk.
    pub(super) fn edits(&self) -> Edits {
        let mut changes = Edits::default();
        match self.mode {
            Change::Add => {}
            Change::Rename => {
                let old = self.selected[0].trim_end_matches('/');
                changes.rename.push((old.to_owned(), self.new_path()));
            }
            Change::Remove => {
                // Selecting a folder also removes every descendant. Send only
                // the top-level selected paths to avoid overlapping edits.
                let names = self
                    .selected
                    .iter()
                    .map(|name| name.trim_end_matches('/'))
                    .collect::<BTreeSet<_>>();
                for &name in &names {
                    if !name
                        .match_indices('/')
                        .any(|(i, _)| names.contains(&name[..i]))
                    {
                        changes.remove.push(name.to_owned());
                    }
                }
            }
        }
        changes
    }

    /// The status line once the change is saved.
    fn message(&self, changes: &Edits) -> String {
        match (self.mode, &changes.remove[..], &self.additions[..]) {
            (Change::Rename, ..) => format!("Renamed to {}", self.name.trim()),
            (Change::Remove, [name], _) => format!("Deleted {} from the archive", parts(name).1),
            (Change::Remove, names, _) => {
                format!("Deleted {} items from the archive", names.len())
            }
            (Change::Add, _, [path]) => format!("Added {} to the archive", filename(path)),
            (Change::Add, _, paths) => format!("Added {} items to the archive", paths.len()),
        }
    }

    fn destination(&self, mut path: PathBuf, queue: &Queue) -> Result<PathBuf, String> {
        if path.extension().is_none() {
            path.set_extension(self.format.ext());
        }
        if editable(&path) != Some(self.format) {
            return Err(format!(
                "Save the copy with a .{} extension.",
                self.format.ext()
            ));
        }
        if path == self.archive || path.exists() || queue.reserved(&path) {
            return Err("Choose a new filename. This location already exists or is reserved for another job.".into());
        }
        Ok(path)
    }

    fn title(&self) -> (Icon, &'static str) {
        match self.mode {
            _ if !self.direct => (Icon::Box, "Edit archive"),
            Change::Add => (Icon::Add, "Add files"),
            Change::Rename => (Icon::File, "Rename"),
            Change::Remove => (Icon::Box, "Delete from the archive"),
        }
    }

    fn options(&mut self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        if self.failed {
            let text = "This archive could not be changed. You can try again or save the changes as a new archive.";
            note(ui, tr(ctx, text), 14., c.amber);
            ui.add_space(6.);
        }
        if !self.direct {
            let entered = self.entered();
            rtl::row(ui, |ui| {
                for (mode, label) in [
                    (Change::Add, "Add files"),
                    (Change::Rename, "Rename"),
                    (Change::Remove, "Delete"),
                ] {
                    let active = self.mode == mode;
                    let tab = |ui: &mut Ui| choice(ui, active, tr(ctx, label), c);
                    if ui.add_enabled_ui(active || !entered, tab).inner.clicked() {
                        self.mode = mode;
                        self.changed = true;
                    }
                }
            });
            if entered {
                let text = "Save this change before you choose another.";
                note(ui, tr(ctx, text), 13., c.muted);
            }
            ui.add_space(8.);
        }
        match self.mode {
            Change::Add => self.add_options(ui, c),
            Change::Rename if self.selected.len() == 1 => self.rename_options(ui, c),
            Change::Rename => {
                let text = "Close this dialog and select one file or folder to rename.";
                note(ui, tr(ctx, text), 14., c.ink);
            }
            Change::Remove if self.selected.is_empty() => {
                let text = "Close this dialog and select what to delete.";
                note(ui, tr(ctx, text), 14., c.ink);
            }
            Change::Remove => {
                list(ui, c, self.selected.len(), |ui, i| {
                    let name = &self.selected[i];
                    ui.add(Label::new(name).truncate()).on_hover_text(name);
                });
                if self.everything {
                    let text = "An archive cannot be empty. Keep at least one item, or delete the archive itself in its folder.";
                    note(ui, tr(ctx, text), 14., c.amber);
                } else if self.folders {
                    let text = "Folders are deleted with everything in them.";
                    note(ui, tr(ctx, text), 14., c.amber);
                }
            }
        }
        ui.add_space(2.);
        ui.separator();
        self.notes(ui, c);
    }

    fn add_options(&mut self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        rtl::row(ui, |ui| {
            if ui.button(tr(ctx, "Choose files…")).clicked()
                && let Some(files) = FileDialog::new().pick_files()
            {
                self.add(files);
            }
            if ui.button(tr(ctx, "Choose folder…")).clicked()
                && let Some(folder) = FileDialog::new().pick_folder()
            {
                self.add(vec![folder]);
            }
            if self.additions.is_empty() {
                ui.colored_label(c.muted, tr(ctx, "or drop files here"));
            }
        });
        ui.add_space(6.);
        if !self.additions.is_empty() {
            let mut gone = None;
            list(ui, c, self.additions.len(), |ui, i| {
                let path = &self.additions[i];
                let full = path.display().to_string();
                ui.with_layout(rtl::trailing(ctx), |ui| {
                    let label = tr(ctx, "Remove");
                    let button = ui.add(
                        Button::new(RichText::new("×").size(17.))
                            .small()
                            .frame(false),
                    );
                    button.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, format!("{label} {full}"))
                    });
                    if button.on_hover_text(label).clicked() {
                        gone = Some(i);
                    }
                    ui.with_layout(Flow::new(ctx).layout(), |ui| {
                        ui.add(Label::new(filename(path)).truncate())
                            .on_hover_text(&full);
                    });
                });
            });
            if let Some(i) = gone {
                self.additions.remove(i);
                self.changed = true;
            }
        }
        if self.left_out {
            let text = if self.records.is_some() {
                "The open archive, its previous version and their repair files are left out."
            } else {
                "The open archive and its previous version are left out."
            };
            note(ui, tr(ctx, text), 13., c.muted);
            ui.add_space(4.);
        }
        // The archive's own name stands for its top level.
        let archive = filename(&self.archive);
        rtl::row(ui, |ui| {
            ui.strong(tr(ctx, "Add to"));
            if self.offered.is_empty() {
                ui.add(Label::new(archive).truncate());
                return;
            }
            let short = |name: &str| {
                let mut text: String = name.chars().take(26).collect();
                if text.len() < name.len() {
                    text.push('…');
                }
                text
            };
            for (place, name) in [
                (self.offered.clone(), parts(&self.offered).1.to_owned()),
                (String::new(), archive),
            ] {
                let hint = join(&place, "");
                let hint = if place.is_empty() { &name } else { &hint };
                if choice(ui, self.target == place, &short(&name), c)
                    .on_hover_text(hint)
                    .clicked()
                {
                    self.target = place;
                    self.changed = true;
                }
            }
        });
        if self.clashes == 0 {
            return;
        }
        ui.add_space(4.);
        let text = if self.clashes == 1 {
            tr(
                ctx,
                "One of these names is already in the archive. What should happen?",
            )
            .to_owned()
        } else {
            let count = self.clashes.to_string();
            let text = "{0} of these names are already in the archive. What should happen?";
            locale::render(ctx, text, &[&count])
        };
        note(ui, &text, 14., c.amber);
        rtl::row(ui, |ui| {
            for (replace, label) in [(true, "Replace"), (false, "Keep both")] {
                if choice(ui, self.replace == Some(replace), tr(ctx, label), c).clicked() {
                    self.replace = Some(replace);
                }
            }
        });
        if let Some(replace) = self.replace {
            let text = if replace {
                "Files with the same name are replaced. Other files in the same folders stay."
            } else {
                "The added files and folders get a number behind their names."
            };
            note(ui, tr(ctx, text), 13., c.muted);
        }
    }

    fn rename_options(&mut self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        let align = Flow::new(ctx).align().x();
        let field = |ui: &mut Ui, label: &str, text: &mut String| {
            rtl::row(ui, |ui| ui.strong(tr(ctx, label)));
            TextEdit::singleline(text)
                .desired_width(f32::INFINITY)
                .horizontal_align(align)
                .show(ui)
        };
        // The present name is selected, and has to stay readable.
        ui.visuals_mut().selection.bg_fill = c.blue.gamma_multiply(0.3);
        let mut name = field(ui, "New name", &mut self.name);
        if self.fresh {
            // Typing replaces the name but keeps what says the type of the file.
            let stem = match self.name.rsplit_once('.') {
                Some((stem, _)) if !self.folders && !stem.is_empty() => stem,
                _ => &self.name,
            };
            let range = text::CCursorRange::two(
                text::CCursor::new(0),
                text::CCursor::new(stem.chars().count()),
            );
            name.state.cursor.set_char_range(Some(range));
            name.state.store(ctx, name.response.id);
            name.response.request_focus();
        }
        ui.add_space(4.);
        let folder = field(ui, "Folder in the archive", &mut self.folder).response;
        self.changed |= name.response.changed() || folder.changed();
        let (text, color) = if self.unusable() {
            (r#"A name cannot contain \ / : * ? " < > |"#, c.amber)
        } else if self.clashes > 0 {
            (
                "This name is already in the archive. Choose another one.",
                c.amber,
            )
        } else {
            (
                "Change the folder to move it. Use / between folders, or leave it empty for the top level.",
                c.muted,
            )
        };
        note(ui, tr(ctx, text), 13., color);
    }

    /// What saving in the same archive means.
    fn notes(&self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        let text = "You can undo this until you leave the archive. The previous version stays next to it until then and needs {0}.";
        let text = locale::render(ctx, text, &[&size(self.bytes)]);
        note(ui, &text, 13., c.muted);
        if let Some(notice) = self.protected {
            note(ui, tr(ctx, notice), 13., c.amber);
        } else if !self.copies {
            let text = "Saving packs the whole archive again. This takes longer and needs extra space for a while.";
            note(ui, tr(ctx, text), 13., c.muted);
        }
        if self.format == Format::Qf && !self.copies && self.protected.is_none() {
            let text = "After saving, opening it requires QuarkFold 0.5.0 or later.";
            note(ui, tr(ctx, text), 13., c.muted);
        }
        if let Some(records) = &self.records {
            repair::edit_notice(ui, records, c);
        }
    }
}

impl App {
    /// The format of the open archive if it can be edited.
    pub(crate) fn editing(&self) -> Option<Format> {
        self.archive.as_deref().and_then(editable)
    }

    /// `direct`: the window is only for this change.
    pub(super) fn open_editor(&mut self, mode: Change, direct: bool, folder: String) {
        let (Some(format), Some(path)) = (self.editing(), &self.archive) else {
            return;
        };
        let selected = self.selected.iter();
        let selected: Vec<_> = selected.map(|&i| self.tree.entry(&self.rows, i)).collect();
        let mut editor = Editor::new(path, format, &selected, &self.rows);
        editor.protected = self
            .archive_protected
            .then(|| protected_notice(format, self.archive_indexed));
        let copy = self.undo.as_ref().map(|undo| in_place::real(undo.copy()));
        editor.own.extend(copy);
        let own = editor.own.iter();
        let records: Vec<_> = own.filter_map(|file| repair::records(file)).collect();
        editor.own.extend(records);
        editor.mode = mode;
        editor.direct = direct;
        editor.target.clone_from(&folder);
        editor.offered = folder;
        self.editor = Some(editor);
    }

    fn selected_folder(&self) -> String {
        match self.selected.first() {
            Some(&id) if self.selected.len() == 1 => folder_of(self.tree.entry(&self.rows, id)),
            _ => String::new(),
        }
    }

    pub(super) fn edit_button(&mut self, ui: &mut Ui) {
        if self.editing().is_some()
            && ui
                .button(tr(ui.ctx(), "Edit archive…"))
                .on_hover_text(tr(ui.ctx(), "Add, rename or delete files in this archive"))
                .clicked()
        {
            self.open_editor(Change::Add, false, self.selected_folder());
        }
    }

    pub(super) fn edit_keys(&mut self, ctx: &Context) {
        // A row reached with Tab has the focus too, and there the keys work.
        let focused = ctx.memory(|m| m.focused());
        let typing = focused.is_some_and(|id| TextEdit::load_state(ctx, id).is_some());
        if self.editing().is_none()
            || self.selected.is_empty()
            || !self.browser_ready()
            || self.queue.showing()
            || typing
            || Popup::is_any_open(ctx)
        {
            return;
        }
        let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::Delete) {
            self.open_editor(Change::Remove, true, String::new());
        } else if pressed(Key::F2) && self.selected.len() == 1 {
            self.open_editor(Change::Rename, true, String::new());
        }
    }

    /// The menu of a row, or of the space below the rows if `id` is missing.
    pub(super) fn row_menu(ui: &mut Ui, selected: Option<usize>) -> Option<Change> {
        let ctx = &ui.ctx().clone();
        ui.set_min_width(190.);
        let mut chosen = None;
        let mut item = |enabled: bool, label: &str, key: &str, change| {
            let key = RichText::new(tr(ctx, key)).weak();
            let label = tr(ctx, label);
            let button = if locale::rtl(ctx) {
                Button::new((key, Atom::grow(), label))
            } else {
                Button::new((label, Atom::grow(), key))
            };
            let response = ui.add_enabled(enabled, button);
            if response.clicked() {
                chosen = Some(change);
                ui.close();
            }
            response
        };
        item(true, "Add files…", "", Change::Add);
        if let Some(count) = selected {
            item(count == 1, "Rename…", "F2", Change::Rename)
                .on_disabled_hover_text(tr(ctx, "Select a single item to rename it."));
            item(true, "Delete…", "Del", Change::Remove);
        }
        chosen
    }

    /// Dropped files go into the open archive. Shows where while they hover.
    pub(super) fn drop_zone(&mut self, ctx: &Context, area: Rect) {
        let folder = self.drop_into.take().unwrap_or_default();
        if !self.takes_files() {
            return;
        }
        let dropped = dropped_files(ctx);
        if !dropped.is_empty() {
            self.open_editor(Change::Add, true, folder);
            if let Some(editor) = &mut self.editor {
                editor.add(dropped);
            }
        } else if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let c = Palette::new(self.dark);
            let archive = self.archive.as_deref().map(filename).unwrap_or_default();
            let place = if folder.is_empty() { &archive } else { &folder };
            let text = locale::render(ctx, "Drop to add to {0}", &[place]);
            let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop-files")));
            painter.rect_stroke(
                area.shrink(2.),
                9.,
                Stroke::new(2_f32, c.blue),
                StrokeKind::Inside,
            );
            let mut job =
                text::LayoutJob::simple_singleline(text, FontId::proportional(15.), Color32::WHITE);
            job.wrap = text::TextWrapping::truncate_at_width(area.width() - 80.);
            let galley = painter.layout_job(job);
            let at = area.center_bottom() - vec2(0., 40.);
            let label = Rect::from_center_size(at, galley.size() + vec2(32., 18.));
            painter.rect_filled(label, 9., ACCENT);
            painter.galley(label.min + vec2(16., 9.), galley, Color32::WHITE);
            // No event tells that the mouse moves on.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    pub(crate) fn takes_files(&self) -> bool {
        self.editing().is_some() && self.browser_ready() && !self.queue.showing()
    }

    pub(super) fn edit_dialog(&mut self, ctx: &Context, c: Palette) {
        let mut editor = self.editor.take().unwrap();
        if editor.mode == Change::Add {
            let dropped = dropped_files(ctx);
            if !dropped.is_empty() {
                editor.add(dropped);
            }
        }
        if editor.changed {
            editor.check(&self.rows);
        }
        let mut save = false;
        let mut cancel = false;
        let mut target = None;
        let response = dialog(ctx, "archive-editor", c).show(ctx, |ui| {
            ui.set_width(510.);
            let (icon, title) = editor.title();
            dialog_title(ui, icon, title, c);
            ScrollArea::vertical()
                .id_salt("edit-options")
                .max_height((ctx.content_rect().height() - 178.).max(120.))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    editor.options(ui, c);
                    self.names_notice(ui, c);
                });
            if editor.changed {
                editor.check(&self.rows);
            }
            action_row(ui, |ui| {
                let ready = editor.ready();
                save = ui
                    .add_enabled_ui(ready, |ui| primary(ui, "Save changes"))
                    .inner;
                if ui
                    .add_enabled(ready, Button::new(tr(ctx, "Save as new archive…")))
                    .on_hover_text(tr(ctx, "Leaves this archive as it is."))
                    .clicked()
                {
                    let ext = editor.format.ext();
                    let stem = editor
                        .archive
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy();
                    target = FileDialog::new()
                        .set_title(locale::native(
                            ui.ctx(),
                            "Save edited archive as a new file",
                        ))
                        .set_directory(editor.archive.parent().unwrap_or(&self.folder))
                        .set_file_name(format!("{stem} - edited.{ext}"))
                        .add_filter(locale::native(ui.ctx(), "Archive"), &[ext])
                        .save_file();
                }
                cancel = ui.button(tr(ui.ctx(), "Cancel")).clicked();
            });
        });
        // Enter saves, except on a button that has the focus.
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        save |= enter && !editor.fresh && editor.ready() && ctx.memory(|m| m.focused()).is_none();
        editor.fresh = false;
        if cancel || response.should_close() {
            return;
        }
        if save {
            return self.save_edit(ctx, editor, None);
        }
        if let Some(path) = target {
            match editor.destination(path, &self.queue) {
                Ok(path) => return self.save_edit(ctx, editor, Some(path)),
                Err(msg) => self.error = Some(msg),
            }
        }
        self.editor = Some(editor);
    }

    /// Save in the open archive, or as `output`.
    pub(super) fn save_edit(&mut self, ctx: &Context, mut editor: Editor, output: Option<PathBuf>) {
        let changes = editor.edits();
        let after = After {
            message: editor.message(&changes),
            show: changes.rename.iter().map(|(_, new)| new.clone()).collect(),
            done: |_, _, _| {},
        };
        editor.failed = output.is_none();
        let add = (editor.mode == Change::Add).then(|| {
            let replace = editor.replace == Some(true);
            let paths = (editor.additions.clone(), editor.own.clone());
            (editor.target.clone(), paths, replace)
        });
        let archive = editor.archive.clone();
        self.unsaved = Some(editor);
        let Some((folder, (paths, own), replace)) = add else {
            return self.apply_edit(ctx, changes, output, after);
        };
        let rows = self.rows.clone();
        let mut work = Work::new("Scanning", archive, move |job| {
            let (changes, show) = in_place::additions(&rows, &folder, &paths, &own, replace, job)?;
            let after = After {
                show,
                ..after.clone()
            };
            let output = output.clone();
            Ok(Box::new(move |app, ctx, cancelled| {
                if cancelled {
                    app.edit_stopped(ctx, Stopped::Cancelled);
                } else {
                    app.apply_edit(ctx, changes, output, after);
                }
            }))
        });
        work.stopped = App::edit_stopped;
        self.start(ctx, Task::Module(Box::new(work)));
    }

    fn apply_edit(&mut self, ctx: &Context, changes: Edits, output: Option<PathBuf>, after: After) {
        match (output, self.archive.clone()) {
            (Some(output), Some(archive)) => {
                self.start(ctx, Task::Edit(archive, output, changes));
            }
            _ => self.save_open(ctx, changes, after),
        }
    }
}

pub(crate) fn dropped_files(ctx: &Context) -> Vec<PathBuf> {
    let path = |file: &DroppedFile| file.path.clone();
    ctx.input(|i| i.raw.dropped_files.iter().filter_map(path).collect())
}

/// Where files are held over the window. Only Windows tells that, because
/// there are no mouse events while another program has the mouse.
pub(super) fn drag_position(ctx: &Context) -> Option<Pos2> {
    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
        let window = ctx.input(|i| i.viewport().inner_rect)?;
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: the call writes to the structure, which outlives it.
        let known = unsafe { GetCursorPos(&mut at) } != 0;
        let at = pos2(at.x as f32, at.y as f32) / ctx.pixels_per_point();
        known.then(|| at - window.min.to_vec2())
    }
    #[cfg(all(not(windows), not(test)))]
    {
        let _ = ctx;
        None
    }
    #[cfg(test)]
    ctx.pointer_latest_pos()
}

#[cfg(test)]
mod tests {
    use super::*;
    use quarkfold_engine::{create, extract, list};

    #[test]
    fn edit_controls_select_exact_members_and_reject_occupied_destinations() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("docs");
        fs::create_dir_all(source.join("sub"))?;
        fs::write(source.join("sub/note"), b"nested")?;
        fs::write(source.join("stay"), b"keep")?;
        let addition = tmp.path().join("new");
        fs::write(&addition, b"added")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let job = Job::default();
        for format in [Format::Qf, Format::Zip, Format::Seven] {
            let archive = tmp.path().join("original").with_extension(format.ext());
            create(&archive, std::slice::from_ref(&source), &job)?;
            let original = fs::read(&archive)?;
            let rows = list(&archive, &job)?;
            let named = |prefix: &str| -> Vec<&Entry> {
                rows.iter().filter(|e| e.name.starts_with(prefix)).collect()
            };
            let output = tmp.path().join("edited").with_extension(format.ext());
            let mut editor = Editor::new(&archive, format, &named("docs/sub"), &rows);
            assert!(!editor.ready() && editor.selected.len() == 2);
            assert_eq!(editor.copies, format == Format::Qf);
            assert!(editor.destination(archive.clone(), &app.queue).is_err());
            assert!(
                editor
                    .destination(output.with_extension("rar"), &app.queue)
                    .is_err()
            );
            app.queue
                .enqueue(vec![source.clone()], output.clone(), Job::default(), false)
                .unwrap();
            assert!(editor.destination(output.clone(), &app.queue).is_err());
            app.queue = Queue::default();
            assert_eq!(
                editor
                    .destination(tmp.path().join("edited"), &app.queue)
                    .unwrap(),
                output
            );
            if format == Format::Qf {
                editor.mode = Change::Remove;
            } else if format == Format::Zip {
                editor = Editor::new(&archive, format, &named("docs/sub/note"), &rows);
                editor.mode = Change::Rename;
                assert!(!editor.ready());
                editor.name = "other".into();
            } else {
                editor.additions.push(addition.clone());
            }
            assert!(editor.ready());
            let changes = if editor.mode == Change::Add {
                in_place::additions(&rows, "", &editor.additions, &[], false, &job)?.0
            } else {
                editor.edits()
            };
            let task = Task::Edit(archive.clone(), output.clone(), changes);
            let settings = app.job_for(&task);
            assert_eq!(settings.options.preset, format.default_preset());
            let worker = Running::start(&ctx, task, settings);
            assert!(matches!(
                worker.rx.recv_timeout(Duration::from_secs(30))??,
                Done::Created(..)
            ));
            let out = tmp.path().join(format.ext());
            extract(&output, &out, &job)?;
            assert_eq!(fs::read(out.join("docs/stay"))?, b"keep");
            match format {
                Format::Qf => assert!(!out.join("docs/sub").exists()),
                Format::Zip => assert_eq!(fs::read(out.join("docs/sub/other"))?, b"nested"),
                Format::Seven => assert_eq!(fs::read(out.join("new"))?, b"added"),
                _ => unreachable!(),
            }
            assert_eq!(fs::read(&archive)?, original);
        }
        Ok(())
    }

    #[test]
    fn edit_dialog_fits_minimum_window_in_both_themes() {
        assert_eq!(editable(Path::new("file.QFOLD")), Some(Format::Qf));
        assert_eq!(editable(Path::new("archive.jar")), None);
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.archive = Some("backup.qfold".into());
        app.rows = vec![Entry {
            name: "docs".into(),
            dir: true,
            size: 0,
        }];
        app.selected.insert(0);
        for dark in [true, false] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            for (mode, copies) in [
                (Change::Add, true),
                (Change::Rename, false),
                (Change::Remove, true),
                (Change::Remove, false),
            ] {
                let mut editor = Editor::new(
                    app.archive.as_ref().unwrap(),
                    Format::Qf,
                    &[&app.rows[0]],
                    &app.rows,
                );
                editor.mode = mode;
                editor.copies = copies;
                app.editor = Some(editor);
                // Keep the same context as the native window moves between monitors.
                for scale in [1., 1.25, 1.5, 2., 1.] {
                    let mut render = || {
                        ctx.run(compact_input(scale), |ctx| {
                            app.panels(ctx);
                            app.dialogs(ctx);
                        })
                    };
                    let _ = render();
                    let output = render();
                    assert_eq!(output.pixels_per_point, scale);
                    for label in [
                        "Edit archive…",
                        "Add files",
                        "Rename",
                        "Delete",
                        "Save changes",
                        "Save as new archive…",
                        "Cancel",
                    ] {
                        visible_label(&output, label);
                    }
                    let shown = |text: &str| {
                        output.shapes.iter().any(|s| {
                            matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(text))
                        })
                    };
                    assert!(shown("You can undo this"));
                    assert_eq!(shown("packs the whole archive again"), !copies);
                }
            }
        }
    }

    #[test]
    fn protected_zip_edit_never_publishes_plaintext() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let archive = tmp.path().join("locked.zip");
        let output = tmp.path().join("copy.zip");
        let file = tmp.path().join("private");
        fs::write(&file, b"confidential")?;
        let mut job = Job::default();
        job.set_password("never saved".into())?;
        create(&archive, &[file], &job)?;
        let task = Task::Edit(
            archive,
            output.clone(),
            Edits {
                rename: vec![("private".into(), "other".into())],
                ..Default::default()
            },
        );
        let ctx = Context::default();
        let worker = Running::start(&ctx, task, Job::default());
        let Done::PasswordNeeded(task, false) =
            worker.rx.recv_timeout(Duration::from_secs(30))??
        else {
            panic!("expected a password prompt")
        };
        assert!(!output.exists());
        let mut wrong = Job::default();
        wrong.set_password("a guess".into())?;
        let worker = Running::start(&ctx, task, wrong);
        let Done::PasswordNeeded(Task::Edit(_, _, changes), true) =
            worker.rx.recv_timeout(Duration::from_secs(30))??
        else {
            panic!("expected another try")
        };
        assert_eq!(changes.rename, [("private".into(), "other".into())]);
        assert!(!output.exists());
        assert_eq!(fs::read_dir(tmp.path())?.count(), 2);
        Ok(())
    }
}
