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
            (0, "File tools"),
            (1, "Compare 7 formats"),
            (2, "Compare 10 formats"),
            (3, "Choose parts folder…"),
            (4, "Create recovery records…"),
            (5, "Repair a copy…"),
        ] {
            app.extended = mode == 2;
            app.parts_dialog = mode >= 3;
            app.tool_tab = if mode >= 4 {
                ToolTab::Recovery
            } else {
                ToolTab::Parts
            };
            app.benchmark_inputs.clear();
            if matches!(mode, 1 | 2) {
                app.benchmark_inputs.push(root.clone());
                let task = Task::Bench(app.benchmark_inputs.clone());
                assert_eq!(app.job_for(&task).options.extended_benchmark, mode == 2);
                assert_eq!(
                    app.job_for(&task).options.qfold_mode,
                    quarkfold_engine::QfoldMode::Auto
                );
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
            if mode >= 4 {
                visible_label(&out, "Strong, about 10% extra. Repairs larger damage.");
            }
            assert!(out.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text()==label && viewport.contains(t.pos) && viewport.contains(t.pos + t.galley.size())
            )), "missing or clipped {label}");
        }
    }
}

#[test]
fn the_recovery_page_reads_from_the_top_in_arabic() {
    let ctx = Context::default();
    locale::initialize(&ctx);
    locale::set_arabic(&ctx, true);
    let mut app = App::with_args(&ctx, std::iter::empty());
    app.parts_dialog = true;
    app.tool_tab = ToolTab::Recovery;
    let mut render = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
    let _ = render();
    let _ = render();
    let output = render();
    for text in [
        "Create a .qfr file while the original is healthy. Keep it private and separate. Recovery records can reveal file contents.",
        "Use the damaged file and its matching .qfr records to save a new copy. The original stays unchanged.",
    ] {
        assert!(rtl::reads_down(&output, tr(&ctx, text)), "{text}");
    }
}

/// The tabs of File tools.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ToolTab {
    #[default]
    Parts,
    Recovery,
    Checksums,
}

impl App {
    pub(super) fn show_benchmark(&mut self, ctx: &Context, c: Palette) {
        let response = dialog(ctx, "benchmark-options", c).show(ctx, |ui| {
            ui.set_width(458.);
            dialog_title(ui, Icon::Bench, "Compare formats", c);
            selection(ui, &self.benchmark_inputs, c);
            dialogs::preset_selector(ui, &mut self.benchmark_preset, c,false);
            ui.add_space(10.);
            ui.label(tr(ui.ctx(),"ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and QFold v6"));
            ui.checkbox(&mut self.thorough, tr(ui.ctx(),"Thorough QFold matching"))
                .on_hover_text(tr(ui.ctx(), "Scan all eligible files for shared sections."));
            self.cpu_option(ui, None, c);
            let mut skip = self.links == LinkPolicy::Skip;
            if ui.checkbox(&mut skip, tr(ui.ctx(),"Skip links and report omissions")).changed() {
                self.links = if skip { LinkPolicy::Skip } else { LinkPolicy::Reject };
            }
            ui.checkbox(&mut self.extended, tr(ui.ctx(),"Include 7Z, XZ and Bzip2"));
            if self.extended {
                let mode = if self.benchmark_preset == Preset::Small {
                    "With solid 7Z. These extra trials can take much longer."
                } else {
                    "With non-solid 7Z. These extra trials can take much longer."
                };
                ui.colored_label(c.amber, tr(ctx, mode));
            }
            ui.add_space(8.);
            ui.label(RichText::new(tr(ui.ctx(),"Tests each archive and keeps the smallest and ZIP ready to save. Allow space for two unencrypted temporary archives.")).color(c.muted));
            action_row(ui, |ui| {
                let label = if self.extended { "Compare 10 formats" } else { "Compare 7 formats" };
                if primary(ui, label) {
                    let inputs = std::mem::take(&mut self.benchmark_inputs);
                    self.recommendation = None;
                    self.start(ctx, Task::Bench(inputs));
                }
                if ui.button(tr(ui.ctx(),"Cancel")).clicked() {
                    self.benchmark_inputs.clear();
                }
            });
        });
        if response.should_close() {
            self.benchmark_inputs.clear();
        }
        if self.benchmark_inputs.is_empty() {
            self.links = LinkPolicy::Reject;
        }
    }

