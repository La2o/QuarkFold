//! Repair data for a new archive, and what to do with a damaged one.
use super::*;
use quarkfold_engine::{
    PasswordRejected, PasswordRequired, naming,
    recovery::{self, Amount, RepairData, Verdict},
};
use std::io;

#[derive(Default)]
pub(crate) struct Repair {
    /// For the archive that is being created. Off for every new one.
    pub(super) chosen: Option<Amount>,
    /// In File tools.
    pub(super) tool: Amount,
    failed: Option<Failure>,
    answer: Option<Answer>,
}

/// A failed test or extraction of an archive that has repair data.
struct Failure {
    archive: PathBuf,
    error: String,
}

struct Answer {
    archive: PathBuf,
    state: State,
}

enum State {
    Checked(Verdict),
    Repaired { copy: PathBuf, test: Test },
}

enum Test {
    Missing,
    Passed,
    Failed(String),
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
        self.answer.is_some()
    }

    /// The same words can come again for another archive.
    pub(super) fn error_closed(&mut self) {
        self.failed = None;
    }

    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

/// The two sizes, with what they are good for.
pub(super) fn amounts(ui: &mut Ui, amount: &mut Amount) {
    for (value, text) in [
        (
            Amount::Normal,
            "Normal, about 3% extra. Repairs a few bad spots.",
        ),
        (
            Amount::Strong,
            "Strong, about 10% extra. Repairs larger damage.",
        ),
    ] {
        rtl::row(ui, |ui| {
            ui.radio_value(amount, value, tr(ui.ctx(), text));
        });
    }
}

/// The repair file beside an archive that can be edited, if it fits.
pub(super) fn records(archive: &Path) -> Option<PathBuf> {
    let amount = recovery::belonging(archive).ok().flatten();
    amount.map(|_| recovery::beside(archive))
}

/// For an archive that is complete, but has no repair file.
pub(super) fn missing(reason: &str) -> String {
    format!("The archive was saved, but without its repair file: {reason}")
}

/// In the window for changes, if the archive has recovery records beside it.
pub(super) fn edit_notice(ui: &mut Ui, records: &str, c: Palette) {
    let ctx = &ui.ctx().clone();
    let text = "The repair file {0} is made again, and Undo brings back both files. Saving takes longer, because the finished archive is read once more.";
    edit::note(ui, &locale::render(ctx, text, &[records]), 13., c.muted);
}

/// Whether an error can come from damage. A full disk, a name that is taken, a
/// missing password or a link that is not allowed say nothing about the archive.
pub(super) fn damage(error: &anyhow::Error) -> bool {
    use io::ErrorKind::*;
    let other = |kind| {
        matches!(
            kind,
            StorageFull
                | QuotaExceeded
                | FileTooLarge
                | AlreadyExists
                | NotFound
                | PermissionDenied
                | ReadOnlyFilesystem
                | InvalidFilename
                | OutOfMemory
        )
    };
    if error.is::<PasswordRequired>()
        || error.is::<PasswordRejected>()
        || error
            .chain()
            .filter_map(|cause| cause.downcast_ref::<io::Error>())
            .any(|cause| other(cause.kind()))
    {
        return false;
    }
    let text = format!("{error:#}");
    // Some libraries pass on only the text of a system error.
    let code = ["(os error ", "Os { code: "].iter().find_map(|start| {
        let rest = &text[text.find(start)? + start.len()..];
        rest[..rest.find([')', ','])?].parse().ok()
    });
    let refused = code.is_some_and(|code| {
        let in_use = cfg!(windows) && matches!(code, 32 | 33);
        in_use || other(io::Error::from_raw_os_error(code).kind())
    });
    let place = [
        "Destination already exists",
        "Destination folder must exist",
    ];
    !refused
        && !place.iter().any(|start| text.starts_with(start))
        && !text.contains("Choose Skip to omit")
}

/// A free name such as `Photos - repaired.qfold` beside the archive.
fn copy_name(archive: &Path) -> PathBuf {
    let name = filename(archive);
    let stem = Format::detect(archive)
        .ok()
        .and_then(|format| naming::archive_stem(&name, format))
        .unwrap_or(&name);
    let first = naming::fitted(stem, &format!(" - repaired{}", &name[stem.len()..]));
    std::iter::once(first.clone())
        .chain((2..).map(|n| naming::numbered(&first, n)))
        .map(|name| archive.with_file_name(name))
        .find(|path| path.symlink_metadata().is_err())
        .expect("an unused number")
}

