use super::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: Color32,
    pub paper: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub pale: Color32,
    pub blue: Color32,
    pub green: Color32,
    pub violet: Color32,
    pub amber: Color32,
    pub disabled: Color32,
}

pub const ACCENT: Color32 = Color32::from_rgb(32, 97, 217);

impl Palette {
    pub fn new(dark: bool) -> Self {
        let rgb = Color32::from_rgb;
        if dark {
            Self {
                surface: rgb(24, 32, 46),
                paper: rgb(16, 23, 36),
                ink: rgb(234, 239, 247),
                muted: rgb(169, 184, 206),
                line: rgb(46, 59, 79),
                pale: rgb(35, 60, 99),
                blue: rgb(133, 185, 255),
                green: rgb(75, 210, 166),
                violet: rgb(188, 161, 255),
                amber: rgb(245, 188, 95),
                disabled: rgb(98, 111, 130),
            }
        } else {
            Self {
                surface: Color32::WHITE,
                paper: rgb(242, 246, 252),
                ink: rgb(28, 42, 64),
                muted: rgb(85, 101, 125),
                line: rgb(218, 226, 238),
                pale: rgb(232, 241, 255),
                blue: ACCENT,
                green: rgb(10, 116, 81),
                violet: rgb(112, 78, 183),
                amber: rgb(154, 92, 12),
                disabled: Color32::from_gray(178),
            }
        }
    }
}

pub fn apply(ctx: &Context, dark: bool) {
    let c = Palette::new(dark);
    let theme = if dark { Theme::Dark } else { Theme::Light };
    ctx.set_theme(theme);
    let mut style = (*ctx.style_of(theme)).clone();
    style.visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    style.visuals.override_text_color = Some(c.ink);
    style.visuals.panel_fill = c.surface;
    style.visuals.window_fill = c.surface;
    style.visuals.extreme_bg_color = c.paper;
    style.visuals.window_stroke = Stroke::new(1.0_f32, c.line);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.line);
    style.visuals.widgets.inactive.weak_bg_fill = c.paper;
    style.visuals.widgets.hovered.weak_bg_fill = c.pale;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c.blue);
    style.visuals.widgets.active.weak_bg_fill = c.pale;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, c.blue);
    style.visuals.widgets.active.fg_stroke.color = c.blue;
    style.visuals.widgets.hovered.fg_stroke.color = c.blue;
    style.visuals.widgets.inactive.fg_stroke.color = c.ink;
    // Chosen options and marked text keep the ink of the theme, which is dark
    // in the light theme and needs a lighter blue behind it than ACCENT.
    style.visuals.selection.bg_fill = if dark {
        ACCENT
    } else {
        Color32::from_rgb(122, 170, 250)
    };
    style.visuals.hyperlink_color = c.blue;
    style.visuals.widgets.inactive.bg_fill = c.paper;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c.line);
    style.spacing.button_padding = vec2(12., 8.);
    style.spacing.interact_size.y = 30.;
    for kind in [TextStyle::Body, TextStyle::Button] {
        style.text_styles.insert(kind, FontId::proportional(14.));
    }
    ctx.set_style(style);
    ctx.request_repaint();
}

pub(super) fn preference() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = PathBuf::from(std::env::var_os("APPDATA")?);
    #[cfg(target_os = "macos")]
    let root = std::env::home_dir()?.join("Library/Application Support");
    #[cfg(not(any(windows, target_os = "macos")))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::home_dir().map(|p| p.join(".config")))?;
    Some(root.join("QuarkFold").join("theme.txt"))
}

fn parse(value: Option<&str>) -> ThemePreference {
    match value.map(str::trim) {
        Some("dark") => ThemePreference::Dark,
        Some("light") => ThemePreference::Light,
        _ => ThemePreference::System,
    }
}

pub fn initialize(ctx: &Context) {
    // Install both palettes before the first frame so a live OS theme
    // change can use the new colors without an intermediate default frame.
    apply(ctx, true);
    apply(ctx, false);
    let saved = preference().and_then(|p| fs::read_to_string(p).ok());
    ctx.set_theme(parse(saved.as_deref()));
}

pub fn save(choice: ThemePreference) -> std::io::Result<()> {
    let path = preference().ok_or_else(|| std::io::Error::other("Settings folder unavailable"))?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(
        path,
        match choice {
            ThemePreference::System => "system",
            ThemePreference::Light => "light",
            ThemePreference::Dark => "dark",
        },
    )
}

#[test]
fn system_follows_changes_until_manual_override() {
    let ctx = Context::default();
    initialize(&ctx);
    assert_eq!(parse(Some("unknown")), ThemePreference::System);
    assert_eq!(parse(Some("system")), ThemePreference::System);
    for (setting, system, expected) in [
        (None, Theme::Dark, true),
        (None, Theme::Light, false),
        (Some("light"), Theme::Dark, false),
        (Some("dark\n"), Theme::Light, true),
        (Some("system"), Theme::Light, false),
    ] {
        ctx.set_theme(parse(setting));
        let _ = ctx.run(
            RawInput {
                system_theme: Some(system),
                ..Default::default()
            },
            |ctx| {
                assert_eq!(ctx.style().visuals.dark_mode, expected);
                assert_eq!(
                    ctx.style().visuals.panel_fill,
                    Palette::new(expected).surface
                );
            },
        );
    }
}

#[test]
fn appearance_switches_without_losing_custom_colors() {
    let ctx = Context::default();
    for dark in [false, true, false] {
        apply(&ctx, dark);
        let c = Palette::new(dark);
        let style = ctx.style();
        assert_eq!(style.visuals.dark_mode, dark);
        assert_eq!(style.visuals.panel_fill, c.surface);
        assert_eq!(style.visuals.window_fill, c.surface);
        assert_eq!(style.visuals.override_text_color, Some(c.ink));
        assert_ne!(c.ink, c.surface);
    }
}

#[test]
fn chosen_options_can_be_read_in_both_themes() {
    // Relative luminance and contrast as WCAG defines them.
    fn luminance(c: Color32) -> f32 {
        let c = Rgba::from(c);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
    }
    let ctx = Context::default();
    for dark in [false, true] {
        apply(&ctx, dark);
        let visuals = &ctx.style().visuals;
        let text = luminance(visuals.override_text_color.unwrap());
        let fill = luminance(visuals.selection.bg_fill);
        let ratio = (text.max(fill) + 0.05) / (text.min(fill) + 0.05);
        assert!(ratio >= 4.5, "dark {dark}: {ratio}");
    }
}
