use super::*;
use zeroize::Zeroizing;

const SECRET: &str = "archive-password";
const CONFIRM: &str = "archive-confirm-password";

pub(crate) struct PasswordPrompt {
    task: Task,
    job: Job,
    value: Zeroizing<String>,
    /// What the job got, until the open archive takes it over.
    entered: Zeroizing<String>,
    confirmation: Zeroizing<String>,
    error: Option<&'static str>,
    focus: bool,
}

impl PasswordPrompt {
    pub(crate) fn new(task: Task, job: Job, retry: bool) -> Self {
        Self {
            task,
            job,
            value: Zeroizing::default(),
            entered: Zeroizing::default(),
            confirmation: Zeroizing::default(),
            error: retry.then_some("Incorrect password or damaged archive. Try again."),
            focus: true,
        }
    }

    fn apply(&mut self) -> Result<(), &'static str> {
        if self.value.is_empty() {
            return Err("Enter a password.");
        }
        if matches!(self.task, Task::Create(..)) && self.value != self.confirmation {
            return Err("The passwords do not match.");
        }
        self.entered.clone_from(&self.value);
        self.job
            .set_password(std::mem::take(&mut *self.value))
            .map_err(|_| "Could not set the password. Try again.")?;
        Ok(())
    }

    /// `kept`: the password stays in memory while the archive is open.
    fn show(&mut self, ctx: &Context, c: Palette, kept: bool) -> Decision {
        let (path, action) = match &self.task {
            Task::Create(_, path) => (path, "Create encrypted archive"),
            Task::Extract(path, _) => (path, "Extract archive"),
            Task::ExtractSelected(path, ..) => (path, "Extract selected items"),
            Task::Open(path) => (path, "Open archive"),
            Task::OpenMember(member) => (&member.archive, "Open file"),
            Task::Test(path) => (path, "Test archive"),
            Task::Edit(path, ..) => (path, "Save"),
            Task::Module(work) => (&work.archive, work.action),
            _ => return Decision::Cancel,
        };
        let (decline, note) = match &self.task {
            Task::Module(work) => (work.decline, work.note),
            _ => (None, None),
        };
        let creating = matches!(self.task, Task::Create(..));
        let mut submit = false;
        let mut declined = false;
        let mut cancel = false;
        let response = dialog(ctx, "archive-password-prompt", c).show(ctx, |ui| {
            ui.set_width(454.);
            dialog_title(ui, Icon::Lock, if creating {"Set a password"} else {"Password required"}, c);
            selection(ui, std::slice::from_ref(path), c);
            // Some encrypted ZIPs expose their names and only ask for a
            // password during extraction. Explain the copy before submission.
            if let Task::OpenMember(member) = &self.task {
                if !member.confirmed {
                    member_notice(ui, member, c);
                }
                ui.colored_label(c.amber, tr(ui.ctx(), "Saves a temporary copy without password protection."));
            }
            let warning = match &self.task {
                Task::Edit(path, ..) => {
                    edit::editable(path).map(|format| edit::protected_notice(format, true))
                }
                Task::Module(work) => work.warning,
                _ => None,
            };
            if let Some(warning) = warning {
                edit::note(ui, tr(ui.ctx(), warning), 14., c.amber);
                ui.add_space(6.);
            }
            if creating {
                match Format::detect(path) {
                    Ok(Format::Zip) => {
                        ui.colored_label(c.amber, tr(ui.ctx(),"ZIP encrypts file contents. File names remain visible."));
                    }
                    Ok(Format::Seven) => {
                        ui.label(tr(ui.ctx(),"7Z encrypts file names and contents."));
                    }
                    Ok(Format::Qf) => {
                        ui.label(tr(ui.ctx(),"File names and contents are encrypted. Requires QuarkFold 0.5.0 or later."));
                    }
                    _ => {
                        cancel = true;
                        return;
                    }
                }
                ui.add_space(6.);
            }
            ui.label(tr(ui.ctx(),"Password"));
            let first = password_field(ui, SECRET, &mut self.value);
            if std::mem::take(&mut self.focus) {
                first.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let mut changed = first.changed();
            if creating {
                ui.label(tr(ui.ctx(),"Confirm password"));
                let second = password_field(ui, CONFIRM, &mut self.confirmation);
                changed |= second.changed();
                if enter && first.lost_focus() {
                    second.request_focus();
                } else {
                    submit = enter && second.lost_focus();
                }
            } else {
                submit = enter && first.lost_focus();
            }
            if changed {
                self.error = None;
            }
            ui.add_space(6.);
            if let Some(message) = self.error {
                ui.colored_label(c.amber,tr(ui.ctx(),message));
            } else {
                let note = if creating {
                    "Keep your password safe. QuarkFold cannot recover it."
                } else if let Some(note) = note {
                    note
                } else if kept {
                    "QuarkFold keeps this password in memory until you leave the archive."
                } else {
                    "QuarkFold uses this password only for this operation."
                };
                let note = rtl::wrap(ui, tr(ui.ctx(), note), FontId::proportional(13.));
                ui.label(RichText::new(note).size(13.).color(c.muted));
            }
            action_row(ui, |ui| {
                submit |= primary(ui, action);
                if let Some(text) = decline {
                    declined = ui.button(tr(ui.ctx(), text)).clicked();
                }
                cancel = ui.button(tr(ui.ctx(), "Cancel")).clicked();
            });
        });
        if declined {
            Decision::Decline
        } else if cancel || response.should_close() {
            Decision::Cancel
        } else if submit {
            match self.apply() {
                Ok(()) => Decision::Start,
                Err(reason) => {
                    self.error = Some(reason);
                    self.focus = true;
                    Decision::Wait
                }
            }
        } else {
            Decision::Wait
        }
    }
}

