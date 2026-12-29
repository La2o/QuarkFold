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
    rtl::row(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
        ui.painter().rect_filled(rect, 9., c.pale);
        draw(ui.painter(), rect.center(), icon, 20., c.blue);
        ui.add_space(2.);
        ui.label(RichText::new(tr(ui.ctx(), title)).size(20.).strong());
    });
    ui.add_space(6.);
}

pub(super) fn action_row(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.add_space(8.);
    ui.separator();
    ui.add_space(6.);
    rtl::row(ui, |ui| {
        ui.with_layout(rtl::trailing(ui.ctx()), f);
    });
}

pub(super) fn selection(ui: &mut Ui, paths: &[PathBuf], c: Palette) {
    let mut text = filename(&paths[0]);
    if paths.len() > 1 {
        text = locale::render(
            ui.ctx(),
            "{0} items   ·   {1} and {2} more",
            &[
                &paths.len().to_string(),
                &text,
                &(paths.len() - 1).to_string(),
            ],
        );
    }
    ui.add(Label::new(RichText::new(text).color(c.muted)).truncate())
        .on_hover_ui(|ui| {
            for p in paths.iter().take(10) {
                ui.label(p.display().to_string());
            }
            if paths.len() > 10 {
                ui.label(locale::render(
                    ui.ctx(),
                    "{0} more items",
                    &[&(paths.len() - 10).to_string()],
                ));
            }
        });
    ui.add_space(8.);
}

fn format_hint(f: Format) -> &'static str {
    match f {
        Format::Zip => "Easy to share across Windows, macOS and Linux.",
        Format::Seven => "Makes small archives. The other person needs an app that opens 7z.",
        Format::Tar => "Groups files into one archive without compression.",
        Format::Zstd => "Fast for large folders. Check that the other person can open .tar.zst.",
        Format::Gzip => "A common choice for sharing with Linux and macOS users.",
        Format::Xz | Format::Lzip | Format::Lzma | Format::Bzip2 => {
            "Favors smaller archives. Compression may take longer."
        }
        Format::Lz4 | Format::Snappy => "Fast, but fewer apps can open this format.",
        Format::Brotli => "Good for text. Check that the other person can open .tar.br.",
        Format::Qf | Format::Rar | Format::Cab => "",
    }
}

