#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod icons;
mod tasks;
mod view;

use eframe::egui::*;
use quarkfold_engine::{Entry, Format, Job, Measurement, Preset, Recommendation};
use rfd::FileDialog;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::TryRecvError,
    time::Duration,
};
use tasks::*;

const BLUE: Color32 = Color32::from_rgb(31, 96, 204);
const INK: Color32 = Color32::from_rgb(28, 42, 64);
const MUTED: Color32 = Color32::from_rgb(85, 101, 125);
const LINE: Color32 = Color32::from_rgb(220, 226, 235);
const PALE: Color32 = Color32::from_rgb(232, 241, 255);
const PAPER: Color32 = Color32::from_rgb(247, 249, 252);

fn size(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut x = n as f64 / 1024.;
    for unit in ["KiB", "MiB", "GiB", "TiB"] {
        if x < 1024. {
            return format!("{x:.1} {unit}");
        }
        x /= 1024.;
    }
    format!("{x:.1} PiB")
}
fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .into_owned()
}
fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

struct App {
    folder: PathBuf,
    archive: Option<PathBuf>,
    rows: Vec<Entry>,
    selected: BTreeSet<usize>,
    search: String,
    recent: Vec<PathBuf>,
    message: String,
    error: Option<String>,
    running: Option<Running>,
    pending: Vec<PathBuf>,
    format: Option<Format>,
    recommendation: Option<Recommendation>,
    preset: Preset,
    results: Vec<Measurement>,
    destination: Option<PathBuf>,
    anchor: Option<usize>,
}

