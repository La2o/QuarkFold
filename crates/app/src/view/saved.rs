use super::*;
use quarkfold_engine::recovery::Amount;
use serde_json::{Value, json};
use std::io::{self, Read, Write};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) struct Saved {
    dir: PathBuf,
    names: Vec<String>,
    name: String,
    include: Vec<bool>,
    removing: Option<usize>,
    error: Option<String>,
}

fn jobs_dir() -> Option<PathBuf> {
    // Absolute input paths belong to this PC. Never fall back to roaming AppData.
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|root| root.join("QuarkFold").join("saved-jobs"))
    }
    #[cfg(not(windows))]
    {
        theme::preference().map(|p| p.with_file_name("saved-jobs"))
    }
}

// Keep names (including slashes, Unicode and reserved Windows filenames) out
// of path syntax. Each definition has its own create_new collision check.
fn definition(dir: &Path, name: &str) -> PathBuf {
    use std::fmt::Write;
    let mut key = String::from("job-");
    for byte in name.as_bytes() {
        write!(key, "{byte:02x}").unwrap();
    }
    dir.join(format!("{key}.json"))
}

fn job_name(path: &Path) -> Option<String> {
    let key = path
        .file_name()?
        .to_str()?
        .strip_prefix("job-")?
        .strip_suffix(".json")?;
    if key.is_empty() || key.len() > 240 || !key.is_ascii() || !key.len().is_multiple_of(2) {
        return None;
    }
    let bytes = (0..key.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&key[i..i + 2], 16).ok())
        .collect::<Option<Vec<_>>>()?;
    let name = String::from_utf8(bytes).ok()?;
    (name.trim() == name
        && !name.chars().any(char::is_control)
        && definition(path.parent()?, &name) == path)
        .then_some(name)
}

