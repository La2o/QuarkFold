use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Column {
    Name,
    Kind,
    Size,
}

pub(super) const TYPE_OFFSET: f32 = 250.;

pub(super) fn kind(path: &Path) -> String {
    if hybrid_path(path) {
        "Q6LAB".into()
    } else if let Ok(f) = Format::detect(path) {
        f.ext().to_uppercase()
    } else {
        path.extension()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_default()
    }
}

impl App {
    pub(super) fn sort_rows(&mut self, column: Column) {
        let descending = self
            .sort
            .or_else(|| {
                (self.archive.is_none() || self.search.is_empty()).then_some((Column::Name, false))
            })
            .filter(|s| s.0 == column)
            .map_or(column == Column::Size, |s| !s.1);
        self.sort = Some((column, descending));
        self.cached_query = None;
        self.anchor = None;
    }

    pub(super) fn order_visible(&mut self) {
        use std::cmp::Reverse;
        let Some((column, descending)) = self.sort else {
            return;
        };
        let rows = &self.rows;
        let list = &mut self.visible_rows;
        // Sort indices only. Archive entry numbers and selections must stay stable.
        match column {
            Column::Size if descending => {
                list.sort_by_key(|&i| (!rows[i].dir, Reverse(rows[i].size)))
            }
            Column::Size => list.sort_by_key(|&i| (!rows[i].dir, rows[i].size)),
            _ => {
                let key = |i: usize| {
                    if column == Column::Name {
                        rows[i].name.to_lowercase()
                    } else if rows[i].dir {
                        String::new()
                    } else {
                        kind(Path::new(&rows[i].name))
                    }
                };
                if descending {
                    list.sort_by_cached_key(|&i| (!rows[i].dir, Reverse(key(i))));
                } else {
                    list.sort_by_cached_key(|&i| (!rows[i].dir, key(i)));
                }
            }
        }
    }

    pub(super) fn header(&mut self, ui: &mut Ui, c: Palette) -> f32 {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let flow = Flow::new(ui.ctx());
        let type_x = r.right() - TYPE_OFFSET;
        ui.painter().rect_filled(r, 0., c.surface);
        for (key, title, start, end) in [
            (Column::Name, "Name", r.left() + 8., type_x - 12.),
            (Column::Kind, "Type", type_x - 12., r.right() - 134.),
            (Column::Size, "Size", r.right() - 134., r.right() - 10.),
        ] {
            let bounds = Rect::from_x_y_ranges(start..=end, r.y_range()).shrink2(vec2(0., 3.));
            let bounds = flow.rect(r, bounds);
            let response = ui.interact(bounds, ui.id().with(title), Sense::click());
            let title = tr(ui.ctx(), title);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(bounds, 6., c.pale);
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.sort_rows(key);
            }
            let active = self.sort.or_else(|| {
                (self.archive.is_none() || self.search.is_empty()).then_some((Column::Name, false))
            });
            let arrow = active.filter(|s| s.0 == key);
            let color = if arrow.is_some() { c.blue } else { c.muted };
            let y = r.center().y;
            let right = (key == Column::Size) != flow.rtl;
            let label = ui.painter().text(
                pos2(
                    if right {
                        bounds.right() - 14.
                    } else {
                        bounds.left() + 12.
                    },
                    y,
                ),
                if right {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                },
                title,
                FontId::proportional(13.),
                color,
            );
            if let Some((_, down)) = arrow {
                let x = if right {
                    label.left() - 12.
                } else {
                    label.right() + 12.
                };
                let d = if down { 1.5 } else { -1.5 };
                ui.painter().line(
                    vec![pos2(x - 3.5, y - d), pos2(x, y + d), pos2(x + 3.5, y - d)],
                    Stroke::new(1.5_f32, color),
                );
            }
        }
        ui.painter()
            .hline(r.x_range(), r.bottom(), Stroke::new(1_f32, c.line));
        type_x
    }
}

