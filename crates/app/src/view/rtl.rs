//! Direction of the controls is independent of file names, paths and measurements.
//! Keep their original text. Only mirror positions, clipping and pointer targets.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Flow {
    pub(super) rtl: bool,
}

impl Flow {
    pub(super) fn new(ctx: &Context) -> Self {
        Self {
            rtl: locale::rtl(ctx),
        }
    }

    pub(super) fn opposite(self) -> Self {
        Self { rtl: !self.rtl }
    }

    pub(super) fn layout(self) -> Layout {
        if self.rtl {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        }
    }

    pub(super) fn align(self) -> Align2 {
        if self.rtl {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        }
    }

    // Map a coordinate from the LTR design into this row.
    pub(super) fn x(self, row: Rect, x: f32) -> f32 {
        if self.rtl {
            row.right() - (x - row.left())
        } else {
            x
        }
    }

    pub(super) fn leading(self, row: Rect, inset: f32) -> Pos2 {
        pos2(self.x(row, row.left() + inset), row.center().y)
    }

    pub(super) fn rect(self, row: Rect, bounds: Rect) -> Rect {
        if !self.rtl {
            return bounds;
        }
        Rect::from_min_max(
            pos2(self.x(row, bounds.right()), bounds.top()),
            pos2(self.x(row, bounds.left()), bounds.bottom()),
        )
    }
}

// Match Ui::horizontal's initial height, even in an auto-sizing modal.
pub(super) fn row<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    horizontal(ui, false, contents)
}

pub(super) fn centered<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let size = ui.available_size_before_wrap();
    ui.allocate_ui_with_layout(size, Flow::new(ui.ctx()).layout(), contents)
}

pub(super) fn wrapped<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    horizontal(ui, true, contents)
}

fn horizontal<R>(ui: &mut Ui, wrap: bool, contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let size = vec2(
        ui.available_size_before_wrap().x,
        ui.spacing().interact_size.y,
    );
    let layout = Flow::new(ui.ctx()).layout().with_main_wrap(wrap);
    ui.allocate_ui_with_layout(size, layout, contents)
}

pub(super) fn columns<R>(ui: &mut Ui, count: usize, contents: impl FnOnce(&mut [Ui]) -> R) -> R {
    let rtl = locale::rtl(ui.ctx());
    ui.columns(count, |columns| {
        if rtl {
            columns.reverse();
        }
        contents(columns)
    })
}

pub(super) fn trailing(ctx: &Context) -> Layout {
    Flow::new(ctx).opposite().layout()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_switch_mirrors_browser_and_create_dialog_at_minimum_size() -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_owned();
        fs::write(root.join("report-01.txt"), b"test")?;
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::empty());
            app.browse(root.clone());
            app.dark = dark;
            theme::apply(&ctx, dark);
            for arabic in [false, true, false] {
                locale::set_arabic(&ctx, arabic);
                let output = ctx.run(compact_input(1.), |ctx| app.panels(ctx));
                let x = |key: &str| visible_label(&output, tr(&ctx, key)).x;
                assert_eq!(x("Add") > x("Browse"), arabic);
                assert_eq!(x("Name") > x("Size"), arabic);
                assert_eq!(x("Locations") > x("Name"), arabic);
                assert_eq!(x("Ready") > x("Check for updates"), arabic);
                visible_label(&output, "report-01.txt");

                app.pending = vec![root.clone()];
                app.format = Some(Format::Qf);
                let mut render = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
                let _ = render();
                let _ = render();
                let output = render();
                let x = |key: &str| visible_label(&output, tr(&ctx, key)).x;
                assert_eq!(x("Compare presets") > x("Save job…"), arabic);
                assert_eq!(x("Choose destination…") < x("Cancel"), arabic);
                app.pending.clear();

                let mut compare = Compare::default();
                compare.open(&root, None);
                let mut render = || {
                    ctx.run(compact_input(1.), |ctx| {
                        compare.show(ctx, Palette::new(dark))
                    })
                };
                let _ = render();
                let _ = render();
                let output = render();
                let x = |key: &str| visible_label(&output, tr(&ctx, key)).x;
                assert_eq!(x("Earlier archive") > x("Later archive"), arabic);
            }
        }
        Ok(())
    }

    #[test]
    fn mirrored_tree_expands_and_selects_original_path() -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("notes");
        fs::create_dir(&dir)?;
        let file = dir.join("report-01.txt");
        fs::write(&file, b"test")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        locale::set_arabic(&ctx, true);
        app.browse(tmp.path().to_owned());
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
        let output = render(vec![]);
        let mut arrow = visible_label(&output, "notes");
        arrow.x = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "notes" => {
                    Some(t.pos.x + t.galley.rect.right() + 39.)
                }
                _ => None,
            })
            .unwrap();
        let mut click = |pos| {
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
            render(vec![])
        };
        let output = click(arrow);
        let child = visible_label(&output, "report-01.txt");
        assert!(child.x < arrow.x);
        click(child);
        click(visible_label(&output, tr(&ctx, "Size")));
        assert!(matches!(app.sort, Some((Column::Size, true))));
        assert_eq!(app.inputs(), [file]);
        Ok(())
    }
}
