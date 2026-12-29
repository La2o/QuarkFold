//! Waiting for free space instead of stopping a job.
use super::*;

/// Choose the jobs that wait.
pub(crate) fn wait_for_space(job: &mut Job, task: &Task) {
    let waits = match task {
        Task::Create(..) | Task::Edit(..) | Task::Extract(..) | Task::ExtractSelected(..) => true,
        Task::Module(work) => work.waits,
        _ => false,
    };
    if waits {
        job.wait_for_space();
    }
}

/// In every view of a running job, while it waits.
pub(super) fn space_wait(_: &mut Ui, job: &Job, _: Palette) {
    if job.disk_full().is_some() {
        job.retry_space();
    }
}
