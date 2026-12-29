//! Show pictures and text of the open archive beside the list. Files are read
//! into memory only. Nothing from the archive reaches the disk.
use super::*;
use ::image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use quarkfold_engine::{PasswordRejected, PasswordRequired};
use std::{
    io::Cursor,
    ops::Range,
    sync::{Arc, Mutex, atomic::Ordering::Relaxed, mpsc},
};

const MAX_BYTES: u64 = 32 << 20;
const MAX_TEXT: usize = 256 << 10;
/// Enough for photos of 64 megapixels. A small file can claim far more.
const MAX_PIXELS: u64 = 1 << 26;
const MAX_DECODED: u64 = 256 << 20;
/// Sharp in every panel, also after the window grows.
const MAX_SIDE: u32 = 1600;

const NO_PREVIEW: &str = "There is no preview for this type of file.";
const TOO_LARGE: &str = "This file is too large for a preview.";
const TOO_MANY_PIXELS: &str = "This picture is too large for a preview.";
const BROKEN: &str = "This picture is damaged or cannot be shown.";
const NOT_TEXT: &str = "This file does not contain readable text.";
const LETTERS: &str =
    "The preview cannot show the letters of this text. Extract the file to read it.";
const OLD_ARCHIVE: &str = "This older archive has no preview. Extract the file to see it.";
const SLOW: &str = "QuarkFold has to read through this archive first. That can take a while.";
const STOPPED: &str = "The preview was cancelled.";
const LOAD: &str = "Load preview";

const TEXT: &[&str] = &[
    "txt",
    "text",
    "md",
    "markdown",
    "log",
    "csv",
    "tsv",
    "nfo",
    "srt",
    "vtt",
    "ini",
    "cfg",
    "conf",
    "properties",
    "env",
    "json",
    "jsonl",
    "xml",
    "yaml",
    "yml",
    "toml",
    "html",
    "htm",
    "css",
    "scss",
    "js",
    "mjs",
    "jsx",
    "ts",
    "tsx",
    "py",
    "rb",
    "php",
    "pl",
    "lua",
    "rs",
    "go",
    "c",
    "h",
    "cc",
    "cpp",
    "hpp",
    "cs",
    "java",
    "kt",
    "swift",
    "sql",
    "sh",
    "ps1",
    "bat",
    "cmd",
    "tex",
    "bib",
    "diff",
    "patch",
    "gradle",
    "cmake",
    "gitignore",
    "gitattributes",
    "editorconfig",
];
const TEXT_NAMES: &[&str] = &[
    "readme",
    "license",
    "licence",
    "copying",
    "authors",
    "changelog",
    "changes",
    "notice",
    "makefile",
    "dockerfile",
];

/// The letters of Windows text files between 0x80 and 0x9F.
const WINDOWS: [char; 32] = [
    '€', '\u{fffd}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{fffd}', 'Ž',
    '\u{fffd}', '\u{fffd}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{fffd}',
    'ž', 'Ÿ',
];

#[derive(Default)]
pub(crate) struct MemberPreview {
    open: bool,
    /// Hidden by the user. Selecting a file does not open it again.
    off: bool,
    target: Option<Target>,
    /// When the target was selected, in the time of the window.
    since: f64,
    state: State,
    /// Only one worker reads and decodes at a time. A stopped one can still be
    /// busy with a large picture.
    turn: Arc<Mutex<()>>,
}

#[derive(Clone)]
struct Target {
    archive: PathBuf,
    stamp: Option<(u64, std::time::SystemTime)>,
    name: String,
    size: u64,
    kind: Option<Kind>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Picture(ImageFormat),
    Text,
}