impl App {
    fn new(ctx: &Context) -> Self {
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::light();
        style.visuals.override_text_color = Some(INK);
        style.visuals.panel_fill = Color32::WHITE;
        style.visuals.window_fill = Color32::WHITE;
        style.visuals.selection.bg_fill = BLUE;
        style.visuals.widgets.inactive.bg_fill = PAPER;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
        style.spacing.button_padding = vec2(12., 8.);
        style.spacing.interact_size.y = 30.;
        for kind in [TextStyle::Body, TextStyle::Button] {
            style.text_styles.insert(kind, FontId::proportional(14.));
        }
        ctx.set_style(style);
        let start = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(home);
        let mut app = Self {
            folder: home(),
            archive: None,
            rows: vec![],
            selected: BTreeSet::new(),
            search: String::new(),
            recent: vec![],
            message: "Ready".into(),
            error: None,
            running: None,
            pending: vec![],
            format: Some(Format::Zip),
            recommendation: None,
            preset: Preset::Balanced,
            results: vec![],
            destination: None,
            anchor: None,
        };
        if start.is_file() {
            app.browse(start.parent().unwrap_or(Path::new(".")).to_owned());
            app.start(ctx, Task::Open(start));
        } else {
            app.browse(start);
        }
        app
    }
    fn reset(&mut self) {
        self.selected.clear();
        self.search.clear();
        self.anchor = None;
        self.destination = None;
    }
    fn browse(&mut self, dir: PathBuf) {
        let read = match fs::read_dir(&dir) {
            Ok(files) => files,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let mut rows = Vec::new();
        for file in read.flatten() {
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            let Ok(meta) = file.metadata() else { continue };
            rows.push(Entry {
                name,
                dir: meta.is_dir(),
                size: if meta.is_file() { meta.len() } else { 0 },
            });
        }
        rows.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
        self.reset();
        self.folder = dir;
        self.archive = None;
        self.rows = rows;
        self.message = "Ready".into();
    }
    fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(6);
    }
    fn start(&mut self, ctx: &Context, task: Task) {
        if self.running.is_some() {
            return;
        }
        let mut job = Job::default();
        job.options.preset = self.preset;
        self.destination = None;
        self.running = Some(Running::start(ctx, task, job));
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(r) = &self.running else { return };
        let result = match r.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Archive worker stopped")),
            Ok(result) => result,
        };
        let duration = format!("{:.2} s", r.started.elapsed().as_secs_f32());
        self.running = None;
        match result {
            Ok(Done::Analyzed(choice)) => self.recommendation = Some(choice),
            Err(e) => {
                self.message = "Stopped".into();
                self.error = Some(format!("{e:#}"));
            }
            Ok(Done::Open(p, rows)) => {
                self.reset();
                self.remember(&p);
                self.rows = rows;
                self.archive = Some(p);
                self.message = "Viewing archive".into();
            }
            Ok(Done::Created(p, s)) => {
                self.remember(&p);
                self.browse(p.parent().unwrap().to_owned());
                if let Some(i) = self.rows.iter().position(|e| e.name == filename(&p)) {
                    self.selected.insert(i);
                }
                self.message = format!(
                    "Created {}   ·   {} to {} in {duration}",
                    filename(&p),
                    size(s.bytes),
                    size(s.packed)
                );
            }
            Ok(Done::Extracted(p, s)) => {
                self.message = format!("Extracted {} items in {duration}", s.count);
                self.destination = Some(p);
            }
            Ok(Done::Tested(s)) => {
                self.message = format!("Test passed   ·   {} entries   ·   {duration}", s.count)
            }
            Ok(Done::Bench(results)) => {
                self.results = results;
                self.message = "Benchmark complete".into();
            }
        }
    }
    fn inputs(&self) -> Vec<PathBuf> {
        if self.archive.is_some() {
            return Vec::new();
        }
        self.selected
            .iter()
            .map(|&i| self.folder.join(&self.rows[i].name))
            .collect()
    }
    fn active(&self) -> Option<PathBuf> {
        self.archive.clone().or_else(|| {
            if self.selected.len() != 1 {
                return None;
            }
            let row = &self.rows[*self.selected.first()?];
            let path = self.folder.join(&row.name);
            (!row.dir && Format::detect(&path).is_ok()).then_some(path)
        })
    }
    fn up(&mut self) {
        if self.archive.is_some() {
            self.browse(self.folder.clone());
        } else if let Some(p) = self.folder.parent() {
            self.browse(p.to_owned());
        }
    }
    fn open_dialog(&mut self, ctx: &Context) {
        if let Some(p) = FileDialog::new()
            .set_directory(&self.folder)
            .set_title("Open archive")
            .pick_file()
        {
            self.start(ctx, Task::Open(p));
        }
    }
    fn extract_dialog(&mut self, ctx: &Context, p: PathBuf) {
        let Ok(f) = Format::detect(&p) else { return };
        let name = filename(&p);
        let suffix = if [".tgz", ".txz", ".tbz2", ".qf"]
            .iter()
            .any(|ext| name.to_lowercase().ends_with(ext))
        {
            p.extension().unwrap().len()
        } else {
            f.ext().len()
        };
        let stem = name
            .get(..name.len().saturating_sub(suffix + 1))
            .filter(|x| !x.is_empty())
            .unwrap_or("Extracted");
        if let Some(out) = FileDialog::new()
            .set_directory(p.parent().unwrap_or(&self.folder))
            .set_title("Extract into a new folder")
            .set_file_name(format!("{stem} - extracted"))
            .save_file()
        {
            self.start(ctx, Task::Extract(p, out));
        }
    }
    fn add(&mut self) {
        self.recommendation = None;
        self.pending = self.inputs();
        if self.pending.is_empty() {
            self.pending = FileDialog::new()
                .set_directory(&self.folder)
                .pick_files()
                .unwrap_or_default();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        if self.running.is_none()
            && self.pending.is_empty()
            && self.error.is_none()
            && self.results.is_empty()
        {
            let dropped = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if dropped.len() == 1 && dropped[0].is_file() && Format::detect(&dropped[0]).is_ok() {
                self.start(ctx, Task::Open(dropped[0].clone()));
            } else if !dropped.is_empty() {
                self.recommendation = None;
                self.pending = dropped;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
                self.open_dialog(ctx);
            }
            if ctx.input(|i| i.key_pressed(Key::Backspace)) && !ctx.wants_keyboard_input() {
                self.up();
            }
        }
        self.panels(ctx);
        self.dialogs(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(task) = &self.running {
            task.job.cancel();
            let _ = task.rx.recv();
        }
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "QuarkFold",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1050., 660.])
                .with_min_inner_size([830., 480.])
                .with_drag_and_drop(true),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