impl App {
    /// In the window for a new archive.
    pub(super) fn repair_option(&mut self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        ui.add_space(5.);
        let mut on = self.repair.chosen.is_some();
        let hint = "A second file that can repair the archive if parts of it go bad.";
        let row = rtl::row(ui, |ui| {
            ui.checkbox(&mut on, tr(ctx, "Add repair data"))
                .on_hover_text(tr(ctx, hint))
        });
        if row.inner.changed() {
            self.repair.chosen = on.then_some(Amount::Normal);
        }
        let Some(amount) = &mut self.repair.chosen else {
            return;
        };
        amounts(ui, amount);
        let format = self.format.or(self.recommendation.map(|r| r.format));
        let text = match (format, self.pending.as_slice()) {
            (Some(format), [first, rest @ ..]) if !self.separate.is_on() => {
                let base = if rest.is_empty() {
                    filename(first)
                } else {
                    "Archive".into()
                };
                let name = format!("{base}.{}.qfr", format.ext());
                let text = "Saved as {0}. Keep both files together. It helps against bad spots, not against losing the drive.";
                locale::render(ctx, text, &[&name])
            }
            _ => tr(ctx, "Saved next to the archive, with .qfr added to its name. Keep both files together. It helps against bad spots, not against losing the drive.").to_owned(),
        };
        edit::note(ui, &text, 13., c.muted);
    }

    /// A test or an extraction has failed. Not after Cancel or a missing
    /// password, and not for a batch, which has its own list. The error window
    /// opens after this.
    pub(crate) fn repair_failed(&mut self, archive: &Path, error: &anyhow::Error) {
        let repairs = damage(error) && recovery::is_records(&recovery::beside(archive));
        self.repair.failed = repairs.then(|| Failure {
            archive: archive.to_owned(),
            error: format!("{error:#}"),
        });
    }

    /// Beside Close in the window for an error.
    pub(super) fn repair_button(&mut self, ctx: &Context, ui: &mut Ui) {
        let failed = self.repair.failed.as_mut();
        let Some(failure) = failed.filter(|f| self.error.as_ref() == Some(&f.error)) else {
            self.repair.failed = None;
            return;
        };
        if ui
            .button(tr(ctx, "Check for damage"))
            .on_hover_text(tr(
                ctx,
                "Compares the archive with its repair file. Changes nothing.",
            ))
            .clicked()
        {
            let archive = std::mem::take(&mut failure.archive);
            self.repair.failed = None;
            self.error = None;
            self.check_damage(ctx, archive);
        }
    }

    /// Whether the password of this archive is known. With it, the engine can
    /// tell an archive that was changed on purpose from a damaged one.
    fn unlocks(&self, archive: &Path) -> bool {
        self.secret.is_some() && self.archive.as_deref() == Some(archive)
    }

    fn check_damage(&mut self, ctx: &Context, archive: PathBuf) {
        let (path, unlocks) = (archive.clone(), self.unlocks(&archive));
        let work = Work::new("Checking for damage", archive, move |job| {
            // The password comes with the second attempt.
            if unlocks && !job.has_password() {
                return Err(PasswordRequired.into());
            }
            let verdict = recovery::check(&path, &recovery::beside(&path), job)?;
            let archive = path.clone();
            Ok(Box::new(move |app, _, _| {
                let state = State::Checked(verdict);
                app.repair.answer = Some(Answer { archive, state });
            }))
        });
        self.start(ctx, Task::Module(Box::new(work)));
    }

    fn save_repaired(&mut self, ctx: &Context, archive: PathBuf) {
        let (path, copy) = (archive.clone(), copy_name(&archive));
        let secret = self.secret.clone().filter(|_| self.unlocks(&archive));
        let work = Work::new("Repairing a new copy", archive, move |job| {
            if secret.is_some() && !job.has_password() {
                return Err(PasswordRequired.into());
            }
            let verdict = recovery::repair_copy(&path, &recovery::beside(&path), &copy, job)?;
            let (archive, copy, secret) = (path.clone(), copy.clone(), secret.clone());
            Ok(Box::new(move |app, ctx, cancelled| {
                if !matches!(verdict, Verdict::Repairable { .. }) {
                    let state = State::Checked(verdict);
                    app.repair.answer = Some(Answer { archive, state });
                    return;
                }
                if app.archive.is_none() {
                    app.reveal(&copy);
                }
                app.message = "Repaired copy saved".into();
                let state = State::Repaired {
                    copy: copy.clone(),
                    test: Test::Missing,
                };
                app.repair.answer = Some(Answer { archive, state });
                if !cancelled {
                    app.test_repaired(ctx, copy, secret);
                }
            }))
        });
        self.start(ctx, Task::Module(Box::new(work)));
    }