#[derive(Default)]
enum State {
    /// Loads by itself as soon as no window or task is in the way.
    #[default]
    Ready,
    /// Waits for the button and says why.
    Ask(&'static str),
    Loading(Worker),
    Locked,
    Picture {
        texture: TextureHandle,
        size: [u32; 2],
    },
    Text(Page),
    Note(&'static str),
    Failed(String),
}

struct Worker {
    job: Arc<Job>,
    rx: mpsc::Receiver<anyhow::Result<Content>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.job.cancel();
    }
}

enum Content {
    Picture { image: ColorImage, size: [u32; 2] },
    Text(Page),
    Note(&'static str),
}

struct Page {
    text: String,
    more: bool,
    /// The width that the rows were made for.
    width: f32,
    rows: Vec<Range<usize>>,
}

enum Action {
    Load,
    Stop,
    Unlock,
}

impl MemberPreview {
    /// The open archive was left or read again.
    pub(crate) fn reset(&mut self) {
        self.target = None;
        self.state = State::Ready;
    }

    /// The app is closing. Stop the worker.
    pub(crate) fn close(&mut self) {
        self.reset();
    }

    fn toggle(&mut self) {
        self.open = !self.open;
        self.off = !self.open;
    }
}

fn kind(name: &str) -> Option<Kind> {
    let leaf = name.rsplit('/').next()?.to_lowercase();
    let Some((_, ext)) = leaf.rsplit_once('.') else {
        return TEXT_NAMES.contains(&leaf.as_str()).then_some(Kind::Text);
    };
    Some(Kind::Picture(match ext {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" | "jpe" | "jfif" => ImageFormat::Jpeg,
        "bmp" | "dib" => ImageFormat::Bmp,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::WebP,
        _ => return TEXT.contains(&ext).then_some(Kind::Text),
    }))
}

impl Target {
    /// What to do when the file is selected.
    fn begin(&self, indexed: bool) -> State {
        if self.kind.is_none() {
            return State::Note(NO_PREVIEW);
        }
        if self.size == 0 {
            return State::Note("This file is empty.");
        }
        if self.size > MAX_BYTES {
            return State::Note(TOO_LARGE);
        }
        if indexed {
            return State::Ready;
        }
        if !supports_member(&self.archive, false) {
            return State::Note(OLD_ARCHIVE);
        }
        // The other formats have to be read from the start.
        match Format::detect(&self.archive) {
            Ok(Format::Zip) => State::Ready,
            _ => State::Ask(SLOW),
        }
    }

