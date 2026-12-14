use super::*;
use std::sync::atomic::Ordering::Relaxed;

pub(super) fn dialog(ctx: &Context, id: &'static str, c: Palette) -> Modal {
    Modal::new(id.into()).frame(
        Frame::window(&ctx.style())
            .inner_margin(20)
            .corner_radius(15)
            .fill(c.surface)
            .stroke(Stroke::new(1.0_f32, c.line)),
    )
}

pub(super) fn dialog_title(ui: &mut Ui, icon: Icon, title: &str, c: Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
        ui.painter().rect_filled(rect, 9., c.pale);
        draw(ui.painter(), rect.center(), icon, 20., c.blue);
        ui.add_space(2.);
        ui.label(RichText::new(title).size(20.).strong());
    });
    ui.add_space(6.);
}

pub(super) fn action_row(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.add_space(8.);
    ui.separator();
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), f);
    });
}

pub(super) fn selection(ui: &mut Ui, paths: &[PathBuf], c: Palette) {
    let mut text = filename(&paths[0]);
    if paths.len() > 1 {
        text = format!(
            "{} items   ·   {} and {} more",
            paths.len(),
            text,
            paths.len() - 1
        );
    }
    ui.add(Label::new(RichText::new(text).color(c.muted)).truncate())
        .on_hover_ui(|ui| {
            for p in paths.iter().take(10) {
                ui.label(p.display().to_string());
            }
            if paths.len() > 10 {
                ui.label(format!("{} more items", paths.len() - 10));
            }
        });
    ui.add_space(8.);
}

fn format_hint(f: Format) -> &'static str {
    match f {
        Format::Zip => "Easy to share across Windows, macOS and Linux.",
        Format::Seven => "A compact archive. Recipients need a compatible 7Z reader.",
        Format::Tar => "Groups files into one archive without compression.",
        Format::Zstd => "Fast general-purpose compression. Use a Zstandard-capable TAR reader.",
        Format::Gzip => "A common choice for sharing with Linux and macOS users.",
        Format::Xz | Format::Bzip2 => "Favors smaller archives. Compression may take longer.",
        Format::Lz4 | Format::Snappy => {
            "Prioritizes speed. Check that your recipient supports this codec."
        }
        Format::Brotli => "Useful for text. Requires a Brotli-capable TAR reader.",
        Format::Qf | Format::Rar => "",
    }
}

pub(super) fn preset_selector(ui: &mut Ui, selected: &mut Preset, c: Palette) {
    let width = (ui.available_width() - ui.spacing().item_spacing.x * 2.) / 3.;
    ui.horizontal(|ui| {
        for (preset, label, help) in [
            (Preset::Fast, "Fast", "Spend less time compressing"),
            (
                Preset::Balanced,
                "Balanced",
                "Balance speed and archive size",
            ),
            (
                Preset::Small,
                "Small size",
                "Spend more time reducing archive size",
            ),
        ] {
            let active = *selected == preset;
            let button =
                Button::new(RichText::new(label).color(if active { c.blue } else { c.ink }))
                    .fill(if active { c.pale } else { c.paper })
                    .stroke(Stroke::new(1.0_f32, if active { c.blue } else { c.line }))
                    .corner_radius(7.);
            if ui
                .add_sized([width, 34.], button)
                .on_hover_text(help)
                .clicked()
            {
                *selected = preset;
            }
        }
    });
}