    fn test_repaired(
        &mut self,
        ctx: &Context,
        copy: PathBuf,
        secret: Option<zeroize::Zeroizing<String>>,
    ) {
        let path = copy.clone();
        let mut work = Work::new("Testing the repaired copy", copy, move |job| {
            quarkfold_engine::test(&path, job)?;
            Ok(Box::new(|app, _, _| app.repair.tested(Test::Passed)))
        });
        work.password = secret;
        work.decline = Some("Do not test");
        work.stopped = |app, _, reason| {
            if let Stopped::Failed { error, .. } = reason {
                app.repair.tested(Test::Failed(format!("{error:#}")));
            }
        };
        self.start(ctx, Task::Module(Box::new(work)));
    }

    /// An archive was changed under its own name.
    pub(super) fn repair_renewed(&mut self, data: Option<RepairData>) {
        if let Some(RepairData::Failed(reason)) = data {
            self.error = Some(missing(&reason));
        }
    }

    pub(super) fn repair_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(answer) = self.repair.answer.take() else {
            return;
        };
        enum Action {
            Close,
            Repair,
            Open,
        }
        let response = dialog(ctx, "repair", c).show(ctx, |ui| {
            ui.set_width(440.);
            let (title, offer) = match &answer.state {
                State::Checked(Verdict::Repairable { .. }) => (
                    "Check for damage",
                    Some(("Save a repaired copy", Action::Repair)),
                ),
                State::Checked(_) => ("Check for damage", None),
                State::Repaired { .. } => (
                    "Repaired copy saved",
                    Some(("Open repaired copy", Action::Open)),
                ),
            };
            dialog_title(ui, Icon::Parts, title, c);
            rtl::row(ui, |ui| {
                ui.add(Label::new(RichText::new(filename(&answer.archive)).strong()).truncate())
                    .on_hover_text(answer.archive.display().to_string());
            });
            ui.add_space(4.);
            answer.show(ui, c);
            let mut action = None;
            action_row(ui, |ui| {
                let last = offer.is_none();
                if let Some((label, chosen)) = offer
                    && primary(ui, label)
                {
                    action = Some(chosen);
                }
                let close = if last {
                    primary(ui, "Close")
                } else {
                    ui.button(tr(ctx, "Close")).clicked()
                };
                if close {
                    action = Some(Action::Close);
                }
            });
            action
        });
        match response.inner {
            Some(Action::Repair) => self.save_repaired(ctx, answer.archive),
            Some(Action::Open) => {
                if let State::Repaired { copy, .. } = answer.state {
                    self.start(ctx, Task::Open(copy));
                }
            }
            None if !response.should_close() => self.repair.answer = Some(answer),
            _ => {}
        }
    }
}

impl Repair {
    fn tested(&mut self, result: Test) {
        if let Some(Answer {
            state: State::Repaired { test, .. },
            ..
        }) = &mut self.answer
        {
            *test = result;
        }
    }
}

