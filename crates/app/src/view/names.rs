//! Names of old archives in another alphabet: the choice above the list, and
//! the reading that every job for the open archive gets.
use super::*;
use quarkfold_engine::{
    NameEncoding,
    names::{EACH, NameChoice},
};

pub(crate) struct Names {
    /// For the open archive. Forgotten when that archive is left.
    pub(super) chosen: NameEncoding,
    choices: Vec<NameChoice>,
    /// The file whose names had to be guessed. A changed archive stores its
    /// names as Unicode, and Undo brings the old file back.
    guessed: Option<(u64, std::time::SystemTime)>,
    /// Until the task ends that reads the list again.
    trying: Option<Trying>,
    refused: Option<Refused>,
}

struct Trying {
    archive: PathBuf,
    encoding: NameEncoding,
    choices: Vec<NameChoice>,
}

/// An archive that cannot be shown because of its names.
struct Refused {
    archive: PathBuf,
    error: String,
    choices: Vec<NameChoice>,
}

impl Default for Names {
    fn default() -> Self {
        // Tests must not depend on the country of the PC.
        #[cfg(all(windows, not(test)))]
        {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                // SAFETY: This read-only system query takes no arguments.
                let page = unsafe { windows_sys::Win32::Globalization::GetOEMCP() };
                if let Some(label) = alphabet(page) {
                    quarkfold_engine::names::set_hint(NameEncoding::Fixed(label));
                }
            });
        }
        Self {
            chosen: NameEncoding::Auto,
            choices: Vec::new(),
            guessed: None,
            trying: None,
            refused: None,
        }
    }
}

/// The engine's name for the alphabet that Windows uses in old programs.
#[cfg(windows)]
fn alphabet(page: u32) -> Option<&'static str> {
    Some(match page {
        437 => "IBM437",
        720 => "IBM720",
        737 => "IBM737",
        850 => "IBM850",
        852 => "IBM852",
        857 => "IBM857",
        862 => "IBM862",
        866 => "IBM866",
        874 => "windows-874",
        932 => "Shift_JIS",
        936 => "GBK",
        949 => "EUC-KR",
        950 => "Big5",
        _ => return None,
    })
}

/// The language of an alphabet, or its own name if there is none.
fn language(label: &'static str) -> &'static str {
    match label {
        "IBM437" | "IBM850" | "windows-1252" => "Western European",
        "IBM852" | "windows-1250" | "ISO-8859-2" => "Central European",
        "IBM857" | "windows-1254" => "Turkish",
        "IBM737" | "windows-1253" => "Greek",
        "IBM862" | "windows-1255" => "Hebrew",
        "IBM720" | "windows-1256" => "Arabic",
        "IBM866" | "windows-1251" | "KOI8-U" => "Cyrillic",
        "windows-1257" => "Baltic",
        "windows-874" => "Thai",
        "Shift_JIS" | "EUC-JP" => "Japanese",
        "GBK" => "Simplified Chinese",
        "Big5" => "Traditional Chinese",
        "EUC-KR" => "Korean",
        EACH => "Mixed",
        _ => label,
    }
}

/// The reading for people, for example "Japanese (Shift_JIS)".
fn title(ctx: &Context, encoding: NameEncoding) -> String {
    let NameEncoding::Fixed(label) = encoding else {
        return String::new();
    };
    let language = tr(ctx, language(label));
    if locale::rtl(ctx) {
        // Arabic texts are stored in the order in which they are drawn.
        format!("({label}) {language}")
    } else {
        format!("{language} ({label})")
    }
}

impl Names {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.refused.is_some()
    }
}

impl App {
    /// How a job has to read the names of this archive.
    pub(crate) fn names_encoding(&self, archive: &Path) -> NameEncoding {
        let trying = self.names.trying.as_ref();
        if let Some(trying) = trying.filter(|trying| trying.archive == archive) {
            trying.encoding
        } else if self.archive.as_deref() == Some(archive) {
            self.names.chosen
        } else {
            NameEncoding::Auto
        }
    }