    fn read(&self, job: &Job) -> anyhow::Result<Content> {
        anyhow::ensure!(
            App::archive_stamp(&self.archive) == self.stamp,
            ARCHIVE_CHANGED
        );
        let bytes =
            quarkfold_engine::read_member(&self.archive, &self.name, self.size, MAX_BYTES, job)?;
        anyhow::ensure!(!job.cancelled.load(Relaxed), "Cancelled");
        Ok(match self.kind {
            Some(Kind::Picture(format)) => picture(&bytes, format),
            _ => text(&bytes),
        })
    }
}

fn picture(bytes: &[u8], format: ImageFormat) -> Content {
    if !::image::guess_format(bytes).is_ok_and(|found| found == format) {
        return Content::Note("This file does not match its extension");
    }
    let decode = || -> ::image::ImageResult<Content> {
        let mut limits = Limits::default();
        limits.max_alloc = Some(MAX_DECODED);
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let (width, height) = decoder.dimensions();
        if u64::from(width) * u64::from(height) > MAX_PIXELS || decoder.total_bytes() > MAX_DECODED
        {
            return Ok(Content::Note(TOO_MANY_PIXELS));
        }
        // Cameras store upright photos turned to the side.
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        if width.max(height) > MAX_SIDE {
            image = image.thumbnail(MAX_SIDE, MAX_SIDE);
        }
        let before = (image.width(), image.height());
        image.apply_orientation(orientation);
        let turned = before != (image.width(), image.height());
        let size = if turned {
            [height, width]
        } else {
            [width, height]
        };
        let mut pixels = image.to_rgba8();
        // Black or white drawings stay visible in both themes.
        for (x, y, pixel) in pixels.enumerate_pixels_mut() {
            let alpha = u16::from(pixel[3]);
            if alpha < 255 {
                let back = if (x / 8 + y / 8) % 2 == 0 { 255 } else { 222 };
                for color in &mut pixel.0[..3] {
                    *color = ((u16::from(*color) * alpha + back * (255 - alpha)) / 255) as u8;
                }
                pixel[3] = 255;
            }
        }
        let shape = [pixels.width() as usize, pixels.height() as usize];
        Ok(Content::Picture {
            image: ColorImage::from_rgba_unmultiplied(shape, &pixels),
            size,
        })
    };
    decode().unwrap_or(Content::Note(BROKEN))
}

/// Text with a few damaged places. Older one-byte text has almost no letters
/// that are valid in UTF-8.
fn mostly_utf8(bytes: &[u8]) -> bool {
    let (mut letters, mut broken) = (0, 0);
    for chunk in bytes.utf8_chunks() {
        letters += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        broken += usize::from(!chunk.invalid().is_empty());
    }
    letters > broken
}

fn text(bytes: &[u8]) -> Content {
    let more = bytes.len() > MAX_TEXT;
    let part = &bytes[..bytes.len().min(MAX_TEXT)];
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units = part[2..].as_chunks().0.iter().map(|b| pair(*b));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or('\u{fffd}'))
            .collect::<String>()
    };
    let text = if part.starts_with(&[0xff, 0xfe]) {
        wide(u16::from_le_bytes)
    } else if part.starts_with(&[0xfe, 0xff]) {
        wide(u16::from_be_bytes)
    } else if part.contains(&0) {
        return Content::Note(NOT_TEXT);
    } else {
        match std::str::from_utf8(part) {
            Ok(text) => text.to_owned(),
            // The limit can cut through a letter.
            Err(e) if more && e.error_len().is_none() => {
                String::from_utf8_lossy(&part[..e.valid_up_to()]).into_owned()
            }
            Err(_) if mostly_utf8(part) => String::from_utf8_lossy(part).into_owned(),
            Err(_) => {
                // Older Windows programs in Western Europe use one byte for each
                // letter, and few of them are above 0x7F. Other alphabets have
                // many, and nothing in the file says which alphabet it is.
                if part.iter().filter(|b| **b > 0x7f).count() > part.len() / 3 {
                    return Content::Note(LETTERS);
                }
                part.iter()
                    .map(|&b| match b {
                        0x80..=0x9f => WINDOWS[usize::from(b) - 0x80],
                        _ => char::from(b),
                    })
                    .collect()
            }
        }
    };
    let mut clean = String::with_capacity(text.len());
    let mut control = 0;
    // DOS programs end a text with 0x1A.
    let mut chars = text.trim_end_matches('\u{1a}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    clean.push('\n');
                }
            }
            '\n' | '\u{c}' => clean.push('\n'),
            '\t' => clean.push_str("    "),
            // Colors for a terminal, as in many logs.
            '\u{1b}' if chars.next_if_eq(&'[').is_some() => {
                while chars.next_if(|c| matches!(c, '0'..='?')).is_some() {}
                chars.next_if(char::is_ascii_alphabetic);
            }
            // Invisible marks.
            '\u{feff}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{61c}' => {}
            // These change the order of what follows and can disguise it.
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => clean.push('\u{fffd}'),
            c if c.is_control() => {
                control += 1;
                clean.push('\u{fffd}');
            }
            c => clean.push(c),
        }
    }
    if control > (clean.len() / 100).max(2) {
        return Content::Note(NOT_TEXT);
    }
    Content::Text(Page {
        text: clean,
        more,
        width: 0.,
        rows: Vec::new(),
    })
}

fn text_font() -> FontId {
    FontId::monospace(13.)
}

