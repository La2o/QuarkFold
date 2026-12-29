//! Edits always write a new file. Preserve exact member names for the
//! engine, including when the browser is displaying a filtered subset.
use super::*;
use quarkfold_engine::Edits;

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
        "Current QFold archives are normally edited without unpacked temporary files. Older ones are unpacked to temporary files without encryption. The new archive gets the same password."
    } else {
        "This edit unpacks all files to temporary storage without encryption. The new archive gets the same password."
    }
}

#[derive(PartialEq)]
enum Change {
    Add,
    Rename,
    Remove,
}

pub(crate) struct Editor {
    archive: PathBuf,
    format: Format,
    /// The archive is QFold v6, so the engine copies unchanged blocks.
    copies: bool,
    /// What to know about an edit of a protected archive.
    protected: Option<&'static str>,
    selected: Vec<String>,
    mode: Change,
    additions: Vec<PathBuf>,
    rename: String,
}

impl Editor {
    pub(super) fn new(
        path: &Path,
        format: Format,
        indices: &BTreeSet<usize>,
        rows: &[Entry],
    ) -> Self {
        let selected = indices
            .iter()
            .map(|&i| rows[i].name.clone())
            .collect::<Vec<_>>();
        let rename = selected.first().cloned().unwrap_or_default();
        Self {
            archive: path.to_owned(),
            format,
            copies: quarkfold_engine::is_v6(path),
            protected: None,
            selected,
            mode: Change::Add,
            additions: vec![],
            rename,
        }
    }

    fn ready(&self) -> bool {
        match self.mode {
            Change::Add => !self.additions.is_empty(),
            Change::Rename => {
                self.selected.len() == 1
                    && !self.rename.trim().is_empty()
                    && self.rename != self.selected[0]
            }
            Change::Remove => !self.selected.is_empty(),
        }
    }

