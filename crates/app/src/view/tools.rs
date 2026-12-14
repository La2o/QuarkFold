use super::*;
use quarkfold_engine::volumes;

#[test]
fn tools_fit_in_both_themes_at_minimum_size() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
    for dark in [false, true] {
        app.dark = dark;
        theme::apply(&ctx, dark);
        for (mode, label) in [
            (0, "Split / Join"),
            (1, "Compare 7 formats"),
            (2, "Compare 10 formats"),
            (3, "Choose parts folder…"),
        ] {
            app.extended = mode == 2;
            app.parts_dialog = mode == 3;
            app.benchmark_inputs.clear();
            if matches!(mode, 1 | 2) {
                app.benchmark_inputs.push(root.clone());
                let task = Task::Bench(app.benchmark_inputs.clone());
                assert_eq!(app.job_for(&task).options.extended_benchmark, mode == 2);
            }
            let mut render = || {
                ctx.run(
                    RawInput {
                        screen_rect: Some(viewport),
                        ..Default::default()
                    },
                    |ctx| {
                        app.panels(ctx);
                        app.dialogs(ctx);
                    },
                )
            };
            let _ = render();
            let _ = render();
            let out = render();
            assert!(out.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text()==label && viewport.contains(t.pos) && viewport.contains(t.pos + t.galley.size())
            )), "missing or clipped {label}");
        }
    }
}

impl App {
    pub(super) fn show_benchmark(&mut self, ctx: &Context, c: Palette) {
        let response = dialog(ctx, "benchmark-options", c).show(ctx, |ui| {
            ui.set_width(458.);
            dialog_title(ui, Icon::Bench, "Compare formats", c);
            selection(ui, &self.benchmark_inputs, c);
            dialogs::preset_selector(ui, &mut self.preset, c);
            ui.add_space(10.);
            ui.label("ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and QFold v2");
            ui.checkbox(&mut self.extended, "Include 7Z, XZ and Bzip2");
            if self.extended {
                let mode = if self.preset == Preset::Small { "solid 7Z" } else { "non-solid 7Z" };
                ui.colored_label(c.amber, format!("With {mode}. These extra trials can take much longer."));
            }
            ui.add_space(8.);
            ui.label(RichText::new("Tests each archive and keeps the smallest and ZIP ready to save. Allow space for two unencrypted temporary archives.").color(c.muted));
            action_row(ui, |ui| {
                let label = if self.extended { "Compare 10 formats" } else { "Compare 7 formats" };
                if primary(ui, label) {
                    let inputs = std::mem::take(&mut self.benchmark_inputs);
                    self.recommendation = None;
                    self.start(ctx, Task::Bench(inputs));
                }
                if ui.button("Cancel").clicked() {
                    self.benchmark_inputs.clear();
                }
            });
        });
        if response.should_close() {
            self.benchmark_inputs.clear();
        }
    }

    pub(super) fn show_parts(&mut self, ctx: &Context, c: Palette) {
        let response = dialog(ctx, "split-join", c).show(ctx, |ui| {
            ui.set_width(468.);
            dialog_title(ui, Icon::Parts, "Split or join a file", c);
            let inputs = self.inputs();
            let selected = self.archive.clone().or_else(|| match inputs.as_slice() {
                [path] if path.is_file() => Some(path.clone()),
                _ => None,
            });
            if let Some(path) = &selected {
                selection(ui, std::slice::from_ref(path), c);
            }
            ui.horizontal(|ui| {
                ui.strong("Part size");
                ui.add(DragValue::new(&mut self.part_mib).range(1..=262144).suffix(" MiB"));
                for n in [10, 100, 1024, 4095] {
                    ui.selectable_value(&mut self.part_mib, n, n.to_string());
                }
            });
            let bytes = self.part_mib << 20;
            let count = selected.as_ref().and_then(|p| p.metadata().ok())
                .map(|m| m.len().div_ceil(bytes).max(1));
            let allowed = count.is_none_or(|n| n <= volumes::MAX_PARTS as u64);
            if let Some(n) = count {
                if allowed {
                    ui.colored_label(c.blue, format!("{n} numbered {} and SHA256SUMS", if n == 1 { "part" } else { "parts" }));
                } else {
                    ui.colored_label(c.amber, "Choose a larger size to stay under 10,000 parts.");
                }
            }
            ui.label("Keep the checksum file with the parts. Splitting preserves the original bytes, including any encryption.");
            let split = if selected.is_some() { "Split selected file…" } else { "Choose a file to split…" };
            if ui.add_enabled_ui(allowed, |ui| primary(ui, split)).inner
                && let Some(path) = selected.or_else(|| FileDialog::new().set_directory(&self.folder).pick_file())
                && let Some(out) = FileDialog::new()
                    .set_directory(path.parent().unwrap_or(&self.folder))
                    .set_title("Save parts in a new folder")
                    .set_file_name(format!("{} - parts",filename(&path))).save_file() {
                self.parts_dialog = false;
                self.start(ctx, Task::Split(path, out, bytes));
            }
            ui.add_space(6.);
            ui.separator();
            ui.add_space(6.);
            ui.strong("Verify and join");
            ui.label("Select a folder created by QuarkFold. Each part and the complete file must match the saved SHA-256 checksums.");
            action_row(ui, |ui| {
                if ui.button("Choose parts folder…").clicked()
                    && let Some(folder) = FileDialog::new().set_directory(&self.folder).pick_folder() {
                    match volumes::original_name(&folder) {
                        Ok(name) => {
                            if let Some(out) = FileDialog::new()
                                .set_directory(folder.parent().unwrap_or(&self.folder))
                                .set_title("Save reassembled file under a new name")
                                .set_file_name(name).save_file() {
                                self.parts_dialog = false;
                                self.start(ctx, Task::Join(folder, out));
                            }
                        }
                        Err(e) => self.error = Some(format!("Cannot read the QuarkFold parts folder. {e:#}")),
                    }
                }
                if ui.button("Cancel").clicked() {
                    self.parts_dialog = false;
                }
            });
        });
        if response.should_close() {
            self.parts_dialog = false;
        }
    }
}