impl Page {
    /// Break the lines for this width. Returns false if the letters are missing
    /// in the font, as for Arabic or Chinese.
    fn wrap(&mut self, ctx: &Context, width: f32) -> bool {
        if self.width == width {
            return true;
        }
        self.width = width;
        self.rows.clear();
        let font = text_font();
        let (mut letters, mut missing) = (0, 0);
        let (mut start, mut x) = (0, 0.);
        let mut space = None;
        ctx.fonts_mut(|fonts| {
            // Looking up a letter in the fonts is slow for a long text.
            let common: [f32; 128] =
                std::array::from_fn(|c| fonts.glyph_width(&font, char::from(c as u8)));
            for (at, c) in self.text.char_indices() {
                if c == '\n' {
                    self.rows.push(start..at);
                    (start, x, space) = (at + 1, 0., None);
                    continue;
                }
                letters += usize::from(c.is_alphabetic());
                let advance = match common.get(c as usize) {
                    Some(&width) => width,
                    None => {
                        missing += usize::from(c.is_alphabetic() && !fonts.has_glyph(&font, c));
                        fonts.glyph_width(&font, c)
                    }
                };
                if x + advance > width && at > start {
                    let (cut, used) = space.take().unwrap_or((at, x));
                    self.rows.push(start..cut);
                    start = cut;
                    x -= used;
                }
                x += advance;
                if c == ' ' {
                    space = Some((at + 1, x));
                }
            }
        });
        if start < self.text.len() {
            self.rows.push(start..self.text.len());
        }
        missing <= letters / 10
    }

    fn show(&self, ui: &mut Ui, name: &str) {
        let height = ui.fonts_mut(|fonts| fonts.row_height(&text_font()));
        ui.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt(("member-text", name))
            .auto_shrink([false, false])
            .show_rows(ui, height, self.rows.len(), |ui, range| {
                for row in &self.rows[range] {
                    let text = RichText::new(&self.text[row.clone()]).font(text_font());
                    ui.add(Label::new(text).extend());
                }
            });
    }
}

/// A short message in the middle of the panel, with at most one button.
fn note(
    ui: &mut Ui,
    c: Palette,
    icon: Icon,
    text: &str,
    more: Option<&str>,
    button: Option<&str>,
) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        let height = ui.available_height();
        ui.add_space((height * 0.4 - 60.).max(4.));
        if height > 170. {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
            draw(ui.painter(), rect.center(), icon, 30., c.muted);
            ui.add_space(6.);
        }
        let text = rtl::wrap(ui, tr(ui.ctx(), text), FontId::proportional(14.));
        ui.label(text);
        if let Some(more) = more {
            let more = rtl::wrap(ui, more, FontId::proportional(13.));
            ui.label(RichText::new(more).size(13.).color(c.muted));
        }
        if let Some(button) = button {
            ui.add_space(4.);
            clicked = primary(ui, button);
        }
    });
    clicked
}