    fn task(self, output: PathBuf) -> Task {
        let mut changes = Edits::default();
        match self.mode {
            Change::Add => changes.add = self.additions,
            Change::Rename => changes.rename.push((self.selected[0].clone(), self.rename)),
            Change::Remove => {
                // Selecting a folder also removes every descendant. Send only
                // the top-level selected paths to avoid overlapping edits.
                let names = self
                    .selected
                    .iter()
                    .map(String::as_str)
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
        Task::Edit(self.archive, output, changes)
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

    fn options(&mut self, ui: &mut Ui, c: Palette) {
        selection(ui, std::slice::from_ref(&self.archive), c);
        rtl::row(ui, |ui| {
            ui.selectable_value(&mut self.mode, Change::Add, tr(ui.ctx(), "Add files"));
            ui.selectable_value(&mut self.mode, Change::Rename, tr(ui.ctx(), "Rename"));
            ui.selectable_value(&mut self.mode, Change::Remove, tr(ui.ctx(), "Remove"));
        });
        ui.add_space(6.);
        match self.mode {
            Change::Add => {
                ui.label(tr(
                    ui.ctx(),
                    "Add files or a folder at the top level of the new archive.",
                ));
                rtl::row(ui, |ui| {
                    if ui.button(tr(ui.ctx(), "Choose files…")).clicked()
                        && let Some(files) = FileDialog::new().pick_files()
                    {
                        self.additions = files;
                    }
                    if ui.button(tr(ui.ctx(), "Choose folder…")).clicked()
                        && let Some(folder) = FileDialog::new().pick_folder()
                    {
                        self.additions = vec![folder];
                    }
                });
                if !self.additions.is_empty() {
                    selection(ui, &self.additions, c);
                }
            }
            Change::Rename if self.selected.len() == 1 => {
                ui.add(Label::new(&self.selected[0]).truncate())
                    .on_hover_text(&self.selected[0]);
                ui.label(tr(ui.ctx(), "New path inside the archive"));
                ui.add(TextEdit::singleline(&mut self.rename).desired_width(f32::INFINITY));
                ui.small(tr(
                    ui.ctx(),
                    "Use / between folders. Renaming a folder moves its contents.",
                ));
            }
            Change::Rename => {
                ui.label(tr(
                    ui.ctx(),
                    "Close this dialog and select one file or folder to rename.",
                ));
            }
            Change::Remove if self.selected.is_empty() => {
                ui.label(tr(
                    ui.ctx(),
                    "Close this dialog and select the entries to remove.",
                ));
            }
            Change::Remove => {
                ui.colored_label(
                    c.amber,
                    tr(ui.ctx(), "Selected folders include all their contents."),
                );
                ui.label(locale::render(
                    ui.ctx(),
                    "Exclude {0} selected entries from the new archive",
                    &[&self.selected.len().to_string()],
                ));
                ScrollArea::vertical().max_height(76.).show_rows(
                    ui,
                    20.,
                    self.selected.len(),
                    |ui, range| {
                        for name in &self.selected[range] {
                            ui.add(Label::new(name).truncate()).on_hover_text(name);
                        }
                    },
                );
            }
        }
        ui.add_space(6.);
        ui.separator();
        if let Some(notice) = self.protected {
            ui.label(tr(ui.ctx(), "The original stays unchanged."));
            ui.colored_label(c.amber, tr(ui.ctx(), notice));
            return;
        }
        if self.copies {
            ui.label(tr(
                ui.ctx(),
                "The original stays unchanged. QuarkFold copies the parts that stay the same without unpacking them.",
            ));
            ui.small(tr(
                ui.ctx(),
                "The new copy keeps the compression of this archive and requires QuarkFold 0.5.0 or later.",
            ));
            return;
        }
        ui.label(tr(ui.ctx(), "The original stays unchanged. QuarkFold needs temporary space to unpack the entire archive and rebuild it."));
        if self.format == Format::Qf {
            ui.small(tr(
                ui.ctx(),
                "The new copy uses QFold v6 Balanced and requires QuarkFold 0.5.0 or later.",
            ));
        }
    }
}

impl App {
    pub(super) fn edit_button(&mut self, ui: &mut Ui) {
        if let Some(path) = &self.archive
            && let Some(format) = editable(path)
            && ui
                .button(tr(ui.ctx(), "Edit archive…"))
                .on_hover_text(tr(
                    ui.ctx(),
                    "Add files, rename an entry or remove selected entries in a new copy",
                ))
                .clicked()
        {
            let mut editor = Editor::new(path, format, &self.selected, &self.rows);
            editor.protected = self
                .archive_protected
                .then(|| protected_notice(format, self.archive_indexed));
            self.editor = Some(editor);
        }
    }

    /// Change the open archive under its own name, keep it open and offer Undo.
    /// `done` runs after the archive was read again. Not ready yet.
    #[allow(dead_code)] // For the editor and the update module.
    pub(super) fn save_in_place(
        &mut self,
        _: &Context,
        _changes: Edits,
        _done: fn(&mut App, &Context, quarkfold_engine::Summary),
    ) {
        self.error = Some("Saving into the same archive is not ready yet.".into());
    }

    pub(super) fn edit_dialog(&mut self, ctx: &Context, c: Palette) {
        let mut editor = self.editor.take().unwrap();
        let mut cancel = false;
        let mut target = None;
        let response = dialog(ctx, "archive-editor", c).show(ctx, |ui| {
            ui.set_width(510.);
            dialog_title(ui, Icon::Box, "Edit archive", c);
            ScrollArea::vertical()
                .id_salt("edit-options")
                .max_height((ctx.content_rect().height() - 178.).max(120.))
                .auto_shrink([false, true])
                .show(ui, |ui| editor.options(ui, c));
            action_row(ui, |ui| {
                if ui
                    .add_enabled_ui(editor.ready(), |ui| primary(ui, "Save as new archive…"))
                    .inner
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
        if cancel || response.should_close() {
            return;
        }
        if let Some(path) = target {
            match editor.destination(path, &self.queue) {
                Ok(path) => {
                    self.start(ctx, editor.task(path));
                    return;
                }
                Err(msg) => self.error = Some(msg),
            }
        }
        self.editor = Some(editor);
    }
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
            let ids = |prefix: &str| {
                rows.iter()
                    .enumerate()
                    .filter_map(|(i, e)| e.name.starts_with(prefix).then_some(i))
                    .collect()
            };
            let output = tmp.path().join("edited").with_extension(format.ext());
            let mut editor = Editor::new(&archive, format, &ids("docs/sub"), &rows);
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
                editor = Editor::new(&archive, format, &ids("docs/sub/note"), &rows);
                editor.mode = Change::Rename;
                assert!(!editor.ready());
                editor.rename = "docs/other".into();
            } else {
                editor.additions.push(addition.clone());
            }
            assert!(editor.ready());
            let task = editor.task(output.clone());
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
                Format::Zip => assert_eq!(fs::read(out.join("docs/other"))?, b"nested"),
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
                    &app.selected,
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
                        "Remove",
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
                    assert_eq!(shown("without unpacking"), copies);
                    assert_eq!(shown("temporary space"), !copies);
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