pub(super) fn preset_selector(
    ui: &mut Ui,
    selected: &mut Preset,
    c: Palette,
    manual: bool,
) -> bool {
    let mut clicked = false;
    let width = (ui.available_width() - ui.spacing().item_spacing.x * 2.) / 3.;
    rtl::row(ui, |ui| {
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
            let active = !manual && *selected == preset;
            let button = Button::new(RichText::new(tr(ui.ctx(), label)).color(if active {
                c.blue
            } else {
                c.ink
            }))
            .fill(if active { c.pale } else { c.paper })
            .stroke(Stroke::new(1.0_f32, if active { c.blue } else { c.line }))
            .corner_radius(7.);
            if ui
                .add_sized([width, 34.], button)
                .on_hover_text(tr(ui.ctx(), help))
                .clicked()
            {
                *selected = preset;
                clicked = true;
            }
        }
    });
    clicked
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
    rtl::row(ui, |ui| {
        ui.add(Spinner::new().size(20.).color(c.blue));
        ui.label(RichText::new(tr(ui.ctx(), r.label)).size(19.).strong());
        ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
            super::compact::toggle(ui, r);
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
            // Last, so that a long name is cut instead of pushing the others out.
            ui.with_layout(Flow::new(ui.ctx()).layout(), |ui| {
                let detail = RichText::new(&r.detail).color(c.muted);
                ui.add(Label::new(detail).truncate());
            });
        });
    });
    ui.add_space(6.);
    rtl::row(ui, |ui| {
        let phase = if cancelling {
            "Cancelling…"
        } else if paused {
            "Paused"
        } else if p.phase.is_empty() {
            "Working…"
        } else {
            p.phase
        };
        ui.colored_label(c.blue, tr(ui.ctx(), phase));
        ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
            if let Some((i, _)) = p.active.first() {
                let mut counter = if p.items > 0 {
                    locale::render(
                        ui.ctx(),
                        "Item {0} of {1}",
                        &[&i.to_string(), &p.items.to_string()],
                    )
                } else {
                    locale::render(ui.ctx(), "Item {0}", &[&i.to_string()])
                };
                if p.active.len() > 1 {
                    counter.push_str("   ·   ");
                    counter.push_str(&locale::render(
                        ui.ctx(),
                        "{0} in parallel",
                        &[&p.active.len().to_string()],
                    ));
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
        .unwrap_or_else(|| tr(ui.ctx(), "Selected files").to_owned());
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
                    RichText::new(locale::render(
                        ui.ctx(),
                        "Current file   ·   {0} of {1}   ·   {2}",
                        &[&size(bytes), &size(length), &format!("{:.1}%", part * 100.)],
                    ))
                    .size(13.)
                    .color(c.muted),
                )
                .on_hover_text(locale::render(
                    ui.ctx(),
                    "{0} of {1} bytes",
                    &[&bytes.to_string(), &length.to_string()],
                ));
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
    disk::space_wait(ui, &r.job, c);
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
    rtl::row(ui, |ui| {
        if total > 0 {
            let percent = if done >= total {
                100
            } else {
                (fraction * 100.).min(99.) as u32
            };
            ui.strong(format!("{percent}%"));
            let template = if p.stream.is_some() {
                "{0} of {1} read from archive"
            } else {
                "{0} of {1} processed"
            };
            ui.label(locale::render(
                ui.ctx(),
                template,
                &[&size(done), &size(total)],
            ));
        } else {
            ui.label(locale::render(ui.ctx(), "{0} processed", &[&size(done)]));
        }
        if !paused && let Some((rate, _)) = estimate {
            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                ui.colored_label(c.muted, format!("{}/s", size(rate)));
            });
        }
    });
    ui.add_space(6.);
    let left = if cancelling || paused || total == 0 {
        "—".to_owned()
    } else if done >= total {
        tr(ui.ctx(), "Finishing…").to_owned()
    } else if let Some((_, seconds)) = estimate {
        format!("≈ {}", crate::estimate::remaining(seconds))
    } else {
        tr(ui.ctx(), "Estimating…").to_owned()
    };
    let metric = |ui: &mut Ui, title: &str, text: String, color: Color32| {
        rtl::row(ui, |ui| {
            ui.colored_label(c.muted, tr(ui.ctx(), title));
            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                ui.label(RichText::new(text).strong().color(color));
            });
        })
        .response
    };
    rtl::columns(ui, 2, |cols| {
        let secs = elapsed.as_secs();
        metric(
            &mut cols[0],
            "Elapsed",
            format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
            c.ink,
        );
        metric(&mut cols[1], "Time left in phase", left, c.blue).on_hover_text(tr(
            cols[1].ctx(),
            "Estimated from recent throughput. Later steps can take additional time.",
        ));
        if let Some(packed) = p.archive_bytes {
            let available = packed > 0 && done > 0;
            let value = if available {
                ratio(packed, done)
            } else {
                "—".into()
            };
            metric(&mut cols[0], "Archive written", size(packed), c.ink);
            metric(&mut cols[1], "Compression ratio", value, if available && packed < done { c.green } else { c.ink })
                .on_hover_text(tr(cols[1].ctx(), "Archive bytes written divided by input processed so far. Buffered data can change this estimate. Lower is smaller."));
        }
    });
    let reused = r.job.reused_bytes();
    if reused > 0 {
        ui.small(locale::render(
            ui.ctx(),
            "Reused {0} from verified checkpoints",
            &[&size(reused)],
        ));
    }
    action_row(ui, |ui| {
        if ui
            .add_enabled(!cancelling, Button::new(tr(ui.ctx(), "Cancel")))
            .clicked()
        {
            r.job.cancel();
        }
        super::queue::pause_button(ui, r);
        if r.creating {
            hide = ui.button(tr(ui.ctx(), return_label)).clicked();
        }
        ui.with_layout(Flow::new(ui.ctx()).layout(), |ui| {
            let (status, color) = if cancelling {
                (tr(ui.ctx(), "Stopping work and cleaning up…").to_owned(), c.muted)
            } else if paused {
                (tr(ui.ctx(), "Paused").to_owned(), c.amber)
            } else if quiet >= 5 {
                (locale::render(ui.ctx(), "Last progress change {0} ago", &[&crate::estimate::remaining(quiet)]), c.amber)
            } else if total > done {
                let template = if p.stream.is_some() { "{0} left to read" } else { "{0} left in this phase" };
                (locale::render(ui.ctx(), template, &[&size(total-done)]), c.muted)
            } else if total > 0 {
                (tr(ui.ctx(), "All bytes processed in this phase").to_owned(), c.green)
            } else {
                (tr(ui.ctx(), "Waiting for a total…").to_owned(), c.muted)
            };
            let response = ui.add(Label::new(RichText::new(status).size(13.).color(color)).truncate());
            if quiet >= 5 && !cancelling && !paused {
                response.on_hover_text(tr(ui.ctx(), "The file, phase and byte counters have not changed. Compression and disk writes can take time between updates."));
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
        tr(ui.ctx(), "Same size").into()
    } else if min >= p.bytes {
        locale::render(
            ui.ctx(),
            "Up to {0} larger",
            &[&format!("{:.1}%", -savings(max))],
        )
    } else if max > p.bytes {
        tr(ui.ctx(), "May grow").to_owned()
    } else {
        locale::render(
            ui.ctx(),
            "{0} saved",
            &[&range(
                format!("{:.1}%", savings(max).min(99.9)),
                format!("{:.1}%", savings(min).min(99.9)),
            )],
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
        rtl::columns(ui, 3, |cols| {
            for (col, (label, value, color)) in cols.iter_mut().zip([
                ("Estimated size", packed, c.blue),
                ("Space change", change, if max < p.bytes { c.green } else { c.amber }),
                ("Estimated time", duration, c.ink),
            ]) {
                col.label(RichText::new(tr(col.ctx(),label)).size(12.).color(c.muted));
                col.add(Label::new(RichText::new(&value).size(13.).strong().color(color)).truncate()).on_hover_text(value);
            }
        });
        ui.add(Label::new(RichText::new(locale::render(ui.ctx(), "Sampled {0} of {1}   ·   Excludes encryption and output I/O", &[&size(p.sampled), &size(p.bytes)])).color(c.muted).size(12.)).truncate())
            .on_hover_text(tr(ui.ctx(), "Rough projections from sample reads and compression. File mix, metadata, duplicates, parallel work and drive speed can move the result outside this range. Queue wait excluded."));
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
    thorough: bool,
    memory: usize,
    threads: usize,
) -> String {
    use std::fmt::Write;
    let numeric_rate = |rate: Option<f64>| rate.map(|r| format!("{r:.6}")).unwrap_or_default();
    let mut out = String::from(
        "version\tformat\tpreset\tmatching\tmemory_target_mib\trequested_threads\tinput_bytes\tarchive_bytes\tcreate_ms\ttest_ms\tsaved_mib_per_s\tcreate_mib_per_s\ttest_mib_per_s\n",
    );
    for m in results {
        let mode = match m.format {
            Format::Qf if thorough => "v6 thorough",
            Format::Qf => "v6 adaptive",
            _ => "",
        };
        let budget = if m.format == Format::Qf && memory > 0 {
            memory.to_string()
        } else {
            String::new()
        };
        writeln!(
            &mut out,
            "{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{}",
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
            numeric_rate(m.saved_mib_per_sec()),
            numeric_rate(m.create_mib_per_sec()),
            numeric_rate(m.test_mib_per_sec())
        )
        .unwrap();
    }
    out
}

pub(super) fn result_table(ui: &mut Ui, results: &[Measurement], c: Palette) {
    let original = results[0].summary.bytes;
    let smallest = results.iter().map(|m| m.summary.packed).min().unwrap();
    let largest = results
        .iter()
        .map(|m| m.summary.packed)
        .max()
        .unwrap()
        .max(1);
    let fastest = results
        .iter()
        .filter_map(Measurement::create_mib_per_sec)
        .reduce(f64::max);
    let quickest_test = results
        .iter()
        .filter_map(Measurement::test_mib_per_sec)
        .reduce(f64::max);
    let best_rate = results
        .iter()
        .filter_map(Measurement::saved_mib_per_sec)
        .filter(|r| *r > 0.)
        .reduce(f64::max);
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
            .spacing(vec2(10., 4.))
            .show(ui, |ui| {
                for h in [
                    "Format",
                    "Create MiB/s",
                    "Create ms",
                    "Test MiB/s",
                    "Test ms",
                    "Relative size",
                    "Archive size",
                    "Saved",
                    "Saved MiB/s",
                ] {
                    ui.label(RichText::new(tr(ui.ctx(),h)).color(c.muted).size(13.).strong());
                }
                ui.end_row();
                for m in results {
                    let packed = m.summary.packed;
                    if m.format == Format::Qf {
                        ui.strong("QFold v6").on_hover_text(tr(ui.ctx(), ".qfold · Indexed archive"));
                    } else {
                        ui.strong(format!(".{}", m.format.ext()))
                            .on_hover_text(tr(ui.ctx(), m.format.method()));
                    }
                    for (rate, best, elapsed, action) in [
                        (m.create_mib_per_sec(), fastest, m.packing, "Created in {0} · Original size divided by elapsed time"),
                        (m.test_mib_per_sec(), quickest_test, m.testing, "Verified in {0} · Original size divided by elapsed time"),
                    ] {
                        value(ui, rate.map_or_else(|| "—".into(), |r| format!("{r:.2}")),
                              rate.is_some() && rate == best && original != 0)
                            .on_hover_text(locale::render(ui.ctx(), action, &[&time_label(elapsed)]));
                        ui.colored_label(c.muted, format!("{:.2}", elapsed.as_secs_f64() * 1000.));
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
                        .on_hover_text(locale::render(ui.ctx(), "{0} bytes", &[&packed.to_string()]));
                    if original == 0 {
                        ui.label("—");
                    } else {
                        ui.label(format!(
                            "{:.1}%",
                            100. * (1. - packed as f64 / original as f64)
                        ));
                    }
                    let rate = m.saved_mib_per_sec();
                    value(ui, rate.map_or_else(|| "—".into(), |r| format!("{r:.2}")), rate.is_some() && rate == best_rate)
                        .on_hover_text(tr(ui.ctx(), "Original size minus archive size, divided by creation time. Negative values mean the archive grew."));
                    ui.end_row();
                }
            });
    });
}

impl App {
    pub(super) fn cpu_option(&mut self, ui: &mut Ui, format: Option<Format>, c: Palette) {
        let hint = match format {
            Some(Format::Zip) => "Compresses several files at once. One file uses one core.",
            Some(Format::Qf) => "Uses more cores when possible. Other apps may slow down.",
            Some(Format::Zstd) => "Uses more threads on large inputs.",
            Some(_) => return,
            None => "Applies to ZIP, QFold and Zstandard.",
        };
        let threads = self.available_threads;
        rtl::row(ui, |ui| {
            ui.checkbox(&mut self.max_cpu, tr(ui.ctx(),"Max CPU"))
                .on_hover_text(locale::render(ui.ctx(), "Request up to {0} CPU threads instead of {1}. Uses more power and memory. Choose Fast for less compression work.", &[&threads.to_string(), &threads.min(8).to_string()]));
            ui.label(
                RichText::new(tr(
                    ui.ctx(),
                    if threads <= 8 {
                        "Already using the available thread limit."
                    } else {
                        hint
                    },
                ))
                .color(c.muted)
                .size(12.),
            );
        });
    }

    pub(super) fn checkpoint_option(&mut self, ui: &mut Ui, c: Palette) {
        if self.format != Some(Format::Qf) || self.protect {
            self.checkpoint = None;
            return;
        }
        ui.add_space(6.);
        rtl::row(ui, |ui| {
            let label = if self.checkpoint.is_some() {
                "Change folder…"
            } else {
                "Save progress…"
            };
            if ui.button(tr(ui.ctx(), label)).clicked()
                && let Some(folder) = FileDialog::new()
                    .set_title(locale::native(
                        ui.ctx(),
                        "Choose a private folder outside the inputs for unencrypted checkpoints",
                    ))
                    .pick_folder()
            {
                self.checkpoint = Some(folder.join("QuarkFold-checkpoints"));
            }
            if self.checkpoint.is_some() && ui.button(tr(ui.ctx(), "Disable")).clicked() {
                self.checkpoint = None;
            }
            ui.label(
                RichText::new(tr(
                    ui.ctx(),
                    "Saves a temporary copy without password protection.",
                ))
                .size(12.)
                .color(c.amber),
            );
        });
        if let Some(path) = &self.checkpoint {
            ui.add(Label::new(RichText::new(path.display().to_string()).size(12.)).truncate())
                .on_hover_text(path.display().to_string());
            ui.small(tr(ui.ctx(), "To retry, choose the same inputs, settings and parent folder. Remove the QuarkFold-checkpoints folder when finished."));
        }
    }

    pub(super) fn creation_options(&mut self, ui: &mut Ui, c: Palette) {
        rtl::row(ui, |ui| {
            ui.strong(tr(ui.ctx(), "Archive format"));
            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                let enabled = self.protect || self.format.is_some_and(Format::supports_password);
                ui.add_enabled(
                    enabled,
                    Checkbox::new(&mut self.protect, tr(ui.ctx(), "Protect with password")),
                )
                .on_hover_text(tr(
                    ui.ctx(),
                    "Set a password after you choose where to save the archive.",
                ))
                .on_disabled_hover_text(tr(
                    ui.ctx(),
                    "Select ZIP, 7Z or QuarkFold to enable password protection.",
                ));
            });
        });
        let previous = (self.format, self.preset);
        let auto = "QuarkFold Auto";
        let ctx = ui.ctx().clone();
        let label = |f: Format| format!(".{}    ·    {}", f.ext(), tr(&ctx, f.method()));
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
            self.custom_level = None;
        }
        if self.protect && !self.format.is_some_and(Format::supports_password) {
            ui.colored_label(
                c.amber,
                tr(
                    ui.ctx(),
                    "Select ZIP, 7Z or QuarkFold, or turn off password protection.",
                ),
            );
        } else if self.protect && self.format == Some(Format::Zip) {
            ui.colored_label(
                c.amber,
                tr(
                    ui.ctx(),
                    "ZIP encrypts file contents. File names remain visible.",
                ),
            );
        } else if self.protect && self.format == Some(Format::Seven) {
            ui.label(tr(ui.ctx(), "7Z encrypts file names and contents."));
        } else if let Some(f) = self.format
            && f != Format::Qf
        {
            ui.label(
                RichText::new(tr(ui.ctx(), format_hint(f)))
                    .size(13.)
                    .color(c.muted),
            );
        }
        ui.add_space(8.);
        if self.format.is_none_or(Format::tunable) {
            ui.strong(tr(ui.ctx(), "Compression"));
            if preset_selector(ui, &mut self.preset, c, self.custom_level.is_some()) {
                self.custom_level = None;
            }
        }
        if let Some(format) = self.format {
            if let Some(range) = format.custom_levels() {
                let mut level = self
                    .custom_level
                    .unwrap_or_else(|| format.compression_level(self.preset).unwrap());
                ui.add_space(4.);
                // Keep the endpoints on the same sides as egui's numeric slider.
                ui.horizontal(|ui| {
                    ui.strong(tr(ui.ctx(), "Level"));
                    ui.add_sized(
                        [26., 24.],
                        Label::new(
                            RichText::new(level.to_string())
                                .color(c.blue)
                                .strong()
                                .size(17.),
                        ),
                    );
                    ui.add_space(10.);
                    ui.label(range.start().to_string());
                    ui.spacing_mut().slider_width = 228.;
                    if ui
                        .add(
                            Slider::new(&mut level, range.clone())
                                .integer()
                                .trailing_fill(true)
                                .handle_shape(style::HandleShape::Circle)
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.custom_level = Some(level);
                    }
                    ui.label(range.end().to_string());
                    if self.custom_level.is_some() && ui.link(tr(ui.ctx(), "Reset")).clicked() {
                        self.preset = format.default_preset();
                        self.custom_level = None;
                    }
                });
                let high_memory = match format {
                    Format::Seven | Format::Xz | Format::Lzma | Format::Lzip => level >= 7,
                    Format::Zstd => level >= 18,
                    Format::Brotli => level >= 10,
                    _ => false,
                };
                let help = if high_memory {
                    "High levels can take much longer and use more memory."
                } else if format == Format::Zip && self.custom_level.is_none() {
                    "ZIP adjusts the level for large files. Move the slider to set a fixed level."
                } else {
                    "Lower levels are faster. Higher levels can save more space."
                };
                ui.label(
                    RichText::new(tr(ui.ctx(), help))
                        .size(13.)
                        .color(if high_memory { c.amber } else { c.muted }),
                );
                if format == Format::Seven {
                    ui.small(tr(
                        ui.ctx(),
                        if self.preset == Preset::Small {
                            "Files are compressed together. Opening one file may take longer."
                        } else {
                            "Each file is compressed separately for quick access."
                        },
                    ));
                }
            } else if format == Format::Qf {
                let help = match self.preset {
                    Preset::Small => {
                        "Tries more ways to shrink files. Saving and opening can take longer."
                    }
                    Preset::Balanced => "A good balance between speed and file size.",
                    Preset::Fast => "Finishes sooner, but the archive may be larger.",
                };
                ui.label(RichText::new(tr(ui.ctx(), help)).size(13.).color(c.muted));
            }
        }
        if previous != (self.format, self.preset) {
            self.recommendation = None;
        }
        if self.format.is_none() {
            ui.add_space(8.);
            if let Some(choice) = self.recommendation {
                ui.label(
                    RichText::new(locale::render(
                        ui.ctx(),
                        "Recommended   {0}   ·   {1}",
                        &[
                            &format!(".{}", choice.format.ext()),
                            tr(ui.ctx(), choice.method()),
                        ],
                    ))
                    .color(c.blue)
                    .strong(),
                );
                ui.label(tr(ui.ctx(), choice.reason));
                if choice.sampled > 0 {
                    ui.small(locale::render(
                        ui.ctx(),
                        "Sampled {0}",
                        &[&size(choice.sampled as u64)],
                    ));
                }
            } else {
                ui.label(tr(
                    ui.ctx(),
                    "Analyze a sample to see a recommended format before saving.",
                ));
            }
        }
        if self.format == Some(Format::Qf) {
            ui.add_space(8.);
            rtl::row(ui, |ui| {
                ui.strong(tr(ui.ctx(), "Find repeats"));
                ui.selectable_value(&mut self.thorough, false, tr(ui.ctx(), "Quick check"))
                    .on_hover_text(tr(
                        ui.ctx(),
                        "Sample eligible files to avoid unnecessary scans.",
                    ));
                ui.selectable_value(&mut self.thorough, true, tr(ui.ctx(), "Thorough"))
                    .on_hover_text(tr(
                        ui.ctx(),
                        "Check every eligible file for matching sections.",
                    ));
            });
            let hint = if self.thorough {
                "Checks more of each file. Useful for backups with small edits."
            } else {
                "Checks a sample. May miss repeated parts of edited files."
            };
            ui.label(RichText::new(tr(ui.ctx(), hint)).size(13.).color(c.muted));
            rtl::row(ui, |ui| {
                ui.strong(tr(ui.ctx(), "Memory target"));
                for (budget, label) in [
                    (0, "Auto"),
                    (64, "64 MiB"),
                    (128, "128 MiB"),
                    (256, "256 MiB"),
                    (512, "512 MiB"),
                ] {
                    ui.selectable_value(&mut self.memory_mib, budget, tr(ui.ctx(),label))
                        .on_hover_text(tr(ui.ctx(), "Applies to QFold creation and extraction this session. Lower targets use fewer concurrent models. Auto targets 256 MiB for Small creation and v6 extraction. Total memory can be higher."));
                }
            });
            ui.colored_label(
                c.amber,
                tr(
                    ui.ctx(),
                    "To open this archive, use QuarkFold 0.5.0 or newer.",
                ),
            );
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
    let text = comparison_tsv(std::slice::from_ref(&row), Preset::Balanced, true, 64, 16);
    assert!(
        text.lines()
            .next()
            .unwrap()
            .ends_with("saved_mib_per_s\tcreate_mib_per_s\ttest_mib_per_s")
    );
    let empty = Measurement {
        packing: Duration::ZERO,
        testing: Duration::ZERO,
        ..row
    };
    let missing = comparison_tsv(&[empty], Preset::Balanced, false, 0, 1);
    assert!(missing.ends_with("\t0.0000\t0.0000\t\t\t\n"));
    assert_eq!(text.lines().count(), 2);
    assert!(text.ends_with(
        "\tqfold\tBalanced\tv6 thorough\t64\t16\t1024\t256\t1.7500\t0.2250\t0.418527\t0.558036\t4.340278\n"
    ));
}

#[test]
fn comparison_speeds_fit_the_compact_viewport() {
    let row = Measurement {
        format: Format::Qf,
        summary: quarkfold_engine::Summary {
            count: 1,
            bytes: 4 << 20,
            packed: 1 << 20,
        },
        packing: Duration::from_millis(10),
        testing: Duration::from_millis(5),
    };
    for (scale, dark) in [(1., false), (1., true), (1.5, false), (1.5, true)] {
        let ctx = Context::default();
        let render = || {
            ctx.run(compact_input(scale), |ctx| {
                let c = Palette::new(dark);
                dialog(ctx, "bench", c).show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 56.).clamp(580., 844.));
                    ScrollArea::both()
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            result_table(ui, std::slice::from_ref(&row), c);
                        });
                });
            })
        };
        let _ = render();
        let _ = render();
        let output = render();
        for label in [
            "Create MiB/s",
            "400.00",
            "Create ms",
            "10.00",
            "Test MiB/s",
            "800.00",
            "Test ms",
            "5.00",
            "Saved MiB/s",
            "300.00",
        ] {
            visible_label(&output, label);
        }
    }
}

#[test]
fn repeat_detection_and_v6_help_fit_the_minimum_window() {
    let ctx = Context::default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
    app.pending = vec![root];
    app.format = Some(Format::Qf);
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
    app.thorough = true;
    let _ = render(&mut app);
    let _ = render(&mut app);
    let result = render(&mut app);
    for label in [
        "Find repeats",
        "Thorough",
        "To open this archive, use QuarkFold 0.5.0",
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
    for label in ["Legacy", "v5", "v2"] {
        assert!(!result.shapes.iter().any(|s| matches!(&s.shape,
            Shape::Text(t) if t.galley.text() == label)));
    }
}
