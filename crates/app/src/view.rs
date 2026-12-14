use super::*;
use icons::{Icon, draw};

fn toolbar(ui: &mut Ui, icon: Icon, label: &str, color: Color32, enabled: bool) -> bool {
    let c = Palette::new(ui.visuals().dark_mode);
    let (r, response) = ui.allocate_exact_size(
        vec2(91., 66.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    if enabled && response.hovered() {
        p.rect_filled(r, 6., c.pale);
    }
    let faint = c.disabled;
    draw(
        p,
        r.center() - vec2(0., 10.),
        icon,
        26.,
        if enabled { color } else { faint },
    );
    p.text(
        r.center() + vec2(0., 16.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.5),
        if enabled { c.ink } else { c.muted },
    );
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
        Button::new(RichText::new(text).color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(5.),
    )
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
                    if toolbar(ui, Icon::Extract, "Extract all", c.green, path.is_some()) {
                        self.extract_dialog(ctx, path.clone().unwrap());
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
                            self.start(ctx, Task::Bench(files));
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(14.);
                        ui.label(RichText::new("QuarkFold").strong().size(17.).color(c.ink));
                        ui.add(Image::new(&self.logo).fit_to_exact_size(Vec2::splat(38.)));
                        ui.add_space(14.);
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
                        if response
                            .on_hover_text(format!("Switch to {}", label.to_lowercase()))
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.dark = !self.dark;
                            theme::apply(ctx, self.dark);
                            if let Err(e) = theme::save(self.dark) {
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
                    ui.painter().circle_filled(r.center(), 4., c.green);
                    ui.label(RichText::new(&self.message).size(13.));
                    if let Some(p) = &self.destination
                        && ui.link("Show files").clicked()
                    {
                        self.browse(p.clone());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
        let query = self.search.to_lowercase();
        let indices: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| query.is_empty() || row.name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(if query.is_empty() {
                    "Drop files here or click Add to create an archive"
                } else {
                    "No matching files"
                })
            });
            return;
        }
        if self.archive.is_none()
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
                    } else if res.hovered() {
                        p.rect_filled(r, 0., c.paper);
                    }
                    let path = Path::new(&e.name);
                    let archive = Format::detect(path).ok();
                    let (icon, color, kind) = if e.dir {
                        (Icon::Folder, c.amber, "Folder".into())
                    } else if let Some(f) = archive {
                        (Icon::Box, c.violet, f.ext().to_uppercase())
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
        if let Some(r) = &self.running {
            Modal::new("progress".into()).show(ctx, |ui| {
                ui.set_width(440.);
                ui.heading(r.label);
                ui.add_space(12.);
                let done = r.job.done.load(std::sync::atomic::Ordering::Relaxed);
                let total = r.job.total.load(std::sync::atomic::Ordering::Relaxed);
                if let Some(p) = r.job.progress()
                    && !p.phase.is_empty()
                {
                    let mut status = p.phase.to_owned();
                    if let Some(format) = p.format {
                        status.push_str(&format!("   ·   .{}", format.ext()));
                    }
                    if let Some((index, name)) = p.active.first() {
                        status.push_str(&format!("   ·   Item {index}"));
                        if p.items > 0 {
                            status.push_str(&format!(" of {}", p.items));
                        }
                        if p.active.len() > 1 {
                            status.push_str(&format!("   ·   {} in parallel", p.active.len()));
                        }
                        ui.colored_label(c.blue, status);
                        let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
                        ui.add(Label::new(RichText::new(file).strong()).truncate())
                            .on_hover_text(name);
                        if !folder.is_empty() {
                            ui.add(
                                Label::new(RichText::new(folder).small().color(c.muted)).truncate(),
                            )
                            .on_hover_text(name);
                        }
                    } else {
                        ui.colored_label(c.blue, status);
                    }
                    ui.add_space(8.);
                }
                if total > 0 {
                    ui.add(
                        ProgressBar::new(done as f32 / total as f32)
                            .show_percentage()
                            .fill(ACCENT),
                    );
                }
                if total == 0 || done >= total {
                    ui.spinner();
                }
                let processed = if total > 0 {
                    format!("{} of {}", size(done), size(total))
                } else {
                    size(done)
                };
                ui.label(format!(
                    "{processed} processed   ·   {:.1} s",
                    r.started.elapsed().as_secs_f32()
                ));
                if ui.button("Cancel").clicked() {
                    r.job.cancel();
                }
            });
        } else if let Some(message) = self.error.clone() {
            let response = Modal::new("error".into()).show(ctx, |ui| {
                ui.set_width(390.);
                ui.heading("Operation stopped");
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
        } else if let Some(path) = self.extract_prompt.clone() {
            let response = Modal::new("extract".into()).show(ctx, |ui| {
                ui.set_width(420.);
                ui.heading("Extract archive");
                ui.label(filename(&path)).on_hover_text(path.display().to_string());
                ui.add_space(12.);
                ui.label("Choose a new folder for the extracted files. The original archive stays in place.");
                ui.add_space(16.);
                ui.horizontal(|ui| {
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
        } else if !self.pending.is_empty() {
            let response = Modal::new("create".into()).show(ctx, |ui| {
                ui.set_width(420.);
                ui.heading("Create archive");
                ui.label(format!(
                    "{} selected   ·   {}",
                    self.pending.len(),
                    filename(&self.pending[0])
                ));
                ui.add_space(14.);
                ui.label("Archive format");
                let previous = (self.format, self.preset);
                let auto = "QuarkFold Auto";
                let deduplicate = self.deduplicate;
                let label = |f: Format| {
                    let method = if f == Format::Qf && deduplicate {
                        "QuarkFold v3 (experimental)"
                    } else {
                        f.method()
                    };
                    format!(".{}    ·    {method}", f.ext())
                };
                ComboBox::from_id_salt("format")
                    .width(400.)
                    .selected_text(self.format.map(label).unwrap_or_else(|| auto.to_owned()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.format, None, auto);
                        for f in Format::ALL.into_iter().filter(|&f| f != Format::Rar) {
                            ui.selectable_value(&mut self.format, Some(f), label(f));
                        }
                    });
                ui.add_space(10.);
                ui.label("Compression");
                let tunable = self.format.is_none_or(Format::tunable);
                ui.add_enabled_ui(tunable, |ui| {
                    ui.horizontal(|ui| {
                        for (p, label) in [
                            (Preset::Fast, "Fast"),
                            (Preset::Balanced, "Balanced"),
                            (Preset::Small, "Small size"),
                        ] {
                            ui.selectable_value(&mut self.preset, p, label);
                        }
                    });
                });
                if !tunable {
                    ui.label("This format uses a fixed setting.");
                }
                if previous != (self.format, self.preset) {
                    self.recommendation = None;
                }
                if self.format.is_none() {
                    ui.add_space(8.);
                    if let Some(choice) = self.recommendation {
                        ui.label(
                            RichText::new(format!(
                                "Recommended   .{}   ·   {}",
                                choice.format.ext(),
                                choice.method()
                            ))
                            .color(c.blue)
                            .strong(),
                        );
                        ui.label(choice.reason);
                        if choice.sampled > 0 {
                            ui.small(format!("Sampled {}", size(choice.sampled as u64)));
                        }
                    } else {
                        ui.label(
                            "Compare a sample of your files and pick one format for the archive.",
                        );
                    }
                }
                if self.format == Some(Format::Qf) {
                    ui.add_space(8.);
                    ui.checkbox(&mut self.deduplicate, "Store duplicate files once");
                    ui.small("Checking for identical files of 64 KiB or larger takes extra time.");
                    if self.deduplicate {
                        ui.colored_label(c.amber, "Requires the latest QuarkFold v3 reader.");
                        ui.small("Compare formats still tests standard v2 without this option.");
                    } else {
                        ui.colored_label(c.amber, "Experimental. The recipient needs QuarkFold v2.");
                    }
                } else {
                    self.deduplicate = false;
                }
                ui.add_space(18.);
                ui.horizontal(|ui| {
                    if let Some(format) = self.format.or(self.recommendation.map(|r| r.format)) {
                        if primary(ui, "Choose destination…") {
                            let first = &self.pending[0];
                            let base = if self.pending.len() == 1 {
                                filename(first)
                            } else {
                                "Archive".to_string()
                            };
                            if let Some(mut out) = FileDialog::new()
                                .set_directory(first.parent().unwrap_or(&self.folder))
                                .set_file_name(format!("{base}.{}", format.ext()))
                                .save_file()
                            {
                                if Format::detect(&out).ok() != Some(format) {
                                    out.as_mut_os_string().push(format!(".{}", format.ext()));
                                }
                                let files = std::mem::take(&mut self.pending);
                                self.start(ctx, Task::Create(files, out));
                            }
                        }
                    } else if primary(ui, "Analyze files") {
                        self.start(ctx, Task::Analyze(self.pending.clone()));
                    }
                    if ui.button("Compare formats")
                        .on_hover_text("Test seven formats and keep the smallest plus ZIP. Needs space for two temporary archives.")
                        .clicked() {
                        let files = std::mem::take(&mut self.pending);
                        self.start(ctx, Task::Bench(files));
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
                self.deduplicate = false;
            }
        } else if let Some(winner) = self.winner.clone() {
            let response = Modal::new("bench".into()).show(ctx, |ui| {
                ui.heading("Compare formats");
                let original = self.results[0].summary.bytes;
                let smallest = self.results.iter().map(|m| m.summary.packed).min().unwrap();
                let fastest = self.results.iter().map(|m| m.packing).min().unwrap();
                let quickest_test = self.results.iter().map(|m| m.testing).min().unwrap();
                ui.label(format!(
                    "{} original   ·   {:?}   ·   All archives verified",
                    size(original),
                    self.preset
                ));
                ui.add_space(10.);
                let value = |ui: &mut Ui, text: String, best: bool| {
                    if best {
                        ui.label(
                            RichText::new(format!(" ✓ {text} "))
                                .color(Color32::from_rgb(5, 46, 32))
                                .background_color(Color32::from_rgb(66, 228, 144)),
                        );
                    } else {
                        ui.label(text);
                    }
                };
                Grid::new("stats")
                    .striped(true)
                    .spacing(vec2(18., 5.))
                    .show(ui, |ui| {
                        for h in ["Format", "Archive size", "Saved", "Create", "Test"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for m in &self.results {
                            ui.label(format!(".{}", m.format.ext()));
                            value(ui, size(m.summary.packed), m.summary.packed == smallest);
                            if original == 0 {
                                ui.label("—");
                            } else {
                                ui.label(format!(
                                    "{:.1}%",
                                    100. * (1. - m.summary.packed as f64 / original as f64)
                                ));
                            }
                            value(
                                ui,
                                format!("{:.2} ms", m.packing.as_secs_f64() * 1000.),
                                m.packing == fastest,
                            );
                            value(
                                ui,
                                format!("{:.2} ms", m.testing.as_secs_f64() * 1000.),
                                m.testing == quickest_test,
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(10.);
                let format = winner.smallest();
                ui.label("Green checks mark the smallest archive and the fastest times.");
                ui.label("Save a tested copy without compressing again.");
                if format == Format::Qf {
                    ui.colored_label(
                        c.amber,
                        "Experimental format. Requires QuarkFold v2 to open.",
                    );
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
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
                        if Format::detect(&out).ok() != Some(chosen) {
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
fn sidebar_drive_click_switches_folder_and_clears_archive_state() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target = root.join("src");
    let mut app = App::new(&ctx);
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
