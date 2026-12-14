use super::*;
use icons::{Icon, draw};

const GREEN: Color32 = Color32::from_rgb(15, 139, 101);
const VIOLET: Color32 = Color32::from_rgb(112, 78, 183);
const AMBER: Color32 = Color32::from_rgb(195, 124, 24);
fn toolbar(ui: &mut Ui, icon: Icon, label: &str, color: Color32, enabled: bool) -> bool {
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
        p.rect_filled(r, 6., PALE);
    }
    let faint = Color32::from_gray(178);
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
        if enabled { INK } else { MUTED },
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
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    let p = ui.painter().with_clip_rect(r);
    if response.hovered() || active {
        p.rect_filled(r, 5., if active { PALE } else { LINE });
    }
    draw(
        &p,
        r.left_center() + vec2(18., 0.),
        icon,
        17.,
        if active { BLUE } else { MUTED },
    );
    p.text(
        r.left_center() + vec2(36., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.),
        if active { BLUE } else { INK },
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn primary(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        Button::new(RichText::new(text).color(Color32::WHITE))
            .fill(BLUE)
            .corner_radius(5.),
    )
    .clicked()
}
fn frame(fill: Color32, pad: i8) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(pad)
        .stroke(Stroke::new(1.0_f32, LINE))
}
fn section(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.horizontal(|ui| {
        ui.add_space(6.);
        ui.label(RichText::new(text).strong().size(11.5).color(MUTED));
    });
    ui.add_space(5.);
}