impl Answer {
    fn show(&self, ui: &mut Ui, c: Palette) {
        let ctx = &ui.ctx().clone();
        let mut line = |text: &str, color| edit::note(ui, text, 14., color);
        match &self.state {
            State::Checked(verdict) => {
                let color = match verdict {
                    Verdict::Undamaged { .. } => c.green,
                    Verdict::Repairable { .. } => c.ink,
                    _ => c.amber,
                };
                line(&messages::translate(ctx, &verdict.to_string()), color);
                match verdict {
                    Verdict::Undamaged { records_damaged } => {
                        line(
                            tr(
                                ctx,
                                "It is still the same as when its repair file was made, so the error has another cause.",
                            ),
                            c.muted,
                        );
                        if *records_damaged {
                            line(
                                tr(
                                    ctx,
                                    "The repair file itself is damaged. Make a new one in File tools, under Recovery.",
                                ),
                                c.amber,
                            );
                        }
                    }
                    Verdict::Repairable { unsure, .. } => {
                        let name = filename(&copy_name(&self.archive));
                        let text = "The copy is saved in the same folder as {0} and then tested. The damaged archive stays as it is.";
                        line(&locale::render(ctx, text, &[&name]), c.muted);
                        if *unsure {
                            line(
                                tr(
                                    ctx,
                                    "If the archive was changed after its repair file was made, the copy will not have those changes.",
                                ),
                                c.amber,
                            );
                        }
                    }
                    Verdict::TooMuch | Verdict::OtherVersion => {
                        line(tr(ctx, "Nothing was changed."), c.muted);
                    }
                }
            }
            State::Repaired { copy, test } => {
                let text = "The copy is {0}. The damaged archive was not changed.";
                line(&locale::render(ctx, text, &[&filename(copy)]), c.ink);
                match test {
                    Test::Passed => line(tr(ctx, "The copy passed its test."), c.green),
                    Test::Missing => line(tr(ctx, "The copy was not tested."), c.amber),
                    Test::Failed(reason) => {
                        line(tr(ctx, "The copy is saved, but its test failed."), c.amber);
                        line(&messages::translate(ctx, reason), c.muted);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::secret_tests::{click, enter, finish, frame, offered, settled, shown};
    use super::*;
    use quarkfold_engine::{Edits, create};
    use recovery::beside;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    type Result<T = ()> = anyhow::Result<T>;
    const PASSWORD: &str = "correct horse";

    /// An archive with repair data in a folder of its own, and the app.
    fn sample(name: &str, password: Option<&str>) -> Result<(tempfile::TempDir, PathBuf, App)> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("noise.bin");
        let mut seed = 1u64;
        let noise = std::iter::repeat_with(|| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 56) as u8
        });
        fs::write(&input, noise.take(200_000).collect::<Vec<_>>())?;
        let folder = dir.path().join("archives");
        fs::create_dir(&folder)?;
        let archive = folder.join(name);
        let mut job = Job::default();
        job.options.repair = Some(Amount::Normal);
        if let Some(password) = password {
            job.set_password(password.into())?;
        }
        create(&archive, &[input], &job)?;
        let app = App::with_args(&Context::default(), std::iter::once(folder));
        Ok((dir, archive, app))
    }

    fn damage(archive: &Path, places: &[usize]) -> Result<Vec<u8>> {
        let mut bytes = fs::read(archive)?;
        for place in places {
            bytes[*place] ^= 0xff;
        }
        fs::write(archive, &bytes)?;
        Ok(bytes)
    }

    fn names(archive: &Path) -> Vec<String> {
        let folder = fs::read_dir(archive.parent().unwrap()).unwrap();
        let mut names: Vec<_> = folder.map(|f| filename(&f.unwrap().path())).collect();
        names.sort();
        names
    }

    fn run(app: &mut App, ctx: &Context, task: Task) {
        app.start(ctx, task);
        finish(app, ctx);
    }

    #[test]
    fn a_damaged_archive_is_checked_repaired_and_tested() -> Result {
        let ctx = Context::default();
        for extracting in [false, true] {
            let (dir, archive, mut app) = sample("Photos.zip", None)?;
            let good = fs::read(&archive)?;
            let bad = damage(&archive, &[50_000, 120_000])?;
            let out = dir.path().join("out");
            let task = match extracting {
                true => Task::Extract(archive.clone(), out),
                false => Task::Test(archive.clone()),
            };
            run(&mut app, &ctx, task);
            assert!(app.error.is_some());
            click(&mut app, &ctx, "Check for damage");
            finish(&mut app, &ctx);
            let output = settled(&mut app, &ctx);
            assert!(shown(&output, "damaged in 2 places. All can be repaired"));
            assert!(shown(&output, "Photos - repaired.zip"));
            assert!(!app.browser_ready());
            assert_eq!(names(&archive), ["Photos.zip", "Photos.zip.qfr"]);

            click(&mut app, &ctx, "Save a repaired copy");
            finish(&mut app, &ctx);
            let output = settled(&mut app, &ctx);
            assert!(
                shown(&output, "The copy passed its test"),
                "{:?}",
                app.error
            );
            let copy = archive.with_file_name("Photos - repaired.zip");
            assert!(fs::read(&copy)? == good && fs::read(&archive)? == bad);
            assert_eq!(app.selected.len(), 1);

            // The next one gets a number.
            assert_eq!(filename(&copy_name(&archive)), "Photos - repaired (2).zip");
            click(&mut app, &ctx, "Open repaired copy");
            finish(&mut app, &ctx);
            assert_eq!(app.archive.as_deref(), Some(&*copy));
            assert!(app.browser_ready());
        }
        Ok(())
    }

    #[test]
    fn the_button_belongs_to_an_error_that_damage_can_cause() -> Result {
        let ctx = Context::default();
        let (_dir, archive, mut app) = sample("Photos.zip", None)?;
        let none = archive.with_file_name("none.zip");
        let fail = |app: &mut App, error: anyhow::Error| {
            app.repair_failed(&archive, &error);
            app.report_stopped(
                &ctx,
                Stopped::Failed {
                    error,
                    cancelled: false,
                },
            );
            let found = offered(app, &ctx, "Check for damage");
            click(app, &ctx, "Close");
            found
        };
        let raw = |code| anyhow::Error::from(io::Error::from_raw_os_error(code));
        let (full, bad_spot) = if cfg!(windows) { (112, 23) } else { (28, 5) };
        for (error, found) in [
            (anyhow::anyhow!("Invalid checksum"), true),
            (io::Error::from(io::ErrorKind::UnexpectedEof).into(), true),
            (raw(bad_spot).context("Reading Photos.zip"), true),
            (
                anyhow::anyhow!("Destination buffer is too small: 119 bytes needed, 118 given"),
                true,
            ),
            (
                anyhow::anyhow!("Destination already exists: photo.jpg"),
                false,
            ),
            (anyhow::anyhow!("Destination folder must exist"), false),
            (raw(full), false),
            (raw(full).context("Cannot write photo.jpg"), false),
            (
                anyhow::anyhow!("Io(Os {{ code: {full}, kind: X }}, \"\")"),
                false,
            ),
            (io::Error::from(io::ErrorKind::StorageFull).into(), false),
            (PasswordRequired.into(), false),
            (PasswordRejected.into(), false),
            (io::Error::from(io::ErrorKind::AlreadyExists).into(), false),
        ] {
            let text = format!("{error:#}");
            assert_eq!(fail(&mut app, error), found, "{text}");
        }

        // The same words about something else.
        assert!(fail(&mut app, anyhow::anyhow!("Invalid checksum")));
        app.error = Some("Invalid checksum".into());
        assert!(!offered(&mut app, &ctx, "Check for damage"));
        app.error = None;

        // A taken name, then Cancel.
        damage(&archive, &[100_000])?;
        let folder = archive.parent().unwrap().to_owned();
        run(&mut app, &ctx, Task::Extract(archive.clone(), folder));
        assert!(app.error.is_some());
        assert!(!offered(&mut app, &ctx, "Check for damage"));
        app.error = None;
        app.start(&ctx, Task::Test(archive.clone()));
        app.running.as_ref().unwrap().job.cancel();
        finish(&mut app, &ctx);
        assert!(!offered(&mut app, &ctx, "Check for damage"));
        app.error = None;

        // Only a header of repair data counts. An archive can lose its end.
        let good = fs::read(beside(&archive))?;
        fs::write(&archive, &fs::read(&archive)?[..150_000])?;
        for (bytes, found) in [(&good[..], true), (b"a note", false), (b"", false)] {
            fs::write(beside(&archive), bytes)?;
            assert_eq!(fail(&mut app, anyhow::anyhow!("Invalid checksum")), found);
        }

        // Without a repair file.
        fs::copy(&archive, &none)?;
        run(&mut app, &ctx, Task::Test(none));
        assert!(app.error.is_some());
        assert!(!offered(&mut app, &ctx, "Check for damage"));
        Ok(())
    }

    #[test]
    fn the_button_stays_until_the_error_is_closed() -> Result {
        let ctx = Context::default();
        let (dir, archive, mut app) = sample("Photos.zip", None)?;
        damage(&archive, &[100_000])?;
        run(&mut app, &ctx, Task::Test(archive));
        let error = app.error.clone();
        assert!(offered(&mut app, &ctx, "Check for damage"));

        // The question about a running job hides the error for a while.
        let task = Task::Create(
            vec![dir.path().join("noise.bin")],
            dir.path().join("next.zip"),
        );
        let job = app.job_for(&task);
        job.pause();
        app.queue.active = Some(Running::start(&ctx, task, job));
        let mut input = compact_input(1.);
        let window = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        window.events.push(ViewportEvent::Close);
        let _ = ctx.run(input, |ctx| assert!(!app.update_jobs(ctx)));
        click(&mut app, &ctx, "Keep open");
        assert_eq!(app.error, error);
        assert!(offered(&mut app, &ctx, "Check for damage"));

        // Later, the same words are about something else.
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, &ctx, vec![escape]);
        assert_eq!(app.error, None);
        app.error = error;
        assert!(!offered(&mut app, &ctx, "Check for damage"));
        app.shutdown();
        Ok(())
    }

    #[test]
    fn a_protected_copy_is_tested_only_with_the_password() -> Result {
        let ctx = Context::default();
        let (_dir, archive, mut app) = sample("Photos.zip", Some(PASSWORD))?;
        let good = fs::read(&archive)?;
        damage(&archive, &[100_000])?;
        for (skip, name) in [
            (true, "Photos - repaired"),
            (false, "Photos - repaired (2)"),
        ] {
            app.check_damage(&ctx, archive.clone());
            finish(&mut app, &ctx);
            assert!(app.password_prompt.is_none());
            click(&mut app, &ctx, "Save a repaired copy");
            finish(&mut app, &ctx);
            if skip {
                click(&mut app, &ctx, "Do not test");
            } else {
                enter(&mut app, &ctx, PASSWORD);
            }
            let output = settled(&mut app, &ctx);
            let result = if skip {
                "The copy was not tested"
            } else {
                "The copy passed its test"
            };
            assert!(shown(&output, result), "{:?}", app.error);
            assert!(fs::read(archive.with_file_name(format!("{name}.zip")))? == good);
            click(&mut app, &ctx, "Close");
            assert!(app.browser_ready());
        }
        Ok(())
    }

    #[test]
    fn an_edited_archive_is_not_taken_for_a_damaged_one() -> Result {
        let ctx = Context::default();
        let (_dir, archive, _) = sample("Photos.zip", Some(PASSWORD))?;
        // Another program has changed only the name, which stands there twice.
        let mut bytes = fs::read(&archive)?;
        let places = bytes.windows(9).enumerate();
        let places: Vec<_> = places
            .filter(|(_, w)| w == b"noise.bin")
            .map(|(n, _)| n)
            .collect();
        assert_eq!(places.len(), 2);
        for place in places {
            bytes[place..place + 5].copy_from_slice(b"voice");
        }
        fs::write(&archive, bytes)?;
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        let check = |app: &mut App| {
            app.check_damage(&ctx, archive.clone());
            finish(app, &ctx);
            // Nothing asks for the password.
            assert!(app.password_prompt.is_none());
            settled(app, &ctx)
        };
        let output = check(&mut app);
        assert!(shown(&output, "the copy will not have those changes"));
        app.repair.close();
        run(&mut app, &ctx, Task::Test(archive.clone()));
        enter(&mut app, &ctx, PASSWORD);
        assert!(app.passed.take().is_some(), "{:?}", app.error);
        let output = check(&mut app);
        assert!(
            shown(&output, "belong to another version"),
            "{:?}",
            app.error
        );
        assert!(!shown(&output, "Save a repaired copy"));
        assert_eq!(names(&archive), ["Photos.zip", "Photos.zip.qfr"]);
        Ok(())
    }

    #[test]
    fn a_change_renews_the_repair_file_and_undo_brings_both_back() -> Result {
        let ctx = Context::default();
        let (_dir, archive, _) = sample("Photos.zip", None)?;
        let before = [archive.clone(), beside(&archive)].map(|path| fs::read(path).unwrap());
        let fits = |archive: &Path| {
            let found = recovery::check(archive, &beside(archive), &Job::default());
            matches!(
                found,
                Ok(Verdict::Undamaged {
                    records_damaged: false
                })
            )
        };
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        app.selected = [0].into();
        app.open_editor(edit::Change::Rename, true, String::new());
        assert!(shown(
            &settled(&mut app, &ctx),
            "The repair file Photos.zip.qfr is made again"
        ));
        app.editor = None;
        let change = |app: &mut App, from: &str, to: &str| {
            let changes = Edits {
                rename: vec![(from.into(), to.into())],
                ..Edits::default()
            };
            app.save_in_place(&ctx, changes, |_, _, _| {});
            finish(app, &ctx);
            assert_eq!(app.error, None);
        };
        change(&mut app, "noise.bin", "silence.bin");
        let copy = archive.with_file_name("Photos - before edit.zip");
        assert!(fits(&archive) && fits(&copy));
        app.undo_last(&ctx);
        finish(&mut app, &ctx);
        assert!(before == [archive.clone(), beside(&archive)].map(|path| fs::read(path).unwrap()));
        assert_eq!(names(&archive), ["Photos.zip", "Photos.zip.qfr"]);

        // A left repair file must not stop the next change.
        fs::write(beside(&copy), "left")?;
        change(&mut app, "noise.bin", "silence.bin");
        change(&mut app, "silence.bin", "quiet.bin");
        assert!(fits(&archive));
        app.browse(archive.parent().unwrap().to_owned());
        let left = [
            "Photos - before edit.zip.qfr",
            "Photos.zip",
            "Photos.zip.qfr",
        ];
        assert_eq!(names(&archive), left);

        // Another file with that name is not mentioned.
        fs::write(beside(&archive), "other")?;
        assert_eq!(records(&archive), None);
        app.repair_renewed(Some(RepairData::Failed("no room".into())));
        assert!(app.error.unwrap().ends_with("repair file: no room"));
        Ok(())
    }

    #[test]
    fn undo_tells_when_another_file_has_the_name_of_the_repair_file() -> Result {
        let ctx = Context::default();
        let (_dir, archive, _) = sample("Photos.zip", None)?;
        let good = fs::read(beside(&archive))?;
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        let changes = Edits {
            rename: vec![("noise.bin".into(), "silence.bin".into())],
            ..Edits::default()
        };
        app.save_in_place(&ctx, changes, |_, _, _| {});
        finish(&mut app, &ctx);
        fs::write(beside(&archive), "other")?;
        app.undo_last(&ctx);
        finish(&mut app, &ctx);
        let kept = "Photos - before edit.zip.qfr";
        assert!(app.message.contains(kept), "{}", app.message);
        assert_eq!(fs::read(beside(&archive))?, b"other");
        assert!(fs::read(archive.with_file_name(kept))? == good);

        // The other file is not mentioned as the repair file.
        app.selected = [0].into();
        app.open_editor(edit::Change::Rename, true, String::new());
        let output = settled(&mut app, &ctx);
        assert!(shown(&output, "You can undo this"));
        assert!(!shown(&output, "Photos.zip.qfr"));
        Ok(())
    }

    #[test]
    fn a_repair_file_that_is_not_saved_after_a_change_is_reported() -> Result {
        let ctx = Context::default();
        let (_dir, archive, _) = sample("Photos.zip", None)?;
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        let mut from = String::from("noise.bin");
        for n in 0..50 {
            let to = format!("{n}.bin");
            let changes = Edits {
                rename: vec![(std::mem::replace(&mut from, to.clone()), to)],
                ..Edits::default()
            };
            // Another program takes the name as soon as the old file has left it.
            let stop = AtomicBool::new(false);
            let taken = std::thread::scope(|s| {
                let other = s.spawn(|| {
                    while !stop.load(Relaxed) {
                        if fs::File::create_new(beside(&archive)).is_ok() {
                            return true;
                        }
                    }
                    false
                });
                app.save_in_place(&ctx, changes, |_, _, _| {});
                finish(&mut app, &ctx);
                stop.store(true, Relaxed);
                other.join().unwrap()
            });
            if taken {
                let error = app.error.as_deref().unwrap_or_default();
                assert!(error.contains("without its repair file"), "{error}");
                assert!(app.undo.is_some());
                return Ok(());
            }
            assert_eq!(app.error, None);
        }
        panic!("the other program was never fast enough");
    }

    #[test]
    fn the_copy_of_a_long_name_leaves_room_for_its_repair_file() -> Result {
        let ctx = Context::default();
        let (_dir, archive, _) = sample(&format!("{}.zip", "x".repeat(247)), None)?;
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        let changes = Edits {
            rename: vec![("noise.bin".into(), "silence.bin".into())],
            ..Edits::default()
        };
        app.save_in_place(&ctx, changes, |_, _, _| {});
        finish(&mut app, &ctx);
        assert_eq!(app.error, None);
        assert_eq!(names(&archive).len(), 4);
        Ok(())
    }

    #[test]
    fn the_list_of_jobs_tells_when_repair_data_is_missing() -> Result {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("large.bin");
        fs::write(&input, vec![7; 32 << 20])?;
        let archive = dir.path().join("Photos.zip");
        let mut app = App::with_args(&ctx, std::iter::empty());
        for taken in [true, false] {
            let task = Task::Create(vec![input.clone()], archive.clone());
            let mut job = app.job_for(&task);
            job.options.repair = Some(Amount::Normal);
            let run = Running::start(&ctx, task, job);
            if taken {
                // The name is free at the start and taken by the end.
                while run.job.done.load(Relaxed) == 0 {
                    std::thread::yield_now();
                }
                run.job.pause();
                fs::write(beside(&archive), "other")?;
                run.job.resume();
            }
            app.queue.active = Some(run);
            while app.queue.busy() {
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(2));
            }
            let missing = "without its repair file";
            assert_eq!(shown(&settled(&mut app, &ctx), missing), taken);
            click(&mut app, &ctx, "Jobs");
            assert_eq!(shown(&settled(&mut app, &ctx), missing), taken);
            click(&mut app, &ctx, "Summary");
            let output = settled(&mut app, &ctx);
            assert_eq!(shown(&output, "Not saved"), taken);
            // In the summary and in the line below it.
            let reasons = output.shapes.iter().filter(|s| {
                matches!(&s.shape, Shape::Text(t) if t.galley.text().contains("already exists"))
            });
            assert_eq!(reasons.count(), if taken { 2 } else { 0 });
            click(&mut app, &ctx, "Close");
            click(&mut app, &ctx, "Jobs");
            click(&mut app, &ctx, "Clear history");
            fs::remove_file(&archive)?;
            fs::remove_file(beside(&archive))?;
        }
        Ok(())
    }

