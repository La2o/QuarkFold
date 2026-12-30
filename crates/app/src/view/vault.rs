//! Remembered passwords: trying them before a question, and their list.
use super::*;
use crate::vault::{Candidate, Passwords, Saved, day};
use quarkfold_engine::{PasswordRejected, Unlocks, unlocks};
use std::{
    collections::VecDeque,
    io,
    sync::{
        Arc, Weak,
        mpsc::{self, Receiver},
    },
};

const REFUSED: &str = "The password was not saved. Windows could not store it.";
const TOO_LONG: &str = "The password was not saved. It is too long.";
const UNPROVEN: &str = "The password was not saved. QuarkFold could not check it.";

#[derive(Default)]
pub(crate) struct Vault {
    passwords: Passwords,
    waiting: Option<Waiting>,
    handed: Option<Handed>,
    /// Likely passwords that an archive refused after all. Not tried on it again.
    refused: Vec<(PathBuf, Zeroizing<String>)>,
    /// To be saved once it has worked for this archive.
    keep: Option<(PathBuf, Zeroizing<String>)>,
    checking: Option<Checking>,
    /// What the status line still has to say.
    notice: Option<&'static str>,
    list: Option<List>,
    /// Whether there are saved ones. Asked once, when the window is first drawn,
    /// and noticed when they are tried: another window may have saved the first.
    any: Option<bool>,
}

/// A task that needs a password while the remembered ones are tried.
struct Waiting {
    task: Task,
    job: Job,
    archive: PathBuf,
    left: VecDeque<Candidate>,
    trying: Option<Candidate>,
    count: usize,
    tried: usize,
    likely: VecDeque<Candidate>,
    /// Several are likely. Read the whole archive to find the right one.
    reading: bool,
    /// The user wants to type one.
    ask: bool,
}

/// The remembered password that a task was started with.
struct Handed {
    archive: PathBuf,
    entry: Option<String>,
    tried: usize,
    run: Weak<Job>,
    /// If it was only likely: the password, and what to do when the task fails.
    likely: Option<(Zeroizing<String>, StoppedBy)>,
}

type StoppedBy = fn(&mut App, &Context, Stopped);

/// Whether a password is right, for one that shall be saved.
struct Checking {
    archive: String,
    password: Zeroizing<String>,
    job: Arc<Job>,
    answer: Receiver<bool>,
}

struct List {
    saved: Vec<Saved>,
    removing: Option<Remove>,
    failed: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Remove {
    One(usize),
    All,
}

impl Vault {
    pub(crate) fn is_open(&self) -> bool {
        self.waiting.is_some() || self.list.is_some()
    }

    /// The app closes. Forget what is only in memory.
    pub(super) fn close(&mut self) {
        if let Some(checking) = &self.checking {
            checking.job.cancel();
        }
        *self = Self::default();
    }

    pub(super) fn can_save(&self) -> bool {
        self.passwords.can_save()
    }

    /// A password was typed for this archive. `save`: the user wants to keep it.
    pub(super) fn typed(
        &mut self,
        archive: Option<&Path>,
        password: &Zeroizing<String>,
        save: bool,
    ) {
        self.keep = archive
            .filter(|_| save)
            .map(|archive| (archive.to_owned(), password.clone()));
    }

    #[cfg(test)]
    pub(super) fn session(&self) -> Vec<&str> {
        self.passwords.session()
    }

    /// Below the progress of a try. A short one goes on to its end.
    pub(super) fn type_instead(&mut self, ui: &mut Ui, trial: &mut Running) {
        if let Some(waiting) = &mut self.waiting {
            ui.add_space(6.);
            rtl::row(ui, |ui| {
                let button = Button::new(tr(ui.ctx(), "Type a password"));
                if ui.add_enabled(!waiting.ask, button).clicked() {
                    waiting.ask = true;
                    if waiting.reading {
                        trial.job.cancel();
                    } else if trial.job.is_paused() {
                        trial.toggle_pause();
                    }
                }
            });
        }
    }

    fn save(&mut self, archive: &str, password: &Zeroizing<String>) {
        match self.passwords.save(archive, password) {
            Ok(()) => self.any = Some(true),
            Err(e) if e.kind() == io::ErrorKind::FileTooLarge => self.notice = Some(TOO_LONG),
            Err(_) => self.notice = Some(REFUSED),
        }
    }
}

/// Try a password on everything in the archive. The job has the password.
fn reads_all(archive: &Path, job: &Job) -> Unlocks {
    match quarkfold_engine::test(archive, job) {
        Ok(_) => Unlocks::Yes,
        Err(e) if e.is::<PasswordRejected>() || repair::damage(&e) => Unlocks::No,
        // Not about the password. The task will tell.
        Err(_) => Unlocks::Likely,
    }
}

/// Whether nothing is written with the password. Then one that is only likely
/// does no harm: every file is checked before it appears.
fn only_reads(task: &Task) -> bool {
    matches!(
        task,
        Task::Open(_)
            | Task::OpenMember(_)
            | Task::Test(_)
            | Task::Extract(..)
            | Task::ExtractSelected(..)
    )
}

impl App {
    /// An archive needs a password and the present one of the open archive did
    /// not help. Returns the task if the user has to be asked. Otherwise it waits
    /// here until the remembered passwords were tried. Never called for a new
    /// archive. `retry`: a password was refused.
    pub(crate) fn find_password(
        &mut self,
        ctx: &Context,
        task: Task,
        job: Job,
        retry: bool,
    ) -> Option<(Task, Job)> {
        let handed = self.vault.handed.take();
        let archive = task.reads()?.to_owned();
        // The files of an archive can have different passwords. Then one that fits
        // is refused later. The run with it still exists while its end is handled.
        if let Some(handed) = handed.filter(|h| h.archive == archive && h.run.strong_count() > 0) {
            if let Some((password, _)) = handed.likely {
                self.vault.refused.push((archive, password));
            }
            self.ask_for(task, job, handed.tried);
            return None;
        }
        if retry {
            return Some((task, job));
        }
        let name = filename(&archive);
        let known = &self.vault.passwords;
        let mut left = VecDeque::from(known.candidates(&name, self.secret.as_ref()));
        if left.iter().any(|known| known.entry.is_some()) {
            self.vault.any = Some(true);
        }
        let refused = &self.vault.refused;
        left.retain(|known| {
            let same = |(path, no): &(_, _)| *path == archive && *no == known.password;
            !refused.iter().any(same)
        });
        if left.is_empty() {
            return Some((task, job));
        }
        self.vault.waiting = Some(Waiting {
            task,
            job,
            archive,
            count: left.len(),
            left,
            trying: None,
            tried: 0,
            likely: VecDeque::new(),
            reading: false,
            ask: false,
        });
        self.try_next(ctx);
        None
    }

