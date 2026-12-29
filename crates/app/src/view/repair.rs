//! Repair data for a new archive, and what to do with a damaged one.
use super::*;
use quarkfold_engine::recovery::Amount;

#[derive(Default)]
pub(crate) struct Repair {
    /// For the archive that is being created. Off for every new one.
    chosen: Option<Amount>,
}

impl Repair {
    pub(crate) fn amount(&self) -> Option<Amount> {
        self.chosen
    }

    /// The window for a new archive was closed.
    pub(super) fn created(&mut self) {
        self.chosen = None;
    }

    pub(crate) fn is_open(&self) -> bool {
        false
    }

    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

/// In the window for changes, if the archive has recovery records beside it.
pub(super) fn edit_notice(ui: &mut Ui, records: &str, c: Palette) {
    let ctx = &ui.ctx().clone();
    let text = "The recovery records in {0} will no longer fit. Create new ones after saving.";
    edit::note(ui, &locale::render(ctx, text, &[records]), 13., c.amber);
}

impl App {
    /// In the window for a new archive.
    pub(super) fn repair_option(&mut self, _: &mut Ui, _: Palette) {}

    /// A test or an extraction has failed. Not after Cancel or a missing
    /// password, and not for a batch, which has its own list. The error window
    /// opens after this.
    pub(crate) fn repair_failed(&mut self, _archive: &Path, _: &anyhow::Error) {}

    /// Beside Close in the window for an error.
    pub(super) fn repair_button(&mut self, _: &Context, _: &mut Ui) {}

    pub(super) fn repair_dialog(&mut self, _: &Context, _: Palette) {}
}

#[test]
fn the_chosen_amount_goes_with_new_archives_only() -> anyhow::Result<()> {
    use super::secret_tests::{click, finish};
    use quarkfold_engine::recovery::beside;
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("letter.txt");
    fs::write(&input, "words ".repeat(900))?;
    let [first, second, plain] =
        ["first.zip", "second.zip", "plain.zip"].map(|name| dir.path().join(name));
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, [PathBuf::from("--create"), input.clone()].into_iter());
    app.repair.chosen = Some(Amount::Strong);
    let create = |path: &Path| Task::Create(vec![input.clone()], path.to_owned());
    app.start(&ctx, create(&first));
    let run = app.running.take().unwrap();
    assert_eq!(run.job.options.repair, Some(Amount::Strong));
    app.queue.active = Some(run);
    // This one waits, and the window closes meanwhile.
    app.start(&ctx, create(&second));
    app.start(&ctx, Task::Test(dir.path().join("none.zip")));
    assert_eq!(app.running.as_ref().unwrap().job.options.repair, None);
    finish(&mut app, &ctx);
    app.error = None;
    click(&mut app, &ctx, "Cancel");
    assert!(app.pending.is_empty() && app.repair.amount().is_none());
    while app.queue.busy() {
        app.poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    app.start(&ctx, create(&plain));
    finish(&mut app, &ctx);
    for (path, safe) in [(&first, true), (&second, true), (&plain, false)] {
        assert!(path.exists());
        assert_eq!(beside(path).exists(), safe, "{}", path.display());
    }
    Ok(())
}
