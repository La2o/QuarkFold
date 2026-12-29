//! Names of old archives in another alphabet: the choice above the list, and
//! the reading that every job for the open archive gets.
use super::*;
use quarkfold_engine::NameEncoding;

#[derive(Default)]
pub(crate) struct Names {
    /// For the open archive. Forgotten when that archive is left.
    pub(super) chosen: NameEncoding,
}

impl Names {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn is_open(&self) -> bool {
        false
    }
}

impl App {
    /// How a job has to read the names of this archive.
    pub(crate) fn names_encoding(&self, archive: &Path) -> NameEncoding {
        if self.archive.as_deref() == Some(archive) {
            self.names.chosen
        } else {
            NameEncoding::Auto
        }
    }

    /// A task that read this archive has ended, with or without an error. What
    /// it found out about the names is in `job.names_read()`.
    pub(crate) fn names_read(&mut self, _: &Context, _archive: &Path, _: &Job) {}

    /// Above the list, only if names had to be guessed.
    pub(super) fn names_strip(&mut self, _: &mut Ui, _: Palette) {}

    /// If no reading is safe, the archive cannot be shown but the choice can.
    pub(super) fn names_dialog(&mut self, _: &Context, _: Palette) {}

    /// In the window for changes: which names will be saved for good.
    pub(super) fn names_notice(&self, _: &mut Ui, _: Palette) {}
}

#[cfg(test)]
mod tests {
    use super::secret_tests::{click, finish};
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
            ("save as", Task::Edit(archive.clone(), copy, edits())),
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
        Ok(())
    }
}