    fn try_next(&mut self, ctx: &Context) {
        let Some(waiting) = &mut self.vault.waiting else {
            return;
        };
        let Some(next) = waiting.left.pop_front().filter(|_| !waiting.ask) else {
            return self.none_proven(ctx);
        };
        waiting.tried += 1;
        let place = waiting.tried;
        self.try_one(ctx, next, place);
    }

    fn try_one(&mut self, ctx: &Context, next: Candidate, place: usize) {
        let Some(waiting) = &mut self.vault.waiting else {
            return;
        };
        let place = [place, waiting.count].map(|n| n.to_string());
        let archive = waiting.archive.clone();
        let (path, password) = (archive.clone(), next.password.clone());
        let (reading, options) = (waiting.reading, waiting.job.options);
        let text = password.to_string();
        waiting.trying = Some(next);
        let mut work = Work::new("Trying remembered password", archive, move |job| {
            // Only as text: an error about a password would begin all this again.
            let fits = if reading {
                reads_all(&path, job)
            } else {
                unlocks(&path, &password, job).map_err(|e| anyhow::anyhow!("{e:#}"))?
            };
            Ok(Box::new(move |app, ctx, cancelled| {
                if cancelled {
                    app.stop_trying(ctx);
                } else {
                    app.tried_one(ctx, fits);
                }
            }))
        });
        work.options = options;
        work.detail = locale::render(ctx, "{0} of {1}", &[&place[0], &place[1]]);
        work.stopped = |app, ctx, reason| match reason {
            // The archive itself is at fault. The task will tell.
            Stopped::Failed {
                cancelled: false, ..
            } => app.ask_instead(0),
            _ => app.stop_trying(ctx),
        };
        let task = Task::Module(Box::new(work));
        let mut job = self.job_for(&task);
        // Only reading everything needs it. Without it, the task will tell.
        let _ = job.set_password(text);
        self.running = Some(Running::start(ctx, task, job));
    }

    fn tried_one(&mut self, ctx: &Context, fits: Unlocks) {
        let Some(waiting) = &mut self.vault.waiting else {
            return;
        };
        let Some(password) = waiting.trying.take() else {
            return;
        };
        match fits {
            Unlocks::Yes => return self.start_with(ctx, password, false),
            Unlocks::Likely if waiting.reading => return self.start_with(ctx, password, true),
            Unlocks::Likely => waiting.likely.push_back(password),
            Unlocks::No if waiting.reading => {
                let refused = (waiting.archive.clone(), password.password);
                self.vault.refused.push(refused);
            }
            Unlocks::No => (),
        }
        self.try_next(ctx);
    }

    /// None is certain, or the user wants to type one.
    fn none_proven(&mut self, ctx: &Context) {
        let extracting = self.batch.is_open();
        let Some(waiting) = &mut self.vault.waiting else {
            return;
        };
        if waiting.likely.is_empty() {
            let tried = waiting.tried;
            return self.ask_instead(tried);
        }
        if waiting.ask || !(extracting || only_reads(&waiting.task)) {
            // One may be right, so do not say that none fits.
            return self.ask_instead(0);
        }
        let Some(password) = waiting.likely.pop_front() else {
            return;
        };
        if waiting.likely.is_empty() {
            // The task itself finds out, so that nothing is read twice.
            self.start_with(ctx, password, true);
        } else {
            waiting.reading = true;
            let place = waiting.count - waiting.likely.len();
            self.try_one(ctx, password, place);
        }
    }

    fn start_with(&mut self, ctx: &Context, password: Candidate, likely: bool) {
        let Some(mut waiting) = self.vault.waiting.take() else {
            return;
        };
        let text = password.password.to_string();
        if waiting.job.set_password(text).is_err() {
            return self.ask_for(waiting.task, waiting.job, 0);
        }
        let secret = password.password.clone();
        self.start_known(ctx, waiting.task, waiting.job, password.password);
        let run = self.running.as_mut();
        self.vault.handed = run.map(|run| Handed {
            archive: waiting.archive,
            entry: password.entry,
            tried: waiting.tried,
            run: Arc::downgrade(&run.job),
            likely: likely.then(|| {
                let stopped = std::mem::replace(&mut run.stopped, Self::likely_stopped);
                (secret, stopped)
            }),
        });
    }

    /// Old ZIP encryption notices a wrong password only as damage. A full disk or
    /// Cancel says nothing about it.
    fn likely_stopped(&mut self, ctx: &Context, reason: Stopped) {
        let Some(handed) = self.vault.handed.take() else {
            return;
        };
        let Some((password, stopped)) = handed.likely else {
            return;
        };
        if let Stopped::Failed {
            error,
            cancelled: false,
        } = &reason
            && repair::damage(error)
        {
            self.vault.refused.push((handed.archive, password));
        }
        stopped(self, ctx, reason);
    }

    fn ask_instead(&mut self, tried: usize) {
        if let Some(waiting) = self.vault.waiting.take() {
            self.ask_for(waiting.task, waiting.job, tried);
        }
    }