    pub(super) fn show_parts(&mut self, ctx: &Context, c: Palette) {
        let response = dialog(ctx, "split-join", c).show(ctx, |ui| {
            ui.set_width(496.);
            dialog_title(ui, Icon::Parts, "File tools", c);
            rtl::row(ui, |ui| {
                for (tab, label) in [
                    (ToolTab::Parts, Some("Split / Join")),
                    (ToolTab::Recovery, Some("Recovery")),
                    (ToolTab::Checksums, self.checksums.tab()),
                ] {
                    if let Some(label) = label {
                        ui.selectable_value(&mut self.tool_tab, tab, tr(ui.ctx(), label));
                    }
                }
            });
            ui.add_space(6.);
            if self.tool_tab == ToolTab::Checksums {
                self.checksum_tools(ctx, ui, c);
                return;
            }
            let selected = self.tool_input();
            if let Some(path) = &selected {
                selection(ui, std::slice::from_ref(path), c);
            }
            if self.tool_tab == ToolTab::Recovery {
                self.recovery_tools(ctx, ui, selected.as_deref());
                return;
            }
            rtl::row(ui, |ui| {
                ui.strong(tr(ui.ctx(),"Part size"));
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
                    let summary = if n == 1 {
                        tr(ctx,"1 numbered part and SHA256SUMS").to_owned()
                    } else {
                        locale::render(ctx,"{0} numbered parts and SHA256SUMS", &[&n.to_string()])
                    };
                    ui.colored_label(c.blue, summary);
                } else {
                    ui.colored_label(c.amber, tr(ctx, "Increase the size to stay under 10,000 parts."));
                }
            }
            ui.label(tr(ui.ctx(), "Keep the checksum file with the parts. Splitting preserves the original bytes, including any encryption."));
            let split = if selected.is_some() { "Split selected file…" } else { "Choose a file to split…" };
            if ui.add_enabled_ui(allowed, |ui| primary(ui, split)).inner
                && let Some(path) = selected.or_else(|| FileDialog::new().set_directory(&self.folder).pick_file())
                && let Some(out) = FileDialog::new()
                    .set_directory(path.parent().unwrap_or(&self.folder))
                    .set_title(locale::native(ui.ctx(), "Save parts in a new folder"))
                    .set_file_name(format!("{} - parts",filename(&path))).save_file() {
                self.parts_dialog = false;
                self.start(ctx, Task::Split(path, out, bytes));
            }
            ui.add_space(6.);
            ui.separator();
            ui.add_space(6.);
            ui.strong(tr(ui.ctx(),"Verify and join"));
            ui.label(tr(ui.ctx(), "Select a folder created by QuarkFold. Each part and the complete file must match the saved SHA-256 checksums."));
            action_row(ui, |ui| {
                if ui.button(tr(ui.ctx(),"Choose parts folder…")).clicked()
                    && let Some(folder) = FileDialog::new().set_directory(&self.folder).pick_folder() {
                    match volumes::original_name(&folder) {
                        Ok(name) => {
                            if let Some(out) = FileDialog::new()
                                .set_directory(folder.parent().unwrap_or(&self.folder))
                                .set_title(locale::native(ui.ctx(), "Save reassembled file under a new name"))
                                .set_file_name(name).save_file() {
                                self.parts_dialog = false;
                                self.start(ctx, Task::Join(folder, out));
                            }
                        }
                        Err(e) => self.error = Some(format!("Cannot read the QuarkFold parts folder. {e:#}")),
                    }
                }
                if ui.button(tr(ui.ctx(),"Cancel")).clicked() {
                    self.parts_dialog = false;
                }
            });
        });
        if response.should_close() {
            self.parts_dialog = false;
        }
        if !self.parts_dialog {
            self.checksums.close();
            self.repair.tool = Default::default();
        }
    }

