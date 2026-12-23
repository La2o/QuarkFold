//! Compare the same in-memory sample without creating an archive.
use super::*;
use quarkfold_engine::{Options, Preview, preview_presets};

const NOTE: &str = "Estimates use the same sample. Memory covers compression workers only. File mix, encryption and disk speed can change the results.";
const PRESETS: [(Preset, &str); 3] = [
    (Preset::Fast, "Fast"),
    (Preset::Balanced, "Balanced"),
    (Preset::Small, "Small size"),
];

#[derive(Clone, Copy)]
pub(crate) struct PresetPreview {
    format: Format,
    rows: [Preview; 3],
    workspace: [Workspace; 3],
}

#[derive(Clone, Copy)]
enum Workspace {
    Budget(usize),
    Class(&'static str),
}

impl Workspace {
    fn label(self, ctx: &Context) -> String {
        match self {
            Self::Budget(mib) => format!("≈ {mib} MiB"),
            Self::Class(class) => tr(ctx, class).to_owned(),
        }
    }
}

// Only QFold exposes a worker budget. For other formats show the broad
// workspace class of the selected codec/level rather than a made-up MiB figure.
fn workspace(format: Format, preset: Preset, row: Preview, options: Options) -> Workspace {
    use Format::*;
    use Preset::*;
    match (format, preset) {
        (Qf, _) => Workspace::Budget(row.qfold_workspace_mib(Options { preset, ..options })),
        (Seven | Xz | Lzma | Lzip, Fast) | (Zstd | Brotli, Balanced) => {
            Workspace::Class("Moderate")
        }
        (Seven | Xz | Lzma | Lzip, _) | (Zstd | Brotli, Small) => Workspace::Class("High"),
        _ => Workspace::Class("Low"),
    }
}

pub(crate) fn run(paths: &[PathBuf], format: Format, job: &Job) -> anyhow::Result<PresetPreview> {
    let rows = preview_presets(paths, format, job)?;
    Ok(PresetPreview {
        format,
        rows,
        workspace: std::array::from_fn(|i| workspace(format, PRESETS[i].0, rows[i], job.options)),
    })
}

fn range((lo, hi): (u64, u64), format: fn(u64) -> String) -> String {
    let (lo, hi) = (format(lo), format(hi));
    if lo == hi {
        lo
    } else {
        format!("{lo} – {hi}")
    }
}

impl App {
    pub(super) fn preset_preview_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(result) = self.preset_preview else {
            return;
        };
        let mut choice = None;
        let response = dialog(ctx, "compare-presets", c).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 72.).clamp(480., 684.));
            dialog_title(ui, Icon::Bench, "Compare presets", c);
            let sample = result.rows[0];
            ui.label(
                RichText::new(format!(
                    ".{}    ·    {}   {} / {}",
                    result.format.ext(),
                    tr(ctx, "Sampled"),
                    size(sample.sampled),
                    size(sample.bytes)
                ))
                .color(c.muted),
            );
            ui.add_space(10.);
            rtl::columns(ui, 3, |columns| {
                for (i, (preset, name)) in PRESETS.into_iter().enumerate() {
                    let active = self.custom_level.is_none() && self.preset == preset;
                    let row = result.rows[i];
                    Frame::new()
                        .inner_margin(12)
                        .corner_radius(10.)
                        .stroke(Stroke::new(1.0_f32, if active { c.blue } else { c.line }))
                        .fill(if active { c.pale } else { c.paper })
                        .show(&mut columns[i], |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new(tr(ctx, name))
                                    .size(17.)
                                    .strong()
                                    .color(if active { c.blue } else { c.ink }),
                            );
                            for (label, value) in [
                                ("Estimated size", range(row.packed, size)),
                                ("Estimated time", range(row.seconds, estimate::remaining)),
                                ("Working memory", result.workspace[i].label(ctx)),
                            ] {
                                ui.add_space(6.);
                                ui.label(RichText::new(tr(ctx, label)).size(12.).color(c.muted));
                                ui.add(
                                    Label::new(
                                        RichText::new(&value).size(14.).strong().color(c.ink),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(value);
                            }
                            ui.add_space(12.);
                            if ui
                                .add_sized(
                                    [ui.available_width(), 30.],
                                    Button::new(tr(ctx, "Choose")),
                                )
                                .clicked()
                            {
                                choice = Some((preset, row));
                            }
                        });
                }
            });
            ui.add_space(10.);
            ui.label(RichText::new(tr(ctx, NOTE)).size(12.).color(c.muted));
            action_row(ui, |ui| {
                if ui.button(tr(ctx, "Close")).clicked() {
                    ui.close();
                }
            });
        });
        if let Some((preset, row)) = choice {
            self.preset = preset;
            self.custom_level = None;
            self.recommendation = None;
            self.preview = Some(row);
            self.preset_preview = None;
        } else if response.should_close() {
            self.preset_preview = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_rounded_limits_only_appear_once() {
        assert_eq!(range((1024, 1025), size), "1.0 KiB");
        assert_eq!(range((1, 3), estimate::remaining), "1 s – 3 s");
    }

    #[test]
    fn choosing_a_preset_keeps_inputs_and_replaces_manual_level() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("input");
        fs::write(&file, [42; 8192])?;
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::empty());
            theme::apply(&ctx, dark);
            app.format = Some(Format::Zip);
            app.custom_level = Some(7);
            app.pending = vec![file.clone()];
            let result = run(&app.pending, Format::Zip, &Job::default())?;
            app.preset_preview = Some(result);
            let frame = |app: &mut App, input| {
                ctx.run(input, |ctx| {
                    app.preset_preview_dialog(ctx, Palette::new(dark));
                })
            };
            let _ = frame(&mut app, compact_input(1.5));
            let output = frame(&mut app, compact_input(1.5));
            for label in [
                "Fast",
                "Balanced",
                "Small size",
                "Estimated size",
                "Estimated time",
                "Working memory",
                "Close",
            ] {
                visible_label(&output, label);
            }
            let pos = visible_label(&output, "Choose");
            for pressed in [true, false] {
                let mut input = compact_input(1.5);
                input.events.push(Event::PointerMoved(pos));
                input.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
                let _ = frame(&mut app, input);
            }
            assert_eq!(app.preset, Preset::Fast);
            assert_eq!(app.preview.unwrap().packed, result.rows[0].packed);
            assert_eq!(app.custom_level, None);
            assert!(app.preset_preview.is_none());
            assert_eq!(app.pending, std::slice::from_ref(&file));
        }
        Ok(())
    }
}