    /// `tried`: how many remembered passwords do not fit.
    fn ask_for(&mut self, task: Task, job: Job, tried: usize) {
        self.password_prompt = Some(PasswordPrompt::new(task, job, false).after(tried));
    }

    fn stop_trying(&mut self, ctx: &Context) {
        // Reading everything was stopped to type a password.
        if self
            .vault
            .waiting
            .as_ref()
            .is_some_and(|w| w.ask && w.reading)
        {
            return self.ask_instead(0);
        }
        if let Some(waiting) = self.vault.waiting.take() {
            self.give_up(ctx, &waiting.task, Stopped::Cancelled);
        }
    }

    /// A task with this password succeeded. `proven`: it read all contents that
    /// it was asked for, so that old ZIP encryption cannot have let it pass.
    pub(crate) fn password_worked(
        &mut self,
        archive: &Path,
        password: &Zeroizing<String>,
        proven: bool,
    ) {
        let name = filename(archive);
        let vault = &mut self.vault;
        vault.passwords.worked(&name, password);
        vault.refused.retain(|(path, _)| path != archive);
        if let Some(handed) = vault.handed.take_if(|h| h.archive == archive)
            && let Some(entry) = handed.entry
        {
            // Without the new date it still works.
            let _ = vault.passwords.used(&entry, &name);
        }
        let keep = vault.keep.take_if(|(path, _)| path == archive);
        if keep.is_none_or(|(_, typed)| typed != *password) {
            return;
        }
        // All that a batch does is to extract whole archives.
        if proven || self.batch.is_open() {
            vault.save(&name, password);
        } else {
            let job = Arc::new(Job::default());
            let (tx, answer) = mpsc::channel();
            let (path, secret, active) = (archive.to_owned(), password.clone(), job.clone());
            std::thread::spawn(move || {
                let fits = unlocks(&path, &secret, &active);
                let _ = tx.send(matches!(fits, Ok(Unlocks::Yes)));
            });
            let earlier = vault.checking.replace(Checking {
                archive: name,
                password: password.clone(),
                job,
                answer,
            });
            if let Some(earlier) = earlier {
                earlier.job.cancel();
                vault.notice = Some(UNPROVEN);
            }
        }
        // The small window has no status line.
        if self.here.is_open()
            && let Some(notice) = self.vault.notice.take()
        {
            self.error = Some(notice.into());
        }
    }

    /// In the side panel under Backups, only if there are saved passwords.
    pub(super) fn vault_entry(&mut self, ui: &mut Ui) {
        self.vault_poll(ui.ctx());
        let passwords = &self.vault.passwords;
        let any = self
            .vault
            .any
            .get_or_insert_with(|| passwords.saved().is_ok_and(|saved| !saved.is_empty()));
        if *any && link(ui, Icon::Lock, "Saved passwords", false) {
            let saved = self.vault.passwords.saved();
            self.vault.list = Some(List {
                removing: None,
                failed: saved
                    .is_err()
                    .then_some("Could not read the saved passwords."),
                saved: saved.unwrap_or_default(),
            });
        }
    }

    fn vault_poll(&mut self, ctx: &Context) {
        if let Some(checking) = &self.vault.checking {
            match checking.answer.try_recv() {
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                answer => {
                    let checked = self.vault.checking.take();
                    if let Some(checked) = checked.filter(|_| answer == Ok(true)) {
                        self.vault.save(&checked.archive, &checked.password);
                    } else {
                        self.vault.notice = Some(UNPROVEN);
                    }
                }
            }
        }
        if let Some(notice) = self.vault.notice.take() {
            // The rest goes below, where the mouse shows it.
            self.message = format!("{notice}\n{}", self.message);
            ctx.request_repaint();
        }
    }

    pub(super) fn vault_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(mut list) = self.vault.list.take() else {
            return;
        };
        let mut close = false;
        let mut remove = None;
        let response = dialog(ctx, "saved-passwords", c).show(ctx, |ui| {
            ui.set_width(465.);
            dialog_title(ui, Icon::Lock, "Saved passwords", c);
            let text = |ui: &mut Ui, text: &str, color| edit::note(ui, tr(ctx, text), 14., color);
            if let Some(removing) = list.removing {
                match removing {
                    Remove::One(i) => {
                        rtl::row(ui, |ui| ui.strong(tr(ctx, "Remove this password?")));
                        rtl::row(ui, |ui| {
                            ui.add(Label::new(&list.saved[i].archive).truncate());
                        });
                    }
                    Remove::All => {
                        rtl::row(ui, |ui| ui.strong(tr(ctx, "Remove all saved passwords?")));
                    }
                }
                text(ui, "You will need to type it again. Your archives stay as they are.", c.ink);
                action_row(ui, |ui| {
                    if ui.button(tr(ctx, "Remove")).clicked() {
                        remove = list.removing.take();
                    }
                    if ui.button(tr(ctx, "Cancel")).clicked() {
                        list.removing = None;
                    }
                });
                return;
            }
            text(
                ui,
                "QuarkFold tries these passwords before it asks. Windows protects them, but programs that you run can read them.",
                c.muted,
            );
            ui.add_space(6.);
            if list.saved.is_empty() && list.failed.is_none() {
                text(ui, "No saved passwords.", c.ink);
            } else if !list.saved.is_empty() {
                outcome::list(ui, c, |ui| {
                    ScrollArea::vertical().max_height(190.).show_rows(
                        ui,
                        42.,
                        list.saved.len(),
                        |ui, range| {
                            for i in range {
                                if saved_row(ui, &list.saved[i], c) {
                                    list.removing = Some(Remove::One(i));
                                }
                            }
                        },
                    );
                });
            }
            if let Some(failed) = list.failed {
                ui.add_space(4.);
                text(ui, failed, c.amber);
            }
            action_row(ui, |ui| {
                close = primary(ui, "Close");
                if !list.saved.is_empty() && ui.button(tr(ctx, "Remove all")).clicked() {
                    list.removing = Some(Remove::All);
                }
            });
        });
        if let Some(remove) = remove {
            self.remove_saved(&mut list, remove);
        }
        if response.should_close() && list.removing.take().is_none() {
            close = true;
        }
        if !close {
            self.vault.list = Some(list);
        }
    }

