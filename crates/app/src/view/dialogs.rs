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
        Format::Xz | Format::Lzip | Format::Lzma | Format::Bzip2 => {
            "Favors smaller archives. Compression may take longer."
        }
        Format::Lz4 | Format::Snappy => {
            "Prioritizes speed. Check that your recipient supports this codec."
        }
        Format::Brotli => "Useful for text. Requires a Brotli-capable TAR reader.",
        Format::Qf | Format::Rar | Format::Cab => "",
    }
}

pub(super) fn version_selector(ui: &mut Ui, mode: &mut QfoldMode, legacy: &str) {
    ui.label("QFold");
    ui.selectable_value(mode, QfoldMode::V6, "v6")
        .on_hover_text("Default for QuarkFold 0.5.0 and later.");
    ui.selectable_value(mode, QfoldMode::Indexed, "v5")
        .on_hover_text("Indexed archives for older readers, including QuarkFold 0.4.0.");
    ui.selectable_value(mode, QfoldMode::Legacy, legacy)
        .on_hover_text("Streaming archive without selective extraction.");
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

pub(super) fn progress(ui: &mut Ui, r: &mut Running, c: Palette, return_label: &str) -> bool {
    let mut hide = false;
    let paused = r.job.is_paused();
    ui.set_width(486.);
    let p = r.job.progress().unwrap_or_default();
    let logical = r.job.done.load(Relaxed);
    let (done, total) = p
        .stream
        .unwrap_or_else(|| (logical, r.job.total.load(Relaxed)));
    let cancelling = r.job.cancelled.load(Relaxed);
    ui.horizontal(|ui| {
        ui.add(Spinner::new().size(20.).color(c.blue));
        ui.label(RichText::new(r.label).size(19.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(f) = p.format {
                ui.label(
                    RichText::new(format!(
                        " .{} ",
                        if r.archive.as_deref().is_some_and(hybrid_path) {
                            "q6lab"
                        } else {
                            f.ext()
                        }
                    ))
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
        } else if paused {
            "Paused"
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
            if let Some((bytes, length)) = p.file_progress(logical)
                && length >= 16 << 20
            {
                ui.add_space(5.);
                let part = bytes as f64 / length as f64;
                ui.add(
                    ProgressBar::new(part as f32)
                        .desired_height(5.)
                        .fill(c.green),
                );
                ui.label(
                    RichText::new(format!(
                        "Current file   ·   {} of {}   ·   {:.1}%",
                        size(bytes),
                        size(length),
                        part * 100.
                    ))
                    .size(13.)
                    .color(c.muted),
                )
                .on_hover_text(format!("{bytes} of {length} bytes"));
            }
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
    let elapsed = r.elapsed();
    let quiet = r.activity.quiet_seconds(&p, logical, elapsed);
    let estimate = r.estimate.observe(p.phase, p.format, total, done, elapsed);
    ui.add(ProgressBar::new(fraction).desired_height(8.).fill(ACCENT));
    ui.horizontal(|ui| {
        if total > 0 {
            let percent = if done >= total {
                100
            } else {
                (fraction * 100.).min(99.) as u32
            };
            ui.strong(format!("{percent}%"));
            let unit = if p.stream.is_some() {
                "read from archive"
            } else {
                "processed"
            };
            ui.label(format!("{} of {} {unit}", size(done), size(total)));
        } else {
            ui.label(format!("{} processed", size(done)));
        }
        if !paused && let Some((rate, _)) = estimate {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(c.muted, format!("{}/s", size(rate)));
            });
        }
    });
    ui.add_space(6.);
    let left = if cancelling || paused || total == 0 {
        "—".to_owned()
    } else if done >= total {
        "Finishing…".to_owned()
    } else if let Some((_, seconds)) = estimate {
        format!("≈ {}", crate::estimate::remaining(seconds))
    } else {
        "Estimating…".to_owned()
    };
    let metric = |ui: &mut Ui, title: &str, text: String, color: Color32| {
        ui.horizontal(|ui| {
            ui.colored_label(c.muted, title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(text).strong().color(color));
            });
        })
        .response
    };
    ui.columns(2, |cols| {
        let secs = elapsed.as_secs();
        metric(&mut cols[0], "Elapsed", format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60), c.ink);
        metric(&mut cols[1], "Time left in phase", left, c.blue)
            .on_hover_text("Estimated from recent throughput. Later steps can take additional time.");
        if let Some(packed) = p.archive_bytes {
            let available = packed > 0 && done > 0;
            let value = if available { ratio(packed, done) } else { "—".into() };
            metric(&mut cols[0], "Archive written", size(packed), c.ink);
            metric(&mut cols[1], "Compression ratio", value, if available && packed < done { c.green } else { c.ink })
                .on_hover_text("Archive bytes written divided by input processed so far. Buffered data can change this estimate. Lower is smaller.");
        }
    });
    let reused = r.job.reused_bytes();
    if reused > 0 {
        ui.small(format!("Reused {} from verified checkpoints", size(reused)));
    }
    action_row(ui, |ui| {
        if ui.add_enabled(!cancelling, Button::new("Cancel")).clicked() {
            r.job.cancel();
        }
        if r.creating {
            super::queue::pause_button(ui, r);
            hide = ui.button(return_label).clicked();
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (status, color) = if cancelling {
                ("Stopping work and cleaning up…".to_owned(), c.muted)
            } else if paused {
                ("Paused".to_owned(), c.amber)
            } else if quiet >= 5 {
                (format!("Last progress change {} ago", crate::estimate::remaining(quiet)), c.amber)
            } else if total > done {
                let unit = if p.stream.is_some() { "left to read" } else { "left in this phase" };
                (format!("{} {unit}", size(total - done)), c.muted)
            } else if total > 0 {
                ("All bytes processed in this phase".to_owned(), c.green)
            } else {
                ("Waiting for a total…".to_owned(), c.muted)
            };
            let response = ui.add(Label::new(RichText::new(status).size(13.).color(color)).truncate());
            if quiet >= 5 && !cancelling && !paused {
                response.on_hover_text("The file, phase and byte counters have not changed. Compression and disk writes can take time between updates.");
            }
        });
    });
    hide
}

pub(super) fn preview_card(ui: &mut Ui, p: quarkfold_engine::Preview, c: Palette) {
    let range = |a: String, b: String| if a == b { a } else { format!("{a} – {b}") };
    let savings = |n: u64| (1. - n as f64 / p.bytes as f64) * 100.;
    let (min, max) = p.packed;
    let change = if min == p.bytes && max == p.bytes {
        "Same size".into()
    } else if min >= p.bytes {
        format!("Up to {:.1}% larger", -savings(max))
    } else if max > p.bytes {
        "May grow".to_owned()
    } else {
        format!(
            "{} saved",
            range(
                format!("{:.1}%", savings(max).min(99.9)),
                format!("{:.1}%", savings(min).min(99.9))
            )
        )
    };
    let duration = range(
        crate::estimate::remaining(p.seconds.0),
        crate::estimate::remaining(p.seconds.1),
    );
    let packed = range(size(min), size(max));
    ui.add_space(5.);
    Frame::new().fill(c.paper).inner_margin(8).corner_radius(7.).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.columns(3, |cols| {
            for (col, (label, value, color)) in cols.iter_mut().zip([
                ("Estimated size", packed, c.blue),
                ("Space change", change, if max < p.bytes { c.green } else { c.amber }),
                ("Estimated time", duration, c.ink),
            ]) {
                col.label(RichText::new(label).size(12.).color(c.muted));
                col.add(Label::new(RichText::new(&value).size(13.).strong().color(color)).truncate()).on_hover_text(value);
            }
        });
        ui.add(Label::new(RichText::new(format!("Sampled {} of {}   ·   Excludes encryption and output I/O", size(p.sampled), size(p.bytes))).color(c.muted).size(12.)).truncate())
            .on_hover_text("Rough projections from sample reads and compression. File mix, metadata, duplicates, parallel work and drive speed can move the result outside this range. Queue wait excluded.");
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

pub(super) fn comparison_tsv(
    results: &[Measurement],
    preset: Preset,
    version: QfoldMode,
    thorough: bool,
    memory: usize,
    threads: usize,
) -> String {
    use std::fmt::Write;
    let mut out = String::from(
        "version\tformat\tpreset\tmatching\tmemory_target_mib\trequested_threads\tinput_bytes\tarchive_bytes\tcreate_ms\ttest_ms\tsaved_mib_per_s\n",
    );
    for m in results {
        let mode = match m.format {
            Format::Qf => match (version, thorough) {
                (QfoldMode::Legacy, _) => "v2",
                (QfoldMode::Indexed, true) => "v5 thorough",
                (QfoldMode::Indexed, false) => "v5 adaptive",
                (_, true) => "v6 thorough",
                (_, false) => "v6 adaptive",
            },
            _ => "",
        };
        let budget = if m.format == Format::Qf && memory > 0 {
            memory.to_string()
        } else {
            String::new()
        };
        writeln!(
            &mut out,
            "{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}",
            env!("CARGO_PKG_VERSION"),
            m.format.ext(),
            preset,
            mode,
            budget,
            threads,
            m.summary.bytes,
            m.summary.packed,
            m.packing.as_secs_f64() * 1000.,
            m.testing.as_secs_f64() * 1000.,
            m.saved_mib_per_sec()
                .map(|r| format!("{r:.6}"))
                .unwrap_or_default()
        )
        .unwrap();
    }
    out
}

pub(super) fn result_table(ui: &mut Ui, results: &[Measurement], version: QfoldMode, c: Palette) {
    let original = results[0].summary.bytes;
    let smallest = results.iter().map(|m| m.summary.packed).min().unwrap();
    let largest = results
        .iter()
        .map(|m| m.summary.packed)
        .max()
        .unwrap()
        .max(1);
    let fastest = results.iter().map(|m| m.packing).min().unwrap();
    let best_rate = results
        .iter()
        .filter_map(Measurement::saved_mib_per_sec)
        .filter(|r| *r > 0.)
        .reduce(f64::max);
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
            .spacing(vec2(13., 4.))
            .show(ui, |ui| {
                for h in [
                    "Format",
                    "Relative size",
                    "Archive size",
                    "Saved",
                    "Create",
                    "Test",
                    "Saved MiB/s",
                ] {
                    ui.label(RichText::new(h).color(c.muted).size(13.).strong());
                }
                ui.end_row();
                for m in results {
                    let packed = m.summary.packed;
                    if m.format == Format::Qf {
                        ui.strong(match version {
                            QfoldMode::Legacy => "QFold v2",
                            QfoldMode::Indexed => "QFold v5",
                            _ => "QFold v6",
                        })
                        .on_hover_text(if version != QfoldMode::Legacy {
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
                    let rate = m.saved_mib_per_sec();
                    value(ui, rate.map_or_else(|| "—".into(), |r| format!("{r:.2}")), rate.is_some() && rate == best_rate)
                        .on_hover_text("Original size minus archive size, divided by creation time. Negative values mean the archive grew.");
                    ui.end_row();
                }
            });
    });
}

impl App {
    pub(super) fn cpu_option(&mut self, ui: &mut Ui, format: Option<Format>, c: Palette) {
        let hint = match format {
            Some(Format::Zip) => "Parallel across files. Large entries use one stream.",
            Some(Format::Qf) => "Block count, preset and memory still limit workers.",
            Some(Format::Zstd) => "Uses more threads on large inputs.",
            Some(_) => {
                ui.small("This encoder uses one CPU thread.");
                return;
            }
            None => "Applies to ZIP, QFold and Zstandard.",
        };
        let threads = self.available_threads;
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.max_cpu, "Max CPU")
                .on_hover_text(format!("Request up to {threads} CPU threads instead of {}. Uses more power and memory. Choose Fast for less compression work.", threads.min(8)));
            ui.label(RichText::new(if threads <= 8 {
                "Already using the available thread limit."
            } else { hint }).color(c.muted).size(12.));
        });
    }

    pub(super) fn checkpoint_option(&mut self, ui: &mut Ui, c: Palette) {
        if self.format != Some(Format::Qf) || self.qfold_mode != QfoldMode::V6 || self.protect {
            self.checkpoint = None;
            return;
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            let label = if self.checkpoint.is_some() {
                "Change folder…"
            } else {
                "Keep checkpoints…"
            };
            if ui.button(label).clicked()
                && let Some(folder) = FileDialog::new()
                    .set_title(
                        "Choose a private folder outside the inputs for unencrypted checkpoints",
                    )
                    .pick_folder()
            {
                self.checkpoint = Some(folder.join("QuarkFold-checkpoints"));
            }
            if self.checkpoint.is_some() && ui.button("Disable").clicked() {
                self.checkpoint = None;
            }
            ui.label(
                RichText::new("Retains unencrypted data on disk.")
                    .size(12.)
                    .color(c.amber),
            );
        });
        if let Some(path) = &self.checkpoint {
            ui.add(Label::new(RichText::new(path.display().to_string()).size(12.)).truncate())
                .on_hover_text(path.display().to_string());
            ui.small("To retry, choose the same inputs, settings and parent folder. Remove the QuarkFold-checkpoints folder when finished.");
        }
    }

    pub(super) fn creation_options(&mut self, ui: &mut Ui, c: Palette) {
        ui.horizontal(|ui| {
            ui.strong("Archive format");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled = self.protect || self.format.is_some_and(Format::supports_password);
                ui.add_enabled(
                    enabled,
                    Checkbox::new(&mut self.protect, "Protect with password"),
                )
                .on_hover_text("Set a password after you choose where to save the archive.")
                .on_disabled_hover_text(
                    "Select ZIP, 7Z or QuarkFold to enable password protection.",
                );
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
        let version = self.qfold_mode;
        let label = |f: Format| {
            let method = match f {
                Format::Qf if version == QfoldMode::Indexed => "QuarkFold v5 · Compatible",
                Format::Qf if version != QfoldMode::Legacy => f.method(),
                Format::Qf if deep => "QuarkFold v4",
                Format::Qf if deduplicate => "QuarkFold v3",
                Format::Qf => "QuarkFold v2 · Legacy",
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
                for f in Format::ALL.into_iter().filter(|f| f.writable()) {
                    ui.selectable_value(&mut self.format, Some(f), label(f));
                }
            });
        if self.format != previous.0 {
            self.preset = self.format.map(Format::default_preset).unwrap_or_default();
        }
        if self.format != Some(Format::Qf) {
            self.qfold_mode = QfoldMode::V6;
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
                    ui.add_space(12.);
                    version_selector(ui, &mut self.qfold_mode, "Legacy");
                }
            });
            preset_selector(ui, &mut self.preset, c);
        }
        if let Some(format) = self.format {
            let default = format.default_preset();
            ui.horizontal_wrapped(|ui| {
                if format.tunable() {
                    if self.preset == default {
                        ui.colored_label(c.blue, "Recommended");
                    } else {
                        let name = if default == Preset::Small {
                            "Small size"
                        } else {
                            "Balanced"
                        };
                        if ui.link(format!("Reset to {name}")).clicked() {
                            self.preset = default;
                        }
                    }
                }
                ui.label(
                    RichText::new(if format == Format::Qf && self.qfold_mode != QfoldMode::V6 && self.preset == Preset::Small {
                        "Zstandard base 12. Adapts by block.".to_owned()
                    } else if format == Format::Qf && self.preset == Preset::Small {
                        "Chooses the smallest encoding per block. Creation and extraction can take longer.".to_owned()
                    } else {
                        format.setting(self.preset)
                    })
                        .size(13.)
                        .color(c.muted),
                );
            });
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
            if self.qfold_mode != QfoldMode::Legacy {
                self.deduplicate = false;
                self.deep_deduplicate = false;
                ui.horizontal(|ui| {
                    ui.strong("Find repeats");
                    ui.selectable_value(&mut self.thorough, false, "Adaptive")
                        .on_hover_text("Sample eligible files to avoid unnecessary scans.");
                    ui.selectable_value(&mut self.thorough, true, "Thorough")
                        .on_hover_text("Check every eligible file for matching sections.");
                });
                let hint = if self.thorough {
                    "Scan all eligible files. Useful for backups with small or scattered edits."
                } else {
                    "Quick sample first. May miss matching sections in edited files."
                };
                ui.label(RichText::new(hint).size(13.).color(c.muted));
                ui.horizontal(|ui| {
                    ui.strong("Worker memory");
                    for (budget, label) in [(0, "Auto"), (64,"64 MiB"), (128,"128 MiB"), (256,"256 MiB"), (512,"512 MiB")] {
                        ui.selectable_value(&mut self.memory_mib, budget, label)
                            .on_hover_text(if self.qfold_mode == QfoldMode::V6 {
                                "Applies to QFold creation and extraction this session. Lower targets use fewer concurrent models. Auto targets 256 MiB for Small creation and 128 MiB for v6 extraction. Total memory can be higher."
                            } else {
                                "Session target for QFold workers. Indexes and buffers can add memory."
                            });
                    }
                });
                ui.colored_label(
                    c.amber,
                    if self.qfold_mode == QfoldMode::V6 {
                        "Requires QuarkFold 0.5.0 or later. Choose v5 for older readers."
                    } else if self.protect {
                        "Encrypted v5 requires QuarkFold 0.2.1 or later."
                    } else {
                        "Requires QuarkFold 0.2.0 or later."
                    },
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
                        "Requires a QuarkFold v{version} reader. Compare formats offers v2, v5 or v6."
                    ),
                );
            } else {
                ui.colored_label(c.amber, "Recipients need a reader that supports QFold v2.");
            }
        } else {
            self.deduplicate = false;
            self.deep_deduplicate = false;
        }
    }
}

#[test]
fn comparison_export_keeps_numeric_results_and_mode() {
    let row = Measurement {
        format: Format::Qf,
        summary: quarkfold_engine::Summary {
            count: 3,
            bytes: 1024,
            packed: 256,
        },
        packing: Duration::from_micros(1750),
        testing: Duration::from_micros(225),
    };
    let text = comparison_tsv(&[row], Preset::Balanced, QfoldMode::Indexed, true, 64, 16);
    assert_eq!(text.lines().count(), 2);
    assert!(text.ends_with(
        "\tqfold\tBalanced\tv5 thorough\t64\t16\t1024\t256\t1.7500\t0.2250\t0.418527\n"
    ));
}

#[test]
fn deep_scan_needs_opt_in_and_fits_the_minimum_window() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    app.pending = vec![root];
    app.format = Some(Format::Qf);
    app.qfold_mode = QfoldMode::Legacy;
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