    fn recovery_tools(&mut self, ctx: &Context, ui: &mut Ui, selected: Option<&Path>) {
        let records = selected.filter(|p| is_record(p));
        let file = selected.filter(|p| !is_record(p));
        if records.is_none() {
            ui.strong(tr(ui.ctx(), "Prepare for damage"));
            let color = ui.visuals().text_color();
            let text = tr(
                ui.ctx(),
                "Create a .qfr file while the original is healthy. Keep it private and separate. Recovery records can reveal file contents.",
            );
            edit::note(ui, text, 14., color);
            repair::amounts(ui, &mut self.repair.tool);
            if primary(ui, "Create recovery records…")
                && let Some(source) = file.map(Path::to_owned).or_else(|| {
                    FileDialog::new()
                        .set_directory(&self.folder)
                        .set_title(locale::native(ui.ctx(), "Choose a healthy file"))
                        .pick_file()
                })
                && let Some(mut out) = FileDialog::new()
                    .set_directory(source.parent().unwrap_or(&self.folder))
                    .set_title(locale::native(ui.ctx(), "Save recovery records"))
                    .set_file_name(format!("{}.qfr", filename(&source)))
                    .save_file()
            {
                if !is_record(&out) {
                    out.as_mut_os_string().push(".qfr");
                }
                self.parts_dialog = false;
                self.start(ctx, Task::Recovery(source, out, self.repair.tool));
            }
            ui.add_space(6.);
            ui.separator();
            ui.add_space(6.);
        }
        ui.strong(tr(ui.ctx(), "Repair a damaged file"));
        let color = ui.visuals().text_color();
        let text = tr(ui.ctx(), "Older .qfr files work too, but repair less.");
        edit::note(ui, text, 14., color);
        let text = if records.is_some() {
            tr(
                ui.ctx(),
                "Choose the damaged file that matches these recovery records. QuarkFold saves a new copy.",
            )
        } else {
            tr(
                ui.ctx(),
                "Use the damaged file and its matching .qfr records to save a new copy. The original stays unchanged.",
            )
        };
        edit::note(ui, text, 14., color);
        action_row(ui, |ui| {
            if primary(ui, "Repair a copy…")
                && let Some(source) = file.map(Path::to_owned).or_else(|| {
                    let mut dialog = FileDialog::new()
                        .set_directory(&self.folder)
                        .set_title(locale::native(ui.ctx(), "Choose the damaged file"));
                    if let Some(records) = records {
                        dialog = dialog.set_file_name(filename(&records.with_extension("")));
                    }
                    dialog.pick_file()
                })
                && let Some(records) = records.map(Path::to_owned).or_else(|| {
                    FileDialog::new()
                        .set_directory(source.parent().unwrap_or(&self.folder))
                        .add_filter(locale::native(ui.ctx(), "Recovery records"), &["qfr"])
                        .set_title(locale::native(ui.ctx(), "Choose matching recovery records"))
                        .set_file_name(format!("{}.qfr", filename(&source)))
                        .pick_file()
                })
                && let Some(out) = FileDialog::new()
                    .set_directory(source.parent().unwrap_or(&self.folder))
                    .set_title(locale::native(
                        ui.ctx(),
                        "Save the repaired file under a new name",
                    ))
                    .set_file_name(format!("Repaired - {}", filename(&source)))
                    .save_file()
            {
                self.parts_dialog = false;
                self.start(ctx, Task::Repair(source, records, out));
            }
            if ui.button(tr(ui.ctx(), "Cancel")).clicked() {
                self.parts_dialog = false;
            }
        });
    }
}

pub(super) fn is_record(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("qfr"))
}