// Keep the leaf in view. Walk filesystem ancestors, so volume roots and UNC
// shares are never reconstructed by splitting the displayed text.
pub(super) fn crumbs(
    ui: &mut Ui,
    current: &Path,
    archive: bool,
    beside: f32,
    c: Palette,
) -> (Option<PathBuf>, bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - beside, 36.), Sense::hover());
    let p = ui.painter_at(r);
    p.rect(
        r,
        9.,
        c.surface,
        Stroke::new(1_f32, c.line),
        StrokeKind::Inside,
    );
    draw(
        &p,
        r.left_center() + vec2(19., 0.),
        if archive { Icon::Box } else { Icon::Folder },
        18.,
        c.blue,
    );
    let icon = Rect::from_center_size(r.right_center() - vec2(19., 0.), Vec2::splat(30.));
    let copy = ui.interact(icon, ui.id().with("copy-path"), Sense::click());
    let label = tr(ui.ctx(), "Copy path");
    copy.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if copy.hovered() || copy.has_focus() {
        p.rect_filled(icon, 6., c.pale);
    }
    let stroke = Stroke::new(1.4_f32, c.muted);
    let back = Rect::from_center_size(icon.center() - vec2(2., 2.), vec2(10., 12.));
    p.rect_stroke(back, 2., stroke, StrokeKind::Middle);
    p.rect(
        back.translate(vec2(4., 4.)),
        2.,
        c.surface,
        stroke,
        StrokeKind::Middle,
    );
    let mut copied = copy
        .on_hover_text(label)
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked();
    let width = icon.left() - r.left() - 42.;
    let mut total = 0.;
    let mut parts = Vec::new();
    for node in current
        .ancestors()
        .filter(|node| !node.as_os_str().is_empty())
    {
        let mut job = text::LayoutJob::simple_singleline(
            filename(node),
            FontId::proportional(14.),
            if parts.is_empty() { c.ink } else { c.muted },
        );
        job.wrap = text::TextWrapping::truncate_at_width((width - 14.).max(0.));
        let text = p.layout_job(job);
        let w = text.size().x + 14.;
        if total + w > width && !parts.is_empty() {
            break;
        }
        parts.push((node, text, w.min(width)));
        total += w + 15.;
    }
    let mut x = r.left() + 31.;
    let mut chosen = None;
    for (index, (node, text, w)) in parts.into_iter().rev().enumerate() {
        let y = r.center().y;
        if index != 0 {
            p.line(
                vec![pos2(x - 9., y - 4.), pos2(x - 5., y), pos2(x - 9., y + 4.)],
                Stroke::new(1.4_f32, c.muted),
            );
        }
        let button = Rect::from_min_size(pos2(x, y - 14.), vec2(w, 28.));
        let res = ui.interact(button, ui.id().with(("crumb", index)), Sense::click());
        res.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, true, node.display().to_string())
        });
        if res.hovered() || res.has_focus() {
            p.rect_filled(button, 6., c.pale);
        }
        let start = pos2(x + 7., y - text.size().y * 0.5);
        p.with_clip_rect(button.shrink(2.))
            .galley(start, text, c.ink);
        if res
            .on_hover_text(node.display().to_string())
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            if node == current {
                copied = true;
            } else {
                chosen = Some(node.to_owned());
            }
        }
        x += w + 15.;
    }
    if copied {
        ui.ctx().copy_text(current.display().to_string());
    }
    (chosen, copied)
}

#[test]
fn sorting_preserves_member_identity_and_resets_shift_selection() {
    let ctx = Context::default();
    let mut app = App::with_args(
        &ctx,
        std::iter::once(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    );
    app.rows = [("a.txt", false, 2), ("b.csv", false, 17), ("dir", true, 0)]
        .into_iter()
        .map(|(name, dir, size)| Entry {
            name: name.into(),
            dir,
            size,
        })
        .collect();
    app.visible_rows = vec![2, 0, 1];
    app.anchor = Some(1);
    app.selected.insert(0);
    app.sort_rows(Column::Name);
    app.order_visible();
    assert_eq!(app.visible_rows, [2, 1, 0]);
    app.sort_rows(Column::Size);
    app.order_visible();
    assert_eq!(app.visible_rows, [2, 1, 0]);
    app.sort_rows(Column::Size);
    app.order_visible();
    assert_eq!(app.visible_rows, [2, 0, 1]);
    app.sort_rows(Column::Kind);
    app.order_visible();
    assert_eq!(app.visible_rows, [2, 1, 0]);
    assert_eq!(app.anchor, None);
    assert_eq!(app.selected, BTreeSet::from([0]));
    assert_eq!(app.rows[0].name, "a.txt");
}
