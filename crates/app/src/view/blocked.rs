//! A file inside an archive that QuarkFold does not open: say why, and offer
//! to extract it, so that the message is not a dead end.
use super::*;

/// Belongs to one error text. Any other error hides the button.
#[derive(Default)]
pub(crate) struct Blocked {
    error: String,
    name: String,
}

/// The ending of a name if it can be shown in a sentence. Archives choose their
/// names freely, so only a short plain ending counts.
fn shown_ending(name: &str) -> Option<String> {
    let (stem, end) = name.rsplit('/').next()?.rsplit_once('.')?;
    let plain = (1..=10).contains(&end.len()) && end.bytes().all(|b| b.is_ascii_alphanumeric());
    (plain && !stem.is_empty() && !open_member::supported(&format!("a.{end}")))
        .then(|| format!(".{}", end.to_ascii_lowercase()))
}

/// Why this type is not opened.
pub(super) fn type_reason(ctx: &Context, name: &str) -> String {
    let Some(end) = shown_ending(name) else {
        return tr(
            ctx,
            "This file type cannot be opened directly. Extract it first.",
        )
        .to_owned();
    };
    let text = "For your safety, QuarkFold does not open {0} files straight from an archive. Extract the file first.";
    locale::render(ctx, text, &[&end])
}

impl App {
    pub(super) fn block_member(&mut self, error: String, name: String) {
        self.blocked = Blocked {
            error: error.clone(),
            name,
        };
        self.error = Some(error);
    }

    /// Beside Close in the window for an error. Returns true for a click.
    pub(super) fn blocked_button(&self, ui: &mut Ui) -> bool {
        if self.error.as_ref() != Some(&self.blocked.error) {
            return false;
        }
        let label = if self.extracts_entries() {
            "Extract this file"
        } else {
            "Extract all"
        };
        ui.button(tr(ui.ctx(), label)).clicked()
    }

    /// Select only the refused file, for the extraction that comes next.
    pub(super) fn take_blocked(&mut self) -> Option<PathBuf> {
        let name = std::mem::take(&mut self.blocked).name;
        self.error = None;
        // An earlier choice must not apply to this archive unseen.
        self.links = LinkPolicy::Reject;
        self.clear_selection();
        if self.extracts_entries() {
            let row = self.rows.iter().position(|e| e.name == name)?;
            self.selected.insert(row);
        }
        self.archive.clone()
    }
}

#[test]
fn a_refused_file_names_its_type_and_can_be_extracted() -> anyhow::Result<()> {
    use super::secret_tests::{frame, settled, shown};
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("sample.qfold");
    fs::write(&archive, [])?;
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::empty());
    let file = |name: &str, size| Entry {
        name: name.into(),
        dir: false,
        size,
    };
    app.show_archive(
        archive.clone(),
        vec![
            file("notes.txt", 4),
            file("a/setup.exe", 9),
            file("film.mkv", open_member::MAX_BYTES + 1),
            file("a/notes", 3),
        ],
        true,
        false,
    );
    app.selected.insert(0);
    app.begin_member(&ctx, 1);
    let text = app.error.clone().unwrap();
    assert!(text.contains(" .exe files"), "{text}");
    assert!(shown(&settled(&mut app, &ctx), "Extract this file"));
    assert_eq!(app.take_blocked(), Some(archive.clone()));
    assert!(app.error.is_none());
    let Task::ExtractSelected(_, _, names) = app.extract_task(archive.clone(), "out".into()) else {
        panic!("the whole archive")
    };
    assert_eq!(names, ["a/setup.exe"]);

    // Too large is no matter of trust, but needs the same way out.
    app.begin_member(&ctx, 2);
    assert!(shown(&settled(&mut app, &ctx), "Extract this file"));
    // Another error takes the place: the button must not stay.
    app.error = Some("The disk is full".into());
    assert!(!shown(&settled(&mut app, &ctx), "Extract this file"));
    app.error = None;
    app.begin_member(&ctx, 3);
    assert!(app.error.as_ref().unwrap().starts_with("This file type"));

    app.error = None;

    let labels = |output: &FullOutput, label: &str| -> Vec<Pos2> {
        let shapes = output.shapes.iter();
        let texts = shapes.filter_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some(t.galley.rect.translate(t.pos.to_vec2()).center())
            }
            _ => None,
        });
        texts.collect()
    };

    // Without single files to extract, everything can be. A click would open
    // the window of the system for the destination.
    let old = dir.path().join("old.qfold");
    fs::write(&old, [])?;
    app.show_archive(old.clone(), vec![file("setup.exe", 9)], false, false);
    let before = labels(&settled(&mut app, &ctx), "Extract all").len();
    app.begin_member(&ctx, 0);
    let buttons = labels(&settled(&mut app, &ctx), "Extract all");
    assert_eq!(buttons.len(), before + 1);
    assert_eq!(app.take_blocked(), Some(old));
    assert!(app.error.is_none() && app.selected.is_empty());

    // A ZIP file needs no index for this. The question about links comes
    // first, as after a click in the toolbar.
    let zip = dir.path().join("sample.zip");
    fs::write(&zip, [])?;
    let rows = vec![file("notes.txt", 4), file("setup.exe", 9)];
    app.show_archive(zip.clone(), rows, false, false);
    app.links = LinkPolicy::Skip;
    app.begin_member(&ctx, 1);
    let pos = labels(&settled(&mut app, &ctx), "Extract this file")[0];
    for pressed in [true, false] {
        let button = PointerButton::Primary;
        let modifiers = Modifiers::NONE;
        let click = Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        frame(&mut app, &ctx, vec![Event::PointerMoved(pos), click]);
    }
    assert_eq!(app.extract_prompt, Some(zip));
    assert!(app.error.is_none() && app.selected.iter().eq([&1]));
    assert_eq!(app.links, LinkPolicy::Reject);
    Ok(())
}

#[test]
fn only_plain_endings_are_repeated_in_the_message() {
    assert_eq!(shown_ending("a/b.EXE").as_deref(), Some(".exe"));
    assert_eq!(shown_ending("b.7z").as_deref(), Some(".7z"));
    for name in [
        "a",
        ".exe",
        "a.",
        "a.b/c",
        "a.\u{202e}fdp",
        "a.p f",
        "a.01234567890",
        "a.ملف",
        // Refused for its name, not for its type.
        "a\u{202e}exe.pdf",
    ] {
        assert_eq!(shown_ending(name), None, "{name:?}");
    }
}