    /// The same for a task. If another program has changed the open archive,
    /// reading it again starts afresh, because a new guess needs its strip.
    pub(crate) fn names_for(&self, task: &Task, archive: &Path) -> NameEncoding {
        let opened = self.archive.as_deref() == Some(archive);
        if opened && matches!(task, Task::Open(_)) && !self.names_current(archive) {
            NameEncoding::Auto
        } else {
            self.names_encoding(archive)
        }
    }

    /// Whether the list shows this file as it is now.
    fn names_current(&self, archive: &Path) -> bool {
        self.archive.as_deref() == Some(archive)
            && self.archive_stamp.is_some()
            && self.archive_stamp == Self::archive_stamp(archive)
    }

    /// A task that read this archive has ended, with or without an error. What
    /// it found out about the names is in `job.names_read()`.
    pub(crate) fn names_read(&mut self, ctx: &Context, archive: &Path, job: &Job) {
        let trying = self.names.trying.take();
        let Some(read) = job.names_read() else {
            return;
        };
        let opened = self.archive.as_deref() == Some(archive);
        let used = read.choices.iter().find(|c| c.encoding == read.encoding);
        // A job that was given its reading does not change the choice. It can
        // have been cancelled, and then the list still has the old names.
        if job.options.names == NameEncoding::Auto && self.names_current(archive) {
            self.names.chosen = read.encoding;
            if read.guessed {
                self.names.choices = read.choices;
                self.names.guessed = self.archive_stamp;
                add_letters(ctx, self.rows.iter().map(|row| row.name.as_str()));
            }
        } else if let Some(used) = used.filter(|choice| choice.problem.is_some()) {
            // A reading from the list brings no list of its own.
            let mut choices = match trying {
                _ if read.choices.len() > 1 => read.choices.clone(),
                Some(trying) => trying.choices,
                None => self.names.choices.clone(),
            };
            if let Some(choice) = choices.iter_mut().find(|c| c.encoding == used.encoding) {
                choice.problem.clone_from(&used.problem);
            }
            if opened && self.names_guessed() {
                self.names.choices = choices;
            } else if let Some(error) = self.error.take() {
                add_letters(ctx, choices.iter().map(|c| c.example.as_str()));
                self.names.refused = Some(Refused {
                    archive: archive.to_owned(),
                    error,
                    choices,
                });
            }
        }
    }

    /// Read the list again. Until that has worked, the old reading stays.
    fn read_names_as(
        &mut self,
        ctx: &Context,
        archive: PathBuf,
        encoding: NameEncoding,
        choices: Vec<NameChoice>,
    ) {
        let (path, texts) = (archive.clone(), choices.clone());
        let mut work = Work::new("Reading archive", archive.clone(), move |job| {
            let (rows, indexed) = quarkfold_engine::list_with_index(&path, job)?;
            let (path, choices) = (path.clone(), texts.clone());
            let protected = job.has_password();
            Ok(Box::new(move |app, ctx, _| {
                let same = app.archive.as_ref() == Some(&path);
                let protected = protected || same && app.archive_protected;
                let notice = app.show_archive(path, rows, indexed, protected);
                app.message = notice.unwrap_or_else(|| "Viewing archive".into());
                app.names.chosen = encoding;
                app.names.choices = choices;
                app.names.guessed = app.archive_stamp;
                add_letters(ctx, app.rows.iter().map(|row| row.name.as_str()));
            }))
        });
        work.stopped = |app, ctx, reason| {
            // After an error, names_read still needs it.
            if !matches!(reason, Stopped::Failed { .. }) {
                app.names.trying = None;
            }
            app.report_stopped(ctx, reason);
        };
        self.names.trying = Some(Trying {
            archive,
            encoding,
            choices,
        });
        self.start(ctx, Task::Module(Box::new(work)));
        if self.running.is_none() {
            self.names.trying = None;
        }
    }

    /// Whether the names of the list are only a guess.
    fn names_guessed(&self) -> bool {
        self.archive.is_some()
            && self.names.guessed.is_some()
            && self.names.guessed == self.archive_stamp
    }

