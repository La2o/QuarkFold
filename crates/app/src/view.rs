use super::*;
use icons::{Icon, draw};

mod dialogs;
mod edit;
mod links;
pub(super) use edit::Editor;
mod password;
mod queue;
pub(super) use queue::Queue;
mod tools;
use dialogs::{action_row, dialog, dialog_title, progress, result_table, selection};
pub(super) use password::PasswordPrompt;

#[cfg(test)]
pub(super) fn compact_input(scale: f32) -> RawInput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(830., 480.))),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    input
}

#[cfg(test)]
pub(super) fn visible_label(output: &FullOutput, label: &str) -> Pos2 {
    let bounds = compact_input(output.pixels_per_point).screen_rect.unwrap();
    output
        .shapes
        .iter()
        .find_map(|shape| {
            let Shape::Text(t) = &shape.shape else {
                return None;
            };
            // Right-aligned status links have their origin at the right edge.
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            (t.galley.text() == label
                && bounds.contains_rect(rect)
                && shape.clip_rect.expand(1.).contains_rect(rect))
            .then(|| rect.center())
        })
        .unwrap_or_else(|| panic!("missing or clipped {label} at {}x", output.pixels_per_point))
}

fn toolbar(ui: &mut Ui, icon: Icon, label: &str, color: Color32, enabled: bool) -> bool {
    let c = Palette::new(ui.visuals().dark_mode);
    let (r, response) = ui.allocate_exact_size(
        vec2(
            if label == "Extract selected" {
                116.
            } else {
                91.
            },
            66.,
        ),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    if matches!(icon, Icon::Add) {
        p.rect_filled(
            r.shrink2(vec2(2., 3.)),
            9.,
            if response.hovered() { ACCENT } else { c.pale },
        );
    } else if enabled && response.hovered() {
        p.rect_filled(r, 6., c.pale);
    }
    let bright = matches!(icon, Icon::Add) && response.hovered();
    draw(
        p,
        r.center() - vec2(0., 10.),
        icon,
        26.,
        if bright {
            Color32::WHITE
        } else if enabled {
            color
        } else {
            c.disabled
        },
    );
    p.text(
        r.center() + vec2(0., 16.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.5),
        if bright {
            Color32::WHITE
        } else if enabled {
            c.ink
        } else {
            c.muted
        },
    );
    let response = match icon {
        Icon::Parts => response.on_hover_text("Split or join files, create recovery records or repair a copy."),
        Icon::Extract if label == "Extract selected" => response.on_hover_text("Includes the contents of selected folders. Press Esc to clear the selection and extract everything."),
        _ => response,
    };
    response
        .on_hover_cursor(if enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Default
        })
        .clicked()
}
fn link(ui: &mut Ui, icon: Icon, text: &str, active: bool) -> bool {
    let c = Palette::new(ui.visuals().dark_mode);
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    let p = ui.painter().with_clip_rect(r);
    if response.hovered() || active {
        p.rect_filled(r, 5., if active { c.pale } else { c.line });
    }
    if active {
        p.rect_filled(
            Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 18.)),
            2.,
            c.blue,
        );
    }
    draw(
        &p,
        r.left_center() + vec2(18., 0.),
        icon,
        17.,
        if active { c.blue } else { c.muted },
    );
    p.text(
        r.left_center() + vec2(36., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.),
        if active { c.blue } else { c.ink },
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn primary(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .corner_radius(7.),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}
fn frame(fill: Color32, pad: i8, line: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(pad)
        .stroke(Stroke::new(1.0_f32, line))
}
fn section(ui: &mut Ui, text: &str) {
    let c = Palette::new(ui.visuals().dark_mode);
    ui.add_space(12.);
    ui.horizontal(|ui| {
        ui.add_space(6.);
        ui.label(RichText::new(text).strong().size(11.5).color(c.muted));
    });
    ui.add_space(5.);
}

impl App {
    pub fn panels(&mut self, ctx: &Context) {
        let c = Palette::new(self.dark);
        TopBottomPanel::top("tools")
            .show_separator_line(false)
            .exact_height(80.0)
            .frame(frame(c.surface, 6, c.line))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.add_space(5.);
                    if toolbar(ui, Icon::Add, "Add", c.blue, true) {
                        self.add();
                    }
                    let path = self.active();
                    let extract = if self.extracting_selection() {
                        "Extract selected"
                    } else {
                        "Extract all"
                    };
                    if toolbar(ui, Icon::Extract, extract, c.green, path.is_some()) {
                        let archive = path.clone().unwrap();
                        if Format::detect(&archive)
                            .is_ok_and(|f| f.supports_links() || f == Format::Zip)
                        {
                            self.links = LinkPolicy::Reject;
                            self.extract_prompt = Some(archive);
                        } else {
                            self.extract_dialog(ctx, archive);
                        }
                    }
                    if toolbar(ui, Icon::Test, "Test", c.violet, path.is_some()) {
                        self.start(ctx, Task::Test(path.unwrap()));
                    }
                    ui.separator();
                    if toolbar(ui, Icon::Open, "Open", c.amber, true) {
                        self.open_dialog(ctx);
                    }
                    if toolbar(ui, Icon::Folder, "Browse", c.blue, true)
                        && let Some(dir) =
                            FileDialog::new().set_directory(&self.folder).pick_folder()
                    {
                        self.browse(dir);
                    }
                    if toolbar(ui, Icon::Bench, "Benchmark", c.green, true) {
                        let mut files = self.inputs();
                        if files.is_empty() {
                            files = FileDialog::new()
                                .set_directory(&self.folder)
                                .pick_files()
                                .unwrap_or_default();
                        }
                        if !files.is_empty() {
                            self.benchmark_inputs = files;
                        }
                    }
                    if toolbar(ui, Icon::Parts, "File tools", c.violet, true) {
                        self.recovery_tab = self.tool_input().is_some_and(|p| tools::is_record(&p));
                        self.parts_dialog = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.available_width() >= 96. {
                            let wide = ui.available_width() >= 215.;
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(if wide { 150. } else { 42. }, 48.),
                                Sense::click(),
                            );
                            response.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, "About QuarkFold")
                            });
                            if response.hovered() || response.has_focus() {
                                ui.painter().rect_filled(rect, 7., c.pale);
                            }
                            Image::new(&self.logo).paint_at(
                                ui,
                                Rect::from_center_size(
                                    rect.left_center() + vec2(21., 0.),
                                    Vec2::splat(38.),
                                ),
                            );
                            if wide {
                                let left = rect.left_center() + vec2(46., 0.);
                                ui.painter().text(
                                    left - vec2(0., 9.),
                                    Align2::LEFT_CENTER,
                                    "QuarkFold",
                                    FontId::proportional(17.),
                                    c.ink,
                                );
                                ui.painter().text(
                                    left + vec2(0., 10.),
                                    Align2::LEFT_CENTER,
                                    "Created by La2o",
                                    FontId::proportional(12.),
                                    c.muted,
                                );
                            }
                            if response
                                .on_hover_text("About QuarkFold")
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.about = true;
                            }
                        }
                        ui.add_space(12.);
                        let label = if self.dark { "Light mode" } else { "Dark mode" };
                        let wide = ui.available_width() >= 122.;
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(if wide { 116. } else { 36. }, 36.),
                            Sense::click(),
                        );
                        ui.painter().rect(
                            rect,
                            7.,
                            if response.hovered() { c.pale } else { c.paper },
                            Stroke::new(1.0_f32, c.line),
                            StrokeKind::Inside,
                        );
                        draw(
                            ui.painter(),
                            rect.left_center() + vec2(18., 0.),
                            if self.dark { Icon::Sun } else { Icon::Moon },
                            19.,
                            if self.dark { c.amber } else { c.blue },
                        );
                        if wide {
                            ui.painter().text(
                                rect.left_center() + vec2(34., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(13.5),
                                c.ink,
                            );
                        }
                        response
                            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                        let current = ctx.options(|o| o.theme_preference);
                        let mut choice = current;
                        response.context_menu(|ui| {
                            for (pref, title) in [
                                (ThemePreference::System, "Follow system"),
                                (ThemePreference::Light, "Light mode"),
                                (ThemePreference::Dark, "Dark mode"),
                            ] {
                                if ui.selectable_value(&mut choice, pref, title).clicked() {
                                    ui.close();
                                }
                            }
                        });
                        let note = if current == ThemePreference::System {
                            "Following system. "
                        } else {
                            ""
                        };
                        if response
                            .on_hover_text(format!(
                                "{note}Switch to {}. Right-click for theme options.",
                                label.to_lowercase()
                            ))
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            choice = if self.dark {
                                ThemePreference::Light
                            } else {
                                ThemePreference::Dark
                            };
                        }
                        if choice != current {
                            ctx.set_theme(choice);
                            self.dark = ctx.theme() == Theme::Dark;
                            ctx.request_repaint();
                            if let Err(e) = theme::save(choice) {
                                self.message = format!("Could not save theme · {e}");
                            }
                        }
                    });
                });
            });
        TopBottomPanel::top("address")
            .show_separator_line(false)
            .exact_height(50.0)
            .frame(frame(c.paper, 8, c.line))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for icon in [Icon::Up, Icon::Refresh] {
                        let (r, response) =
                            ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(r, 4., c.line);
                        }
                        draw(ui.painter(), r.center(), icon, 17., c.muted);
                        if response
                            .on_hover_text(if matches!(icon, Icon::Up) {
                                "Go up"
                            } else {
                                "Refresh"
                            })
                            .clicked()
                        {
                            if matches!(icon, Icon::Up) {
                                self.up();
                            } else {
                                self.drives = drives::roots();
                                if let Some(p) = &self.archive {
                                    self.start(ctx, Task::Open(p.clone()));
                                } else {
                                    self.browse(self.folder.clone());
                                }
                            }
                        }
                    }
                    if let Some(path) = &self.archive
                        && let Some(format) = edit::editable(path)
                        && ui.add_enabled(!self.archive_protected, Button::new("Edit archive…"))
                            .on_hover_text("Add files, rename an entry or remove selected entries in a new copy")
                            .on_disabled_hover_text("Use quarkfold edit --password for protected archives.")
                            .clicked()
                    {
                        self.editor = Some(Editor::new(path, format, &self.selected, &self.rows));
                    }
                    let path = self
                        .archive
                        .as_ref()
                        .unwrap_or(&self.folder)
                        .display()
                        .to_string();
                    let (r, res) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 237., 32.),
                        Sense::click(),
                    );
                    ui.painter().rect(
                        r,
                        5.,
                        c.surface,
                        Stroke::new(1.0_f32, c.line),
                        StrokeKind::Inside,
                    );
                    draw(
                        ui.painter(),
                        r.left_center() + vec2(17., 0.),
                        if self.archive.is_some() {
                            Icon::Box
                        } else {
                            Icon::Folder
                        },
                        17.,
                        c.blue,
                    );
                    ui.painter().with_clip_rect(r.shrink(4.)).text(
                        r.left_center() + vec2(34., 0.),
                        Align2::LEFT_CENTER,
                        &path,
                        FontId::proportional(14.),
                        c.ink,
                    );
                    if res
                        .on_hover_text(format!("{path}\nClick to copy path"))
                        .clicked()
                    {
                        ctx.copy_text(path);
                        self.message = "Path copied".into();
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(220., 32.), Sense::hover());
                    ui.painter().rect(
                        r,
                        5.,
                        c.surface,
                        Stroke::new(1.0_f32, c.line),
                        StrokeKind::Inside,
                    );
                    draw(
                        ui.painter(),
                        r.left_center() + vec2(16., 0.),
                        Icon::Search,
                        16.,
                        c.muted,
                    );
                    if ui
                        .put(
                            Rect::from_min_max(r.min + vec2(30., 5.), r.max - vec2(6., 3.)),
                            TextEdit::singleline(&mut self.search)
                                .hint_text("Filter by name")
                                .frame(false),
                        )
                        .changed()
                    {
                        self.selected.clear();
                        self.anchor = None;
                    }
                });
            });
        TopBottomPanel::bottom("status")
            .show_separator_line(false)
            .exact_height(49.0)
            .frame(frame(c.paper, 9, c.line))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(4.);
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.), Sense::hover());
                    ui.painter().circle_filled(
                        r.center(),
                        4.,
                        if self.message == "Stopped" {
                            c.amber
                        } else {
                            c.green
                        },
                    );
                    let width = (ui.available_width()
                        - 340.
                        - if self.destination.is_some() { 90. } else { 0. })
                    .max(80.);
                    ui.allocate_ui(vec2(width, 30.), |ui| {
                        ui.add(Label::new(RichText::new(&self.message).size(13.)).truncate())
                            .on_hover_text(&self.message);
                    });
                    if let Some(p) = &self.destination
                        && ui.link("Show files").clicked()
                    {
                        self.browse(p.clone());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let idle = self.can_update();
                        self.updates.button(ui, idle);
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "{} items    |    {} selected",
                                self.rows.len(),
                                self.selected.len()
                            ))
                            .size(13.)
                            .color(c.muted),
                        );
                    });
                });
            });
        self.queue.panel(ctx, c);
        SidePanel::left("places")
            .show_separator_line(false)
            .resizable(false)
            .exact_width(186.)
            .frame(frame(c.paper, 9, c.line))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    section(ui, "LOCATIONS");
                    for (label, sub, icon) in [
                        ("Home", "", Icon::Home),
                        ("Desktop", "Desktop", Icon::Screen),
                        ("Downloads", "Downloads", Icon::Download),
                        ("Documents", "Documents", Icon::File),
                        ("Pictures", "Pictures", Icon::Photo),
                    ] {
                        let p = home().join(sub);
                        if p.is_dir()
                            && link(ui, icon, label, self.archive.is_none() && self.folder == p)
                        {
                            self.browse(p);
                        }
                    }
                    ui.add_space(14.);
                    ui.separator();
                    section(ui, "DRIVES");
                    let mut chosen = None;
                    let columns = if cfg!(windows) { 2 } else { 1 };
                    let current = self.archive.as_ref().unwrap_or(&self.folder);
                    let active = self
                        .drives
                        .iter()
                        .filter(|d| current.starts_with(d))
                        .max_by_key(|d| d.components().count());
                    for group in self.drives.chunks(columns) {
                        ui.columns(columns, |ui| {
                            for (ui, root) in ui.iter_mut().zip(group) {
                                let label = if root.parent().is_none() && !cfg!(windows) {
                                    "File system".into()
                                } else {
                                    filename(root)
                                };
                                if link(ui, Icon::Drive, &label, active == Some(root)) {
                                    chosen = Some(root.clone());
                                }
                            }
                        });
                    }
                    if let Some(path) = chosen {
                        self.browse(path);
                    }
                    ui.add_space(14.);
                    ui.separator();
                    section(ui, "RECENT ARCHIVES");
                    if self.recent.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(7.);
                            ui.label(RichText::new("No archives opened").size(13.).color(c.muted));
                        });
                    }
                    for p in self.recent.clone() {
                        if link(
                            ui,
                            Icon::Box,
                            &filename(&p),
                            self.archive.as_ref() == Some(&p),
                        ) {
                            self.start(ctx, Task::Open(p));
                        }
                    }
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(c.surface))
            .show(ctx, |ui| self.table(ctx, ui));
    }

    fn table(&mut self, ctx: &Context, ui: &mut Ui) {
        let c = Palette::new(self.dark);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 0., c.paper);
        let type_x = r.right() - 250.;
        for (x, title, align) in [
            (r.left() + 19., "Name", Align2::LEFT_CENTER),
            (type_x, "Type", Align2::LEFT_CENTER),
            (r.right() - 32., "Size", Align2::RIGHT_CENTER),
        ] {
            p.text(
                pos2(x, r.center().y),
                align,
                title,
                FontId::proportional(13.),
                c.muted,
            );
        }
        p.hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, c.line));
        // Scrolling an indexed archive should touch only the visible rows.
        // Rebuild matches once per query or directory change.
        if self.cached_query.as_ref() != Some(&self.search) {
            self.visible_rows.clear();
            let query = self.search.to_lowercase();
            if query.is_empty() {
                self.visible_rows.extend(0..self.rows.len());
            } else {
                self.visible_rows.extend(
                    self.rows.iter().enumerate().filter_map(|(i, row)| {
                        row.name.to_lowercase().contains(&query).then_some(i)
                    }),
                );
            }
            self.cached_query = Some(self.search.clone());
        }
        let indices = &self.visible_rows;
        if indices.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(if self.search.is_empty() {
                    "Drop files here or click Add to create an archive"
                } else {
                    "No matching files"
                })
            });
            return;
        }
        if (self.archive.is_none()
            || self.archive_indexed
            || self.archive.as_deref().and_then(edit::editable).is_some())
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A))
        {
            self.selected = indices.iter().copied().collect();
        }
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt((&self.folder, &self.archive))
            .auto_shrink([false, false])
            .show_rows(ui, 34., indices.len(), |ui, range| {
                for visible in range {
                    let idx = indices[visible];
                    let e = &self.rows[idx];
                    let (r, res) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
                    let p = ui.painter();
                    if self.selected.contains(&idx) {
                        p.rect_filled(r, 0., c.pale);
                        p.rect_filled(Rect::from_min_size(r.min, vec2(3., r.height())), 0., c.blue);
                    } else if res.hovered() {
                        p.rect_filled(r, 0., c.paper);
                    }
                    let path = Path::new(&e.name);
                    let archive = Format::detect(path).ok();
                    let (icon, color, kind) = if e.dir {
                        (Icon::Folder, c.amber, "Folder".into())
                    } else if let Some(f) = archive {
                        (
                            Icon::Box,
                            c.violet,
                            if hybrid_path(path) {
                                "Q6LAB".to_owned()
                            } else {
                                f.ext().to_uppercase()
                            },
                        )
                    } else {
                        (
                            Icon::File,
                            c.blue,
                            path.extension()
                                .map(|s| s.to_string_lossy().to_uppercase())
                                .unwrap_or("File".into()),
                        )
                    };
                    let y = r.center().y;
                    draw(p, r.left_center() + vec2(25., 0.), icon, 17., color);
                    let text = |a, b, value: &str, color| {
                        p.with_clip_rect(r.intersect(Rect::from_x_y_ranges(a..=b, r.y_range())))
                            .text(
                                pos2(a, y),
                                Align2::LEFT_CENTER,
                                value,
                                FontId::proportional(14.),
                                color,
                            );
                    };
                    text(r.left() + 44., type_x - 18., &e.name, c.ink);
                    text(type_x, r.right() - 135., &kind, c.muted);
                    if !e.dir {
                        p.text(
                            pos2(r.right() - 24., y),
                            Align2::RIGHT_CENTER,
                            size(e.size),
                            FontId::proportional(13.5),
                            c.muted,
                        );
                    }
                    if res.clicked() {
                        let mods = ctx.input(|i| i.modifiers);
                        if !mods.command {
                            self.selected.clear();
                        }
                        if mods.shift
                            && let Some(a) = self.anchor
                        {
                            self.selected
                                .extend(indices[a.min(visible)..=a.max(visible)].iter().copied());
                        } else {
                            if !self.selected.insert(idx) {
                                self.selected.remove(&idx);
                            }
                            self.anchor = Some(visible);
                        }
                    }
                    if res.double_clicked()
                        && self.archive.is_none()
                        && (e.dir || archive.is_some())
                    {
                        open = Some((self.folder.join(&e.name), e.dir));
                    }
                    res.on_hover_text(&e.name);
                }
            });
        if let Some((path, dir)) = open {
            if dir {
                self.browse(path)
            } else {
                self.start(ctx, Task::Open(path))
            }
        }
    }

    pub fn dialogs(&mut self, ctx: &Context) {
        let c = Palette::new(self.dark);
        if self.close_dialog(ctx, c) {
            return;
        }
        if let Some(r) = &mut self.running {
            let send = dialog(ctx, "progress", c)
                .show(ctx, |ui| progress(ui, r, c, "Background"))
                .inner;
            if send {
                self.queue.active = self.running.take();
            }
        } else if self.password_prompt.is_some() {
            self.password_dialog(ctx, c);
        } else if let Some(message) = self.error.clone() {
            let response = dialog(ctx, "error", c).show(ctx, |ui| {
                ui.set_width(390.);
                dialog_title(ui, Icon::Box, "Operation stopped", c);
                ui.add_space(10.);
                ui.label(message);
                ui.add_space(10.);
                if primary(ui, "Close") {
                    self.error = None;
                }
            });
            if response.should_close() {
                self.error = None;
            }
        } else if !self.skipped.is_empty() {
            self.skipped_dialog(ctx, c);
        } else if let Some((path, summary, elapsed)) = &self.passed {
            let response = dialog(ctx, "test-passed", c).show(ctx, |ui| {
                ui.set_width(388.);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                    draw(ui.painter(), rect.center(), Icon::Test, 28., c.green);
                    ui.label(RichText::new("Archive test passed").size(20.).strong());
                });
                ui.add_space(8.);
                ui.add(Label::new(RichText::new(filename(path)).strong()).truncate())
                    .on_hover_text(path.display().to_string());
                let noun = if summary.count == 1 {
                    "entry"
                } else {
                    "entries"
                };
                ui.colored_label(
                    c.muted,
                    format!(
                        "{} {noun}   ·   {} checked in {elapsed}",
                        summary.count,
                        size(summary.bytes)
                    ),
                );
                let mut close = false;
                action_row(ui, |ui| close = primary(ui, "OK"));
                close
            });
            if response.inner || response.should_close() || ctx.input(|i| i.key_pressed(Key::Enter))
            {
                self.passed = None;
            }
        } else if self.editor.is_some() {
            self.edit_dialog(ctx, c);
        } else if self.queue.showing() {
            self.queue_dialog(ctx, c);
        } else if self.about {
            let response = dialog(ctx, "about", c).show(ctx, |ui| {
                ui.set_width(350.);
                ui.horizontal(|ui| {
                    ui.add(Image::new(&self.logo).fit_to_exact_size(Vec2::splat(52.)));
                    ui.vertical(|ui| {
                        ui.heading("QuarkFold");
                        ui.colored_label(c.muted, concat!("Version ", env!("CARGO_PKG_VERSION")));
                    });
                });
                ui.add_space(10.);
                ui.label("QuarkFold and the .qfold archive format were created by La2o.");
                ui.add_space(6.);
                ui.hyperlink_to(
                    "Project history and credits",
                    "https://github.com/La2o/QuarkFold/blob/main/AUTHORS.md",
                );
                action_row(ui, |ui| {
                    if primary(ui, "Close") {
                        self.about = false;
                    }
                });
            });
            if response.should_close() {
                self.about = false;
            }
        } else if self.parts_dialog {
            self.show_parts(ctx, c);
        } else if !self.benchmark_inputs.is_empty() {
            self.show_benchmark(ctx, c);
        } else if let Some(path) = self.extract_prompt.clone() {
            let response = dialog(ctx, "extract", c).show(ctx, |ui| {
                ui.set_width(468.);
                dialog_title(ui, Icon::Extract, "Extract archive", c);
                selection(ui, std::slice::from_ref(&path), c);
                ui.label("Choose a new folder for the extracted files. The original archive stays in place.");
                if let Ok(format) = Format::detect(&path)
                    && (format.supports_links() || format == Format::Zip)
                {
                    self.link_options(ui, Some(format), true, c);
                }
                action_row(ui, |ui| {
                    if primary(ui, "Choose destination…") {
                        self.extract_dialog(ctx, path.clone());
                        if self.running.is_some() {
                            self.extract_prompt = None;
                        }
                    }
                    if ui.button("View contents").clicked() {
                        self.extract_prompt = None;
                        self.start(ctx, Task::Open(path));
                    }
                    if ui.button("Cancel").clicked() {
                        self.extract_prompt = None;
                    }
                });
            });
            if response.should_close() {
                self.extract_prompt = None;
            }
            if self.extract_prompt.is_none() {
                self.links = LinkPolicy::Reject;
            }
        } else if !self.pending.is_empty() {
            let response = dialog(ctx, "create", c).show(ctx, |ui| {
                ui.set_width(492.);
                dialog_title(ui, Icon::Add, "Create archive", c);
                selection(ui, &self.pending, c);
                let settings = |app: &Self| (app.format, app.preset, app.memory_mib,
                    app.thorough, app.protect, app.max_cpu, app.links);
                let before = settings(self);
                ScrollArea::vertical()
                    .id_salt("create-options")
                    .max_height((ctx.content_rect().height() - if self.preview.is_some() { 273. } else { 196. }).max(100.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if self.queue.busy() {
                            ui.colored_label(c.blue, "This archive will run after the jobs already in the queue.");
                            if self.protect {
                                ui.label("You’ll be asked for a password when it’s ready to start.");
                            }
                            ui.add_space(5.);
                        }
                        self.creation_options(ui, c);
                        self.cpu_option(ui, self.format.or(self.recommendation.map(|r| r.format)), c);
                        self.link_options(ui, self.format, false, c);
                        self.checkpoint_option(ui, c);
                    });
                if before.6 != self.links {
                    self.recommendation = None;
                }
                if settings(self) != before {
                    self.preview = None;
                }
                if let Some(preview) = self.preview {
                    dialogs::preview_card(ui, preview, c);
                }
                action_row(ui, |ui| {
                    let allowed = !self.protect || self.format.is_some_and(Format::supports_password);
                    if let Some(format) = self.format.or(self.recommendation.map(|r| r.format)) {
                        if ui.add_enabled_ui(allowed, |ui| primary(ui, if self.queue.busy() { "Add to queue…" } else { "Choose destination…" })).inner {
                            let first = &self.pending[0];
                            let base = if self.pending.len() == 1 {
                                filename(first)
                            } else {
                                "Archive".to_string()
                            };
                            let ext = format.ext();
                            if let Some(mut out) = FileDialog::new()
                                .set_directory(first.parent().unwrap_or(&self.folder))
                                .set_file_name(format!("{base}.{ext}"))
                                .save_file()
                            {
                                if Format::for_creation(&out).ok() != Some(format) {
                                    out.as_mut_os_string().push(format!(".{ext}"));
                                }
                                let files = std::mem::take(&mut self.pending);
                                self.start(ctx, Task::Create(files, out));
                            }
                        }
                        if ui.add_enabled(allowed, Button::new("Estimate"))
                            .on_hover_text("Sample up to 2 MiB in memory to estimate size and time without creating an archive.")
                            .clicked() {
                            self.start(ctx, Task::Preview(self.pending.clone(), format));
                        }
                    } else if ui.add_enabled_ui(allowed, |ui| primary(ui, "Analyze files")).inner {
                        self.start(ctx, Task::Analyze(self.pending.clone()));
                    }
                    if ui.add_enabled(!self.protect && self.links != LinkPolicy::Preserve, Button::new("Compare formats"))
                        .on_disabled_hover_text("Turn off password protection and link preservation to compare across formats.")
                        .on_hover_text("Compare seven or ten formats and keep the smallest plus ZIP.")
                        .clicked() {
                        let files = std::mem::take(&mut self.pending);
                        self.benchmark_inputs = files;
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending.clear();
                    }
                });
            });
            if response.should_close() {
                self.pending.clear();
            }
            if self.pending.is_empty() {
                if self.benchmark_inputs.is_empty() {
                    self.links = LinkPolicy::Reject;
                }
                self.preview = None;
                self.protect = false;
                self.checkpoint = None;
            }
        } else if let Some(winner) = self.winner.clone() {
            let response = dialog(ctx, "bench", c).show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 56.).clamp(580., 700.));
                dialog_title(ui, Icon::Bench, "Compare formats", c);
                let original = self.results[0].summary.bytes;
                let format = winner.smallest();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} original   ·   {:?} preset",size(original), self.benchmark_preset)).color(c.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.colored_label(c.green, "All archives verified");
                        let (icon,_) = ui.allocate_exact_size(vec2(17.,17.),Sense::hover());
                        draw(ui.painter(),icon.center(),Icon::Test,16.,c.green);
                    });
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Sort by").color(c.muted));
                    for (i, title) in ["Smallest", "Fastest create", "Fastest test", "Most saved/s"].iter().enumerate() {
                        let label = RichText::new(*title);
                        let label = if self.result_sort == i { label.color(Color32::WHITE) } else { label };
                        ui.selectable_value(&mut self.result_sort, i, label);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Copy results").on_hover_text("Copy numeric results for a spreadsheet, without filenames.").clicked() {
                            ctx.copy_text(dialogs::comparison_tsv(&self.results, self.benchmark_preset, self.thorough, self.memory_mib, if self.max_cpu { self.available_threads } else { self.available_threads.min(8) }));
                        }
                    });
                });
                let mut ordered = self.results.clone();
                ordered.sort_by(|a, b| match self.result_sort {
                    1 => b.create_mib_per_sec().partial_cmp(&a.create_mib_per_sec()).unwrap_or(std::cmp::Ordering::Equal),
                    2 => b.test_mib_per_sec().partial_cmp(&a.test_mib_per_sec()).unwrap_or(std::cmp::Ordering::Equal),
                    3 => b.saved_mib_per_sec().partial_cmp(&a.saved_mib_per_sec()).unwrap_or(std::cmp::Ordering::Equal),
                    _ => a.summary.packed.cmp(&b.summary.packed),
                });
                ui.add_space(5.);
                ScrollArea::both()
                    .id_salt("comparison-table")
                    .max_height((ctx.content_rect().height() - 340.).max(92.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| result_table(ui, &ordered, c));
                ui.add_space(6.);
                ui.label(RichText::new("Test verifies the archive without restoring files. Lower times and higher speeds are better.").size(13.).color(c.muted));
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.label("Part size");
                    ui.add(DragValue::new(&mut self.part_mib).range(1..=262144).suffix(" MiB"))
                        .on_hover_text("Use this limit in File tools → Split / Join after saving. The checksum file is separate.");
                    let best = self.results.iter().find(|m| m.format == format).unwrap().summary.packed;
                    let parts = |n: u64| n.div_ceil(self.part_mib << 20).max(1);
                    let count = parts(best);
                    let zip = parts(best + winner.zip_extra_bytes());
                    if count > quarkfold_engine::volumes::MAX_PARTS as u64 {
                        ui.colored_label(c.amber, "Increase the size to stay under 10,000 parts.");
                    } else {
                        let label = if count == 1 { "part" } else { "parts" };
                        ui.colored_label(c.blue, format!(".{} fits in {count} {label}", format.ext()));
                        if format != Format::Zip {
                            if zip > quarkfold_engine::volumes::MAX_PARTS as u64 {
                                ui.colored_label(c.amber, "ZIP exceeds 9,999 parts");
                            } else {
                                ui.label(format!("·   ZIP needs {zip}"));
                            }
                        }
                    }
                });
                if format == Format::Zip {
                    ui.label("ZIP is the smallest. Save the tested copy without recompressing.");
                } else {
                    ui.label(format!("Save the smallest copy (.{}) or choose ZIP for sharing. No recompression needed.", format.ext()));
                }
                if format == Format::Qf {
                    ui.colored_label(c.amber, "QFold v6 requires QuarkFold 0.5.0 or later.");
                }
                action_row(ui, |ui| {
                    let choice = if primary(ui, &format!("Save .{}…", format.ext())) {
                        Some(format)
                    } else if format != Format::Zip
                        && ui
                            .button(format!("Save ZIP (+{})…", size(winner.zip_extra_bytes())))
                            .on_hover_text(format!(
                                "{} extra bytes for wider compatibility",
                                winner.zip_extra_bytes()
                            ))
                            .clicked()
                    {
                        Some(Format::Zip)
                    } else {
                        None
                    };
                    if let Some(chosen) = choice
                        && let Some(mut out) = FileDialog::new()
                            .set_directory(&self.folder)
                            .set_file_name(format!("Archive.{}", chosen.ext()))
                            .save_file()
                    {
                        if Format::for_creation(&out).ok() != Some(chosen) {
                            out.as_mut_os_string().push(format!(".{}", chosen.ext()));
                        }
                        self.start(ctx, Task::Save(winner, out));
                    }
                    if ui.button("Close").clicked() {
                        self.results.clear();
                        self.winner = None;
                    }
                });
            });
            if response.should_close() {
                self.results.clear();
                self.winner = None;
            }
        }
    }
}

