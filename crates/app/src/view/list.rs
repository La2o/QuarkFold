//! The list of files in the folder or archive that is shown.
use super::*;

impl App {
    pub(super) fn table(&mut self, ctx: &Context, ui: &mut Ui) {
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
        self.leave_filter(ctx);
        let before = ctx.memory(|m| m.has_focus(keys::list_id()));
        let area = ui.available_rect_before_wrap();
        let list = ui.interact(area, keys::list_id(), Sense::focusable_noninteractive());
        if list.has_focus() {
            let stroke = Stroke::new(1_f32, c.blue);
            ui.painter()
                .rect_stroke(area, 0., stroke, StrokeKind::Inside);
        }
        let hierarchy = self.search.is_empty() && !self.tree.flat;
        let indices = &self.visible_rows;
        if indices.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(tr(
                    ctx,
                    if self.search.is_empty() {
                        "Drop files here or click Add to create an archive"
                    } else {
                        self.find.nothing()
                    },
                ))
            });
            return;
        }
        if self.selectable()
            && self.browser_ready()
            && !self.queue.showing()
            && keys::list_has_keys(ctx)
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A))
        {
            self.selected = if hierarchy && self.archive.is_some() {
                let folders = if self.folders_selectable() {
                    self.tree.implied()
                } else {
                    0
                };
                (0..self.rows.len() + folders).collect()
            } else {
                indices.iter().copied().collect()
            };
        }
        let mut activated = None;
        let mut expand = None;
        let editing = self.editing().is_some();
        let folders = self.folders_selectable();
        let mut change = None;
        let mut dragged = None;
        let mut checksums = false;
        let drag = edit::drag_position(ctx).filter(|_| {
            let held = |i: &InputState| !i.raw.hovered_files.is_empty();
            editing && ctx.input(|i| held(i) || !i.raw.dropped_files.is_empty())
        });
        ui.spacing_mut().item_spacing.y = 0.;
        let shown = ScrollArea::vertical()
            .id_salt((&self.folder, &self.archive))
            .auto_shrink([false, false])
            // The arrow keys must not get ahead of a slow movement.
            .animated(false)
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
                    let selectable = member || folders;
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
                    // Without the focus: a focused row would take Enter as a
                    // click, and Tab would stop at each one.
                    let sense = if self.drag.ready() {
                        Sense::CLICK | Sense::DRAG
                    } else {
                        Sense::CLICK
                    };
                    let res =
                        ui.interact(flow.rect(r, hit), ui.id().with(("member", idx)), sense);
                    if res.drag_started_by(PointerButton::Primary) {
                        dragged = Some(idx);
                    }
                    res.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::SelectableLabel, true, name)
                    });
                    if editing || (self.checksums.in_menu() && selectable) {
                        if res.secondary_clicked() && !self.selected.contains(&idx) {
                            self.selected = [idx].into();
                            self.anchor = Some(visible);
                            self.keys.cursor = Some(idx);
                        }
                        let count = self.selected.len();
                        res.context_menu(|ui| {
                            if editing {
                                let mode = Self::row_menu(ui, Some(count));
                                change = change.or(mode.map(|mode| (mode, Some(idx))));
                            }
                            checksums |= checksum::menu_entry(ui);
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
                    // The keys are at a folder that cannot be selected.
                    if !selectable && self.selected.is_empty() && self.keys.cursor == Some(idx) {
                        let stroke = Stroke::new(1_f32, c.blue);
                        p.rect_stroke(r.shrink2(vec2(6., 1.)), 7., stroke, StrokeKind::Inside);
                    }
                    if branch {
                        let mut arrow = r;
                        arrow.min.x = x - 12.;
                        arrow.max.x = x + 12.;
                        let arrow = flow.rect(r, arrow);
                        let button =
                            ui.interact(arrow, ui.id().with(("folder", idx)), Sense::CLICK);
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
                        let hot = button.hovered();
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
                    if let Some(note) = self.find.row_note(&e.name) {
                        let font = FontId::proportional(14.);
                        let name = p.layout_no_wrap(name.to_owned(), font, c.ink);
                        let start = icon_x + 29. + name.size().x;
                        text(start, type_x - 18., note, c.muted);
                    }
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
                    if branch && !selectable && res.clicked() {
                        expand = Some(idx);
                    }
                    if selectable && res.clicked() {
                        self.keys.cursor = Some(idx);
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
                                    .filter(|&i| folders || i < self.rows.len()),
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
                        activated = Some(idx);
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
        self.keys.page = ((shown.inner_rect.height() / 34.) as usize).saturating_sub(1);
        // egui also stops at the space around the rows and at the scrollbar.
        let inside = [shown.id.with("area"), shown.id.with(1_usize)];
        if let Some(id) = ctx.memory(|m| m.focused()).filter(|id| inside.contains(id)) {
            if before {
                ctx.memory_mut(|m| m.surrender_focus(id));
                self.keys.onward = true;
            } else {
                list.request_focus();
            }
            ctx.request_repaint();
        }
        if editing {
            let mut rest = shown.inner_rect;
            rest.min.y += shown.content_size.y;
            if rest.height() > 0. {
                ui.interact(rest, ui.id().with("below-rows"), Sense::CLICK)
                    .context_menu(|ui| change = Self::row_menu(ui, None).map(|mode| (mode, None)));
            }
        }
        if let Some((mode, row)) = change {
            let folder = row.map(|id| edit::folder_of(self.tree.entry(&self.rows, id)));
            let folder = folder.unwrap_or_default();
            self.open_editor(mode, true, folder);
        }
        if checksums {
            self.open_checksums(ctx);
        }
        if let Some(row) = dragged {
            self.drag_out(ctx, row);
        }
        if let Some(id) = expand {
            self.toggle_branch(id);
        }
        if let Some(id) = activated {
            self.activate(ctx, id);
        }
    }

    /// What a double click and Enter do.
    pub(super) fn activate(&mut self, ctx: &Context, id: usize) {
        if self.archive.is_some() {
            if self.unfolds(id) {
                self.toggle_branch(id);
            } else {
                self.begin_member(ctx, id);
            }
            return;
        }
        let entry = &self.rows[id];
        let path = self.folder.join(&entry.name);
        if entry.dir {
            self.browse(path);
        } else if Format::detect(Path::new(&entry.name)).is_ok() {
            self.start(ctx, Task::Open(path));
        } else if self.browser_ready() && !self.queue.showing() {
            if open_member::local_supported(&path) {
                self.start(ctx, Task::OpenLocal(path));
            } else {
                self.error = Some(tr(ctx, "QuarkFold cannot open this file type directly.").into());
            }
        }
    }
}

#[test]
fn a_folder_without_an_entry_is_selected_only_where_that_works() {
    use super::secret_tests::{click, frame};
    let ctx = Context::default();
    for (name, editable) in [("old.zip", true), ("old.cab", false)] {
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.reset();
        app.archive = Some(name.into());
        app.archive_indexed = true;
        let entry = |name: &str| Entry {
            name: name.into(),
            dir: false,
            size: 1,
        };
        app.rows = ["docs/a.txt", "docs/b.txt", "top.txt"].map(entry).into();
        assert!(editable <= app.folders_selectable());
        let folder = app.rows.len();
        click(&mut app, &ctx, "docs");
        let selected = app.selected.contains(&folder);
        assert_eq!(selected, app.folders_selectable(), "{name}");
        let key = Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        frame(&mut app, &ctx, vec![key]);
        let all = folder + usize::from(app.folders_selectable());
        assert_eq!(app.selected, (0..all).collect(), "{name}");
    }
}