    /// Above the list, only if names had to be guessed.
    pub(super) fn names_strip(&mut self, ui: &mut Ui, c: Palette) {
        if !self.names_guessed() {
            return;
        }
        let ctx = ui.ctx().clone();
        let mut chosen = None;
        Frame::new()
            .fill(c.pale)
            .inner_margin(Margin::symmetric(14, 3))
            .show(ui, |ui| {
                rtl::row(ui, |ui| {
                    let label = title(&ctx, self.names.chosen);
                    ui.label(
                        RichText::new(locale::render(&ctx, "Names read as {0}.", &[&label]))
                            .size(13.),
                    );
                    let ready = self.browser_ready();
                    ui.add_enabled_ui(ready, |ui| {
                        let button = RichText::new(tr(&ctx, "Not right?")).size(13.);
                        ui.menu_button(button.color(c.blue), |ui| {
                            let texts = self.names.choices.iter();
                            add_letters(&ctx, texts.map(|choice| choice.example.as_str()));
                            ui.set_width(330.);
                            chosen = choice_list(ui, &self.names.choices, self.names.chosen, c);
                        });
                    });
                    ui.allocate_space(vec2(ui.available_width(), 0.));
                });
            });
        let chosen = chosen.filter(|encoding| *encoding != self.names.chosen);
        if let (Some(encoding), Some(archive)) = (chosen, self.archive.clone()) {
            let choices = self.names.choices.clone();
            self.read_names_as(&ctx, archive, encoding, choices);
        }
    }

    /// If no reading is safe, the archive cannot be shown but the choice can.
    pub(super) fn names_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(refused) = self.names.refused.take() else {
            return;
        };
        let mut chosen = None;
        let mut close = false;
        let response = dialog(ctx, "old-names", c).show(ctx, |ui| {
            ui.set_width(468.);
            dialog_title(
                ui,
                Icon::File,
                "This archive cannot be opened with these names",
                c,
            );
            selection(ui, std::slice::from_ref(&refused.archive), c);
            let error = messages::translate(ctx, &refused.error);
            rtl::row(ui, |ui| {
                let line = rtl::short(ui, &error, TextStyle::Body.resolve(ui.style()));
                ui.add(Label::new(RichText::new(line).color(c.amber)).truncate())
                    .on_hover_text(&error);
            });
            let text = "The archive does not say which alphabet its names use. Choose another one.";
            edit::note(ui, tr(ctx, text), 14., c.ink);
            ui.add_space(4.);
            chosen = choice_list(ui, &refused.choices, NameEncoding::Auto, c);
            action_row(ui, |ui| close = ui.button(tr(ctx, "Cancel")).clicked());
        });
        if let Some(encoding) = chosen {
            self.read_names_as(ctx, refused.archive, encoding, refused.choices);
        } else if !close && !response.should_close() {
            self.names.refused = Some(refused);
        }
    }

    /// In the window for changes: which names will be saved for good.
    pub(super) fn names_notice(&self, ui: &mut Ui, c: Palette) {
        let NameEncoding::Fixed(label) = self.names.chosen else {
            return;
        };
        if !self.names_guessed() {
            return;
        }
        let ctx = ui.ctx().clone();
        let text = "Names will be saved as shown (read as {0}). Check them first.";
        let text = locale::render(&ctx, text, &[tr(&ctx, language(label))]);
        ui.add_space(6.);
        edit::note(ui, &text, 14., c.amber);
    }
}

/// The height of a choice with the space below it.
const ROW: f32 = 44.;

/// Each reading with a real name from the archive, or why it cannot be used.
fn choice_list(
    ui: &mut Ui,
    choices: &[NameChoice],
    current: NameEncoding,
    c: Palette,
) -> Option<NameEncoding> {
    let mut chosen = None;
    // Half a row at the end shows that there are more.
    let rows = ((ui.ctx().content_rect().height() - 260.) / ROW).floor();
    let room = rows.clamp(3., 7.) * ROW + ROW / 2.;
    ScrollArea::vertical()
        .id_salt("old-names")
        .max_height(room)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for choice in choices {
                if choice_row(ui, choice, choice.encoding == current, c) {
                    chosen = Some(choice.encoding);
                }
            }
        });
    chosen
}

