//! The common list of what became of several archives or jobs: a row with the name
//! and the result, then the reason or an action.
use super::*;

pub(super) enum Outcome {
    Extracted {
        folder: PathBuf,
        links: Vec<PathBuf>,
    },
    Skipped,
    Failed(String),
    Cancelled,
}

pub(super) fn list(ui: &mut Ui, c: Palette, rows: impl FnOnce(&mut Ui)) {
    frame(c.paper, 7, c.line).corner_radius(7.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 20.;
        // Always show the scroll bar of a long list. Its usual color is that of
        // the list itself.
        ui.spacing_mut().scroll = style::ScrollStyle::solid();
        ui.visuals_mut().widgets.inactive.bg_fill = c.muted;
        rows(ui);
    });
}

pub(super) fn archive_row(ui: &mut Ui, path: &Path, icon: Color32, (note, color): (&str, Color32)) {
    rtl::row(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
        draw(ui.painter(), rect.center(), Icon::Box, 16., icon);
        before(ui, filename(path).into(), path, |ui| {
            ui.colored_label(color, note);
        });
    });
}

/// The note at the end of the row keeps its room. A long name before it is cut.
pub(super) fn before<R>(
    ui: &mut Ui,
    name: RichText,
    path: &Path,
    note: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
        let result = note(ui);
        ui.with_layout(Flow::new(ui.ctx()).layout(), |ui| {
            ui.add(Label::new(name).truncate())
                .on_hover_text(path.display().to_string());
        });
        result
    })
    .inner
}

/// Returns the skipped links if the user asks for them. `note` is what else
/// happened to the archive.
pub(super) fn result_row<'a>(
    ui: &mut Ui,
    path: &Path,
    result: Option<&'a Outcome>,
    note: Option<&str>,
    c: Palette,
) -> Option<&'a [PathBuf]> {
    let (status, color) = match result {
        Some(Outcome::Extracted { .. }) => ("Extracted", c.green),
        Some(Outcome::Failed(_)) => ("Failed", c.amber),
        Some(Outcome::Skipped) => ("Skipped", c.muted),
        Some(Outcome::Cancelled) => ("Cancelled", c.muted),
        None => ("Not started", c.muted),
    };
    let ctx = &ui.ctx().clone();
    archive_row(ui, path, color, (tr(ctx, status), color));
    match result? {
        Outcome::Extracted { folder, links } => {
            let name = RichText::new(filename(folder)).size(13.).color(c.muted);
            let clicked = rtl::row(ui, |ui| {
                ui.add_space(24.);
                before(ui, name, folder, |ui| {
                    let text = match links.len() {
                        0 => return false,
                        1 => tr(ctx, "1 link skipped").to_owned(),
                        n => locale::render(ctx, "{0} links skipped", &[&n.to_string()]),
                    };
                    ui.link(RichText::new(text).size(13.).color(c.blue))
                        .clicked()
                })
            });
            if let Some(note) = note {
                reason(ui, note, c);
            }
            return clicked.inner.then_some(links);
        }
        Outcome::Skipped => reason(ui, tr(ctx, "This archive needs a password."), c),
        Outcome::Failed(error) => reason(ui, &messages::status(ctx, error), c),
        Outcome::Cancelled => (),
    }
    None
}

pub(super) fn reason(ui: &mut Ui, text: &str, c: Palette) {
    let flow = Flow::new(ui.ctx());
    let mut margin = Margin::ZERO;
    *(if flow.rtl {
        &mut margin.right
    } else {
        &mut margin.left
    }) = 24;
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.with_layout(Layout::top_down(flow.align().x()), |ui| {
            let text = rtl::wrap(ui, text, FontId::proportional(13.));
            ui.label(RichText::new(text).size(13.).color(c.muted));
        });
    });
}