impl App {
    /// Drawn in the address row, next to Edit archive.
    pub(super) fn preview_button(&mut self, ui: &mut Ui) {
        if self.archive.is_none() {
            return;
        }
        let c = Palette::new(self.dark);
        let open = self.member_preview.open;
        let label = tr(ui.ctx(), if open { "Hide preview" } else { "Show preview" });
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, label));
        if open || response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect, 6., if open { c.pale } else { c.line });
        }
        let color = if open { c.blue } else { c.muted };
        draw(ui.painter(), rect.center(), Icon::Photo, 18., color);
        if response
            .on_hover_text(label)
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            self.member_preview.toggle();
        }
    }

    /// Drawn before the list, which takes the space that is left.
    pub(super) fn preview_panel(&mut self, ctx: &Context, c: Palette) {
        if self.archive.is_none() {
            return;
        }
        self.preview_keys(ctx);
        self.follow_selection(ctx);
        if !self.member_preview.open {
            return;
        }
        let window = ctx.content_rect().size();
        let beside = window.x >= 1000.;
        let mut view = std::mem::take(&mut self.member_preview);
        let mut action = None;
        let mut hide = false;
        let contents = |ui: &mut Ui| {
            hide = view.header(ui, c, beside);
            action = view.contents(ui, c);
        };
        let frame = frame(c.surface, 10, c.line);
        // The list keeps room for names, types and sizes.
        if beside {
            let panel = if Flow::new(ctx).rtl {
                SidePanel::left("member-preview")
            } else {
                SidePanel::right("member-preview")
            };
            panel
                .show_separator_line(false)
                .resizable(false)
                .exact_width(((window.x - 186.) * 0.42).clamp(300., 900.))
                .frame(frame)
                .show(ctx, contents);
        } else {
            TopBottomPanel::bottom("member-preview")
                .show_separator_line(false)
                .exact_height(((window.y - 171.) * 0.5).clamp(120., 420.))
                .frame(frame)
                .show(ctx, contents);
        }
        self.member_preview = view;
        if hide {
            self.member_preview.toggle();
        }
        match action {
            Some(Action::Load) => self.load_preview(ctx),
            Some(Action::Stop) => self.member_preview.state = State::Ask(STOPPED),
            Some(Action::Unlock) => self.unlock_preview(ctx),
            None => {}
        }
    }

    /// Up and Down select the previous and the next file in the list.
    fn preview_keys(&mut self, ctx: &Context) {
        if !self.browser_ready()
            || self.queue.showing()
            || ctx.wants_keyboard_input()
            || Popup::is_any_open(ctx)
        {
            return;
        }
        // consume_key alone lets Shift and Alt pass.
        let pressed =
            |key| ctx.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, key));
        let down = pressed(Key::ArrowDown);
        if !down && !pressed(Key::ArrowUp) {
            return;
        }
        // Sorting forgets the anchor, but not the selection.
        let list = &self.visible_rows;
        let at = self
            .anchor
            .filter(|&at| list.get(at).is_some_and(|i| self.selected.contains(i)))
            .or_else(|| list.iter().position(|i| self.selected.contains(i)));
        let file = |&at: &usize| self.rows.get(list[at]).is_some_and(|e| !e.dir);
        let next = if down {
            (at.map_or(0, |at| at + 1)..list.len()).find(file)
        } else {
            (0..at.unwrap_or(list.len())).rev().find(file)
        };
        if let Some(row) = next {
            self.selected = [list[row]].into();
            self.anchor = Some(row);
            self.scroll_to = Some(row);
        }
    }

    fn follow_selection(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let entry = (self.selected.len() == 1)
            .then(|| self.rows.get(*self.selected.first()?))
            .flatten()
            .filter(|e| !e.dir);
        let same = match (&self.member_preview.target, entry) {
            (Some(target), Some(e)) => target.name == e.name && target.size == e.size,
            (None, None) => true,
            _ => false,
        };
        if !same {
            let target = entry.zip(self.archive.clone()).map(|(e, archive)| Target {
                archive,
                stamp: self.archive_stamp,
                name: e.name.clone(),
                size: e.size,
                kind: kind(&e.name),
            });
            let view = &mut self.member_preview;
            // Replacing the state stops the worker of the file before.
            view.state = target
                .as_ref()
                .map(|t| t.begin(self.archive_indexed))
                .unwrap_or_default();
            view.target = target;
            view.since = now;
        }
        let idle = self.browser_ready();
        let view = &mut self.member_preview;
        let Some(target) = &view.target else { return };
        let previewable = target.kind.is_some();
        if let State::Loading(worker) = &view.state {
            match worker.rx.try_recv() {
                Ok(result) => self.show_preview(ctx, result),
                // An edit cannot replace an archive that is still being read.
                Err(TryRecvError::Empty) if view.off || !idle => {
                    view.state = target.begin(self.archive_indexed);
                }
                Err(TryRecvError::Empty) => {}
                // The worker has crashed, most likely in the decoder.
                Err(TryRecvError::Disconnected) => {
                    view.state = match target.kind {
                        Some(Kind::Picture(_)) => State::Note(BROKEN),
                        _ => State::Failed("Archive worker stopped".into()),
                    }
                }
            }
        }
        let view = &mut self.member_preview;
        if view.off || !idle {
            return;
        }
        if !view.open && previewable {
            // The panel takes space from the list. Opening it at once would move
            // the row away from the second click of a double-click.
            let wait = view.since + double_click_delay(ctx) - now;
            if wait > 0. {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            } else {
                view.open = true;
                self.scroll_to = self.anchor;
            }
        }
        if matches!(self.member_preview.state, State::Ready) {
            self.load_preview(ctx);
        }
    }

    fn load_preview(&mut self, ctx: &Context) {
        let Some(target) = self.member_preview.target.clone() else {
            return;
        };
        let mut job = match self.reading_job() {
            Ok(job) => job,
            Err(e) => return self.show_preview(ctx, Err(e)),
        };
        job.track_items();
        let job = Arc::new(job);
        let active = job.clone();
        let turn = self.member_preview.turn.clone();
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            // Wake the window even if the decoder crashes.
            struct Wake(Context);
            impl Drop for Wake {
                fn drop(&mut self) {
                    self.0.request_repaint();
                }
            }
            let _wake = Wake(wake);
            let tx = tx;
            let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
            let _ = tx.send(target.read(&active));
        });
        self.member_preview.since = ctx.input(|i| i.time);
        self.member_preview.state = State::Loading(Worker { job, rx });
    }

    /// Read the file as a normal task, which asks for the password.
    fn unlock_preview(&mut self, ctx: &Context) {
        let Some(target) = self.member_preview.target.clone() else {
            return;
        };
        let archive = target.archive.clone();
        let mut work = Work::new("Loading preview…", archive, move |job| {
            let content = target.read(job)?;
            Ok(Box::new(move |app, ctx, _| {
                app.show_preview(ctx, Ok(content))
            }))
        });
        work.options.memory_mib = self.memory_mib;
        work.stopped = |app, ctx, reason| match reason {
            Stopped::Failed { error, .. } => app.show_preview(ctx, Err(error)),
            _ => app.report_stopped(ctx, reason),
        };
        self.start(ctx, Task::Module(Box::new(work)));
    }

    fn show_preview(&mut self, ctx: &Context, result: anyhow::Result<Content>) {
        self.member_preview.state = match result {
            Ok(Content::Picture { image, size }) => {
                let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
                State::Picture {
                    texture: ctx.load_texture("member-preview", image, options),
                    size,
                }
            }
            Ok(Content::Text(page)) => State::Text(page),
            Ok(Content::Note(text)) => State::Note(text),
            Err(e) if e.is::<PasswordRequired>() || e.is::<PasswordRejected>() => State::Locked,
            Err(e) => State::Failed(format!("{e:#}")),
        };
    }
}