    #[test]
    fn a_comparison_of_formats_does_not_drop_the_repair_data() -> Result {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("letter.txt");
        fs::write(&input, "words ".repeat(900))?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, [PathBuf::from("--create"), input].into_iter());
        app.repair.chosen = Some(Amount::Strong);
        click(&mut app, &ctx, "Compare formats");
        assert!(app.benchmark_inputs.is_empty());
        assert_eq!(app.repair.amount(), Some(Amount::Strong));
        app.repair.chosen = None;
        click(&mut app, &ctx, "Compare formats");
        assert_eq!(app.benchmark_inputs.len(), 1);
        Ok(())
    }

    #[test]
    fn the_option_starts_switched_off_and_names_the_file() -> Result {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("Photos");
        fs::create_dir(&input)?;
        let mut app = App::with_args(&ctx, [PathBuf::from("--create"), input].into_iter());
        app.format = Some(Format::Tar);
        for dark in [false, true] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            assert_eq!(app.repair.amount(), None);
            let mut draw = |events: Vec<Event>| {
                let mut output = None;
                for events in [events, vec![], vec![]] {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(620., 900.))),
                        events,
                        ..Default::default()
                    };
                    output = Some(ctx.run(input, |ctx| {
                        CentralPanel::default().show(ctx, |ui| {
                            app.repair_option(ui, Palette::new(dark));
                        });
                    }));
                }
                (output.unwrap(), app.repair.amount())
            };
            let press = |pos| {
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                vec![Event::PointerMoved(pos), button(true), button(false)]
            };
            let (output, _) = draw(vec![]);
            assert!(!shown(&output, "Keep both files together"));
            let (output, amount) = draw(press(visible_label(&output, "Add repair data")));
            assert_eq!(amount, Some(Amount::Normal));
            assert!(shown(
                &output,
                "Saved as Photos.tar.qfr. Keep both files together"
            ));
            let strong = "Strong, about 10% extra. Repairs larger damage.";
            let (output, amount) = draw(press(visible_label(&output, strong)));
            assert_eq!(amount, Some(Amount::Strong));
            let (_, amount) = draw(press(visible_label(&output, "Add repair data")));
            assert_eq!(amount, None);
        }
        Ok(())
    }

    #[test]
    fn every_answer_fits_the_minimum_window() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        let archive = PathBuf::from("a long name ".repeat(30) + ".zip");
        let repairable = Verdict::Repairable {
            places: 12,
            pieces: 40,
            unsure: true,
        };
        let copy = || archive.clone();
        for dark in [false, true] {
            app.dark = dark;
            theme::apply(&ctx, dark);
            for state in [
                State::Checked(repairable),
                State::Checked(Verdict::Undamaged {
                    records_damaged: true,
                }),
                State::Checked(Verdict::TooMuch),
                State::Checked(Verdict::OtherVersion),
                State::Repaired {
                    copy: copy(),
                    test: Test::Passed,
                },
                State::Repaired {
                    copy: copy(),
                    test: Test::Failed("Invalid checksum. ".repeat(12)),
                },
            ] {
                app.repair.answer = Some(Answer {
                    archive: archive.clone(),
                    state,
                });
                visible_label(&settled(&mut app, &ctx), "Close");
            }
        }
    }

    #[test]
    fn the_chosen_amount_goes_with_new_archives_only() -> Result {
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
}