pub(super) fn progress(ui: &mut Ui, r: &Running, c: Palette) {
    ui.set_width(486.);
    let p = r.job.progress().unwrap_or_default();
    let done = r.job.done.load(Relaxed);
    let total = r.job.total.load(Relaxed);
    let cancelling = r.job.cancelled.load(Relaxed);
    ui.horizontal(|ui| {
        ui.add(Spinner::new().size(20.).color(c.blue));
        ui.label(RichText::new(r.label).size(19.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(f) = p.format {
                ui.label(
                    RichText::new(format!(" .{} ", f.ext()))
                        .color(c.blue)
                        .background_color(c.pale),
                );
            }
        });
    });
    ui.add_space(6.);
    ui.horizontal(|ui| {
        let phase = if cancelling {
            "Cancelling…"
        } else if p.phase.is_empty() {
            "Working…"
        } else {
            p.phase
        };
        ui.colored_label(c.blue, phase);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some((i, _)) = p.active.first() {
                let mut counter = format!("Item {i}");
                if p.items > 0 {
                    counter.push_str(&format!(" of {}", p.items));
                }
                if p.active.len() > 1 {
                    counter.push_str(&format!("   ·   {} in parallel", p.active.len()));
                }
                ui.label(RichText::new(counter).size(13.).color(c.muted));
            }
        });
    });
    // Keep two lines reserved throughout scanning, compression and finalization.
    let path = p
        .active
        .first()
        .map(|(_, name)| r.source_path(name))
        .or_else(|| r.archive.clone());
    let title = path
        .as_deref()
        .map(filename)
        .unwrap_or_else(|| "Selected files".to_owned());
    let folder = path
        .as_deref()
        .and_then(Path::parent)
        .map(|s| s.display().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| " ".into());
    Frame::new()
        .fill(c.paper)
        .inner_margin(12)
        .corner_radius(8.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(Label::new(RichText::new(title).strong().size(15.)).truncate());
            ui.add(Label::new(RichText::new(folder).size(13.).color(c.muted)).truncate());
        })
        .response
        .on_hover_ui(|ui| {
            if let Some(archive) = &r.archive {
                ui.label(archive.display().to_string());
            }
            for (_, name) in &p.active {
                ui.label(r.source_path(name).display().to_string());
            }
        });
    ui.add_space(10.);
    let fraction = if total > 0 {
        (done as f32 / total as f32).min(1.)
    } else {
        0.
    };
    ui.add(ProgressBar::new(fraction).desired_height(8.).fill(ACCENT));
    ui.horizontal(|ui| {
        if total > 0 {
            ui.strong(format!("{:.0}%", fraction * 100.));
            ui.label(format!("{} of {} processed", size(done), size(total)));
        } else {
            ui.label(format!("{} processed", size(done)));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{:.1} s elapsed",
                    r.started.elapsed().as_secs_f32()
                ))
                .color(c.muted),
            );
        });
    });
    action_row(ui, |ui| {
        if ui.add_enabled(!cancelling, Button::new("Cancel")).clicked() {
            r.job.cancel();
        }
    });
}

fn time_label(duration: Duration) -> String {
    let seconds = duration.as_secs_f64();
    if seconds >= 1. {
        format!("{seconds:.2} s")
    } else {
        format!("{:.2} ms", seconds * 1000.)
    }
}