impl MemberPreview {
    /// The name, what is known about the file and the button that hides the
    /// panel. Returns whether it was clicked.
    fn header(&self, ui: &mut Ui, c: Palette, beside: bool) -> bool {
        let ctx = ui.ctx().clone();
        let Some(target) = &self.target else {
            return self.title(ui, c, tr(&ctx, "Preview"), "", None);
        };
        let mut details = size(target.size);
        if let State::Picture { size, .. } = &self.state {
            details = format!("{} × {}  ·  {details}", size[0], size[1]);
        }
        let leaf = tree::leaf(&target.name, true);
        let hide = self.title(
            ui,
            c,
            leaf,
            &target.name,
            (!beside).then_some(details.as_str()),
        );
        if beside {
            rtl::row(ui, |ui| {
                ui.label(RichText::new(details).size(13.).color(c.muted));
            });
        }
        if let State::Text(page) = &self.state
            && page.more
        {
            let text = "Only the beginning is shown. Extract the file to read all of it.";
            rtl::row(ui, |ui| {
                ui.label(RichText::new(tr(&ctx, text)).size(13.).color(c.amber));
            });
        }
        ui.add_space(4.);
        hide
    }

    fn title(
        &self,
        ui: &mut Ui,
        c: Palette,
        name: &str,
        full: &str,
        details: Option<&str>,
    ) -> bool {
        rtl::row(ui, |ui| {
            let flow = Flow::new(ui.ctx());
            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                let label = tr(ui.ctx(), "Hide preview");
                let (rect, close) = ui.allocate_exact_size(Vec2::splat(26.), Sense::click());
                close.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                if close.hovered() || close.has_focus() {
                    ui.painter().rect_filled(rect, 6., c.pale);
                }
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::proportional(20.),
                    c.muted,
                );
                if let Some(details) = details {
                    ui.label(RichText::new(details).size(13.).color(c.muted));
                }
                ui.with_layout(flow.layout(), |ui| {
                    let name =
                        ui.add(Label::new(RichText::new(name).size(15.).color(c.ink)).truncate());
                    if !full.is_empty() {
                        name.on_hover_text(full);
                    }
                });
                close
                    .on_hover_text(label)
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            })
            .inner
        })
        .inner
    }

    fn contents(&mut self, ui: &mut Ui, c: Palette) -> Option<Action> {
        let ctx = ui.ctx().clone();
        let Some(target) = &self.target else {
            let text = "Select a picture or a text file to see it here.";
            note(ui, c, Icon::Photo, text, None, None);
            return None;
        };
        let icon = match target.kind {
            Some(Kind::Picture(_)) => Icon::Photo,
            _ => Icon::File,
        };
        let clicked = |clicked: bool, action| clicked.then_some(action);
        if let State::Text(page) = &mut self.state
            && !page.wrap(&ctx, ui.available_width() - 14.)
        {
            self.state = State::Note(LETTERS);
        }
        match &self.state {
            State::Ready => None,
            State::Ask(text) => clicked(note(ui, c, icon, text, None, Some(LOAD)), Action::Load),
            State::Loading(worker) => {
                // Most files are there at once. Do not let a message flash by.
                let wait = self.since + 0.3 - ctx.input(|i| i.time);
                if wait > 0. {
                    ctx.request_repaint_after(Duration::from_secs_f64(wait));
                    return None;
                }
                ctx.request_repaint_after(Duration::from_millis(80));
                let counted = (
                    worker.job.done.load(Relaxed),
                    worker.job.total.load(Relaxed),
                );
                let (done, total) = worker
                    .job
                    .progress()
                    .and_then(|p| p.stream)
                    .unwrap_or(counted);
                let mut stop = false;
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.4 - 60.).max(4.));
                    ui.label(tr(&ctx, "Loading preview…"));
                    if total > 0 {
                        let part = done as f32 / total as f32;
                        ui.add(
                            ProgressBar::new(part)
                                .desired_width(180.)
                                .desired_height(8.),
                        );
                    } else {
                        ui.spinner();
                    }
                    ui.add_space(4.);
                    stop = ui.button(tr(&ctx, "Cancel")).clicked();
                });
                clicked(stop, Action::Stop)
            }
            State::Locked => {
                let text = "This file is protected with a password.";
                let button = Some("Enter password…");
                clicked(note(ui, c, Icon::Lock, text, None, button), Action::Unlock)
            }
            State::Picture { texture, size } => {
                let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                let full = vec2(size[0] as f32, size[1] as f32);
                // Small pictures keep their size. Enlarged ones look blurred.
                let scale = (area.size() / full).min_elem().min(1.);
                let shown = (full * scale).max(Vec2::splat(1.));
                Image::new(texture).paint_at(ui, Rect::from_center_size(area.center(), shown));
                None
            }
            State::Text(page) => {
                page.show(ui, &target.name);
                None
            }
            State::Note(text) => {
                note(ui, c, icon, text, None, None);
                None
            }
            State::Failed(reason) => {
                let reason = messages::translate(&ctx, reason);
                ScrollArea::vertical().show(ui, |ui| {
                    let text = "The preview could not be loaded.";
                    note(ui, c, icon, text, Some(&reason), None);
                });
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
