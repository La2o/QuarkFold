//! Only application-owned labels are translated. Paths and archive data stay verbatim.
use super::*;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Language {
    #[default]
    English,
    Arabic,
    Spanish,
    French,
    German,
}

const LANGUAGES: [(Language, &str, &str); 5] = [
    (Language::English, "en", "English"),
    (Language::Arabic, "ar", "ﺔﻴﺑﺮﻌﻟﺍ"),
    (Language::Spanish, "es", "Español"),
    (Language::French, "fr", "Français"),
    (Language::German, "de", "Deutsch"),
];

type Catalog = BTreeMap<String, String>;
static LABELS: LazyLock<[Catalog; 4]> = LazyLock::new(|| {
    [
        include_str!("../locales/ar.display.json"),
        include_str!("../locales/es.json"),
        include_str!("../locales/fr.json"),
        include_str!("../locales/de.json"),
    ]
    .map(|source| serde_json::from_str(source).expect("bundled language catalog"))
});

fn current(ctx: &Context) -> Language {
    ctx.data(|data| data.get_temp(Id::new("language")))
        .unwrap_or_default()
}

fn select(ctx: &Context, lang: Language) {
    ctx.data_mut(|data| data.insert_temp(Id::new("language"), lang));
    ctx.request_repaint();
}

pub fn english(ctx: &Context) -> bool {
    current(ctx) == Language::English
}

pub fn rtl(ctx: &Context) -> bool {
    current(ctx) == Language::Arabic
}

#[cfg(test)]
pub fn set_arabic(ctx: &Context, enabled: bool) {
    select(
        ctx,
        if enabled {
            Language::Arabic
        } else {
            Language::English
        },
    );
}

fn setting() -> Option<PathBuf> {
    Some(theme::preference()?.with_file_name("language.txt"))
}

pub fn initialize(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let arabic =
        FontData::from_static(include_bytes!("../locales/NotoNaskhArabic.ttf")).tweak(FontTweak {
            scale: 1.25,
            ..Default::default()
        });
    fonts
        .font_data
        .insert("naskh".into(), std::sync::Arc::new(arabic));
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .push("naskh".into());
    ctx.set_fonts(fonts);
    if !cfg!(test)
        && let Some(path) = setting()
    {
        load(ctx, &path);
    }
}

fn load(ctx: &Context, file: &Path) {
    if let Ok(code) = fs::read_to_string(file)
        && let Some(&(lang, _, _)) = LANGUAGES.iter().find(|(_, tag, _)| code.trim() == *tag)
    {
        select(ctx, lang);
    }
}

#[cfg(test)]
pub fn set_language(ctx: &Context, code: &str) {
    let found = LANGUAGES.iter().find(|(_, tag, _)| *tag == code);
    select(ctx, found.expect("known language").0);
}

/// Text for native windows and file dialogs. The system orders Arabic itself,
/// so it must not receive the strings prepared for the app's own renderer.
pub fn native<'a>(ctx: &Context, key: &'a str) -> &'a str {
    static ARABIC: LazyLock<Catalog> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../locales/ar.json")).expect("bundled language catalog")
    });
    if rtl(ctx) {
        ARABIC.get(key).map(String::as_str).unwrap_or(key)
    } else {
        tr(ctx, key)
    }
}

pub fn tr<'a>(ctx: &Context, key: &'a str) -> &'a str {
    let lang = current(ctx);
    if lang == Language::English {
        return key;
    }
    LABELS[lang as usize - 1]
        .get(key)
        .map(String::as_str)
        .unwrap_or(key)
}

// Only translate known application messages. A system error can include
// filenames, localized OS diagnostics or a second error separated by ": ".
pub(crate) const OPEN_ERRORS: &[&str] = &[
    "QuarkFold cannot open this file type directly.",
    "Only regular files can be opened directly.",
    "Only supported documents can be opened directly",
    "This file is too large to open directly",
    "Unexpected archive contents",
    "Cannot open this file with the default app",
    "This file does not match its extension",
    "Cannot prepare a private temporary folder",
    crate::view::ARCHIVE_CHANGED,
    "Cancelled",
];

/// Substitute numbered fields after translation and Arabic shaping. Never parse
/// inserted values again, even when a filename looks like a placeholder.
pub fn render(ctx: &Context, key: &str, args: &[&str]) -> String {
    let template = tr(ctx, key);
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((prefix, field)) = rest.split_once('{') {
        text.push_str(prefix);
        let Some((index, tail)) = field.split_once('}') else {
            text.push('{');
            rest = field;
            break;
        };
        if let Some(value) = index.parse::<usize>().ok().and_then(|n| args.get(n)) {
            text.push_str(value);
        } else {
            text.push('{');
            text.push_str(index);
            text.push('}');
        }
        rest = tail;
    }
    text.push_str(rest);
    text
}