fn choice_row(ui: &mut Ui, choice: &NameChoice, current: bool, c: Palette) -> bool {
    let ctx = ui.ctx().clone();
    let flow = Flow::new(&ctx);
    let enabled = choice.problem.is_none();
    let (row, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ROW - 2.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let label = title(&ctx, choice.encoding);
    let below = match &choice.problem {
        Some(problem) => messages::translate(&ctx, problem),
        None => choice.example.clone(),
    };
    response.widget_info(|| {
        let text = format!("{label}. {below}");
        WidgetInfo::selected(WidgetType::SelectableLabel, enabled, current, text)
    });
    if ui.is_rect_visible(row) {
        let p = ui.painter().with_clip_rect(row.intersect(ui.clip_rect()));
        if current || enabled && response.hovered() {
            p.rect_filled(row, 6., c.pale);
        }
        if response.has_focus() {
            p.rect_stroke(row, 6., Stroke::new(1_f32, c.blue), StrokeKind::Inside);
        }
        let line = |y: f32, text: &str, size: f32, color: Color32| {
            let mut job =
                text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
            job.wrap = text::TextWrapping::truncate_at_width(row.width() - 20.);
            let galley = p.layout_job(job);
            let left = Rect::from_min_size(row.min + vec2(10., y), galley.size());
            p.galley(flow.rect(row, left).min, galley, color);
        };
        let (ink, muted) = if enabled {
            (if current { c.blue } else { c.ink }, c.muted)
        } else {
            (c.disabled, c.disabled)
        };
        line(4., &label, 14., ink);
        line(22., &below, 13., muted);
    }
    let response = response.on_hover_text(below);
    enabled && response.clicked()
}

/// The app's own fonts have no letters of East Asia, no Hebrew and no Thai.
/// Take them from the system as soon as a name needs them.
fn add_letters<'a>(ctx: &Context, texts: impl Iterator<Item = &'a str>) {
    // The first file that exists is used.
    const FONTS: [(&str, [&str; 4]); 3] = [
        (
            "system-han",
            [
                "msyh.ttc",
                "msgothic.ttc",
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ],
        ),
        (
            "system-hangul",
            [
                "malgun.ttf",
                "gulim.ttc",
                "/System/Library/Fonts/AppleSDGothicNeo.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ],
        ),
        (
            "system-other",
            [
                "tahoma.ttf",
                "segoeui.ttf",
                "/System/Library/Fonts/Supplemental/Tahoma.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ],
        ),
    ];
    let known = Id::new("system-letters");
    let mut present: [bool; 3] = ctx.data(|data| data.get_temp(known)).unwrap_or_default();
    let before = present;
    for text in texts.filter(|text| !text.is_ascii()) {
        for c in text.chars() {
            let font = match c {
                '\u{ac00}'..='\u{d7af}' => 1,
                '\u{590}'..='\u{5ff}' | '\u{e00}'..='\u{e7f}' => 2,
                '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' => 0,
                _ => continue,
            };
            present[font] = true;
        }
        if present == [true; 3] {
            break;
        }
    }
    if present == before {
        return;
    }
    // Also if there is no such file, so that nobody looks for it again.
    ctx.data_mut(|data| data.insert_temp(known, present));
    let windows = std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("Fonts"));
    for (n, (name, files)) in FONTS.into_iter().enumerate() {
        if !present[n] || before[n] {
            continue;
        }
        let paths = files.iter().filter_map(|file| match &windows {
            Some(folder) => Some(folder.join(file)),
            None => file.starts_with('/').then(|| PathBuf::from(file)),
        });
        if let Some(bytes) = paths.into_iter().find_map(|path| fs::read(path).ok()) {
            ctx.add_font(epaint::text::FontInsert::new(
                name,
                FontData::from_owned(bytes),
                vec![epaint::text::InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: epaint::text::FontPriority::Lowest,
                }],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::secret_tests::{click, finish, settled, shown};
    use super::*;
    use quarkfold_engine::{Edits, create};

    #[test]
    fn the_chosen_alphabet_reaches_every_job_for_the_open_archive() -> anyhow::Result<()> {
        const DOS: NameEncoding = NameEncoding::Fixed("cp866");
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("letter.txt");
        fs::write(&file, "words ".repeat(900))?;
        let archive = dir.path().join("old.zip");
        create(&archive, std::slice::from_ref(&file), &Job::default())?;
        let other = dir.path().join("other.zip");
        fs::copy(&archive, &other)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        assert_eq!(app.rows.len(), 1);
        let first = Edits {
            rename: vec![("letter.txt".into(), "page.txt".into())],
            ..Edits::default()
        };
        app.save_in_place(&ctx, first, |_, _, _| {});
        finish(&mut app, &ctx);
        assert!(app.undo.is_some(), "{:?}", app.error);
        app.names.chosen = DOS;

        let edits = || Edits {
            rename: vec![("letter.txt".into(), "note.txt".into())],
            ..Edits::default()
        };
        let check = |app: &mut App, what: &str| {
            let run = app.running.as_ref().expect(what);
            assert_eq!(run.job.options.names, DOS, "{what}");
            finish(app, &ctx);
            app.error = None;
            assert_eq!(app.archive.as_ref(), Some(&archive), "{what}");
            assert_eq!(app.names.chosen, DOS, "{what}");
        };
        let (out, copy) = (dir.path().join("out"), dir.path().join("copy.zip"));
        app.undo_last(&ctx);
        check(&mut app, "undo");
        for (what, task) in [
            ("open", Task::Open(archive.clone())),
            ("test", Task::Test(archive.clone())),
            ("extract", Task::Extract(archive.clone(), out.clone())),
            (
                "extract some",
                Task::ExtractSelected(archive.clone(), out, vec!["letter.txt".into()]),
            ),
        ] {
            app.start(&ctx, task);
            check(&mut app, what);
        }
        app.save_in_place(&ctx, edits(), |_, _, _| {});
        check(&mut app, "save");
        click(&mut app, &ctx, "Repack…");
        click(&mut app, &ctx, "Check savings");
        check(&mut app, "repack");
        app.repack.reset();
        // For the preview and the comparison with a folder.
        assert_eq!(app.reading_job()?.options.names, DOS);

        // Another archive starts afresh, and so does this one the next time.
        app.start(&ctx, Task::Test(other));
        let run = app.running.as_ref().unwrap();
        assert_eq!(run.job.options.names, NameEncoding::Auto);
        finish(&mut app, &ctx);
        app.browse(dir.path().to_owned());
        assert_eq!(app.names.chosen, NameEncoding::Auto);

        // Saving as another file moves on to that one.
        app.start(&ctx, Task::Open(archive.clone()));
        finish(&mut app, &ctx);
        app.names.chosen = DOS;
        let edits = Edits {
            rename: vec![("note.txt".into(), "last.txt".into())],
            ..Edits::default()
        };
        app.start(&ctx, Task::Edit(archive, copy.clone(), edits));
        assert_eq!(app.running.as_ref().unwrap().job.options.names, DOS);
        finish(&mut app, &ctx);
        assert!(copy.exists(), "{:?}", app.error);
        Ok(())
    }

    /// A ZIP file whose names are these bytes, without saying so.
    fn old_zip(dir: &Path, names: &[&[u8]]) -> anyhow::Result<PathBuf> {
        let input = dir.join("input");
        fs::create_dir_all(&input)?;
        let archive = dir.join("old.zip");
        let mut files = Vec::new();
        for (n, name) in names.iter().enumerate() {
            let place = format!("{n}{}", "x".repeat(name.len() - 1));
            files.push(input.join(place));
            fs::write(&files[n], n.to_string())?;
        }
        create(&archive, &files, &Job::default())?;
        let mut bytes = fs::read(&archive)?;
        for (file, name) in files.iter().zip(names) {
            let place = filename(file).into_bytes();
            let found = |bytes: &[u8]| bytes.windows(place.len()).position(|w| w == place);
            while let Some(at) = found(&bytes) {
                bytes[at..at + name.len()].copy_from_slice(name);
            }
        }
        fs::write(&archive, bytes)?;
        Ok(archive)
    }

    /// Two Japanese names.
    const PHOTO: &[u8] = b"\x8e\xca\x90^.jpg";
    const MANUAL: &[u8] = b"\x90\xe0\x96\xbe\x8f\x91.txt";
    const STRIP: &str = "Names read as";

    fn names(app: &App) -> Vec<&str> {
        let mut names: Vec<_> = app.rows.iter().map(|row| row.name.as_str()).collect();
        names.sort();
        names
    }

    fn opened(ctx: &Context, archive: &Path) -> App {
        let mut app = App::with_args(ctx, std::iter::once(archive.to_owned()));
        finish(&mut app, ctx);
        app
    }

    #[test]
    fn all_tasks_use_the_reading_chosen_above_the_list() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = old_zip(dir.path(), &[PHOTO, MANUAL])?;
        let ctx = Context::default();
        let mut app = opened(&ctx, &archive);
        assert_eq!(names(&app), ["写真.jpg", "説明書.txt"], "{:?}", app.error);
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Names read as Japanese (Shift_JIS).");

        // Each choice shows a name from this archive.
        click(&mut app, &ctx, "Not right?");
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Japanese (Shift_JIS)");
        assert!(shown(&output, "説明書.txt"));
        app.selected.insert(0);
        let choice = app.names.choices[1].clone();
        assert!(choice.problem.is_none());
        click(&mut app, &ctx, &title(&ctx, choice.encoding));
        assert!(app.running.is_some(), "a click reads the list again");
        finish(&mut app, &ctx);
        assert_eq!(app.names.chosen, choice.encoding);
        assert!(app.selected.is_empty());
        let shown_names: Vec<_> = names(&app).into_iter().map(String::from).collect();
        assert!(shown_names.contains(&choice.example), "{shown_names:?}");
        let label = format!("Names read as {}.", title(&ctx, choice.encoding));
        visible_label(&settled(&mut app, &ctx), &label);
        assert!(
            app.names.choices.len() > 2,
            "the other choices are still there"
        );

        let out = dir.path().join("out");
        app.start(&ctx, Task::Extract(archive.clone(), out.clone()));
        finish(&mut app, &ctx);
        for name in &shown_names {
            assert!(out.join(name).exists(), "{name}: {:?}", app.error);
        }

        // A changed archive stores its names for good.
        click(&mut app, &ctx, "Edit archive…");
        let notice = "Names will be saved as shown";
        assert!(shown(&settled(&mut app, &ctx), notice));
        app.editor = None;
        let (first, second) = (shown_names[0].clone(), shown_names[1].clone());
        let edits = Edits {
            rename: vec![(first.clone(), "new.txt".into())],
            ..Edits::default()
        };
        app.save_in_place(&ctx, edits, |_, _, _| {});
        finish(&mut app, &ctx);
        assert_eq!(app.error, None);
        assert_eq!(names(&app).len(), 2);
        assert!(names(&app).contains(&"new.txt") && names(&app).contains(&&*second));
        assert!(!shown(&settled(&mut app, &ctx), STRIP));
        // Undo brings the old file back, and the choice with it.
        app.undo_last(&ctx);
        finish(&mut app, &ctx);
        assert_eq!(names(&app), shown_names);
        assert!(shown(&settled(&mut app, &ctx), STRIP));

        // The next time it is a guess again.
        app.browse(dir.path().to_owned());
        assert!(!shown(&settled(&mut app, &ctx), STRIP));
        app.start(&ctx, Task::Open(archive));
        finish(&mut app, &ctx);
        assert_eq!(names(&app), ["写真.jpg", "説明書.txt"]);
        Ok(())
    }

    #[test]
    fn the_choice_appears_only_after_a_guess() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let plain = [&b"a.txt"[..], b"b.txt"];
        for (n, names) in [plain, ["ä.txt".as_bytes(), b"b.txt"]].iter().enumerate() {
            let archive = old_zip(&dir.path().join(n.to_string()), names)?;
            let mut app = opened(&ctx, &archive);
            assert_eq!(app.rows.len(), 2, "{:?}", app.error);
            assert!(!shown(&settled(&mut app, &ctx), STRIP));
            click(&mut app, &ctx, "Edit archive…");
            assert!(app.editor.is_some());
            let output = settled(&mut app, &ctx);
            assert!(!shown(&output, "Names will be saved as shown"));
        }
        Ok(())
    }

    #[test]
    fn the_old_reading_stays_until_the_new_one_has_worked() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = old_zip(dir.path(), &[PHOTO, MANUAL])?;
        let ctx = Context::default();
        let mut app = opened(&ctx, &archive);
        app.selected.insert(1);
        let choices = app.names.choices.clone();
        let before = app.names.chosen;
        let dos = NameEncoding::Fixed("IBM437");
        app.read_names_as(&ctx, archive.clone(), dos, choices.clone());
        app.running.as_ref().unwrap().job.cancel();
        finish(&mut app, &ctx);
        // The job can be faster than Cancel.
        if app.message == "Cancelled" {
            assert_eq!(app.names.chosen, before);
            assert_eq!(app.names_encoding(&archive), before);
            assert_eq!(names(&app), ["写真.jpg", "説明書.txt"]);
        }
        // Cancelled when the engine had settled the names, but not yet the list.
        let mut app = opened(&ctx, &archive);
        let mut late = Job::default();
        late.options.names = dos;
        quarkfold_engine::list(&archive, &late)?;
        assert_eq!(late.names_read().unwrap().encoding, dos);
        late.cancel();
        app.names_read(&ctx, &archive, &late);
        assert_eq!(app.names_encoding(&archive), before);
        let label = format!("Names read as {}.", title(&ctx, before));
        visible_label(&settled(&mut app, &ctx), &label);
        // A reading that does not fit.
        let mut app = opened(&ctx, &archive);
        let wrong = NameEncoding::Fixed("UTF-8");
        app.read_names_as(&ctx, archive.clone(), wrong, choices);
        finish(&mut app, &ctx);
        assert!(app.error.take().is_some());
        assert_eq!(app.names_encoding(&archive), before);
        assert_eq!(names(&app), ["写真.jpg", "説明書.txt"]);
        assert!(shown(&settled(&mut app, &ctx), STRIP));
        Ok(())
    }

    #[test]
    fn a_file_that_another_program_changed_is_guessed_again() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = old_zip(dir.path(), &[PHOTO, MANUAL])?;
        let ctx = Context::default();
        let mut app = opened(&ctx, &archive);
        let choices = app.names.choices.clone();
        let dos = NameEncoding::Fixed("IBM437");
        app.read_names_as(&ctx, archive.clone(), dos, choices);
        finish(&mut app, &ctx);
        // The same file: Refresh keeps the choice.
        app.start(&ctx, Task::Open(archive.clone()));
        finish(&mut app, &ctx);
        assert_eq!(app.names.chosen, dos);
        assert!(shown(&settled(&mut app, &ctx), STRIP));

        let touch = |seconds| {
            let file = fs::File::options().write(true).open(&archive)?;
            file.set_modified(std::time::SystemTime::now() + Duration::from_secs(seconds))
        };
        touch(60)?;
        // Other jobs still use the names of the list.
        assert_eq!(app.reading_job()?.options.names, dos);
        app.start(&ctx, Task::Open(archive.clone()));
        app.running.as_ref().unwrap().job.cancel();
        finish(&mut app, &ctx);
        if app.message == "Cancelled" {
            assert_eq!(app.names.chosen, dos);
        }
        app.start(&ctx, Task::Open(archive.clone()));
        finish(&mut app, &ctx);
        assert_eq!(names(&app), ["写真.jpg", "説明書.txt"]);
        assert!(shown(&settled(&mut app, &ctx), STRIP));
        click(&mut app, &ctx, "Edit archive…");
        let notice = "Names will be saved as shown";
        assert!(shown(&settled(&mut app, &ctx), notice));
        app.editor = None;

        // Another old archive in its place.
        let russian: [&[u8]; 2] = [
            b"\x8e\xe2\xaf\xe3\xe1\xaa.jpg",
            b"\x84\xae\xaa\xe3\xac\xa5\xad\xe2\xeb.doc",
        ];
        fs::copy(old_zip(&dir.path().join("other"), &russian)?, &archive)?;
        touch(120)?;
        app.start(&ctx, Task::Open(archive));
        finish(&mut app, &ctx);
        assert_eq!(names(&app), ["Документы.doc", "Отпуск.jpg"]);
        visible_label(&settled(&mut app, &ctx), "Names read as Cyrillic (IBM866).");
        Ok(())
    }

    #[test]
    fn a_list_that_cannot_be_extracted_offers_the_other_readings() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // In DOS the file has the name of the folder.
        let archive = old_zip(dir.path(), &[b"\x90t", b"\x82t/x"])?;
        let ctx = Context::default();
        let mut app = opened(&ctx, &archive);
        assert_eq!(names(&app), ["Ét", "ét/x"], "{:?}", app.error);
        visible_label(
            &settled(&mut app, &ctx),
            "Names read as Western European (IBM437).",
        );
        click(&mut app, &ctx, "Not right?");
        assert!(shown(
            &settled(&mut app, &ctx),
            "File used as a directory in ét/x"
        ));
        Ok(())
    }

    #[test]
    fn names_that_cannot_be_used_offer_the_other_readings() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        // In DOS these are the same letter, large and small.
        let archive = old_zip(dir.path(), &[b"\x90t\x90", b"\x82t\x82"])?;
        let ctx = Context::default();
        let mut app = opened(&ctx, &archive);
        assert!(app.archive.is_none() && app.error.is_none());
        assert!(app.names.is_open());
        let output = settled(&mut app, &ctx);
        assert!(shown(&output, "cannot be opened with these names"));
        assert!(shown(&output, "Duplicate path"));
        // A grey choice does nothing.
        let grey = app.names.refused.as_ref().unwrap().choices.iter();
        let grey = grey.filter(|c| c.problem.is_some()).map(|c| c.encoding);
        for encoding in grey.collect::<Vec<_>>() {
            let label = title(&ctx, encoding);
            if shown(&output, &label) {
                click(&mut app, &ctx, &label);
                assert!(app.running.is_none() && app.names.is_open());
            }
        }
        click(&mut app, &ctx, "Cyrillic (IBM866)");
        finish(&mut app, &ctx);
        assert_eq!(names(&app), ["ВtВ", "РtР"], "{:?}", app.error);
        assert!(!app.names.is_open());
        assert_eq!(app.names.chosen, NameEncoding::Fixed("IBM866"));
        visible_label(&settled(&mut app, &ctx), "Names read as Cyrillic (IBM866).");

        // Nothing makes this one safe. The window closes without a choice.
        let archive = old_zip(&dir.path().join("unsafe"), &[b"..\\\x81"])?;
        let mut app = opened(&ctx, &archive);
        assert!(shown(
            &settled(&mut app, &ctx),
            "Unsafe or nonportable path"
        ));
        // A long reason keeps its start in Arabic, which is on the right.
        let error = format!("Unsafe or nonportable path: {}", "long name ".repeat(9));
        app.names.refused.as_mut().unwrap().error = error.clone();
        locale::initialize(&ctx);
        locale::set_arabic(&ctx, true);
        let output = settled(&mut app, &ctx);
        assert!(rtl::shows_start(
            &output,
            &messages::translate(&ctx, &error)
        ));
        locale::set_arabic(&ctx, false);
        click(&mut app, &ctx, "Cancel");
        assert!(!app.names.is_open() && app.archive.is_none());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn the_alphabet_of_the_pc_is_known_to_the_engine() {
        for page in [
            437, 720, 737, 850, 852, 857, 862, 866, 874, 932, 936, 949, 950,
        ] {
            let encoding = NameEncoding::Fixed(alphabet(page).unwrap());
            assert!(quarkfold_engine::names::decode(b"a", encoding).is_ok());
            assert_ne!(
                title(&Context::default(), encoding),
                alphabet(page).unwrap()
            );
        }
        assert_eq!(alphabet(65001), None);
    }
}
