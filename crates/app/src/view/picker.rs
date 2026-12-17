//! Add accepts files and folders together. Only double-click navigates into a folder.
use super::*;

pub(crate) struct Picker {
    dir: PathBuf,
    rows: Vec<(PathBuf, bool)>,
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    error: Option<String>,
}

impl Picker {
    pub(crate) fn new(dir: PathBuf) -> Self {
        let mut rows = Vec::new();
        let error = fs::read_dir(&dir)
            .and_then(|mut entries| {
                entries.try_for_each(|entry| {
                    let entry = entry?;
                    rows.push((entry.path(), entry.file_type()?.is_dir()));
                    Ok(())
                })
            })
            .err()
            .map(|e| e.to_string());
        rows.sort_by_cached_key(|(p, dir)| (!*dir, filename(p).to_lowercase()));
        Self {
            dir,
            rows,
            selected: BTreeSet::new(),
            anchor: None,
            error,
        }
    }

    fn select(&mut self, i: usize, toggle: bool, range: bool) {
        if !toggle {
            self.selected.clear();
        }
        if range && let Some(a) = self.anchor {
            self.selected.extend(a.min(i)..=a.max(i));
        } else {
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
            self.anchor = Some(i);
        }
    }

    fn paths(&self) -> Vec<PathBuf> {
        self.selected
            .iter()
            .map(|&i| self.rows[i].0.clone())
            .collect()
    }

    fn with_folders(&self, folders: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        if folders.is_empty() {
            return None;
        }
        let mut inputs = self.paths();
        let mut seen: BTreeSet<_> = inputs.iter().cloned().collect();
        inputs.extend(folders.into_iter().filter(|path| seen.insert(path.clone())));
        Some(inputs)
    }

    fn show(&mut self, ui: &mut Ui, c: Palette) -> Option<Vec<PathBuf>> {
        let mut navigate = None;
        let mut accept = None;
        ui.set_width(582.);
        dialog_title(ui, Icon::Add, "Choose files and folders", c);
        ui.label(tr(
            ui.ctx(),
            "Click to select. Double-click a folder to look inside.",
        ));
        ui.horizontal(|ui| {
            let up = ui.add_enabled(
                self.dir.parent().is_some(),
                Button::new(tr(ui.ctx(), "Go up")),
            );
            if up.clicked() {
                navigate = self.dir.parent().map(Path::to_owned);
            }
            ui.menu_button(tr(ui.ctx(), "Browse"), |ui| {
                if ui.button(tr(ui.ctx(), "Home")).clicked() {
                    navigate = Some(home());
                    ui.close();
                }
                for root in drives::roots() {
                    if ui.button(root.display().to_string()).clicked() {
                        navigate = Some(root);
                        ui.close();
                    }
                }
            });
            let label = tr(ui.ctx(), "Select folders…");
            if ui.button(label).clicked()
                && let Some(folders) = FileDialog::new()
                    .set_title(label)
                    .set_directory(&self.dir)
                    .pick_folders()
            {
                accept = self.with_folders(folders);
            }
            let dir = self.dir.display().to_string();
            ui.add(Label::new(&dir).truncate()).on_hover_text(dir);
        });
        ui.separator();
        if let Some(err) = &self.error {
            ui.colored_label(c.amber, err);
        }
        let h = (ui.ctx().content_rect().height() - 260.).clamp(95., 368.);
        let row_height = ui.spacing().interact_size.y;
        let spacing = ui.spacing().item_spacing.y;
        let h = ((h + spacing) / (row_height + spacing)).floor() * (row_height + spacing) - spacing;
        ScrollArea::vertical()
            .id_salt(&self.dir)
            .max_height(h)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, self.rows.len(), |ui, range| {
                for i in range {
                    let (path, dir) = &self.rows[i];
                    let name = filename(path);
                    let mut selected = self.selected.contains(&i);
                    let (toggle, res) = ui
                        .horizontal(|ui| {
                            let toggle = ui.checkbox(&mut selected, "").changed();
                            let (rect, icon) =
                                ui.allocate_exact_size(Vec2::splat(18.), Sense::click());
                            draw(
                                ui.painter(),
                                rect.center(),
                                if *dir { Icon::Folder } else { Icon::File },
                                16.,
                                if *dir { c.amber } else { c.muted },
                            );
                            let res = ui
                                .add_sized(
                                    [ui.available_width(), row_height],
                                    Button::selectable(selected, &name)
                                        .right_text("")
                                        .truncate(),
                                )
                                .on_hover_text(&name);
                            (toggle, res.union(icon))
                        })
                        .inner;
                    if res.double_clicked()
                        && *dir
                        && self.anchor == Some(i)
                        && ui.input(|i| !i.modifiers.command && !i.modifiers.shift)
                    {
                        navigate = Some(path.clone());
                    } else if toggle || res.clicked() {
                        let mods = ui.input(|i| i.modifiers);
                        self.select(i, toggle || mods.command, mods.shift);
                    }
                }
            });
        action_row(ui, |ui| {
            let open = ui.add_enabled(
                !self.selected.is_empty(),
                Button::new(RichText::new(tr(ui.ctx(), "Open")).color(Color32::WHITE)).fill(ACCENT),
            );
            if open.clicked()
                || (!self.selected.is_empty()
                    && !ui.ctx().wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                accept = Some(self.paths());
            }
            if ui.button(tr(ui.ctx(), "Cancel")).clicked() {
                ui.close();
            }
            if ui
                .add_enabled(
                    self.dir.parent().is_some() && self.selected.is_empty(),
                    Button::new(tr(ui.ctx(), "Use this folder")),
                )
                .clicked()
            {
                accept = Some(vec![self.dir.clone()]);
            }
            ui.label(format!(
                "{} {}",
                self.selected.len(),
                tr(ui.ctx(), "selected")
            ));
        });
        if let Some(dir) = navigate {
            *self = Self::new(dir);
            return None;
        }
        accept
    }
}