#[test]
fn creation_actions_fit_the_minimum_window_in_both_themes() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root));
    app.pending = vec![PathBuf::from("project-".repeat(32))];
    app.format = Some(Format::Qf);
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
    for dark in [false, true] {
        app.dark = dark;
        theme::apply(&ctx, dark);
        let mut render = || {
            ctx.run(
                RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| app.dialogs(ctx),
            )
        };
        // The modal and its scroll area measure themselves before centering.
        let _ = render();
        let _ = render();
        let output = render();
        for label in [
            "Compare formats",
            "Choose destination…",
            "Estimate",
            "Cancel",
        ] {
            assert!(
                output.shapes.iter().any(|s| matches!(&s.shape,
                    Shape::Text(t) if t.galley.text() == label
                        && viewport.contains(t.pos)
                        && viewport.contains(t.pos + t.galley.size())
                )),
                "{label} must remain visible"
            );
        }
    }
}

#[test]
fn sidebar_drive_click_switches_folder_and_clears_archive_state() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target = root.join("src");
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.browse(root.clone());
    app.drives = vec![root, target.clone()];
    app.archive = Some(PathBuf::from("sample.qfold"));
    app.search = "filter".into();
    app.selected.insert(0);
    let mut render = |events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1050., 800.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| app.panels(ctx))
    };
    let output = render(Vec::new());
    let pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == "src" && t.pos.x < 186. => {
                Some(t.pos + vec2(4., 5.))
            }
            _ => None,
        })
        .expect("second drive is visible");
    for pressed in [true, false] {
        render(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    assert_eq!(app.folder, target);
    assert!(app.archive.is_none());
    assert!(app.selected.is_empty());
    assert!(app.search.is_empty());
}

#[test]
fn logo_opens_creator_credit_at_compact_and_normal_widths() {
    for (width, dark) in [(830., true), (1050., false)] {
        let ctx = Context::default();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut app = App::with_args(&ctx, std::iter::once(root));
        app.dark = dark;
        theme::apply(&ctx, dark);
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(width, 480.));
        let mut render = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.panels(ctx);
                    app.dialogs(ctx);
                },
            )
        };
        let first = render(vec![]);
        if width > 900. {
            assert!(
                first.shapes.iter().any(
                    |s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="Created by La2o")
                )
            );
        }
        let pos = pos2(width - 29., 40.);
        for pressed in [true, false] {
            render(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        let _ = render(vec![]);
        let output = render(vec![]);
        for label in ["created by La2o", "Project history and credits", "Close"] {
            assert!(output.shapes.iter().any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text().contains(label) && viewport.contains(t.pos+t.galley.size()))),"{label} should fit at {width}");
        }
        assert!(app.about);
    }
}
