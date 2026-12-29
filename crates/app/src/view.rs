use super::*;
use icons::{Icon, draw};

mod batch;
mod browser;
mod compact;
mod compare;
mod completion;
mod dialogs;
mod edit;
mod in_place;
mod links;
mod password;
mod picker;
pub(super) mod presets;
mod preview;
mod queue;
mod repack;
mod restore;
mod rtl;
mod saved;
mod space;
mod tools;
mod tree;
mod update;

pub(super) use batch::Batch;
pub(super) use browser::Column;
pub(super) use compare::Compare;
pub(super) use completion::Completion;
use dialogs::{action_row, dialog, dialog_title, progress, result_table, selection};
pub(super) use edit::{Editor, dropped_files};
pub(super) use in_place::{OldCopy, Undo};
pub(super) use password::PasswordPrompt;
pub(super) use picker::Picker;
pub(super) use presets::PresetPreview;
pub(super) use preview::MemberPreview;
pub(super) use queue::Queue;
pub(super) use repack::Repack;
pub(super) use restore::{ARCHIVE_CHANGED, Restore};
use rtl::Flow;
pub(super) use saved::Saved;
pub(super) use space::Space;
pub(crate) use tree::Tree;
pub(super) use update::Update;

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
    let narrow = ui.ctx().content_rect().width() < 990.
        || (ui.ctx().content_rect().width() < 1080. && !locale::english(ui.ctx()));
    let flow = Flow::new(ui.ctx());
    let title = tr(ui.ctx(), label);
    let prominent = matches!(icon, Icon::Add);
    let text = ui
        .painter()
        .layout_no_wrap(title.to_owned(), FontId::proportional(14.), c.ink);
    let width = if narrow {
        if label == "Extract selected" {
            130.
        } else {
            81.
        }
    } else {
        text.size().x + 47.
    };
    let (r, response) = ui.allocate_exact_size(
        vec2(width, if narrow { 54. } else { 40. }),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, title));
    let p = ui.painter_at(r);
    let hot = enabled && (response.hovered() || response.has_focus());
    if prominent {
        p.rect_filled(
            r,
            10.,
            if hot {
                Color32::from_rgb(22, 78, 190)
            } else {
                ACCENT
            },
        );
    } else if hot {
        p.rect_filled(r, 9., c.pale);
    }
    let ink = if prominent {
        Color32::WHITE
    } else if enabled {
        c.ink
    } else {
        c.muted
    };
    let center = if narrow {
        r.center() - vec2(0., 10.)
    } else {
        flow.leading(r, 20.)
    };
    draw(
        &p,
        center,
        icon,
        if narrow { 22. } else { 20. },
        if prominent {
            Color32::WHITE
        } else if enabled {
            color
        } else {
            c.disabled
        },
    );
    let font = if narrow {
        (14. * (width - 5.) / text.size().x).min(13.)
    } else {
        14.
    };
    p.text(
        if narrow {
            r.center() + vec2(0., 13.)
        } else {
            flow.leading(r, 36.)
        },
        if narrow {
            Align2::CENTER_CENTER
        } else {
            flow.align()
        },
        title,
        FontId::proportional(font),
        ink,
    );
    let response = match icon {
        Icon::Parts => response.on_hover_text(tr(ui.ctx(), "Split or join files, create recovery records or repair a copy.")),
        Icon::Extract if label == "Extract selected" => response.on_hover_text(tr(ui.ctx(), "Includes the contents of selected folders. Press Esc to clear the selection and extract everything.")),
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
    let flow = Flow::new(ui.ctx());
    let text = if matches!(icon, Icon::Box | Icon::Drive) {
        text
    } else {
        tr(ui.ctx(), text)
    };
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    let p = ui.painter().with_clip_rect(r);
    if response.hovered() || active {
        p.rect_filled(r, 9., if active { c.pale } else { c.line });
    }
    if response.has_focus() {
        p.rect_stroke(r, 9., Stroke::new(1.0_f32, c.blue), StrokeKind::Inside);
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
    }
    if active {
        p.rect_filled(
            Rect::from_center_size(flow.leading(r, 2.), vec2(3., 18.)),
            2.,
            c.blue,
        );
    }
    draw(
        &p,
        flow.leading(r, 18.),
        icon,
        17.,
        if active { c.blue } else { c.muted },
    );
    p.text(
        flow.leading(r, 36.),
        flow.align(),
        text,
        FontId::proportional(14.),
        if active { c.blue } else { c.ink },
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn primary(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        Button::new(
            RichText::new(tr(ui.ctx(), text))
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(ACCENT)
        .stroke(Stroke::NONE)
        .corner_radius(7.),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn member_notice(ui: &mut Ui, member: &Member, c: Palette) {
    ui.add(Label::new(RichText::new(&member.name).strong()).truncate())
        .on_hover_text(&member.name);
    ui.colored_label(
        c.amber,
        tr(
            ui.ctx(),
            "Only open files you trust. Documents can contain active content.",
        ),
    );
    ui.label(tr(
        ui.ctx(),
        "A temporary copy stays on this computer until cleanup. Edits will not change the archive.",
    ));
}

fn double_click_delay(ctx: &Context) -> f64 {
    #[cfg(windows)]
    {
        // SAFETY: This read-only system query takes no arguments.
        let ms = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
        if ms > 0 {
            return f64::from(ms) / 1000.;
        }
    }
    ctx.options(|o| o.input_options.max_double_click_delay)
}

fn supports_member(archive: &Path, indexed: bool) -> bool {
    // Detecting the ambiguous legacy .qf suffix probes the file itself.
    // Its supported indexed variants are already identified by the listing.
    indexed
        || (archive
            .extension()
            .is_some_and(|ext| !ext.eq_ignore_ascii_case("qf"))
            && Format::detect(archive).is_ok_and(|format| format != Format::Qf))
}

fn frame(fill: Color32, pad: i8, line: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(pad)
        .stroke(Stroke::new(1.0_f32, line))
}
fn section(ui: &mut Ui, text: &str) {
    let c = Palette::new(ui.visuals().dark_mode);
    ui.add_space(7.);
    rtl::row(ui, |ui| {
        ui.add_space(6.);
        ui.label(
            RichText::new(tr(ui.ctx(), text))
                .strong()
                .size(12.5)
                .color(c.muted),
        );
    });
    ui.add_space(5.);
}

impl App {
    pub fn panels(&mut self, ctx: &Context) {
        let flow = Flow::new(ctx);
        if !self.selected.is_empty()
            && self.browser_ready()
            && !self.queue.showing()
            && !ctx.wants_keyboard_input()
            && !Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.clear_selection();
        }
        self.edit_keys(ctx);
        let c = Palette::new(self.dark);
        TopBottomPanel::top("tools")
            .show_separator_line(false)
            .exact_height(68.)
            .frame(frame(c.surface, 6, c.line))
            .show(ctx, |ui| {
                rtl::row(ui, |ui| {
                    ui.set_height(54.);
                    ui.spacing_mut().item_spacing.x = 3.;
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
                    let several = self.batch_inputs();
                    if toolbar(
                        ui,
                        Icon::Extract,
                        extract,
                        c.green,
                        path.is_some() || !several.is_empty(),
                    ) {
                        // An earlier choice must not apply to this archive unseen.
                        self.links = LinkPolicy::Reject;
                        if let Some(archive) = path.clone() {
                            if Format::detect(&archive).is_ok_and(links::skippable) {
                                self.extract_prompt = Some(archive);
                            } else {
                                self.extract_dialog(ctx, archive);
                            }
                        } else {
                            self.open_batch(several);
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
                    ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                        if ui.available_width() >= 72. {
                            let wide = ui.available_width() >= 236.;
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(if wide { 150. } else { 42. }, 48.),
                                Sense::click(),
                            );
                            response.widget_info(|| {
                                WidgetInfo::labeled(
                                    WidgetType::Button,
                                    true,
                                    tr(ctx, "About QuarkFold"),
                                )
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
                                    tr(ctx, "Created by La2o"),
                                    FontId::proportional(12.),
                                    c.muted,
                                );
                            }
                            if response
                                .on_hover_text(tr(ctx, "About QuarkFold"))
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.about = true;
                            }
                        }
                        ui.add_space(4.);
                        if let Err(err) = locale::menu(ui, c) {
                            self.message = format!("Could not save language · {err}");
                        }
                        let label = tr(ctx, if self.dark { "Light mode" } else { "Dark mode" });
                        let wide = ui.available_width() >= 166.;
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(if wide { 138. } else { 36. }, 36.),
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
                            flow.leading(rect, 18.),
                            if self.dark { Icon::Sun } else { Icon::Moon },
                            19.,
                            if self.dark { c.amber } else { c.blue },
                        );
                        if wide {
                            ui.painter().text(
                                flow.leading(rect, 34.),
                                flow.align(),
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
                                if ui
                                    .selectable_value(&mut choice, pref, tr(ctx, title))
                                    .clicked()
                                {
                                    ui.close();
                                }
                            }
                        });
                        let hint = if current == ThemePreference::System {
                            "Following system. Switch to {0}. Right-click for theme options."
                        } else {
                            "Switch to {0}. Right-click for theme options."
                        };
                        if response
                            .on_hover_text(locale::render(ctx, hint, &[label]))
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
            .exact_height(54.0)
            .frame(frame(c.paper, 8, c.line))
            .show(ctx, |ui| {
                rtl::row(ui, |ui| {
                    for icon in [Icon::Up, Icon::Refresh] {
                        let (r, response) =
                            ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(r, 4., c.line);
                        }
                        draw(ui.painter(), r.center(), icon, 17., c.muted);
                        if response
                            .on_hover_text(tr(
                                ctx,
                                if matches!(icon, Icon::Up) {
                                    "Go up"
                                } else {
                                    "Refresh"
                                },
                            ))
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
                    self.edit_button(ui);
                    if ctx.content_rect().width() >= 1000. || self.editing().is_none() {
                        self.update_button(ui);
                        self.repack_button(ui);
                    } else {
                        // Leave room for the path.
                        ui.menu_button(tr(ctx, "More"), |ui| {
                            ui.set_min_width(150.);
                            ui.with_layout(Layout::top_down_justified(flow.align().x()), |ui| {
                                self.update_button(ui);
                                self.repack_button(ui);
                            });
                        });
                    }
                    self.preview_button(ui);
                    let (to, copied) = browser::crumbs(
                        ui,
                        self.archive.as_deref().unwrap_or(&self.folder),
                        self.archive.is_some(),
                        c,
                    );
                    if let Some(parent) = to {
                        self.browse(parent);
                    }
                    if copied {
                        self.message = "Path copied".into();
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(220., 36.), Sense::hover());
                    ui.painter().rect(
                        r,
                        9.,
                        c.surface,
                        Stroke::new(1.0_f32, c.line),
                        StrokeKind::Inside,
                    );
                    draw(
                        ui.painter(),
                        flow.leading(r, 16.),
                        Icon::Search,
                        16.,
                        c.muted,
                    );
                    if !self.search.is_empty() {
                        let clear = Rect::from_center_size(
                            flow.opposite().leading(r, 17.),
                            Vec2::splat(25.),
                        );
                        let res = ui.interact(clear, ui.id().with("clear-filter"), Sense::click());
                        let label = tr(ctx, "Clear filter");
                        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                        ui.painter().text(
                            clear.center(),
                            Align2::CENTER_CENTER,
                            "×",
                            FontId::proportional(20.),
                            if res.hovered() { c.blue } else { c.muted },
                        );
                        if res
                            .on_hover_text(label)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.search.clear();
                            self.selected.clear();
                            self.anchor = None;
                        }
                    }
                    if ui
                        .put(
                            Rect::from_min_max(r.min + vec2(30., 6.), r.max - vec2(30., 5.)),
                            TextEdit::singleline(&mut self.search)
                                .hint_text(tr(ctx, "Filter by name"))
                                .horizontal_align(flow.align().x())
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
                rtl::row(ui, |ui| {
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
                        - 402.
                        - if self.selected.is_empty() { 0. } else { 160. }
                        - if self.destination.is_some() { 90. } else { 0. }
                        - self.undo_width(ui))
                    .max(80.);
                    ui.allocate_ui(vec2(width, 30.), |ui| {
                        let message = messages::status(ctx, &self.message);
                        ui.add(Label::new(RichText::new(&message).size(13.)).truncate())
                            .on_hover_text(message);
                    });
                    if let Some(p) = &self.destination
                        && ui.link(tr(ctx, "Show files")).clicked()
                    {
                        self.browse(p.clone());
                    }
                    self.undo_link(ui);
                    ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                        let idle = self.can_update();
                        self.updates.button(ui, idle);
                        ui.separator();
                        if !self.selected.is_empty()
                            && ui
                                .button(tr(ctx, "Clear selection"))
                                .on_hover_text("Esc")
                                .clicked()
                        {
                            self.clear_selection();
                        }
                        let items = tr(ctx, "Items");
                        let selected = tr(ctx, "Selected");
                        let total = self.rows.len();
                        let count = self.selected.len();
                        let counts = if flow.rtl {
                            format!("{count}  {selected}    ·    {total}  {items}")
                        } else {
                            format!("{items}  {total}    ·    {selected}  {count}")
                        };
                        let font = FontId::proportional(13.);
                        let counts = ui.painter().layout_no_wrap(counts, font, c.muted);
                        // The links beside the message can need the space.
                        let gap = ui.spacing().item_spacing.x;
                        if counts.size().x <= ui.available_width() + gap {
                            ui.label(counts);
                        }
                    });
                });
            });
        self.queue.panel(ctx, c);
        let places = if flow.rtl {
            SidePanel::right("places")
        } else {
            SidePanel::left("places")
        };
        places
            .show_separator_line(false)
            .resizable(false)
            .exact_width(186.)
            .frame(frame(c.paper, 9, c.line))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    section(ui, "Locations");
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
                    ui.add_space(9.);
                    ui.separator();
                    section(ui, "Drives");
                    let mut chosen = None;
                    let columns = if cfg!(windows) { 2 } else { 1 };
                    let current = self.archive.as_ref().unwrap_or(&self.folder);
                    let active = self
                        .drives
                        .iter()
                        .filter(|d| current.starts_with(d))
                        .max_by_key(|d| d.components().count());
                    for group in self.drives.chunks(columns) {
                        rtl::columns(ui, columns, |ui| {
                            for (ui, root) in ui.iter_mut().zip(group) {
                                let label = if root.parent().is_none() && !cfg!(windows) {
                                    tr(ctx, "File system").into()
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
                    ui.add_space(9.);
                    ui.separator();
                    section(ui, "Backups");
                    if link(ui, Icon::File, "Saved jobs", false) {
                        self.open_saved(ctx);
                    }
                    if link(ui, Icon::Parts, "Compare backups", false) {
                        let first = self.active();
                        self.compare.open(&self.folder, first);
                    }
                    ui.add_space(9.);
                    ui.separator();
                    section(ui, "Recent archives");
                    if self.recent.is_empty() {
                        rtl::row(ui, |ui| {
                            ui.add_space(7.);
                            ui.label(
                                RichText::new(tr(ctx, "No archives opened"))
                                    .size(13.)
                                    .color(c.muted),
                            );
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
        self.preview_panel(ctx, c);
        CentralPanel::default()
            .frame(Frame::new().fill(c.surface))
            .show(ctx, |ui| {
                let area = ui.max_rect();
                self.table(ctx, ui);
                self.drop_zone(ctx, area);
            });
    }

    fn begin_member(&mut self, ctx: &Context, index: usize) {
        if !self.browser_ready() || self.queue.showing() {
            return;
        }
        let (Some(archive), Some(entry)) = (&self.archive, self.rows.get(index)) else {
            return;
        };
        if entry.dir {
            return;
        }
        let reason = if self.queue.busy() {
            Some("Wait for the current job to finish before opening a file.")
        } else if !open_member::supported(&entry.name) {
            Some("This file type cannot be opened directly. Extract it first.")
        } else if entry.size > open_member::MAX_BYTES {
            Some("Files larger than 64 MiB must be extracted first.")
        } else if !supports_member(archive, self.archive_indexed) {
            Some("This archive does not support opening a single file. Extract it first.")
        } else {
            None
        };
        if let Some(reason) = reason {
            self.error = Some(tr(ctx, reason).to_owned());
            return;
        }
        let Some(stamp) = self.archive_stamp else {
            self.error = Some(tr(ctx, ARCHIVE_CHANGED).to_owned());
            return;
        };
        // Use the clicked row's full member path, never a displayed leaf,
        // a previously selected sibling, or a path on the local filesystem.
        let member = Member {
            archive: archive.clone(),
            name: entry.name.clone(),
            size: entry.size,
            stamp,
            confirmed: false,
        };
        if self.archive_protected {
            self.member_prompt = Some(member);
        } else {
            self.start(ctx, Task::OpenMember(member));
        }
    }

    fn confirm_member(&mut self, ctx: &Context, c: Palette) {
        let Some(mut member) = self.member_prompt.take() else {
            return;
        };
        let mut launch = false;
        let mut cancel = false;
        let response = dialog(ctx, "open-member", c).show(ctx, |ui| {
            ui.set_width(454.);
            dialog_title(ui, Icon::File, "Open with the default app?", c);
            member_notice(ui, &member, c);
            // Without a password prompt, nothing else says so.
            if self.archive_protected {
                ui.colored_label(
                    c.amber,
                    tr(ctx, "Saves a temporary copy without password protection."),
                );
            }
            action_row(ui, |ui| {
                launch = primary(ui, "Open file");
                cancel = ui.button(tr(ctx, "Cancel")).clicked();
            });
        });
        if cancel || response.should_close() {
            self.message = "Cancelled".into();
        } else if launch {
            if self.browser_ready()
                && !self.queue.busy()
                && self.archive.as_ref() == Some(&member.archive)
                && self.archive_stamp == Some(member.stamp)
            {
                member.confirmed = true;
                self.start(ctx, Task::OpenMember(member));
            } else {
                self.message = "Cancelled".into();
            }
        } else {
            self.member_prompt = Some(member);
        }
    }

    fn table(&mut self, ctx: &Context, ui: &mut Ui) {
        // egui counts consecutive clicks across widgets. Never launch a file
        // when the first click landed on a different row or another control.
        let previous = if ctx.input(|i| i.pointer.any_released()) {
            self.last_row_click.take()
        } else {
            None
        };
        let c = Palette::new(self.dark);
        let flow = Flow::new(ctx);
        let type_x = self.header(ui, c);
        self.refresh_rows();
        let hierarchy = self.search.is_empty() && !self.tree.flat;
        let indices = &self.visible_rows;
        if indices.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(tr(
                    ctx,
                    if self.search.is_empty() {
                        "Drop files here or click Add to create an archive"
                    } else {
                        "No matching files"
                    },
                ))
            });
            return;
        }
        if (self.archive.is_none()
            || self.archive_indexed
            || self.archive.as_deref().and_then(edit::editable).is_some())
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A))
        {
            self.selected = if hierarchy && self.archive.is_some() {
                let folders = if self.editing().is_some() {
                    self.tree.implied()
                } else {
                    0
                };
                (0..self.rows.len() + folders).collect()
            } else {
                indices.iter().copied().collect()
            };
        }
        let mut open = None;
        let mut local_to_open = None;
        let mut member_to_open = None;
        let mut expand = None;
        // Changes to the archive work on folders without an entry as well.
        let editing = self.editing().is_some();
        let mut change = None;
        let drag = edit::drag_position(ctx).filter(|_| {
            let held = |i: &InputState| !i.raw.hovered_files.is_empty();
            editing && ctx.input(|i| held(i) || !i.raw.dropped_files.is_empty())
        });
        ui.spacing_mut().item_spacing.y = 0.;
        let shown = ScrollArea::vertical()
            .id_salt((&self.folder, &self.archive))
            .auto_shrink([false, false])
            .show_rows(ui, 34., indices.len(), |ui, range| {
                if let Some(row) = self.scroll_to.take() {
                    let top = ui.min_rect().top() + (row as f32 - range.start as f32) * 34.;
                    let row = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + 34.);
                    ui.scroll_to_rect(row, None);
                    ctx.request_repaint();
                }
                for visible in range {
                    let idx = indices[visible];
                    let e = self.tree.entry(&self.rows, idx);
                    let member = idx < self.rows.len();
                    let selectable = member || editing;
                    let packed = self.archive.is_some();
                    let name = if hierarchy {
                        tree::leaf(&e.name, packed)
                    } else {
                        &e.name
                    };
                    let branch = hierarchy && e.dir && self.tree.branch(idx, packed);
                    let (depth, lines) = if hierarchy {
                        self.tree.guides[visible]
                    } else {
                        (0, 0)
                    };
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
                    // The scrollbar can narrow the row on the right.
                    let type_x = if flow.rtl {
                        r.right() - browser::TYPE_OFFSET
                    } else {
                        type_x
                    };
                    let step = 18.;
                    let levels = depth
                        .min(((type_x - r.left() - 150.) / step) as usize)
                        .min(32);
                    let indent = levels as f32 * step;
                    let x = r.left() + 23. + indent;
                    let mut hit = r;
                    if branch {
                        hit.min.x = x + 12.;
                    }
                    let res = ui.interact(
                        flow.rect(r, hit),
                        ui.id().with(("member", idx)),
                        Sense::click(),
                    );
                    res.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::SelectableLabel, true, name)
                    });
                    if editing {
                        if res.secondary_clicked() && !self.selected.contains(&idx) {
                            self.selected = [idx].into();
                            self.anchor = Some(visible);
                        }
                        let count = self.selected.len();
                        res.context_menu(|ui| {
                            let mode = Self::row_menu(ui, Some(count));
                            change = change.or(mode.map(|mode| (mode, Some(idx))));
                        });
                        if drag.is_some_and(|at| r.contains(at)) {
                            self.drop_into = Some(edit::folder_of(e));
                        }
                    }
                    let p = ui.painter();
                    if self.selected.contains(&idx) {
                        p.rect_filled(r.shrink2(vec2(6., 1.)), 7., c.pale);
                        p.rect_filled(
                            Rect::from_center_size(flow.leading(r, 8.), vec2(3., 20.)),
                            2.,
                            c.blue,
                        );
                    } else if res.hovered() {
                        p.rect_filled(r.shrink2(vec2(6., 1.)), 7., c.paper);
                    }
                    if branch {
                        let mut arrow = r;
                        arrow.min.x = x - 12.;
                        arrow.max.x = x + 12.;
                        let arrow = flow.rect(r, arrow);
                        let button =
                            ui.interact(arrow, ui.id().with(("folder", idx)), Sense::click());
                        let label = tr(
                            ctx,
                            if self.tree.open(idx) {
                                "Collapse folder"
                            } else {
                                "Expand folder"
                            },
                        );
                        button.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, format!("{label} {name}"))
                        });
                        let hot = button.hovered() || button.has_focus();
                        if button
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(label)
                            .clicked()
                        {
                            expand = Some(idx);
                        }
                        let a = arrow.center();
                        let stroke = Stroke::new(1.65_f32, if hot { c.blue } else { c.muted });
                        let points = if self.tree.open(idx) {
                            vec![a + vec2(-4., -2.), a + vec2(0., 2.), a + vec2(4., -2.)]
                        } else {
                            let dx = if flow.rtl { -2. } else { 2. };
                            vec![a + vec2(-dx, -4.), a + vec2(dx, 0.), a + vec2(-dx, 4.)]
                        };
                        ui.painter().line(points, stroke);
                    }
                    let path = Path::new(&e.name);
                    let archive = Format::detect(path).ok();
                    let kind = if e.dir {
                        tr(ctx, "Folder").to_owned()
                    } else {
                        browser::kind(path)
                    };
                    let (icon, color) = if e.dir {
                        (Icon::Folder, c.amber)
                    } else if archive.is_some() {
                        (Icon::Box, c.violet)
                    } else {
                        match kind.as_str() {
                            "PNG" | "JPG" | "JPEG" | "SVG" | "WEBP" | "GIF" | "AVIF" => {
                                (Icon::Photo, c.green)
                            }
                            "CSV" | "XLSX" | "ODS" => (Icon::File, c.green),
                            "RS" | "JS" | "PY" | "TOML" | "JSON" => (Icon::File, c.amber),
                            _ => (Icon::File, c.blue),
                        }
                    };
                    let y = r.center().y;
                    let line = Stroke::new(1_f32, c.line);
                    for level in 0..levels {
                        let guide = x - step * (levels - level) as f32;
                        let more = lines & (1 << level) != 0;
                        let current = level + 1 == levels;
                        if more || current {
                            p.vline(
                                flow.x(r, guide),
                                r.top()..=if more { r.bottom() } else { y },
                                line,
                            );
                        }
                        if current {
                            let start = flow.x(r, guide);
                            let end = flow.x(r, if branch { x - 9. } else { x + 6. });
                            p.hline(start.min(end)..=start.max(end), y, line);
                        }
                    }
                    if branch && self.tree.open(idx) {
                        p.vline(flow.x(r, x), y + 9.0..=r.bottom(), line);
                    }
                    let icon_x = if hierarchy { x + 22. } else { r.left() + 25. };
                    draw(p, pos2(flow.x(r, icon_x), y), icon, 19., color);
                    let text = |a, b, value: &str, color| {
                        let bounds = Rect::from_x_y_ranges(a..=b, r.y_range());
                        p.with_clip_rect(r.intersect(flow.rect(r, bounds))).text(
                            pos2(flow.x(r, a), y),
                            flow.align(),
                            value,
                            FontId::proportional(14.),
                            color,
                        );
                    };
                    text(icon_x + 17., type_x - 18., name, c.ink);
                    if !e.dir && archive.is_some() {
                        let rect = Rect::from_min_size(
                            pos2(type_x - 6., y - 10.),
                            vec2((kind.len() as f32 * 8.5 + 14.).min(108.), 20.),
                        );
                        let rect = flow.rect(r, rect);
                        p.rect_filled(rect, 6., c.violet.gamma_multiply(0.14));
                        p.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            &kind,
                            FontId::proportional(12.),
                            c.violet,
                        );
                    } else {
                        text(
                            type_x,
                            r.right() - 135.,
                            if kind.is_empty() {
                                tr(ctx, "File")
                            } else {
                                &kind
                            },
                            c.muted,
                        );
                    }
                    if !e.dir {
                        p.text(
                            flow.opposite().leading(r, 24.),
                            flow.opposite().align(),
                            size(e.size),
                            FontId::proportional(13.5),
                            c.muted,
                        );
                    }
                    let mut activate = false;
                    if selectable && res.clicked_by(PointerButton::Primary)
                        && ctx.input(|i| i.modifiers == Modifiers::NONE)
                        && let Some(pos) = res.interact_pointer_pos()
                    {
                        let now = ctx.input(|i| i.time);
                        activate = previous.is_some_and(|(row, first, time)| {
                            row == idx
                                && (0.0..=double_click_delay(ctx)).contains(&(now - time))
                                && first.distance(pos) <= ctx.options(|o| o.input_options.max_click_dist)
                        });
                        if !activate {
                            self.last_row_click = Some((idx, pos, now));
                        }
                    }
                    if branch
                        && ((!selectable && res.clicked()) || (packed && activate))
                    {
                        expand = Some(idx);
                    }
                    if selectable && res.clicked() {
                        let mods = ctx.input(|i| i.modifiers);
                        if !mods.command {
                            self.selected.clear();
                        }
                        if mods.shift
                            && let Some(a) = self.anchor
                        {
                            self.selected.extend(
                                indices[a.min(visible)..=a.max(visible)]
                                    .iter()
                                    .copied()
                                    .filter(|&i| editing || i < self.rows.len()),
                            );
                        } else {
                            if !self.selected.insert(idx) {
                                self.selected.remove(&idx);
                                if packed {
                                    // A selected folder takes its contents
                                    // along, and those of a folded one are
                                    // out of sight.
                                    self.selected.retain(|&i| {
                                        let other = self.tree.entry(&self.rows, i);
                                        !tree::nested(&e.name, &other.name)
                                    });
                                }
                            }
                            self.anchor = Some(visible);
                        }
                    }
                    if activate {
                        if packed {
                            if !e.dir {
                                member_to_open = Some(idx);
                            }
                        } else if e.dir || archive.is_some() {
                            open = Some((self.folder.join(&e.name), e.dir));
                        } else {
                            local_to_open = Some(self.folder.join(&e.name));
                        }
                    }
                    if packed
                        && member
                        && !e.dir
                        && res.hovered()
                        && e.size <= open_member::MAX_BYTES
                        && open_member::supported(&e.name)
                        && self.archive.as_deref().is_some_and(|p| supports_member(p, self.archive_indexed))
                    {
                        res.on_hover_ui(|ui| {
                            ui.label(&e.name);
                            ui.small(tr(ctx, "A temporary copy stays on this computer until cleanup. Edits will not change the archive."));
                        });
                    } else if !packed && member && !e.dir && res.hovered()
                        && open_member::local_supported(path)
                    {
                        res.on_hover_ui(|ui| {
                            ui.label(&e.name);
                            ui.small(tr(ctx, "Double-click to open the original file in your default app."));
                        });
                    } else {
                        res.on_hover_text(&e.name);
                    }
                }
            });
        if editing {
            let mut rest = shown.inner_rect;
            rest.min.y += shown.content_size.y;
            if rest.height() > 0. {
                ui.interact(rest, ui.id().with("below-rows"), Sense::click())
                    .context_menu(|ui| change = Self::row_menu(ui, None).map(|mode| (mode, None)));
            }
        }
        if let Some((mode, row)) = change {
            let folder = row.map(|id| edit::folder_of(self.tree.entry(&self.rows, id)));
            let folder = folder.unwrap_or_default();
            self.open_editor(mode, true, folder);
        }
        if let Some(id) = expand {
            self.toggle_branch(id);
        }
        if let Some(index) = member_to_open {
            self.begin_member(ctx, index);
        }
        if let Some(path) = local_to_open
            && self.browser_ready()
            && !self.queue.showing()
        {
            if !open_member::local_supported(&path) {
                self.error = Some(tr(ctx, "QuarkFold cannot open this file type directly.").into());
            } else {
                self.start(ctx, Task::OpenLocal(path));
            }
        }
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
            compact::show(ctx, r, c);
            if send {
                self.queue.active = self.running.take();
            }
        } else if self.password_prompt.is_some() {
            self.password_dialog(ctx, c);
        } else if self.member_prompt.is_some() {
            self.confirm_member(ctx, c);
        } else if let Some(message) = self.error.clone() {
            let response = dialog(ctx, "error", c).show(ctx, |ui| {
                ui.set_width(390.);
                dialog_title(ui, Icon::Box, "Operation stopped", c);
                ui.add_space(10.);
                let text = messages::translate(ctx, &message);
                let font = TextStyle::Body.resolve(ui.style());
                ui.label(rtl::wrap(ui, &text, font));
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
        } else if self.completion.showing() {
            self.completion_dialog(ctx, c);
        } else if let Some((path, summary, elapsed)) = &self.passed {
            let response = dialog(ctx, "test-passed", c).show(ctx, |ui| {
                ui.set_width(388.);
                rtl::row(ui, |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                    draw(ui.painter(), rect.center(), Icon::Test, 28., c.green);
                    ui.label(
                        RichText::new(tr(ui.ctx(), "Archive test passed"))
                            .size(20.)
                            .strong(),
                    );
                });
                ui.add_space(8.);
                ui.add(Label::new(RichText::new(filename(path)).strong()).truncate())
                    .on_hover_text(path.display().to_string());
                let result = if summary.count == 1 {
                    locale::render(
                        ctx,
                        "1 entry   ·   {0} checked in {1}",
                        &[&size(summary.bytes), elapsed],
                    )
                } else {
                    locale::render(
                        ctx,
                        "{0} entries   ·   {1} checked in {2}",
                        &[&summary.count.to_string(), &size(summary.bytes), elapsed],
                    )
                };
                ui.colored_label(c.muted, result);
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
                rtl::row(ui, |ui| {
                    ui.add(Image::new(&self.logo).fit_to_exact_size(Vec2::splat(52.)));
                    ui.vertical(|ui| {
                        ui.heading("QuarkFold");
                        ui.colored_label(
                            c.muted,
                            locale::render(ctx, "Version {0}", &[env!("CARGO_PKG_VERSION")]),
                        );
                    });
                });
                ui.add_space(10.);
                ui.label(tr(
                    ui.ctx(),
                    "QuarkFold and the .qfold archive format were created by La2o.",
                ));
                ui.add_space(6.);
                ui.hyperlink_to(
                    tr(ctx, "Project history and credits"),
                    "https://github.com/La2o/QuarkFold/blob/main/AUTHORS.md",
                );
                ui.collapsing(tr(ctx, "Font license"), |ui| {
                    ScrollArea::vertical().max_height(120.).show(ui, |ui| {
                        ui.label(include_str!("../locales/OFL.txt"));
                    });
                });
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
        } else if self.restore.is_some() {
            self.restore_dialog(ctx, c);
        } else if let Some(path) = self.extract_prompt.clone() {
            let response = dialog(ctx, "extract", c).show(ctx, |ui| {
                ui.set_width(468.);
                dialog_title(ui, Icon::Extract, "Extract archive", c);
                selection(ui, std::slice::from_ref(&path), c);
                ui.label(tr(ui.ctx(),"Choose a new folder for the extracted files. The original archive stays in place."));
                if let Ok(format) = Format::detect(&path)
                    && links::skippable(format)
                {
                    self.link_options(ui, Some(format), true, c);
                }
                action_row(ui, |ui| {
                    if primary(ui, "Choose destination…") {
                        self.extract_dialog(ctx, path.clone());
                    }
                    if ui.button(tr(ui.ctx(),"View contents")).clicked() {
                        self.extract_prompt = None;
                        self.start(ctx, Task::Open(path));
                    }
                    if ui.button(tr(ui.ctx(),"Cancel")).clicked() {
                        self.extract_prompt = None;
                    }
                });
            });
            if response.should_close() {
                self.extract_prompt = None;
            }
            if self.extract_prompt.is_none() && self.restore.is_none() {
                self.links = LinkPolicy::Reject;
            }
        } else if self.batch.is_open() {
            self.batch_dialog(ctx, c);
        } else if self.update.is_open() {
            self.update_dialog(ctx, c);
        } else if self.repack.is_open() {
            self.repack_dialog(ctx, c);
        } else if self.compare.is_open() {
            self.compare.show(ctx, c);
        } else if self.saved.is_some() {
            self.saved_dialog(ctx, c);
        } else if self.space.is_some() {
            self.space_dialog(ctx);
        } else if self.preset_preview.is_some() {
            self.preset_preview_dialog(ctx, c);
        } else if self.picker.is_some() {
            self.pick_inputs(ctx, c);
        } else if !self.pending.is_empty() {
            let response = dialog(ctx, "create", c).show(ctx, |ui| {
                ui.set_width(580.);
                dialog_title(ui, Icon::Add, "Create archive", c);
                self.input_selection(ui, c);
                rtl::wrapped(ui, |ui| {
                    if let Some(format) = self.format.filter(|f| f.tunable())
                        && ui.button(tr(ctx, "Compare presets")).clicked()
                    {
                        self.start(ctx, Task::ComparePresets(self.pending.clone(), format));
                    }
                    if ui.button(tr(ctx, "Space breakdown")).clicked() {
                        self.open_space(ctx, self.pending.clone());
                    }
                    if ui.button(tr(ctx, "Save job…")).clicked() {
                        self.open_saved(ctx);
                    }
                });
                ui.add_space(5.);
                let settings = |app: &Self| (app.format, app.preset, app.memory_mib,
                    app.thorough, app.protect, app.max_cpu, app.links, app.custom_level);
                let before = settings(self);
                ScrollArea::vertical()
                    .id_salt("create-options")
                    .max_height((ctx.content_rect().height() - if self.preview.is_some() { 314. } else { 237. }).max(90.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if self.queue.busy() {
                            ui.colored_label(c.blue, tr(ctx, "This archive will run after the jobs already in the queue."));
                            if self.protect {
                                ui.label(tr(ui.ctx(),"You’ll be asked for a password when it’s ready to start."));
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
                        if ui.add_enabled(allowed, Button::new(tr(ui.ctx(),"Estimate")))
                            .on_hover_text(tr(ctx, "Sample up to 2 MiB in memory to estimate size and time without creating an archive."))
                            .clicked() {
                            self.start(ctx, Task::Preview(self.pending.clone(), format));
                        }
                    } else if ui.add_enabled_ui(allowed, |ui| primary(ui, "Analyze files")).inner {
                        self.start(ctx, Task::Analyze(self.pending.clone()));
                    }
                    if ui.add_enabled(!self.protect && self.links != LinkPolicy::Preserve, Button::new(tr(ui.ctx(),"Compare formats")))
                        .on_disabled_hover_text(tr(ctx, "Turn off password protection and link preservation to compare across formats."))
                        .on_hover_text(tr(ctx, "Compare seven or ten formats and keep the smallest plus ZIP."))
                        .clicked() {
                        let files = std::mem::take(&mut self.pending);
                        self.benchmark_inputs = files;
                    }
                    if ui.button(tr(ui.ctx(),"Cancel")).clicked() {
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
                rtl::row(ui, |ui| {
                    ui.label(RichText::new(format!("{}   ·   {}",size(original), tr(ctx,match self.benchmark_preset {Preset::Fast=>"Fast", Preset::Balanced=>"Balanced", Preset::Small=>"Small size"}))).color(c.muted));
                    ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                        ui.colored_label(c.green, tr(ui.ctx(),"All archives verified"));
                        let (icon,_) = ui.allocate_exact_size(vec2(17.,17.),Sense::hover());
                        draw(ui.painter(),icon.center(),Icon::Test,16.,c.green);
                    });
                });
                ui.add_space(5.);
                rtl::row(ui, |ui| {
                    ui.label(RichText::new(tr(ui.ctx(),"Sort by")).color(c.muted));
                    for (i, title) in ["Smallest", "Fastest create", "Fastest test", "Most saved/s"].iter().enumerate() {
                        let label = RichText::new(tr(ctx,title));
                        let label = if self.result_sort == i { label.color(Color32::WHITE) } else { label };
                        ui.selectable_value(&mut self.result_sort, i, label);
                    }
                    ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                        if ui.button(tr(ui.ctx(),"Copy results")).on_hover_text(tr(ui.ctx(), "Copy numeric results for a spreadsheet, without filenames.")).clicked() {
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
                    .max_height((ctx.content_rect().height() - 402.).max(92.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| result_table(ui, &ordered, c));
                ui.add_space(6.);
                ui.label(RichText::new(tr(ui.ctx(),"Test verifies the archive without restoring files. Lower times and higher speeds are better.")).size(13.).color(c.muted));
                ui.add_space(5.);
                rtl::row(ui, |ui| {
                    ui.label(tr(ui.ctx(),"Part size"));
                    ui.add(DragValue::new(&mut self.part_mib).range(1..=262144).suffix(" MiB"))
                        .on_hover_text(tr(ui.ctx(), "Use this limit in File tools → Split / Join after saving. The checksum file is separate."));
                    let best = self.results.iter().find(|m| m.format == format).unwrap().summary.packed;
                    let parts = |n: u64| n.div_ceil(self.part_mib << 20).max(1);
                    let count = parts(best);
                    let zip = parts(best + winner.zip_extra_bytes());
                    if count > quarkfold_engine::volumes::MAX_PARTS as u64 {
                        ui.colored_label(c.amber, tr(ui.ctx(), "Increase the size to stay under 10,000 parts."));
                    } else {
                        let ext = format!(".{}", format.ext());
                        let summary = if count == 1 {
                            locale::render(ctx, "{0} fits in 1 part", &[&ext])
                        } else {
                            locale::render(ctx, "{0} fits in {1} parts", &[&ext, &count.to_string()])
                        };
                        ui.colored_label(c.blue, summary);
                        if format != Format::Zip {
                            if zip > quarkfold_engine::volumes::MAX_PARTS as u64 {
                                ui.colored_label(c.amber, tr(ui.ctx(), "ZIP exceeds 9,999 parts"));
                            } else {
                                ui.label(locale::render(ctx, "·   ZIP needs {0}", &[&zip.to_string()]));
                            }
                        }
                    }
                });
                if format == Format::Zip {
                    ui.label(tr(ctx,"ZIP is the smallest. Save the tested copy without recompressing."));
                } else {
                    ui.label(tr(ctx,"Save the smallest copy or choose ZIP for sharing. No recompression needed."));
                }
                if format == Format::Qf {
                    ui.colored_label(c.amber, tr(ui.ctx(), "QFold v6 requires QuarkFold 0.5.0 or later."));
                }
                action_row(ui, |ui| {
                    let choice = if primary(ui, &format!("{} .{}…", tr(ctx,"Save"), format.ext())) {
                        Some(format)
                    } else if format != Format::Zip
                        && ui
                            .button(format!("{} ZIP (+{})…", tr(ctx,"Save"), size(winner.zip_extra_bytes())))
                            .on_hover_text(locale::render(ctx, "{0} extra bytes for wider compatibility", &[&winner.zip_extra_bytes().to_string()]))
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
                    if ui.button(tr(ui.ctx(),"Close")).clicked() {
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
            "Compare presets",
            "Space breakdown",
            "Save job…",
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
fn open_member_targets_only_the_clicked_row_and_respects_busy_state() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
    let archive = tmp.path().join("sample.zip");
    fs::write(&archive, [])?;
    app.archive_stamp = App::archive_stamp(&archive);
    app.archive = Some(archive.clone());
    app.archive_protected = true;
    app.rows = vec![
        Entry {
            name: "a".into(),
            dir: true,
            size: 0,
        },
        Entry {
            name: "a/note.txt".into(),
            dir: false,
            size: 7,
        },
        Entry {
            name: "b/note.txt".into(),
            dir: false,
            size: 9,
        },
    ];
    app.selected.insert(1);
    app.begin_member(&ctx, 0);
    app.begin_member(&ctx, app.rows.len());
    assert!(app.member_prompt.is_none() && app.running.is_none());
    app.begin_member(&ctx, 2);
    let target = app.member_prompt.take().unwrap();
    assert_eq!(target.archive, archive);
    assert_eq!(target.name, "b/note.txt");
    assert_eq!(target.size, 9);
    assert!(!target.confirmed);
    app.queue.prompting = true;
    app.begin_member(&ctx, 1);
    assert!(app.error.take().is_some());
    app.queue.prompting = false;
    app.rows[1].size = open_member::MAX_BYTES + 1;
    app.begin_member(&ctx, 1);
    assert!(app.error.take().is_some());
    for ext in ["tar", "tar.gz", "7z", "rar", "cab"] {
        app.archive = Some(tmp.path().join(format!("supported.{ext}")));
        app.begin_member(&ctx, 2);
        assert_eq!(app.member_prompt.take().unwrap().name, "b/note.txt");
        assert!(app.error.is_none());
    }
    app.archive_indexed = false;
    app.archive = Some(tmp.path().join("legacy.qfold"));
    app.begin_member(&ctx, 2);
    assert!(app.error.is_some());
    assert!(app.member_prompt.is_none() && app.running.is_none());
    Ok(())
}

#[test]
fn clearing_browser_selection_reopens_add_picker() {
    for keyboard in [true, false] {
        let ctx = Context::default();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.browse(root);
        app.selected.extend([0, 1]);
        app.anchor = Some(1);
        let mut render = |events| {
            ctx.run(
                RawInput {
                    events,
                    ..compact_input(1.)
                },
                |ctx| app.panels(ctx),
            )
        };
        let _ = render(vec![]);
        let pos = visible_label(&render(vec![]), "Clear selection");
        if keyboard {
            render(vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        } else {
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
        }
        assert!(app.selected.is_empty() && app.anchor.is_none());
        app.add();
        assert!(app.picker.is_some() && app.pending.is_empty());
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

#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod member_ui;
#[cfg(test)]
mod module_tests;
#[cfg(test)]
mod secret_tests;