fn list(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Some(name) = job_name(&entry.path())
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn save(path: &Path, app: &App, include: &[bool]) -> io::Result<()> {
    if include.len() != app.pending.len()
        || !include.contains(&true)
        || (app.protect && !app.format.is_some_and(Format::supports_password))
        || (app.links == LinkPolicy::Preserve && !app.format.is_some_and(Format::supports_links))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let inputs = app
        .pending
        .iter()
        .zip(include)
        .filter(|(_, checked)| **checked)
        .map(|(p, _)| std::path::absolute(p))
        .collect::<io::Result<Vec<_>>>()?;
    if inputs.iter().any(|path| path.to_str().is_none()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Explicit allow-list. Never serialize a live task, password, output path
    // or checkpoint. Auto jobs must analyze the current files again.
    let bytes = serde_json::to_vec(&json!({
        "version": 1, "inputs": inputs,
        "format": app.format.map(Format::ext),
        "preset": match app.preset {
            Preset::Fast => "fast", Preset::Balanced => "balanced", Preset::Small => "small",
        },
        "level": app.custom_level, "max_cpu": app.max_cpu, "thorough": app.thorough,
        "memory_mib": app.memory_mib, "protect": app.protect,
        "links": match app.links {
            LinkPolicy::Reject => "reject", LinkPolicy::Skip => "skip", LinkPolicy::Preserve => "preserve",
        },
        "repair": app.repair.amount().map(|amount| match amount {
            Amount::Normal => "normal", Amount::Strong => "strong",
        }),
    }))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(path)?;
    if let Err(error) = file.write_all(&bytes) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

fn load(path: &Path) -> Option<Value> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

// Validate every field before changing the draft, especially protection and
// the link policy. An unsupported value must not silently weaken either.
fn review(app: &mut App, job: &Value) -> Option<()> {
    if job["version"].as_u64()? != 1 {
        return None;
    }
    let inputs = job["inputs"]
        .as_array()?
        .iter()
        .map(|p| p.as_str().map(PathBuf::from))
        .collect::<Option<Vec<_>>>()?;
    if inputs.is_empty() || inputs.iter().any(|p| !p.is_absolute()) {
        return None;
    }
    let format = match job.get("format")? {
        Value::Null => None,
        value => {
            let ext = value.as_str()?;
            Some(
                Format::ALL
                    .into_iter()
                    .find(|f| f.writable() && f.ext() == ext)?,
            )
        }
    };
    let level = match job.get("level")? {
        Value::Null => None,
        value => {
            let level = u32::try_from(value.as_u64()?).ok()?;
            if !format?.custom_levels()?.contains(&level) {
                return None;
            }
            Some(level)
        }
    };
    let preset = match job["preset"].as_str()? {
        "fast" => Preset::Fast,
        "balanced" => Preset::Balanced,
        "small" => Preset::Small,
        _ => return None,
    };
    let links = match job["links"].as_str()? {
        "skip" => LinkPolicy::Skip,
        "reject" => LinkPolicy::Reject,
        "preserve" if format?.supports_links() => LinkPolicy::Preserve,
        _ => return None,
    };
    let protect = job["protect"].as_bool()?;
    if protect && !format?.supports_password() {
        return None;
    }
    let memory = job["memory_mib"].as_u64()?;
    if !matches!(memory, 0 | 64 | 128 | 256 | 512) {
        return None;
    }
    // Earlier versions did not save this.
    let repair = match job.get("repair") {
        None | Some(Value::Null) => None,
        Some(value) => Some(match value.as_str()? {
            "normal" => Amount::Normal,
            "strong" => Amount::Strong,
            _ => return None,
        }),
    };
    let thorough = job["thorough"].as_bool()?;
    let max_cpu = job["max_cpu"].as_bool()?;

    app.pending = inputs;
    app.format = format;
    app.custom_level = level;
    app.preset = preset;
    app.links = links;
    app.protect = protect;
    app.memory_mib = memory as usize;
    app.thorough = thorough;
    app.max_cpu = max_cpu;
    app.repair.chosen = repair;
    app.checkpoint = None;
    app.destination = None;
    app.preview = None;
    app.recommendation = None;
    Some(())
}

impl App {
    pub(super) fn open_saved(&mut self, ctx: &Context) {
        if !self.pending.is_empty()
            && self.protect
            && !self.format.is_some_and(Format::supports_password)
        {
            self.error = Some(
                tr(
                    ctx,
                    "Select ZIP, 7Z or QuarkFold, or turn off password protection.",
                )
                .into(),
            );
            return;
        }
        let Some(dir) = jobs_dir() else {
            self.error = Some(tr(ctx, "Could not open this job.").into());
            return;
        };
        let Ok(names) = list(&dir) else {
            self.error = Some(tr(ctx, "Could not open this job.").into());
            return;
        };
        self.saved = Some(Saved {
            dir,
            names,
            name: String::new(),
            include: vec![true; self.pending.len()],
            removing: None,
            error: None,
        });
    }

    pub(super) fn saved_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(mut saved) = self.saved.take() else {
            return;
        };
        if saved.include.len() != self.pending.len() {
            return;
        }
        let mut close = false;
        let response = dialog(ctx, "saved-jobs", c).show(ctx, |ui| {
            ui.set_width(465.);
            let saving = !saved.include.is_empty();
            dialog_title(ui, Icon::Box, if saving { "Save job" } else { "Saved jobs" }, c);
            if let Some(i) = saved.removing {
                ui.strong(tr(ctx, "Remove saved job?"));
                ui.label(&saved.names[i]);
                ui.label(tr(ctx, "Your files and archives will stay in place."));
                action_row(ui, |ui| {
                    if ui.button(tr(ctx, "Remove")).clicked() {
                        if fs::remove_file(definition(&saved.dir, &saved.names[i])).is_ok() {
                            saved.names.remove(i);
                        } else {
                            saved.error = Some(tr(ctx, "Could not remove this job.").into());
                        }
                        saved.removing = None;
                    }
                    if ui.button(tr(ctx, "Cancel")).clicked() { saved.removing = None; }
                });
                return;
            }
            ui.colored_label(c.muted, tr(ctx, "Stores paths and options on this device. Choose where to save and enter any password each time."));
            ui.add_space(6.);
            if saving {
                rtl::row(ui, |ui| {
                    ui.strong(tr(ctx, "Job name"));
                    ui.add(TextEdit::singleline(&mut saved.name).char_limit(30).desired_width(f32::INFINITY));
                });
                ui.label(tr(ctx, "Uncheck items to leave them out of this saved job."));
                ScrollArea::vertical().max_height(145.).show_rows(ui, 22., self.pending.len(), |ui, range| {
                    for i in range {
                        let path = &self.pending[i];
                        let label = format!("{}  ·  {}", filename(path), path.display());
                        rtl::row(ui, |ui| {
                            ui.add(Checkbox::without_text(&mut saved.include[i]));
                            if ui.add(Label::new(label).truncate().sense(Sense::click()))
                                .on_hover_text(path.display().to_string()).clicked() {
                                saved.include[i] = !saved.include[i];
                            }
                        });
                    }
                });
            } else if saved.names.is_empty() {
                ui.label(tr(ctx, "Use Save job in Create archive to keep a setup here."));
            } else {
                ScrollArea::vertical().max_height(200.).show_rows(ui, 27., saved.names.len(), |ui, range| {
                    for i in range {
                        rtl::row(ui, |ui| {
                            ui.add_sized([215., 24.], Label::new(&saved.names[i]).truncate());
                            if ui.button(tr(ctx, "Review")).clicked() {
                                let job = load(&definition(&saved.dir, &saved.names[i]));
                                if job.as_ref().and_then(|job| review(self, job)).is_some() {
                                    close = true;
                                } else {
                                    saved.error = Some(tr(ctx, "Could not open this job.").into());
                                }
                            }
                            if ui.button(tr(ctx, "Remove")).clicked() {
                                saved.error = None;
                                saved.removing = Some(i);
                            }
                        });
                    }
                });
            }
            if let Some(error) = &saved.error {
                ui.colored_label(c.amber, error);
            }
            action_row(ui, |ui| {
                if saving {
                    let name = saved.name.trim();
                    let enabled = !name.is_empty() && !name.chars().any(char::is_control) && saved.include.contains(&true);
                    if ui.add_enabled_ui(enabled, |ui| primary(ui, "Save job")).inner {
                        match save(&definition(&saved.dir, name), self, &saved.include) {
                            Ok(()) => {
                                self.message = "Job saved".into();
                                close = true;
                            }
                            Err(error) => {
                                let message = if error.kind() == io::ErrorKind::AlreadyExists {
                                    "A job with that name already exists."
                                } else { "Could not save this job." };
                                saved.error = Some(tr(ctx, message).into());
                            }
                        }
                    }
                }
                if ui.button(tr(ctx, if saving { "Cancel" } else { "Close" })).clicked() {
                    close = true;
                }
            });
        });
        if !close && !response.should_close() {
            self.saved = Some(saved);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_job_actions_fit_the_minimum_window_in_both_themes() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        for dark in [true, false] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            for saving in [true, false] {
                let count = if saving { 30 } else { 0 };
                app.pending = vec![PathBuf::from("folder-name".repeat(40)); count];
                app.saved = Some(Saved {
                    dir: dir.path().to_owned(),
                    names: (1..=30).map(|i| format!("Backup {i}")).collect(),
                    name: String::from("Daily"),
                    include: vec![true; count],
                    removing: None,
                    error: None,
                });
                let mut render = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
                let _ = render();
                let _ = render();
                let output = render();
                let actions = if saving {
                    ["Save job", "Cancel"]
                } else {
                    ["Review", "Remove"]
                };
                for label in actions {
                    visible_label(&output, label);
                }
            }
        }
    }

    #[test]
    fn saved_job_reopens_protected_for_review_without_output_or_checkpoint() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::with_args(&Context::default(), std::iter::once(dir.path().to_owned()));
        app.pending = vec![dir.path().join("data"), dir.path().join("excluded")];
        app.destination = Some(dir.path().join("private-output"));
        app.checkpoint = Some(dir.path().join("private-workspace"));
        app.protect = true;
        app.preset = Preset::Small;
        app.memory_mib = 64;
        app.thorough = true;
        app.max_cpu = true;
        app.links = LinkPolicy::Skip;
        app.repair.chosen = Some(Amount::Strong);
        let path = definition(dir.path(), "../دفتر");
        assert_eq!(path.parent(), Some(dir.path()));
        save(&path, &app, &[true, false]).unwrap();
        assert_eq!(list(dir.path()).unwrap(), ["../دفتر"]);
        app.protect = false;
        app.memory_mib = 0;
        app.thorough = false;
        app.preset = Preset::Fast;
        app.max_cpu = false;
        app.links = LinkPolicy::Reject;
        app.repair.chosen = None;
        assert_eq!(
            save(&path, &app, &[true, true]).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let mut job = load(&path).unwrap();
        assert!(!job.to_string().contains("private-"));
        assert!(job.get("password").is_none());
        app.pending.clear();
        review(&mut app, &job).unwrap();
        assert_eq!(app.pending, [dir.path().join("data")]);
        assert_eq!(app.links, LinkPolicy::Skip);
        assert_eq!(app.preset, Preset::Small);
        assert_eq!(app.memory_mib, 64);
        assert!(app.protect && app.max_cpu && app.thorough);
        assert!(app.destination.is_none() && app.checkpoint.is_none() && app.running.is_none());
        assert_eq!(app.repair.amount(), Some(Amount::Strong));

        job["repair"] = json!("huge");
        assert!(review(&mut app, &job).is_none());
        // Jobs of earlier versions do not mention it.
        job.as_object_mut().unwrap().remove("repair");
        review(&mut app, &job).unwrap();
        assert_eq!(app.repair.amount(), None);
    }

    #[test]
    fn custom_jobs_reject_invalid_settings_before_mutating_the_draft() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::with_args(&Context::default(), std::iter::once(dir.path().to_owned()));
        app.pending.push(dir.path().to_owned());
        app.format = Some(Format::Xz);
        app.custom_level = Some(9);
        app.links = LinkPolicy::Preserve;
        let path = definition(dir.path(), "Archive");
        app.protect = true;
        assert!(save(&path, &app, &[true]).is_err());
        assert!(!path.exists());
        app.protect = false;
        save(&path, &app, &[true]).unwrap();
        let mut job = load(&path).unwrap();
        app.pending.clear();
        app.format = None;
        app.custom_level = None;
        app.links = LinkPolicy::Reject;
        job["level"] = json!(10);
        assert!(review(&mut app, &job).is_none());
        assert!(app.pending.is_empty());
        job["level"] = json!(9);
        job["protect"] = Value::Null;
        assert!(review(&mut app, &job).is_none());
        assert!(app.format.is_none());
        job["protect"] = json!(false);
        review(&mut app, &job).unwrap();
        assert_eq!(app.format, Some(Format::Xz));
        assert_eq!(app.custom_level, Some(9));
        assert_eq!(app.links, LinkPolicy::Preserve);
    }
}