pub(super) fn result_table(ui: &mut Ui, results: &[Measurement], indexed: bool, c: Palette) {
    let original = results[0].summary.bytes;
    let smallest = results.iter().map(|m| m.summary.packed).min().unwrap();
    let largest = results
        .iter()
        .map(|m| m.summary.packed)
        .max()
        .unwrap()
        .max(1);
    let fastest = results.iter().map(|m| m.packing).min().unwrap();
    let quickest_test = results.iter().map(|m| m.testing).min().unwrap();
    let value = |ui: &mut Ui, text: String, best: bool| {
        if best {
            let ink = Color32::from_rgb(5, 46, 32);
            let label = ui
                .painter()
                .layout_no_wrap(text, FontId::proportional(14.), ink);
            let (rect, response) =
                ui.allocate_exact_size(vec2(label.size().x + 27., 22.), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 5., Color32::from_rgb(66, 228, 144));
            let center = rect.left_center() + vec2(11., 0.);
            painter.add(Shape::line(
                vec![
                    center + vec2(-4., 0.),
                    center + vec2(-1., 3.),
                    center + vec2(5., -3.),
                ],
                Stroke::new(1.8_f32, ink),
            ));
            painter.galley(
                rect.left_center() + vec2(21., -label.size().y / 2.),
                label,
                ink,
            );
            response
        } else {
            ui.label(text)
        }
    };
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 22.;
        Grid::new("stats")
            .striped(true)
            .spacing(vec2(18., 4.))
            .show(ui, |ui| {
                for h in [
                    "Format",
                    "Relative size",
                    "Archive size",
                    "Saved",
                    "Create",
                    "Test",
                ] {
                    ui.label(RichText::new(h).color(c.muted).size(13.).strong());
                }
                ui.end_row();
                for m in results {
                    let packed = m.summary.packed;
                    if m.format == Format::Qf {
                        ui.strong(if indexed { "QFold v5" } else { "QFold v2" })
                            .on_hover_text(if indexed {
                                ".qfold · Indexed archive"
                            } else {
                                ".qfold · Streaming archive"
                            });
                    } else {
                        ui.strong(format!(".{}", m.format.ext()))
                            .on_hover_text(m.format.method());
                    }
                    let (rect, _) = ui.allocate_exact_size(vec2(90., 8.), Sense::hover());
                    ui.painter().rect_filled(rect, 3., c.line);
                    let fraction = packed as f32 / largest as f32;
                    let bar = Rect::from_min_size(
                        rect.min,
                        vec2((rect.width() * fraction).max(2.), rect.height()),
                    );
                    ui.painter().rect_filled(
                        bar,
                        3.,
                        if packed == smallest { c.green } else { c.blue },
                    );
                    value(ui, size(packed), packed == smallest)
                        .on_hover_text(format!("{packed} bytes"));
                    if original == 0 {
                        ui.label("—");
                    } else {
                        ui.label(format!(
                            "{:.1}%",
                            100. * (1. - packed as f64 / original as f64)
                        ));
                    }
                    value(ui, time_label(m.packing), m.packing == fastest);
                    value(ui, time_label(m.testing), m.testing == quickest_test);
                    ui.end_row();
                }
            });
    });
}