impl App {
    pub fn panels(&mut self, ctx: &Context) {
        TopBottomPanel::top("tools")
            .show_separator_line(false)
            .exact_height(80.0)
            .frame(frame(Color32::WHITE, 6))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.add_space(5.);
                    if toolbar(ui, Icon::Add, "Add", BLUE, true) {
                        self.add();
                    }
                    let path = self.active();
                    if toolbar(ui, Icon::Extract, "Extract all", GREEN, path.is_some()) {
                        self.extract_dialog(ctx, path.clone().unwrap());
                    }
                    if toolbar(ui, Icon::Test, "Test", VIOLET, path.is_some()) {
                        self.start(ctx, Task::Test(path.unwrap()));
                    }
                    ui.separator();
                    if toolbar(ui, Icon::Open, "Open", AMBER, true) {
                        self.open_dialog(ctx);
                    }
                    if toolbar(ui, Icon::Folder, "Browse", BLUE, true)
                        && let Some(dir) =
                            FileDialog::new().set_directory(&self.folder).pick_folder()
                    {
                        self.browse(dir);
                    }
                    if toolbar(ui, Icon::Bench, "Benchmark", GREEN, true) {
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
                        ui.label(RichText::new("QuarkFold").strong().size(17.).color(INK));
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                        ui.painter().rect_filled(r, 8., BLUE);
                        draw(ui.painter(), r.center(), Icon::Box, 23., Color32::WHITE);
                    });
                });
            });
        TopBottomPanel::top("address")
            .show_separator_line(false)
            .exact_height(50.0)
            .frame(frame(PAPER, 8))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for icon in [Icon::Up, Icon::Refresh] {
                        let (r, response) =
                            ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(r, 4., LINE);
                        }
                        draw(ui.painter(), r.center(), icon, 17., MUTED);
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
                            } else if let Some(p) = &self.archive {
                                self.start(ctx, Task::Open(p.clone()));
                            } else {
                                self.browse(self.folder.clone());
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
                        Color32::WHITE,
                        Stroke::new(1.0_f32, LINE),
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
                        BLUE,
                    );
                    ui.painter().with_clip_rect(r.shrink(4.)).text(
                        r.left_center() + vec2(34., 0.),
                        Align2::LEFT_CENTER,
                        &path,
                        FontId::proportional(14.),
                        INK,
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
                        Color32::WHITE,
                        Stroke::new(1.0_f32, LINE),
                        StrokeKind::Inside,
                    );
                    draw(
                        ui.painter(),
                        r.left_center() + vec2(16., 0.),
                        Icon::Search,
                        16.,
                        MUTED,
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
            .frame(frame(PAPER, 9))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(4.);
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4., GREEN);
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
                            .color(MUTED),
                        );
                    });
                });
            });
        SidePanel::left("places")
            .show_separator_line(false)
            .resizable(false)
            .exact_width(186.)
            .frame(frame(PAPER, 9))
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
                    section(ui, "RECENT ARCHIVES");
                    if self.recent.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(7.);
                            ui.label(RichText::new("No archives opened").size(13.).color(MUTED));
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
            .frame(Frame::new().fill(Color32::WHITE))
            .show(ctx, |ui| self.table(ctx, ui));
    }

    fn table(&mut self, ctx: &Context, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 0., PAPER);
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
                MUTED,
            );
        }
        p.hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, LINE));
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
                        p.rect_filled(r, 0., PALE);
                    } else if res.hovered() {
                        p.rect_filled(r, 0., PAPER);
                    }
                    let path = Path::new(&e.name);
                    let archive = Format::detect(path).ok();
                    let (icon, color, kind) = if e.dir {
                        (Icon::Folder, AMBER, "Folder".into())
                    } else if let Some(f) = archive {
                        (Icon::Box, VIOLET, f.ext().to_uppercase())
                    } else {
                        (
                            Icon::File,
                            BLUE,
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
                    text(r.left() + 44., type_x - 18., &e.name, INK);
                    text(type_x, r.right() - 135., &kind, MUTED);
                    if !e.dir {
                        p.text(
                            pos2(r.right() - 24., y),
                            Align2::RIGHT_CENTER,
                            size(e.size),
                            FontId::proportional(13.5),
                            MUTED,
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
        if let Some(r) = &self.running {
            Modal::new("progress".into()).show(ctx, |ui| {
                ui.set_width(360.);
                ui.heading(r.label);
                ui.add_space(12.);
                let done = r.job.done.load(std::sync::atomic::Ordering::Relaxed);
                let total = r.job.total.load(std::sync::atomic::Ordering::Relaxed);
                if total > 0 {
                    ui.add(
                        ProgressBar::new(done as f32 / total as f32)
                            .show_percentage()
                            .fill(BLUE),
                    );
                } else {
                    ui.spinner();
                }
                ui.label(format!(
                    "{} processed   ·   {:.1} s",
                    size(done),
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
                let label = |f: Format| format!(".{}    ·    {}", f.ext(), f.method());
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
                            .color(BLUE)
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
                    if ui.button("Cancel").clicked() {
                        self.pending.clear();
                    }
                });
            });
            if response.should_close() {
                self.pending.clear();
            }
        } else if !self.results.is_empty() {
            let response = Modal::new("bench".into()).show(ctx, |ui| {
                ui.heading("Benchmark results");
                ui.label(format!(
                    "{} original size   ·   {:?} preset",
                    size(self.results[0].summary.bytes),
                    self.preset
                ));
                ui.add_space(12.);
                Grid::new("stats")
                    .striped(true)
                    .spacing(vec2(22., 10.))
                    .show(ui, |ui| {
                        for h in ["Format", "Packed", "Pack MiB/s", "Test MiB/s"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for m in &self.results {
                            let mib = m.summary.bytes as f64 / 1048576.;
                            ui.label(m.format.ext());
                            ui.label(size(m.summary.packed));
                            ui.label(format!("{:.1}", mib / m.packing.as_secs_f64()));
                            ui.label(format!("{:.1}", mib / m.testing.as_secs_f64()));
                            ui.end_row();
                        }
                    });
                ui.add_space(14.);
                if primary(ui, "Close") {
                    self.results.clear();
                }
            });
            if response.should_close() {
                self.results.clear();
            }
        }
    }
}