pub fn menu(ui: &mut Ui, c: Palette) -> std::io::Result<()> {
    menu_at(ui, c, setting())
}

fn menu_at(ui: &mut Ui, c: Palette, settings: Option<PathBuf>) -> std::io::Result<()> {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.), Sense::click());
    let label = tr(ui.ctx(), "Language");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 9., c.pale);
    }
    let center = rect.center();
    let p = ui.painter();
    let stroke = Stroke::new(1.5_f32, c.ink);
    p.circle_stroke(center, 8.5, stroke);
    p.add(Shape::ellipse_stroke(center, vec2(3.8, 8.5), stroke));
    p.hline(center.x - 8.5..=center.x + 8.5, center.y, stroke);
    let response = response
        .on_hover_text(label)
        .on_hover_cursor(CursorIcon::PointingHand);
    let mut choice = None;
    Popup::menu(&response).show(|ui| {
        ui.set_min_width(145.);
        ui.strong(label);
        ui.separator();
        for (lang, tag, name) in LANGUAGES {
            if ui
                .selectable_label(lang == current(ui.ctx()), name)
                .clicked()
            {
                choice = Some((lang, tag));
                ui.close();
            }
        }
    });
    if let Some((lang, tag)) = choice {
        select(ui.ctx(), lang);
        let path = settings.ok_or_else(|| std::io::Error::other("Settings folder unavailable"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, tag)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_match_and_switch_without_touching_unknown_text() {
        let arabic: Catalog = serde_json::from_str(include_str!("../locales/ar.json")).unwrap();
        let ctx = Context::default();
        for (lang, _, _) in LANGUAGES {
            select(&ctx, lang);
            assert_eq!(tr(&ctx, "Sample.zip"), "Sample.zip");
            assert_eq!(tr(&ctx, "Add") == "Add", lang == Language::English);
        }
        for catalog in LABELS.iter() {
            assert!(catalog.keys().eq(arabic.keys()));
            assert!(catalog.values().all(|s| !s.trim().is_empty()));
        }
    }

    #[test]
    fn open_file_messages_and_errors_preserve_system_details() {
        let ctx = Context::default();
        let labels = [
            "Open file",
            "Opening file…",
            "File opened in the default app.",
            "Double-click to open the original file in your default app.",
            "Opened a temporary copy. Edits will not change the archive.",
            "This file type cannot be opened directly. Extract it first.",
            "This archive does not support opening a single file. Extract it first.",
            "Files larger than 64 MiB must be extracted first.",
            "Open with the default app?",
            "Only open files you trust. Documents can contain active content.",
            "A temporary copy stays on this computer until cleanup. Edits will not change the archive.",
            "Wait for the current job to finish before opening a file.",
        ];
        for (lang, code, _) in LANGUAGES {
            select(&ctx, lang);
            for key in labels.iter().chain(OPEN_ERRORS) {
                let translated = tr(&ctx, key);
                assert_eq!(
                    translated == *key,
                    lang == Language::English,
                    "{code} / {key}"
                );
            }
            for key in OPEN_ERRORS {
                let detail = r": C:\ملفات\Open file-{0}.pdf: Permission denied";
                let expected = if rtl(&ctx) {
                    format!("{} :{}", &detail[2..], tr(&ctx, key))
                } else {
                    format!("{}{detail}", tr(&ctx, key))
                };
                assert_eq!(
                    crate::messages::translate(&ctx, &format!("{key}{detail}")),
                    expected
                );
                assert_eq!(crate::messages::translate(&ctx, key), tr(&ctx, key));
            }
            // Valid catalog labels are not necessarily file opening errors.
            for raw in ["Open file", "Open file: sample.pdf", "document.pdf"] {
                assert_eq!(crate::messages::translate(&ctx, raw), raw);
            }
        }
    }

    #[test]
    fn translated_templates_preserve_fields_and_user_text() {
        fn order(template: &str) -> Vec<usize> {
            template
                .split('{')
                .skip(1)
                .map(|part| part.split_once('}').unwrap().0.parse::<usize>().unwrap())
                .collect()
        }
        fn fields(template: &str) -> Vec<usize> {
            let mut indices = order(template);
            indices.sort_unstable();
            indices
        }
        let arabic: Catalog = serde_json::from_str(include_str!("../locales/ar.json")).unwrap();
        for catalog in LABELS.iter().chain([&arabic]) {
            for (key, text) in catalog {
                assert_eq!(fields(key), fields(text), "{key} -> {text}");
            }
        }
        // Keys whose translation has to name the fields in another order. A new
        // one goes here, so that a swap by mistake does not pass.
        const REORDERED: &[&str] = &[];
        // The first catalog holds Arabic in display order, so read its source.
        for catalog in LABELS.iter().skip(1).chain([&arabic]) {
            for (key, text) in catalog {
                if !REORDERED.contains(&key.as_str()) {
                    assert!(order(text).is_sorted(), "{key} -> {text}");
                }
            }
        }
        let ctx = Context::default();
        let file = "Add-{2}-ملف.zip";
        for (lang, _, _) in LANGUAGES {
            select(&ctx, lang);
            let result = render(&ctx, "{0} items   ·   {1} and {2} more", &["3", file, "2"]);
            assert!(result.contains(file));
            assert_eq!(rtl(&ctx), lang == Language::Arabic);
        }
        set_arabic(&ctx, true);
        let text = render(&ctx, "Item {0} of {1}", &["12", "45"]);
        assert!(text.find("45").unwrap() < text.find("12").unwrap());
        set_arabic(&ctx, false);
        assert_eq!(
            render(&ctx, "Item {0} of {1}", &["12", "45"]),
            "Item 12 of 45"
        );
    }

    #[test]
    fn localized_browser_and_creation_actions_fit_both_themes() {
        let ctx = Context::default();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
        for (lang, code, _) in LANGUAGES {
            select(&ctx, lang);
            for dark in [true, false] {
                app.dark = dark;
                theme::apply(&ctx, dark);
                let output = ctx.run(view::compact_input(1.), |ctx| app.panels(ctx));
                for key in [
                    "Add",
                    "Extract all",
                    "Browse",
                    "Benchmark",
                    "File tools",
                    "Name",
                    "Type",
                    "Size",
                    "Check for updates",
                ] {
                    view::visible_label(&output, tr(&ctx, key));
                }
                app.selected.insert(0);
                let output = ctx.run(view::compact_input(1.), |ctx| app.panels(ctx));
                view::visible_label(&output, tr(&ctx, "Clear selection"));
                app.clear_selection();
                app.pending = vec![root.clone()];
                app.format = Some(Format::Qf);
                let mut render = || ctx.run(view::compact_input(1.), |ctx| app.dialogs(ctx));
                let _ = render();
                let _ = render();
                let output = render();
                for key in [
                    "Create archive",
                    "Edit selection…",
                    "Compare presets",
                    "Space breakdown",
                    "Save job…",
                    "Choose destination…",
                    "Estimate",
                    "Compare formats",
                    "Cancel",
                ] {
                    let label = tr(&ctx, key);
                    assert!(
                        output
                            .shapes
                            .iter()
                            .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text()==label)),
                        "{code} missing {key}"
                    );
                    view::visible_label(&output, label);
                }
                app.format = Some(Format::Xz);
                app.custom_level = Some(9);
                for _ in 0..3 {
                    let _ = ctx.run(view::compact_input(1.), |ctx| app.dialogs(ctx));
                }
                let output = ctx.run(view::compact_input(1.), |ctx| app.dialogs(ctx));
                for key in ["Level", "Reset", "Estimate"] {
                    view::visible_label(&output, tr(&ctx, key));
                }
                app.pending.clear();
                app.custom_level = None;
                app.add();
                for _ in 0..3 {
                    let _ = ctx.run(view::compact_input(1.), |ctx| app.dialogs(ctx));
                }
                let output = ctx.run(view::compact_input(1.), |ctx| app.dialogs(ctx));
                for key in [
                    "Choose files and folders",
                    "Go up",
                    "Select folders…",
                    "Use this folder",
                    "Open",
                    "Cancel",
                ] {
                    view::visible_label(&output, tr(&ctx, key));
                }
                app.picker = None;
            }
        }
    }

    #[test]
    fn globe_menu_switches_language_and_saves_for_the_next_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("language.txt");
        let ctx = Context::default();
        let render = |events: Vec<Event>| {
            let mut input = view::compact_input(1.);
            input.events = events;
            ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    menu_at(ui, Palette::new(false), Some(path.clone())).unwrap();
                });
            })
        };
        let click = |pos| {
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        };
        let output = render(vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Ellipse(e) => Some(e.center),
                _ => None,
            })
            .unwrap();
        click(pos);
        render(vec![]);
        let output = render(vec![]);
        click(view::visible_label(&output, "Français"));
        assert_eq!(tr(&ctx, "Add"), "Ajouter");
        let next = Context::default();
        load(&next, &path);
        assert_eq!(tr(&next, "Open"), "Ouvrir");
    }
}