impl App {
    pub(super) fn pick_inputs(&mut self, ctx: &Context, c: Palette) {
        let picker = self.picker.as_mut().unwrap();
        let res = dialog(ctx, "pick-inputs", c).show(ctx, |ui| picker.show(ui, c));
        if let Some(paths) = res.inner {
            self.pending = paths;
            self.picker = None;
        } else if res.should_close() {
            self.picker = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render(ctx: &Context, app: &mut App, events: Vec<Event>) -> FullOutput {
        let mut input = compact_input(1.);
        input.events = events;
        ctx.run(input, |ctx| app.dialogs(ctx))
    }
    fn click(ctx: &Context, app: &mut App, pos: Pos2, modifiers: Modifiers) {
        for pressed in [true, false] {
            let mut input = compact_input(1.);
            input.modifiers = modifiers;
            input.events = vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                },
            ];
            let _ = ctx.run(input, |ctx| app.dialogs(ctx));
        }
    }
    fn stable(ctx: &Context, app: &mut App) -> FullOutput {
        for _ in 0..3 {
            render(ctx, app, vec![]);
        }
        render(ctx, app, vec![])
    }
    #[test]
    fn open_accepts_folders_and_files_together() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_owned();
        fs::create_dir(root.join("First"))?;
        fs::create_dir(root.join("Second"))?;
        fs::write(root.join("report.txt"), b"test")?;
        for dark in [true, false] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.add();
            assert!(!app.browser_ready());
            let out = stable(&ctx, &mut app);
            for (i, name) in ["First", "Second", "report.txt"].iter().enumerate() {
                click(
                    &ctx,
                    &mut app,
                    visible_label(&out, name),
                    if i == 0 {
                        Modifiers::NONE
                    } else {
                        Modifiers::COMMAND
                    },
                );
            }
            let out = stable(&ctx, &mut app);
            click(&ctx, &mut app, visible_label(&out, "Open"), Modifiers::NONE);
            assert_eq!(
                app.pending,
                [
                    root.join("First"),
                    root.join("Second"),
                    root.join("report.txt")
                ]
            );
            assert_eq!(app.folder, root);
            assert!(app.picker.is_none());
        }
        Ok(())
    }

    #[test]
    fn double_click_browses_and_cancel_does_not_add() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_owned();
        let sub = root.join("Photos");
        fs::create_dir(&sub)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
        app.add();
        let pos = visible_label(&stable(&ctx, &mut app), "Photos");
        for _ in 0..2 {
            click(&ctx, &mut app, pos, Modifiers::NONE);
        }
        assert_eq!(app.picker.as_ref().unwrap().dir, sub);
        let pos = visible_label(&stable(&ctx, &mut app), "Cancel");
        click(&ctx, &mut app, pos, Modifiers::NONE);
        assert!(app.picker.is_none() && app.pending.is_empty());
        assert_eq!(app.folder, root);
        app.selected.insert(0);
        app.add();
        assert_eq!(app.pending, [sub]);
        Ok(())
    }

    #[test]
    fn folder_dialog_adds_whole_folders_and_keeps_checked_items() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let photos = root.join("Photos");
        let extra = root.join("Travel");
        fs::create_dir(&photos)?;
        fs::create_dir(&extra)?;
        fs::write(photos.join("example.txt"), b"sample")?;
        let mut picker = Picker::new(root.to_owned());
        picker.select(0, false, false);
        assert_eq!(picker.with_folders(vec![]), None);
        assert_eq!(
            picker.with_folders(vec![extra.clone(), photos.clone()]),
            Some(vec![photos, extra])
        );
        assert_eq!(picker.dir, root);
        Ok(())
    }

    #[test]
    fn icon_then_open_and_current_folder_both_choose_the_directory() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_owned();
        let sub = root.join("Photos");
        fs::create_dir(&sub)?;
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.add();
            let out = stable(&ctx, &mut app);
            let pos = visible_label(&out, "Photos");
            let icon = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == "Photos" => {
                        Some(pos2(t.pos.x - 29., pos.y))
                    }
                    _ => None,
                })
                .unwrap();
            click(&ctx, &mut app, icon, Modifiers::NONE);
            assert_eq!(
                app.picker.as_ref().unwrap().paths().as_slice(),
                std::slice::from_ref(&sub)
            );
            let open = visible_label(&stable(&ctx, &mut app), "Open");
            click(&ctx, &mut app, open, Modifiers::NONE);
            assert_eq!(app.pending.as_slice(), std::slice::from_ref(&sub));
            app.pending.clear();
            app.picker = Some(Picker::new(sub.clone()));
            let here = visible_label(&stable(&ctx, &mut app), "Use this folder");
            click(&ctx, &mut app, here, Modifiers::NONE);
            assert_eq!(app.pending.as_slice(), std::slice::from_ref(&sub));
        }
        Ok(())
    }

    #[test]
    fn xz_slider_changes_the_job_and_estimate_only() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.pending = vec!["file.txt".into()];
        app.format = Some(Format::Xz);
        let out = stable(&ctx, &mut app);
        let end = visible_label(&out, "9");
        click(&ctx, &mut app, end - vec2(16., 0.), Modifiers::NONE);
        assert_eq!(app.custom_level, Some(9));
        for task in [
            Task::Create(vec![], "sample.tar.xz".into()),
            Task::Preview(vec![], Format::Xz),
        ] {
            assert_eq!(
                app.job_for(&task).options.custom_level,
                Some((Format::Xz, 9))
            );
        }
        for task in [
            Task::Bench(vec![]),
            Task::Preview(vec![], Format::Zip),
            Task::Create(vec![], "test.zip".into()),
        ] {
            assert_eq!(app.job_for(&task).options.custom_level, None);
        }
        let pos = visible_label(&stable(&ctx, &mut app), "Balanced");
        click(&ctx, &mut app, pos, Modifiers::NONE);
        assert!(app.custom_level.is_none());
    }
}