impl App {
    pub(super) fn creation_options(&mut self, ui: &mut Ui, c: Palette) {
        ui.horizontal(|ui| {
            ui.strong("Archive format");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled = self.protect
                    || (!self.indexed && self.format.is_some_and(Format::supports_password));
                ui.add_enabled(
                    enabled,
                    Checkbox::new(&mut self.protect, "Protect with password"),
                )
                .on_hover_text("Set a password after you choose where to save the archive.")
                .on_disabled_hover_text(if self.indexed {
                    "Turn off indexed mode to enable password protection."
                } else {
                    "Select ZIP, 7Z or QuarkFold to enable password protection."
                });
            });
        });
        let previous = (self.format, self.preset);
        let auto = "QuarkFold Auto";
        // Closing the creation dialog clears the parent option. A new
        // selection must explicitly opt into the deeper scan again.
        if !self.deduplicate {
            self.deep_deduplicate = false;
        }
        let deduplicate = self.deduplicate;
        let deep = self.deep_deduplicate;
        let indexed = self.indexed;
        let label = |f: Format| {
            let method = match f {
                Format::Qf if indexed => "QuarkFold v5 · Indexed (experimental)",
                Format::Qf if deep => "QuarkFold v4 (experimental)",
                Format::Qf if deduplicate => "QuarkFold v3 (experimental)",
                _ => f.method(),
            };
            format!(".{}    ·    {method}", f.ext())
        };
        ComboBox::from_id_salt("format")
            .width(ui.available_width() - 8.)
            .height(246.)
            .selected_text(self.format.map(label).unwrap_or_else(|| auto.to_owned()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.format, None, auto);
                for f in Format::ALL.into_iter().filter(|&f| f != Format::Rar) {
                    ui.selectable_value(&mut self.format, Some(f), label(f));
                }
            });
        if self.format != Some(Format::Qf) {
            self.indexed = false;
        }
        if self.protect && !self.format.is_some_and(Format::supports_password) {
            ui.colored_label(
                c.amber,
                "Select ZIP, 7Z or QuarkFold, or turn off password protection.",
            );
        } else if self.protect && self.format == Some(Format::Zip) {
            ui.colored_label(
                c.amber,
                "ZIP encrypts file contents. File names remain visible.",
            );
        } else if self.protect && self.format == Some(Format::Seven) {
            ui.label("7Z encrypts file names and contents.");
        } else if let Some(f) = self.format
            && f != Format::Qf
        {
            ui.label(RichText::new(format_hint(f)).size(13.).color(c.muted));
        }
        ui.add_space(8.);
        if self.format.is_none_or(Format::tunable) {
            ui.horizontal(|ui| {
                ui.strong("Compression");
                if self.format == Some(Format::Qf) {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled(
                            !self.protect,
                            Checkbox::new(&mut self.indexed, "Indexed archive (v5)"),
                        )
                        .on_hover_text("Browse quickly and extract selected files or folders.")
                        .on_disabled_hover_text(
                            "Turn off password protection to create an indexed archive.",
                        );
                    });
                }
            });
            preset_selector(ui, &mut self.preset, c);
        } else {
            ui.label(RichText::new("This format uses a fixed compression setting.").color(c.muted));
        }
        if self.format == Some(Format::Seven) {
            let detail = match self.preset {
                Preset::Fast => "LZMA2 with a smaller dictionary for faster compression.",
                Preset::Balanced => "Compress each file separately for independent access.",
                Preset::Small => {
                    "Solid 7Z groups related data in blocks up to 32 MiB. Extracting a single file may take longer."
                }
            };
            ui.label(RichText::new(detail).size(13.).color(c.muted));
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
                    .color(c.blue)
                    .strong(),
                );
                ui.label(choice.reason);
                if choice.sampled > 0 {
                    ui.small(format!("Sampled {}", size(choice.sampled as u64)));
                }
            } else {
                ui.label("Analyze a sample to see a recommended format before saving.");
            }
        }
        if self.format == Some(Format::Qf) {
            ui.add_space(8.);
            if self.indexed {
                self.deduplicate = false;
                self.deep_deduplicate = false;
                ui.label("Browse quickly and extract selected files or folders. QuarkFold detects duplicates automatically.");
                ui.colored_label(
                    c.amber,
                    "Requires a QuarkFold v5 reader. Passwords are unavailable.",
                );
                return;
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.deduplicate, "Store duplicate files once");
                ui.label(
                    RichText::new("Checks files of 64 KiB or more. Takes extra time.")
                        .color(c.muted)
                        .size(12.),
                );
            });
            if self.deduplicate {
                ui.horizontal(|ui| {
                    ui.add_space(16.);
                    ui.checkbox(&mut self.deep_deduplicate, "Find matching sections")
                        .on_hover_text("Look for shared sections even when whole files differ.");
                    ui.label(
                        RichText::new("Slower and uses more memory.")
                            .color(c.muted)
                            .size(12.),
                    );
                });
            } else {
                self.deep_deduplicate = false;
            }
            if self.protect {
                ui.colored_label(
                    c.amber,
                    "Encrypted archives require QuarkFold 0.2.0 or later.",
                );
            } else if self.deduplicate {
                let version = if self.deep_deduplicate { 4 } else { 3 };
                ui.colored_label(
                    c.amber,
                    format!(
                        "Requires a QuarkFold v{version} reader. Compare formats offers v2 or v5."
                    ),
                );
            } else {
                ui.colored_label(c.amber, "Experimental. The recipient needs QuarkFold v2.");
            }
        } else {
            self.deduplicate = false;
            self.deep_deduplicate = false;
        }
    }
}

#[test]
fn deep_scan_needs_opt_in_and_fits_the_minimum_window() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    app.pending = vec![root];
    app.format = Some(Format::Qf);
    assert!(!app.deduplicate && !app.deep_deduplicate);
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
    let render = |app: &mut App| {
        ctx.run(
            RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| app.dialogs(ctx),
        )
    };
    app.deduplicate = true;
    app.deep_deduplicate = true;
    let _ = render(&mut app);
    let _ = render(&mut app);
    let result = render(&mut app);
    for label in [
        "Find matching sections",
        "QuarkFold v4 reader",
        "Choose destination…",
    ] {
        assert!(
            result.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Text(t) if t.galley.text().contains(label)
                    && viewport.contains(t.pos)
                    && viewport.contains(t.pos + t.galley.size())
            )),
            "{label} must remain visible"
        );
    }
    app.deduplicate = false;
    let _ = render(&mut app);
    assert!(!app.deep_deduplicate);
}