    #[cfg(test)]
    pub(super) fn forget_passwords(&mut self) {
        self.vault.passwords = Passwords::default();
    }

    #[cfg(test)]
    fn remove_one(&mut self, at: usize) {
        let mut list = self.vault.list.take().unwrap();
        self.remove_saved(&mut list, Remove::One(at));
        self.vault.list = Some(list);
    }

    fn remove_saved(&mut self, list: &mut List, remove: Remove) {
        let Vault {
            passwords, refused, ..
        } = &mut self.vault;
        list.failed = None;
        let mut at = 0..;
        list.saved.retain(|saved| {
            let at = at.next();
            if matches!(remove, Remove::One(chosen) if at != Some(chosen)) {
                return true;
            }
            let stays = passwords.remove(saved).is_err();
            if stays {
                list.failed = Some("Windows could not remove a password.");
            } else {
                refused.retain(|(_, no)| *no != saved.password);
            }
            stays
        });
        self.vault.any = Some(!list.saved.is_empty());
    }
}

/// Returns whether Remove was pressed. The password itself is never shown.
fn saved_row(ui: &mut Ui, saved: &Saved, c: Palette) -> bool {
    let ctx = ui.ctx().clone();
    let size = vec2(ui.available_width(), 42.);
    ui.allocate_ui_with_layout(size, rtl::trailing(&ctx), |ui| {
        let remove = ui.button(tr(&ctx, "Remove")).clicked();
        ui.vertical(|ui| {
            rtl::row(ui, |ui| {
                ui.add(Label::new(RichText::new(&saved.archive).strong()).truncate())
                    .on_hover_text(&saved.archive);
            });
            rtl::row(ui, |ui| {
                let days = [day(saved.saved), day(saved.used)];
                let dates =
                    locale::render(&ctx, "Saved {0}   ·   Last used {1}", &[&days[0], &days[1]]);
                ui.label(RichText::new(dates).size(13.).color(c.muted));
            });
        });
        remove
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::super::secret_tests::{
        PASSWORD, TINY, ZIPCRYPTO, click, enter, finish, frame, locked, press, settled, shown,
    };
    use super::*;
    use crate::vault::tests::Memory;
    use quarkfold_engine::{Edits, create, list};

    /// An app that uses this stand-in for the store of Windows.
    fn start(ctx: &Context, store: &Memory) -> App {
        let mut app = App::with_args(ctx, std::iter::empty());
        app.vault.passwords = Passwords::with_store(Box::new(store.clone()));
        app
    }

    fn knows(app: &mut App, passwords: &[&str]) {
        for password in passwords {
            let password = Zeroizing::new((*password).to_owned());
            app.password_worked(Path::new("earlier.zip"), &password, true);
        }
    }

    fn pack(dir: &Path, name: &str, password: &str) -> anyhow::Result<PathBuf> {
        let file = dir.join("private.txt");
        fs::write(&file, name)?;
        let archive = dir.join(name);
        let job = if password.is_empty() {
            Job::default()
        } else {
            locked(password)
        };
        create(&archive, &[file], &job)?;
        Ok(archive)
    }

    fn run(app: &mut App, ctx: &Context, task: Task) {
        app.start(ctx, task);
        finish(app, ctx);
    }

    /// Go on until the first try has started.
    fn trying(app: &mut App, ctx: &Context) {
        while !app.vault.is_open() {
            assert!(app.running.is_some(), "nothing is tried");
            app.poll(ctx);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn tick(app: &mut App, ctx: &Context) {
        click(app, ctx, "Remember on this PC");
        assert!(app.password_prompt.as_ref().unwrap().saves());
    }

    /// Let the check in the background end.
    fn checked(app: &mut App, ctx: &Context) {
        let limit = std::time::Instant::now() + Duration::from_secs(60);
        while app.vault.checking.is_some() {
            assert!(std::time::Instant::now() < limit, "the check did not end");
            frame(app, ctx, vec![]);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_password_that_worked_opens_the_next_archive_without_a_question() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        let first = pack(dir.path(), "a.7z", "one")?;
        run(&mut app, &ctx, Task::Open(first));
        // Nothing was tried, so nothing is said about it.
        assert!(!shown(&settled(&mut app, &ctx), "Remembered passwords"));
        enter(&mut app, &ctx, "one");
        for name in ["b.7z", "b.zip", "b.qfold"] {
            let next = pack(dir.path(), name, "one")?;
            run(&mut app, &ctx, Task::Open(next.clone()));
            assert!(app.password_prompt.is_none(), "{name}");
            assert_eq!(app.archive, Some(next.clone()));
            run(&mut app, &ctx, Task::Test(next));
            assert!(app.password_prompt.is_none(), "{name}");
            assert!(app.passed.take().is_some() && app.secret.is_some());
        }
        for (count, name) in [("1", "two"), ("2", "three")] {
            let other = pack(dir.path(), &format!("{name}.7z"), name)?;
            run(&mut app, &ctx, Task::Open(other));
            let text = format!("Remembered passwords tried: {count}. None of them fits.");
            assert!(shown(&settled(&mut app, &ctx), &text), "{name}");
            enter(&mut app, &ctx, "wrong");
            assert!(!shown(&settled(&mut app, &ctx), "Remembered passwords"));
            enter(&mut app, &ctx, name);
            assert!(app.password_prompt.is_none() && app.error.is_none());
        }
        assert_eq!(app.vault.session(), ["three", "two", "one"]);
        app.shutdown();
        assert!(app.vault.session().is_empty());
        Ok(())
    }

    #[test]
    fn a_protected_rar_is_tried_too() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/rar-reader/tests/fixtures/quarkfold");
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &["abc", "abd"]);
        for name in ["locked.rar", "locked-names.rar", "locked-split.part1.rar"] {
            run(&mut app, &ctx, Task::Test(folder.join(name)));
            assert!(app.password_prompt.is_none(), "{name}: {:?}", app.error);
            assert!(app.passed.take().is_some(), "{name}");
        }
    }

    #[test]
    fn trying_can_be_stopped_to_type_or_to_cancel() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.7z", "another")?;
        let before = fs::read(&archive)?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &["one", "two", "three"]);
        for (button, late) in [
            ("Type a password", false),
            ("Cancel", false),
            ("Cancel", true),
        ] {
            app.start(&ctx, Task::Extract(archive.clone(), dir.path().join("out")));
            trying(&mut app, &ctx);
            // Hold the end of this try back, so that the button is there.
            let (_hold, silent) = mpsc::channel();
            let trial = app.running.as_mut().unwrap();
            let answer = std::mem::replace(&mut trial.rx, silent);
            // Also a try that ends before the click.
            while late && Arc::strong_count(&app.running.as_ref().unwrap().job) > 1 {
                std::thread::sleep(Duration::from_millis(1));
            }
            let output = settled(&mut app, &ctx);
            visible_label(&output, "Trying remembered password");
            visible_label(&output, "1 of 3");
            press(&mut app, &ctx, button);
            app.running.as_mut().unwrap().rx = answer;
            finish(&mut app, &ctx);
            assert!(!app.vault.is_open() && app.error.is_none());
            if button == "Cancel" {
                assert!(app.password_prompt.is_none());
                assert_eq!(app.message, "Cancelled");
            } else {
                let text = "Remembered passwords tried: 1.";
                assert!(shown(&settled(&mut app, &ctx), text));
                app.password_prompt = None;
            }
        }
        assert_eq!(fs::read(&archive)?, before);
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);
        assert_eq!(app.vault.session(), ["three", "two", "one"]);
        Ok(())
    }

    #[test]
    fn a_password_that_only_passes_the_short_check_is_not_used() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("old.zip");
        fs::write(&archive, ZIPCRYPTO)?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &["typo 7"]);
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.error.is_none(), "{:?}", app.error);
        assert!(app.password_prompt.take().is_some());
        knows(&mut app, &[PASSWORD]);
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.passed.take().is_some());

        // Three bytes prove too little. Reading may try, but nothing is written.
        fs::write(&archive, TINY)?;
        app.vault.passwords = Passwords::default();
        knows(&mut app, &[PASSWORD]);
        let copy = dir.path().join("copy.zip");
        let edits = Edits {
            rename: vec![("private.txt".into(), "new.txt".into())],
            ..Edits::default()
        };
        run(
            &mut app,
            &ctx,
            Task::Edit(archive.clone(), copy.clone(), edits),
        );
        assert!(!copy.exists());
        assert!(!shown(&settled(&mut app, &ctx), "None of them fits"));
        assert!(app.password_prompt.take().is_some());
        run(&mut app, &ctx, Task::Test(archive));
        assert!(app.passed.take().is_some() && app.password_prompt.is_none());

        // If such a try fails, the user is asked at once the next time.
        let (file, plain) = (dir.path().join("plain.txt"), dir.path().join("plain.zip"));
        fs::write(&file, "damaged below")?;
        create(&plain, &[file], &Job::default())?;
        let mut plain = fs::read(plain)?;
        let data = 30 + "plain.txt".len() + usize::from(plain[28]);
        plain[data] ^= 0x55;
        let archive = dir.path().join("both.zip");
        fs::write(&archive, joined(TINY, &plain))?;
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.error.take().is_some() && app.password_prompt.is_none());
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.password_prompt.is_some() && app.error.is_none());
        assert!(!shown(&settled(&mut app, &ctx), "None of them fits"));
        Ok(())
    }

    /// One ZIP from two that each hold one file.
    fn joined(first: &[u8], second: &[u8]) -> Vec<u8> {
        let number = |data: &[u8], at: usize| {
            u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize
        };
        let split = |data: &[u8]| {
            let end = data.len() - 22;
            let start = number(data, end + 16);
            (data[..start].to_vec(), data[start..end].to_vec())
        };
        let ((mut zip, list), (local, mut entry)) = (split(first), split(second));
        let (offset, start) = (zip.len() as u32, zip.len() + local.len());
        entry[42..46].copy_from_slice(&offset.to_le_bytes());
        zip.extend([local, list, entry].concat());
        let size = (zip.len() - start) as u32;
        zip.extend(b"PK\x05\x06\0\0\0\0\x02\0\x02\0");
        zip.extend([size, start as u32].map(u32::to_le_bytes).concat());
        zip.extend([0, 0]);
        zip
    }

    /// An old ZIP whose first file is empty, so that every password that passes
    /// the short check is likely. The second file shows which one is right.
    fn unclear(dir: &Path) -> anyhow::Result<PathBuf> {
        let mut empty = TINY[..53].to_vec();
        empty.extend(&TINY[56..]);
        let list = empty.len() - 22 - 57;
        // Sizes, checksum and its part in the encrypted start.
        for at in [14, list + 16] {
            empty[at..at + 12].copy_from_slice(&[0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0]);
        }
        empty[52] ^= TINY[17];
        let end = empty.len() - 6;
        empty[end] -= 3;
        for at in [30, list + 46] {
            empty[at..at + 7].copy_from_slice(b"another");
        }
        let path = dir.join("unclear.zip");
        fs::write(&path, joined(&empty, TINY))?;
        Ok(path)
    }

    /// Wrong passwords that are likely for this archive.
    fn wrong(archive: &Path, count: usize) -> Vec<String> {
        let likely = |guess: &String| {
            matches!(
                unlocks(archive, guess, &Job::default()),
                Ok(Unlocks::Likely)
            )
        };
        let guesses = (0..9999).map(|i| format!("typo {i}"));
        let found = guesses.filter(likely).take(count).collect::<Vec<_>>();
        assert_eq!(found.len(), count);
        found
    }

    #[test]
    fn all_likely_passwords_are_tried_before_the_question() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = unclear(dir.path())?;
        let wrong = wrong(&archive, 2);
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &[PASSWORD, &wrong[0], &wrong[1]]);
        let out = dir.path().join("out");
        run(&mut app, &ctx, Task::Extract(archive.clone(), out.clone()));
        assert!(app.password_prompt.is_none(), "{:?}", app.message);
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(fs::read(out.join("private.txt"))?.len(), 3);
        assert_eq!(app.vault.session()[0], PASSWORD);

        // Each one was really refused, so none fits.
        let mut bytes = fs::read(&archive)?;
        let second = bytes.windows(4).rposition(|part| part == b"PK\x03\x04");
        bytes[second.unwrap() + 30 + 11 + 11] ^= 1;
        fs::write(&archive, bytes)?;
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &[&wrong[0], &wrong[1]]);
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.error.is_none(), "{:?}", app.error);
        let text = "Remembered passwords tried: 2. None of them fits.";
        assert!(shown(&settled(&mut app, &ctx), text));
        app.password_prompt = None;
        // The next time only another one is tried.
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(!shown(&settled(&mut app, &ctx), "Remembered passwords"));
        assert!(app.password_prompt.take().is_some());
        knows(&mut app, &["another"]);
        run(&mut app, &ctx, Task::Test(archive));
        let text = "Remembered passwords tried: 1.";
        assert!(shown(&settled(&mut app, &ctx), text));
        Ok(())
    }

    #[test]
    fn typing_instead_stops_likely_tries_too() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = unclear(dir.path())?;
        let wrong = wrong(&archive, 2);
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &[PASSWORD, &wrong[0], &wrong[1]]);
        for reading in [false, true] {
            app.start(&ctx, Task::Extract(archive.clone(), dir.path().join("out")));
            trying(&mut app, &ctx);
            while app.vault.waiting.as_ref().unwrap().reading != reading {
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(1));
            }
            let (_hold, silent) = mpsc::channel();
            let trial = app.running.as_mut().unwrap();
            let answer = std::mem::replace(&mut trial.rx, silent);
            visible_label(&settled(&mut app, &ctx), "1 of 3");
            press(&mut app, &ctx, "Type a password");
            let trial = app.running.as_mut().unwrap();
            // It could take as long as the extraction.
            let cancelled = trial
                .job
                .cancelled
                .load(std::sync::atomic::Ordering::Relaxed);
            assert_eq!(cancelled, reading);
            trial.rx = answer;
            while app.vault.is_open() {
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(app.running.is_none() && app.error.is_none());
            assert!(app.password_prompt.is_some());
            assert!(!shown(&settled(&mut app, &ctx), "Remembered passwords"));
            app.password_prompt = None;
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn a_paused_try_goes_on_when_the_user_wants_to_type() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.7z", "another")?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &["one", "two"]);
        app.start(&ctx, Task::Test(archive));
        trying(&mut app, &ctx);
        let (_hold, silent) = mpsc::channel();
        let trial = app.running.as_mut().unwrap();
        let answer = std::mem::replace(&mut trial.rx, silent);
        trial.toggle_pause();
        press(&mut app, &ctx, "Type a password");
        let trial = app.running.as_mut().unwrap();
        let paused = trial.job.is_paused();
        // Do not leave the thread waiting if this fails.
        trial.job.resume();
        assert!(!paused);
        trial.rx = answer;
        finish(&mut app, &ctx);
        assert!(app.password_prompt.is_some());
        Ok(())
    }

    #[test]
    fn a_likely_password_is_used_again_unless_the_archive_refused_it() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = unclear(dir.path())?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        knows(&mut app, &[PASSWORD]);
        let full = || io::Error::from(io::ErrorKind::StorageFull);
        for (error, cancel) in [(io::Error::other("Cancelled"), true), (full(), false)] {
            app.start(&ctx, Task::Test(archive.clone()));
            while app.vault.handed.is_none() {
                assert!(app.running.is_some(), "it is not used");
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(1));
            }
            let (end, answer) = mpsc::channel();
            let task = app.running.as_mut().unwrap();
            task.rx = answer;
            if cancel {
                task.job.cancel();
            }
            assert!(end.send(Err(error.into())).is_ok());
            app.poll(&ctx);
            assert!(app.running.is_none() && app.password_prompt.is_none());
            // The end is still that of the task.
            assert_eq!(app.error.take().is_some(), !cancel);
            assert_eq!(app.message == "Cancelled", cancel);
        }
        run(&mut app, &ctx, Task::Test(archive));
        assert!(app.passed.is_some() && app.password_prompt.is_none());
        Ok(())
    }

    #[test]
    fn a_password_saved_in_another_window_gets_into_the_list() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        assert!(!shown(&settled(&mut app, &ctx), "Saved passwords"));
        assert_eq!(app.vault.any, Some(false));
        let other = Passwords::with_store(Box::new(store.clone()));
        other.save("a.zip", &Zeroizing::new("one".into()))?;
        let next = pack(dir.path(), "b.7z", "one")?;
        run(&mut app, &ctx, Task::Open(next.clone()));
        assert!(app.archive.is_some() && app.password_prompt.is_none());
        assert_eq!(app.vault.any, Some(true));

        // Removing it leaves no copy behind.
        let secret = Zeroizing::new("one".to_owned());
        app.vault.refused.push((next, secret));
        let saved = app.vault.passwords.saved()?;
        app.vault.list = Some(List {
            saved,
            removing: None,
            failed: None,
        });
        app.remove_one(0);
        assert!(app.vault.refused.is_empty() && store.entries.borrow().is_empty());
        Ok(())
    }

    #[test]
    fn a_zip_with_two_passwords_asks_instead_of_trying_forever() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = start(&ctx, &Memory::default());
        let mut parts = Vec::new();
        for (name, text) in [("small.txt", "small".into()), ("large.txt", "x".repeat(99))] {
            let file = dir.path().join(name);
            fs::write(&file, text)?;
            let part = dir.path().join(name).with_extension("zip");
            create(&part, &[file], &locked(name))?;
            parts.push(fs::read(part)?);
        }
        let archive = dir.path().join("both.zip");
        fs::write(&archive, joined(&parts[0], &parts[1]))?;
        assert_eq!(list(&archive, &Job::default())?.len(), 2);
        knows(&mut app, &["small.txt"]);
        run(&mut app, &ctx, Task::Test(archive.clone()));
        assert!(app.passed.is_none() && app.error.is_none());
        assert!(app.password_prompt.is_some());
        assert!(!shown(&settled(&mut app, &ctx), "Incorrect password"));
        Ok(())
    }

    #[test]
    fn a_ticked_password_is_saved_once_it_has_worked() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        assert!(!shown(&settled(&mut app, &ctx), "Saved passwords"));
        let archive = pack(dir.path(), "first.7z", "one")?;
        run(&mut app, &ctx, Task::Open(archive.clone()));
        assert!(!app.password_prompt.as_ref().unwrap().saves());
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, "wrong");
        checked(&mut app, &ctx);
        assert!(store.entries.borrow().is_empty());
        // Off again for the next try. Without it nothing is saved.
        assert!(!app.password_prompt.as_ref().unwrap().saves());
        enter(&mut app, &ctx, "one");
        checked(&mut app, &ctx);
        assert!(app.archive.is_some() && store.entries.borrow().is_empty());

        // Opening proves nothing for a ZIP, a test does.
        for (name, password) in [("second.7z", "two"), ("third.zip", "three")] {
            let archive = pack(dir.path(), name, password)?;
            let task = if name.ends_with("zip") {
                Task::Test(archive)
            } else {
                Task::Open(archive)
            };
            run(&mut app, &ctx, task);
            tick(&mut app, &ctx);
            enter(&mut app, &ctx, password);
            checked(&mut app, &ctx);
            app.passed = None;
        }
        assert_eq!(store.entries.borrow().len(), 2);

        // The next start of the app knows them, and nothing of this session.
        let mut app = start(&ctx, &store);
        run(&mut app, &ctx, Task::Open(archive));
        let text = "Remembered passwords tried: 2.";
        assert!(shown(&settled(&mut app, &ctx), text));
        app.password_prompt = None;
        let later = pack(dir.path(), "later.7z", "two")?;
        run(&mut app, &ctx, Task::Open(later));
        assert!(app.password_prompt.is_none() && app.archive.is_some());

        // The side panel is longer than this window.
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., -300.),
            modifiers: Modifiers::NONE,
        };
        frame(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(pos2(100., 300.)), wheel],
        );
        for _ in 0..20 {
            settled(&mut app, &ctx);
        }
        click(&mut app, &ctx, "Saved passwords");
        let output = settled(&mut app, &ctx);
        for name in ["later.7z", "third.zip", "Last used"] {
            assert!(shown(&output, name), "{name}");
        }
        assert!(!shown(&output, "second.7z"));
        assert!(!shown(&output, "two") && !shown(&output, "three"));
        // Leaving the question removes nothing.
        click(&mut app, &ctx, "Remove all");
        click(&mut app, &ctx, "Cancel");
        assert_eq!(store.entries.borrow().len(), 2);
        store.broken.set(true);
        click(&mut app, &ctx, "Remove all");
        click(&mut app, &ctx, "Remove");
        let output = settled(&mut app, &ctx);
        visible_label(&output, "Windows could not remove a password.");
        assert!(shown(&output, "later.7z"));
        store.broken.set(false);
        app.remove_one(0);
        assert_eq!(store.entries.borrow().len(), 1);
        click(&mut app, &ctx, "Remove all");
        click(&mut app, &ctx, "Remove");
        assert!(store.entries.borrow().is_empty());
        visible_label(&settled(&mut app, &ctx), "No saved passwords.");
        click(&mut app, &ctx, "Close");
        assert!(!shown(&settled(&mut app, &ctx), "Saved passwords"));
        Ok(())
    }

    #[test]
    fn a_password_that_was_not_proven_or_not_stored_is_reported() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        let archive = pack(dir.path(), "a.7z", "one")?;
        store.broken.set(true);
        run(&mut app, &ctx, Task::Open(archive.clone()));
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, "one");
        checked(&mut app, &ctx);
        assert!(app.archive.is_some() && app.error.is_none());
        assert!(app.message.starts_with(REFUSED), "{}", app.message);
        store.broken.set(false);

        // An edit does not prove the password of an old ZIP.
        fs::write(dir.path().join("old.zip"), TINY)?;
        let typed = Zeroizing::new("typo 7".to_owned());
        let old = dir.path().join("old.zip");
        app.vault.typed(Some(&old), &typed, true);
        app.password_worked(&old, &typed, false);
        checked(&mut app, &ctx);
        assert!(app.message.starts_with(UNPROVEN), "{}", app.message);
        assert!(store.entries.borrow().is_empty());

        // It was typed for another archive or it is another password.
        app.vault.typed(Some(&old), &typed, true);
        app.password_worked(&archive, &typed, true);
        app.password_worked(&old, &Zeroizing::new("else".into()), true);
        app.password_worked(&old, &typed, true);
        assert!(store.entries.borrow().is_empty());
        Ok(())
    }

    #[test]
    fn an_empty_chosen_file_proves_no_password() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = unclear(dir.path())?;
        let wrong = wrong(&archive, 1);
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        let out = dir.path().join("out");
        let chosen = Task::ExtractSelected(archive, out.clone(), vec!["another.txt".into()]);
        run(&mut app, &ctx, chosen);
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, &wrong[0]);
        checked(&mut app, &ctx);
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(fs::read(out.join("another.txt"))?, b"");
        assert!(app.message.starts_with(UNPROVEN), "{}", app.message);
        assert!(store.entries.borrow().is_empty());
        Ok(())
    }

    #[test]
    fn a_batch_saves_and_uses_remembered_passwords() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        let archives = ["a.zip", "b.zip"].map(|name| pack(dir.path(), name, "one").unwrap());
        app.extract_here(&ctx, archives.to_vec());
        finish(&mut app, &ctx);
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, "one");
        assert!(app.password_prompt.is_none() && app.error.is_none());
        assert_eq!(store.entries.borrow().len(), 1);
        let count = || fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(count(), 5, "both files are there");

        let mut app = start(&ctx, &store);
        let next = pack(dir.path(), "c.zip", "one")?;
        app.extract_here(&ctx, vec![next]);
        finish(&mut app, &ctx);
        assert!(app.password_prompt.is_none() && app.error.is_none());
        assert_eq!(count(), 7);
        Ok(())
    }

    #[test]
    fn the_small_window_of_explorer_tries_saved_ones_and_reports_a_failure() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let small = |name: &str| {
            let archive = pack(dir.path(), name, "one").unwrap();
            let mut app = App::with_args(&ctx, ["--extract-here".into(), archive].into_iter());
            app.vault.passwords = Passwords::with_store(Box::new(store.clone()));
            app
        };
        let draw = |app: &mut App| {
            let input = || RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SMALL)),
                ..Default::default()
            };
            for _ in 0..3 {
                let _ = ctx.run(input(), |ctx| assert!(app.small_window(ctx)));
            }
            ctx.run(input(), |ctx| assert!(app.small_window(ctx)))
        };
        // Saved by the main window. What was only typed there is not known here.
        let known = Passwords::with_store(Box::new(store.clone()));
        known.save("other.zip", &Zeroizing::new("else".into()))?;
        let mut app = small("a.zip");
        trying(&mut app, &ctx);
        let (_hold, silent) = mpsc::channel();
        let answer = std::mem::replace(&mut app.running.as_mut().unwrap().rx, silent);
        visible_label(&draw(&mut app), "Type a password");
        app.running.as_mut().unwrap().rx = answer;
        finish(&mut app, &ctx);
        assert!(shown(&draw(&mut app), "Remembered passwords tried: 1."));

        store.broken.set(true);
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, "one");
        assert_eq!(app.error.as_deref(), Some(REFUSED));
        assert!(shown(&draw(&mut app), REFUSED), "there is no status line");
        assert_eq!(fs::read_dir(dir.path())?.count(), 3);
        Ok(())
    }

    #[test]
    fn nothing_new_or_unprotected_gets_a_remembered_password() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        knows(&mut app, &["one"]);
        app.vault
            .passwords
            .save("x.zip", &Zeroizing::new("two".into()))?;
        for ext in ["qfold", "7z", "zip"] {
            let plain = pack(dir.path(), &format!("plain.{ext}"), "")?;
            let copy = dir.path().join(format!("copy.{ext}"));
            let edits = Edits {
                rename: vec![("private.txt".into(), "new.txt".into())],
                ..Edits::default()
            };
            run(&mut app, &ctx, Task::Edit(plain, copy.clone(), edits));
            quarkfold_engine::test(&copy, &Job::default())?;

            app.protect = true;
            app.format = Format::detect(&copy).ok();
            let new = dir.path().join(format!("new.{ext}"));
            let file = dir.path().join("private.txt");
            run(&mut app, &ctx, Task::Create(vec![file], new.clone()));
            assert!(app.password_prompt.take().is_some() && !new.exists());
            assert!(!app.vault.is_open());
            app.protect = false;
        }
        Ok(())
    }

    #[test]
    fn no_password_or_archive_name_leaves_a_trace() -> anyhow::Result<()> {
        const TEST: &str = "secret-of-the-test";
        let dir = tempfile::tempdir()?;
        let store = Memory::default();
        let ctx = Context::default();
        let mut app = start(&ctx, &store);
        let archive = pack(dir.path(), "traceable.zip", TEST)?;
        run(&mut app, &ctx, Task::Test(archive.clone()));
        tick(&mut app, &ctx);
        enter(&mut app, &ctx, TEST);
        assert!(app.passed.take().is_some());
        for (name, data) in store.entries.borrow().iter() {
            assert!(!name.contains(TEST) && !name.contains("traceable"));
            assert!(String::from_utf8_lossy(data).contains(TEST));
        }
        // Damage every byte of the contents, so that all tasks complain.
        let mut bytes = fs::read(&archive)?;
        for byte in &mut bytes[60..75] {
            *byte ^= 0x55;
        }
        fs::write(&archive, bytes)?;
        let mut texts = Vec::new();
        for task in [
            Task::Test(archive.clone()),
            Task::Extract(archive.clone(), dir.path().join("out")),
        ] {
            run(&mut app, &ctx, task);
            texts.extend(app.error.take());
            texts.push(app.message.clone());
            let output = settled(&mut app, &ctx);
            texts.extend(output.shapes.iter().filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            }));
            app.password_prompt = None;
        }
        assert!(texts.iter().all(|text| !text.contains(TEST)), "{texts:?}");
        // The app keeps only the place of its window, and no file beside the archive.
        assert!(!eframe::App::persist_egui_memory(&app));
        let files = fs::read_dir(dir.path())?.collect::<Result<Vec<_>, _>>()?;
        for file in &files {
            let data = fs::read(file.path())?;
            assert!(!data.windows(TEST.len()).any(|part| part == TEST.as_bytes()));
        }
        assert_eq!(files.len(), 2);
        Ok(())
    }
}
