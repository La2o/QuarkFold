//! Remembered passwords: trying them before a question, and their list.
use super::*;

#[derive(Default)]
pub(crate) struct Vault {}

impl Vault {
    pub(crate) fn is_open(&self) -> bool {
        false
    }

    /// The app closes. Forget what is only in memory.
    pub(super) fn close(&mut self) {
        *self = Self::default();
    }
}

impl App {
    /// An archive needs a password and the present one of the open archive did
    /// not help. Returns the task if the user has to be asked. Otherwise it waits
    /// here until the remembered passwords were tried. Never called for a new
    /// archive. `retry`: a password was refused.
    pub(crate) fn find_password(
        &mut self,
        _: &Context,
        task: Task,
        job: Job,
        _retry: bool,
    ) -> Option<(Task, Job)> {
        Some((task, job))
    }

    /// A task with this password succeeded. `proven`: it read all contents that
    /// it was asked for, so that old ZIP encryption cannot have let it pass.
    pub(crate) fn password_worked(
        &mut self,
        _archive: &Path,
        _: &Zeroizing<String>,
        _proven: bool,
    ) {
    }

    /// In the side panel under Backups, only if there are saved passwords.
    pub(super) fn vault_entry(&mut self, _: &mut Ui) {}

    pub(super) fn vault_dialog(&mut self, _: &Context, _: Palette) {}
}
