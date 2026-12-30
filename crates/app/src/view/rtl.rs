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

/// egui breaks lines from the left, but prepared Arabic starts on the right.
/// Break it here so that the first row holds the start of each paragraph.
pub(super) fn wrap(ui: &Ui, text: &str, font: FontId) -> String {
    if !locale::rtl(ui.ctx()) {
        return text.to_owned();
    }
    let width = ui.available_width() - 1.;
    let fits = |row: &str| {
        let galley = ui
            .painter()
            .layout_no_wrap(row.to_owned(), font.clone(), Color32::WHITE);
        galley.size().x <= width
    };
    text.split('\n')
        .map(|paragraph| rows(paragraph, fits).join("\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// egui shortens a line at its right end, where prepared Arabic starts. Leave out
/// the end of the sentence instead, which is on the left.
pub(super) fn short(ui: &Ui, text: &str, font: FontId) -> String {
    let fits = |row: &str| {
        let galley = ui
            .painter()
            .layout_no_wrap(row.to_owned(), font.clone(), Color32::WHITE);
        galley.size().x <= ui.available_width() - 1.
    };
    let first = text.split('\n').next().unwrap_or_default();
    // A system message that is not translated starts on the left.
    if !locale::rtl(ui.ctx()) || !prepared(first) || first == text && fits(text) {
        return text.to_owned();
    }
    format!("… {}", rows(first, |row| fits(&format!("… {row}")))[0])
}

/// Only prepared labels use these forms. Names and system messages do not,
/// so their words keep the order they are written in.
fn prepared(word: &str) -> bool {
    word.chars()
        .any(|c| matches!(c, '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}'))
}

fn rows(paragraph: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let words = paragraph.split(' ').collect::<Vec<_>>();
    let mut reading = Vec::new();
    let runs = words
        .chunk_by(|a, b| prepared(a) == prepared(b))
        .collect::<Vec<_>>();
    for (run, chunk) in runs.into_iter().enumerate().rev() {
        let mut chunk = chunk.to_vec();
        if prepared(chunk[0]) {
            chunk.reverse();
        }
        reading.extend(chunk.into_iter().map(|word| (run, word)));
    }
    let shown = |row: &[(usize, &str)]| {
        let mut words = Vec::new();
        for chunk in row.chunk_by(|a, b| a.0 == b.0).rev() {
            let start = words.len();
            words.extend(chunk.iter().map(|&(_, word)| word));
            if prepared(chunk[0].1) {
                words[start..].reverse();
            }
        }
        words.join(" ")
    };
    let mut rows = Vec::new();
    let mut start = 0;
    for end in 1..reading.len() {
        if !fits(&shown(&reading[start..=end])) {
            rows.push(shown(&reading[start..end]));
            start = end;
        }
    }
    rows.push(shown(&reading[start..]));
    rows
}

pub(super) fn trailing(ctx: &Context) -> Layout {
    Flow::new(ctx).opposite().layout()
}

/// Whether this prepared text is on screen without its end, but with its start.
#[cfg(test)]
pub(super) fn shows_start(output: &FullOutput, full: &str) -> bool {
    let first = full.split('\n').next().unwrap();
    let start = first.rsplit(' ').next().unwrap();
    output.shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Text(t) if !t.galley.elided
            && t.galley.text().starts_with('…') && t.galley.text().ends_with(start))
    })
}

/// Whether this prepared text is on screen in several rows, read from the top.
#[cfg(test)]
pub(super) fn reads_down(output: &FullOutput, full: &str) -> bool {
    let (start, end) = (full.rsplit(' ').next(), full.split(' ').next());
    output.shapes.iter().any(|s| {
        let Shape::Text(t) = &s.shape else {
            return false;
        };
        let rows: Vec<_> = t.galley.rows.iter().map(|row| row.row.text()).collect();
        rows.len() > 1
            && rows[0].rsplit(' ').next() == start
            && rows[rows.len() - 1].split(' ').next() == end
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_rows_read_from_the_top() {
        let fits = |row: &str| row.chars().count() <= 8;
        // Display order: an English cause on the left, the Arabic start on the right.
        assert_eq!(
            rows("one two three :ﺍﺏ ﺝﺩ ﻩﻭ", fits),
            ["ﺝﺩ ﻩﻭ", "one :ﺍﺏ", "two", "three"]
        );
        assert_eq!(rows("plain words here", fits), ["plain", "words", "here"]);
        assert_eq!(rows("", fits), [""]);
    }

    #[test]
    fn a_shortened_arabic_status_keeps_its_start() {
        let ctx = Context::default();
        locale::initialize(&ctx);
        let mut app = App::with_args(&ctx, std::iter::empty());
        app.message = "The archive stays. The file is in use by another program.".into();
        app.destination = Some("out".into());
        locale::set_arabic(&ctx, true);
        let mut render = || ctx.run(compact_input(1.), |ctx| app.panels(ctx));
        let _ = render();
        let output = render();
        let full = messages::status(
            &ctx,
            "The archive stays. The file is in use by another program.",
        );
        assert!(shows_start(&output, &full));

        // The second line of a short message is left out in the same way.
        app.message = "Archive saved\nThe previous version was kept as a.zip".into();
        let output = ctx.run(compact_input(1.), |ctx| app.panels(ctx));
        assert!(shows_start(&output, tr(&ctx, "Archive saved")));
        // egui cuts a message of the system at its end, which is on the right.
        app.message = "The system says something. ".repeat(9);
        let output = ctx.run(compact_input(1.), |ctx| app.panels(ctx));
        let cut = |s: &epaint::ClippedShape| matches!(&s.shape, Shape::Text(t) if t.galley.elided && t.galley.text() == app.message);
        assert!(output.shapes.iter().any(cut));
    }

    #[test]
    fn a_long_arabic_error_starts_on_the_first_row() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        locale::initialize(&ctx);
        locale::set_arabic(&ctx, true);
        let message = r"Link or reparse point at C:\a. Choose Skip to omit links or use TAR to preserve supported file symlinks.";
        app.error = Some(message.into());
        let mut render = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
        let _ = render();
        let _ = render();
        let output = render();
        let full = messages::translate(&ctx, message);
        let galley = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text().contains(r"C:\a") => Some(t.galley.clone()),
                _ => None,
            })
            .unwrap();
        assert!(galley.rows.len() > 1);
        assert_eq!(galley.rows.len(), galley.text().split('\n').count());
        let first = galley.rows[0].row.text();
        assert!(full.ends_with(&first), "{first} / {full}");
    }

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