enum Decision {
    Wait,
    Cancel,
    Decline,
    Start,
}

fn password_field(ui: &mut Ui, salt: &'static str, text: &mut String) -> Response {
    let mut output = TextEdit::singleline(text)
        .id(Id::new(salt))
        .password(true)
        .desired_width(f32::INFINITY)
        .show(ui);
    // Masking prevents copy and rendering of the secret, but egui also keeps
    // a separate undo history in its widget state. Don't retain those copies.
    output.state.clear_undoer();
    output.response
}

impl App {
    pub(super) fn password_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(mut prompt) = self.password_prompt.take() else {
            return;
        };
        let kept = matches!(prompt.task, Task::Open(_))
            || (prompt.task.reads().is_some() && prompt.task.reads() == self.archive.as_deref());
        match prompt.show(ctx, c, kept) {
            Decision::Wait => {
                self.password_prompt = Some(prompt);
                return;
            }
            end @ (Decision::Cancel | Decision::Decline) => {
                if self.queue.prompting {
                    self.queue.cancel_prompt(prompt.task);
                    ctx.request_repaint();
                } else {
                    let stopped = match &prompt.task {
                        Task::Module(work) => work.stopped,
                        Task::Edit(..) => Self::edit_stopped,
                        _ => Self::report_stopped,
                    };
                    // Beside a way to go on without the password, leaving means
                    // to stop everything.
                    let go_on =
                        matches!(&prompt.task, Task::Module(work) if work.decline.is_some());
                    let reason = match end {
                        Decision::Cancel if go_on => Stopped::Cancelled,
                        _ => Stopped::NoPassword,
                    };
                    stopped(self, ctx, reason);
                }
            }
            Decision::Start => {
                if let Task::Module(work) = &prompt.task
                    && let Some(entered) = work.entered
                {
                    entered(self, prompt.entered.clone());
                }
                let mut run = Running::start(ctx, prompt.task, prompt.job);
                run.password = run.reads.is_some().then_some(prompt.entered);
                if std::mem::take(&mut self.queue.prompting) {
                    self.queue.active = Some(run);
                } else {
                    self.running = Some(run);
                }
            }
        }
        for salt in [SECRET, CONFIRM] {
            let id = Id::new(salt);
            ctx.memory_mut(|m| m.surrender_focus(id));
            TextEdit::store_state(ctx, id, Default::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(ctx: &Context) -> App {
        App::with_args(
            ctx,
            std::iter::once(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
        )
    }

    #[test]
    fn protected_create_waits_for_confirmation_and_disallows_fallback() {
        let ctx = Context::default();
        let mut app = app(&ctx);
        app.format = Some(Format::Qf);
        app.protect = true;
        app.thorough = true;
        app.start(&ctx, Task::Create(vec![], "backup.qfold".into()));
        assert!(app.running.is_none());
        let mut prompt = app.password_prompt.take().unwrap();
        assert_eq!(
            prompt.job.options.qfold_mode,
            quarkfold_engine::QfoldMode::Auto
        );
        assert!(prompt.job.options.thorough);
        assert!(prompt.apply().is_err());
        prompt.value.push_str("sample password");
        prompt.confirmation.push_str("different password");
        assert!(prompt.apply().is_err());
        assert!(!prompt.job.has_password());
        prompt.confirmation.clone_from(&prompt.value);
        prompt.apply().unwrap();
        assert!(prompt.job.has_password());
        assert!(prompt.value.is_empty());
        app.format = Some(Format::Tar);
        app.start(&ctx, Task::Create(vec![], "backup.tar".into()));
        assert!(app.error.is_some() && app.running.is_none());
        app.start(&ctx, Task::Bench(vec![]));
        assert!(app.running.is_none());
    }

    #[test]
    fn encrypted_zip_extraction_retries_the_selected_destination() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let input = temp.path().join("sample.txt");
        let output = temp.path().join("new output");
        let archive = temp.path().join("protected.zip");
        fs::write(&input, b"sample")?;
        let mut create = Job::default();
        create.set_password("sample password".to_owned())?;
        quarkfold_engine::create(&archive, &[input], &create)?;
        let ctx = Context::default();
        let task = Task::Extract(archive, output.clone());
        let first = Running::start(&ctx, task, Job::default());
        let Done::PasswordNeeded(task, false) =
            first.rx.recv_timeout(Duration::from_secs(20))??
        else {
            panic!("Expected password prompt before extraction");
        };
        assert!(!output.exists());
        let mut wrong = Job::default();
        wrong.set_password("wrong password".to_owned())?;
        let attempt = Running::start(&ctx, task, wrong);
        let Done::PasswordNeeded(task, true) =
            attempt.rx.recv_timeout(Duration::from_secs(20))??
        else {
            panic!("Expected a retry after an incorrect password");
        };
        assert!(!output.exists());
        let mut prompt = PasswordPrompt::new(task, Job::default(), true);
        assert!(prompt.value.is_empty() && !prompt.job.has_password());
        prompt.value.push_str("sample password");
        prompt.apply().unwrap();
        let retry = Running::start(&ctx, prompt.task, prompt.job);
        let Done::Extracted(dest, _) = retry.rx.recv_timeout(Duration::from_secs(20))?? else {
            panic!("Expected extraction to finish");
        };
        assert_eq!(dest, output);
        assert_eq!(fs::read(output.join("sample.txt"))?, b"sample");
        Ok(())
    }

    #[test]
    fn password_prompt_masks_values_and_fits_the_minimum_window() {
        let ctx = Context::default();
        let mut app = app(&ctx);
        app.format = Some(Format::Zip);
        app.protect = true;
        app.start(&ctx, Task::Create(vec![], "example.zip".into()));
        let prompt = app.password_prompt.as_mut().unwrap();
        prompt.value.push_str("sample password");
        prompt.confirmation.push_str("sample password");
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(830., 480.));
        let mut render = || {
            ctx.run(
                RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| app.dialogs(ctx),
            )
        };
        let _ = render();
        let _ = render();
        let output = render();
        let mut can_create = false;
        for shape in output.shapes {
            if let Shape::Text(text) = shape.shape {
                assert!(!text.galley.text().contains("sample password"));
                if text.galley.text() == "Create encrypted archive" {
                    can_create = viewport.contains(text.pos)
                        && viewport.contains(text.pos + text.galley.size());
                }
            }
        }
        assert!(can_create);
    }
}
