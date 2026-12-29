//! Move an archive to the Recycle Bin after everything in it was extracted.
use super::*;

#[derive(Default)]
pub(crate) struct Recycle {
    /// The calls that a test looks at.
    #[cfg(test)]
    pub(super) started: Option<PathBuf>,
    #[cfg(test)]
    pub(super) ended: Vec<(Option<PathBuf>, Extraction)>,
}

/// How an extraction has ended.
pub(crate) struct Extraction {
    /// Nothing if the task was not an extraction.
    pub(crate) archive: Option<PathBuf>,
    /// Not only a selection.
    pub(crate) whole: bool,
    pub(crate) cancelled: bool,
    pub(crate) failed: bool,
    /// Links that were left out.
    pub(crate) links: usize,
}

impl Recycle {
    /// A window for an extraction opens, or a start was refused. The choice is off
    /// each time, and what `begin` has noted is forgotten.
    pub(super) fn reset(&mut self) {
        #[cfg(test)]
        self.started.take();
    }

    /// The extraction starts. Notes the choice and the date of the archive.
    pub(super) fn begin(&mut self, _archive: &Path) {
        #[cfg(test)]
        self.started.replace(_archive.to_owned());
    }

    pub(super) fn close(&mut self) {
        *self = Self::default();
    }

    /// What became of this archive, for its row in the list of several.
    pub(super) fn note(&self, _: &Context, _archive: &Path) -> Option<String> {
        None
    }
}

impl App {
    /// In the windows for an extraction. Not offered for a selection.
    pub(super) fn recycle_option(&mut self, _: &mut Ui, _archives: &[PathBuf], _whole: bool) {}

    /// Every frame, for the answer of a thread that moves an archive.
    pub(super) fn recycle_poll(&mut self, _: &Context) {}

    /// Called for each extraction, before the next one starts. The status line
    /// already has its message.
    pub(crate) fn recycle_after(&mut self, _: &Context, done: Extraction) {
        // Not ready: the archive stays.
        let _ = (&done.archive, done.whole, done.cancelled);
        let _ = (done.failed, done.links);
        #[cfg(test)]
        self.recycle.ended.push((self.recycle.started.take(), done));
    }
}
