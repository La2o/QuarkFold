//! A second view of the running job. Closing it only hides the monitor.
use super::*;
use std::sync::{Arc, atomic::Ordering::Relaxed};

const SIZE: Vec2 = vec2(380., 148.);

pub(super) fn toggle(ui: &mut Ui, r: &mut Running) {
    if ui
        .toggle_value(&mut r.compact, tr(ui.ctx(), "Compact view"))
        .changed()
    {
        ui.ctx().request_repaint();
    }
}

pub(super) fn show(ctx: &Context, r: &mut Running, c: Palette) {
    if !r.compact {
        return;
    }
    // The same worker can move from the foreground into the queue. Different
    // workers can also run concurrently, so the title alone is not a unique ID.
    let id = ViewportId::from_hash_of(("progress", Arc::as_ptr(&r.job)));
    let title = format!("QuarkFold · {}", tr(ctx, r.label));
    let builder = ViewportBuilder::default()
        .with_title(format!("QuarkFold · {}", locale::native(ctx, r.label)))
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_always_on_top();
    ctx.show_viewport_immediate(id, builder, |ctx, class| {
        if class == ViewportClass::Embedded {
            let mut open = true;
            Window::new(&title)
                .id(id.0)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(SIZE.x)
                .show(ctx, |ui| body(ui, r, c));
            r.compact = open;
        } else {
            native(ctx, r, c);
        }
    });
    if r.compact {
        ctx.request_repaint_after(Duration::from_millis(150));
    } else {
        ctx.request_repaint();
    }
}

fn native(ctx: &Context, r: &mut Running, c: Palette) {
    if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
        r.compact = false;
        return;
    }
    CentralPanel::default()
        .frame(Frame::new().fill(c.surface).inner_margin(12))
        .show(ctx, |ui| body(ui, r, c));
}

pub(super) fn metrics(
    ctx: &Context,
    stopped: bool,
    done: u64,
    total: u64,
    estimate: Option<(u64, u64)>,
) -> (String, String) {
    match estimate {
        _ if stopped || total == 0 => ("—".into(), "—".into()),
        _ if done >= total => ("—".into(), tr(ctx, "Finishing…").into()),
        Some((rate, seconds)) => (
            format!("{}/s", size(rate)),
            format!("≈ {}", crate::estimate::remaining(seconds)),
        ),
        None => ("—".into(), tr(ctx, "Estimating…").into()),
    }
}

fn body(ui: &mut Ui, r: &mut Running, c: Palette) {
    let p = r.job.progress().unwrap_or_default();
    let (done, total) = p
        .stream
        .unwrap_or_else(|| (r.job.done.load(Relaxed), r.job.total.load(Relaxed)));
    let cancelled = r.job.cancelled.load(Relaxed);
    let paused = r.job.is_paused();
    let color = if cancelled || paused { c.amber } else { c.blue };
    let state = if cancelled {
        "Cancelling…"
    } else if paused {
        "Paused"
    } else if p.phase.is_empty() {
        "Working…"
    } else {
        p.phase
    };
    let fraction = (done.min(total) as f64 / total.max(1) as f64) as f32;
    let percent = if total == 0 {
        "—".to_string()
    } else {
        format!("{}%", u128::from(done.min(total)) * 100 / u128::from(total))
    };
    let estimate = r
        .estimate
        .observe(p.phase, p.format, total, done, r.elapsed());
    let (speed, left) = metrics(ui.ctx(), paused || cancelled, done, total, estimate);
    let path = p
        .active
        .first()
        .map(|(_, name)| r.source_path(name))
        .or_else(|| r.archive.clone());

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 26.),
        rtl::trailing(ui.ctx()),
        |ui| {
            ui.strong(percent);
            ui.with_layout(Flow::new(ui.ctx()).layout(), |ui| {
                let phase = tr(ui.ctx(), state);
                ui.add(Label::new(RichText::new(phase).color(color)).truncate())
                    .on_hover_text(phase);
            });
        },
    );
    ui.add(ProgressBar::new(fraction).desired_height(7.).fill(color));
    ui.add_space(4.);
    disk::space_wait(ui, &r.job, c);
    if let Some(path) = path {
        ui.add(Label::new(RichText::new(filename(&path)).strong()).truncate())
            .on_hover_text(path.display().to_string());
    } else {
        ui.label(tr(ui.ctx(), "Selected files"));
    }
    ui.add_space(5.);
    rtl::row(ui, |ui| {
        let width = (ui.available_width() - 120.) / 2.;
        for (key, value) in [("Speed", speed), ("Time left in phase", left)] {
            ui.allocate_ui_with_layout(
                vec2(width, 40.),
                Layout::top_down(Flow::new(ui.ctx()).align().x()),
                |ui| {
                    let label = tr(ui.ctx(), key);
                    ui.add(Label::new(RichText::new(label).size(12.).color(c.muted)).truncate())
                        .on_hover_text(label);
                    ui.add(Label::new(RichText::new(&value).strong()).truncate())
                        .on_hover_text(value);
                },
            );
        }
        ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
            queue::pause_button(ui, r);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_stale_rate_or_eta_after_a_pause_or_phase_change() {
        let ctx = Context::default();
        let sample = Some((1 << 20, 65));
        assert_eq!(
            metrics(&ctx, false, 1, 5, sample),
            ("1.0 MiB/s".into(), "≈ 1 min 05 s".into())
        );
        for (stopped, total) in [(true, 5), (false, 0)] {
            assert_eq!(
                metrics(&ctx, stopped, 1, total, sample),
                ("—".into(), "—".into())
            );
        }
        assert_eq!(metrics(&ctx, false, 5, 5, sample).1, "Finishing…");
        assert_eq!(metrics(&ctx, false, 1, 5, None).1, "Estimating…");
    }

    #[test]
    fn closing_monitor_preserves_paused_job_and_resume_works() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let source = tmp.path().join("notes.txt");
        fs::write(&source, [7; 65536])?;
        let path = tmp.path().join("backup.zip");
        let task = Task::Create(vec![source], path.clone());
        let job = Job::default();
        job.pause();
        let mut r = Running::start(&ctx, task, job);
        r.toggle_pause();
        assert!(!r.compact);
        for (dark, scale) in [(true, 1.), (false, 1.5)] {
            theme::apply(&ctx, dark);
            let c = Palette::new(dark);
            r.compact = true;
            let mut input = compact_input(scale);
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, SIZE));
            let _ = ctx.run(input.clone(), |ctx| native(ctx, &mut r, c));
            let out = ctx.run(input.clone(), |ctx| native(ctx, &mut r, c));
            for label in ["Paused", "Resume", "Speed", "Time left in phase"] {
                assert!(
                    input
                        .screen_rect
                        .unwrap()
                        .contains(visible_label(&out, label))
                );
            }
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .events
                .push(ViewportEvent::Close);
            let _ = ctx.run(input, |ctx| native(ctx, &mut r, c));
            assert!(!r.compact);
            assert!(r.job.is_paused());
            assert!(!r.job.cancelled.load(Relaxed));
        }
        r.toggle_pause();
        assert!(matches!(
            r.rx.recv_timeout(Duration::from_secs(15))??,
            Done::Created(..)
        ));
        assert!(path.is_file());
        Ok(())
    }
}
