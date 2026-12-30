//! Move an archive to the Recycle Bin after everything in it was extracted.
use super::*;
#[cfg(windows)]
use crate::shell::recycle::has_another_name;
use quarkfold_engine::naming::numbered;
use std::{
    io::Read,
    sync::{Arc, mpsc},
    time::Instant,
};

type Stamp = (u64, std::time::SystemTime);
type ToBin = dyn Fn(&Path) -> std::io::Result<()> + Send + Sync;

// Full sentences, so that each one can be translated.
const MOVED: &str = "Archive moved to the Recycle Bin";
const MOVING: &str = "Moving the archive to the Recycle Bin…";
const INCOMPLETE: &str = "The archive stays. Not everything was extracted.";
const CHANGED: &str = "The archive stays. It has changed since the extraction started.";
const SPLIT: &str = "The archive stays. It may be one part of a split archive.";
const NEEDED: &str = "The archive stays. Another job is using it.";
const NO_BIN: &str = "The archive stays. This drive has no usable Recycle Bin.";
const FOR_GOOD: &str = "The archive stays. Windows would delete it for good.";
const IN_USE: &str = "The archive stays. The file is in use by another program.";
const DENIED: &str = "The archive stays. Access was denied.";
const NOT_MOVED: &str = "The archive stays. Windows did not move it.";

/// Why an archive did not go to the Recycle Bin.
fn stays(reason: std::io::Error) -> String {
    use std::io::ErrorKind::{PermissionDenied, Unsupported};
    match (reason.kind(), reason.raw_os_error()) {
        (_, Some(32 | 33)) => IN_USE.into(),
        (PermissionDenied, _) => DENIED.into(),
        // There is no bin for it, or it does not fit in.
        (Unsupported, _) => FOR_GOOD.into(),
        // In the words of Windows.
        _ => format!("The archive stays. {reason}"),
    }
}

/// What Windows does here. A test has to bring its own, so that none can reach
/// the real Recycle Bin.
#[derive(Clone)]
struct Shell {
    drive_type: fn(&Path) -> u32,
    to_bin: Arc<ToBin>,
}

impl Default for Shell {
    #[cfg(all(windows, not(test)))]
    fn default() -> Self {
        use crate::shell::recycle::{drive_type, to_bin};
        Self {
            drive_type,
            to_bin: Arc::new(to_bin),
        }
    }

    #[cfg(any(not(windows), test))]
    fn default() -> Self {
        Self {
            drive_type: |_| 0,
            to_bin: Arc::new(|_| Err(std::io::ErrorKind::Unsupported.into())),
        }
    }
}

impl Shell {
    /// The only kind of drive that surely has a bin: not a USB stick, not a network.
    fn has_bin(&self, archive: &Path) -> bool {
        const DRIVE_FIXED: u32 = 3;
        (self.drive_type)(archive) == DRIVE_FIXED
    }
}

struct Moving {
    archive: PathBuf,
    /// The status line of the extraction, and what it says during the move.
    line: Option<(String, String)>,
    answer: mpsc::Receiver<String>,
}

#[derive(Default)]
pub(crate) struct Recycle {
    chosen: bool,
    /// The archive that is being extracted, and its size and date.
    noted: Option<(PathBuf, Option<Stamp>)>,
    moving: Vec<Moving>,
    /// What became of each archive.
    notes: Vec<(PathBuf, String)>,
    /// Archives that are gone, with their notes, until the window has noticed.
    gone: Vec<(PathBuf, String)>,
    shell: Shell,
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
        self.chosen = false;
        self.noted = None;
        self.notes.clear();
        #[cfg(test)]
        self.started.take();
    }

    /// The extraction starts. Notes the choice and the date of the archive.
    pub(super) fn begin(&mut self, archive: &Path) {
        self.noted = self
            .chosen
            .then(|| (archive.to_owned(), App::archive_stamp(archive)));
        #[cfg(test)]
        self.started.replace(archive.to_owned());
    }

    pub(super) fn close(&mut self) {
        // The app may end after this. Let the moves finish that have begun.
        let end = Instant::now() + Duration::from_secs(5);
        for moving in self.moving.drain(..) {
            let left = end.saturating_duration_since(Instant::now());
            let _ = moving.answer.recv_timeout(left);
        }
        *self = Self::default();
    }

    /// What became of this archive, for its row in the list of several.
    pub(super) fn note(&self, ctx: &Context, archive: &Path) -> Option<String> {
        let (_, note) = self.notes.iter().find(|(path, _)| path == archive)?;
        Some(messages::status(ctx, note))
    }

    fn set_note(&mut self, archive: &Path, note: &str) {
        self.notes.retain(|(path, _)| path != archive);
        self.notes.push((archive.to_owned(), note.to_owned()));
    }
}

/// Only after a clean extraction of the whole archive. The reason is empty if the
/// user already knows why the archive stays.
fn may_recycle(
    done: &Extraction,
    before: Option<Stamp>,
    now: Option<Stamp>,
    split: bool,
) -> Result<(), &'static str> {
    if done.failed || done.cancelled {
        Err("")
    } else if !done.whole || done.links > 0 {
        Err(INCOMPLETE)
    } else if before.is_none() || before != now {
        Err(CHANGED)
    } else if split {
        Err(SPLIT)
    } else {
        Ok(())
    }
}

/// `photos.part1.rar`, or `photos.rar` and `photos.zip` with more parts beside it.
/// A RAR file also says so itself, whatever its name is. If it cannot be read, it
/// counts as a part.
fn is_split(archive: &Path) -> bool {
    let name = filename(archive).to_ascii_lowercase();
    let part = |stem: &str| {
        stem.rsplit_once(".part")
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let beside = |ending| archive.with_extension(ending).exists();
    match name.rsplit_once('.') {
        Some((stem, "rar")) => part(stem) || beside("r00") || rar_part(archive).unwrap_or(true),
        Some((_, "zip")) => beside("z01"),
        _ => false,
    }
}

/// What the main header of a RAR file says. Nothing if it is encrypted.
fn rar_part(archive: &Path) -> Option<bool> {
    let mut head = Vec::new();
    let file = fs::File::open(archive).ok()?;
    file.take(64).read_to_end(&mut head).ok()?;
    if let Some(block) = head.strip_prefix(b"Rar!\x1a\x07\x00") {
        // A checksum, the type and the flags.
        return match block {
            [_, _, 0x73, flags, ..] => Some(flags & 1 != 0),
            _ => None,
        };
    }
    // RAR 5 has numbers of 7 bits in each byte. All that matter here have one byte.
    let block = head.strip_prefix(b"Rar!\x1a\x07\x01\x00")?;
    let mut numbers = block.get(4..)?.split_inclusive(|byte| byte & 0x80 == 0);
    let _size = numbers.next()?;
    let (kind, &[flags]) = (numbers.next()?, numbers.next()?) else {
        return None;
    };
    // The sizes of an extra area and of data are there only if flagged.
    let volume = numbers.nth((flags & 3).count_ones() as usize)?;
    (kind == [1]).then_some(volume[0] & 1 != 0)
}

#[cfg(not(windows))]
fn has_another_name(file: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().is_ok_and(|now| now.nlink() > 1)
}

/// On a thread of its own. Returns the note for the user.
fn send(archive: &Path, stamp: Option<Stamp>, shell: &Shell) -> String {
    // Windows deletes a file for good if it is too large for the bin, and says so
    // only afterwards. With a second name, the file survives that.
    let spare = match second_name(archive) {
        Ok(spare) => spare,
        // Some drives, such as exFAT, allow only one name.
        Err(e) if matches!(e.raw_os_error(), Some(1 | 50)) => return NO_BIN.into(),
        Err(e) => return stays(e),
    };
    let kept = || format!("The archive stays as {}.", filename(&spare));
    let mut note = IN_USE.to_owned();
    // A virus scanner or a preview may need a moment to let go of the file.
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        if [archive, &*spare].map(App::archive_stamp) != [stamp; 2] {
            note = CHANGED.into();
            break;
        }
        match (shell.to_bin)(archive) {
            Err(reason) => {
                note = stays(reason);
                if note == IN_USE {
                    continue;
                }
            }
            Ok(()) if archive.symlink_metadata().is_ok() => note = NOT_MOVED.into(),
            Ok(()) => note = MOVED.into(),
        }
        // Its own name comes back if Windows has removed it after all. An archive
        // that is missing at any other time was taken away by the user.
        let still_there =
            App::archive_stamp(archive).is_some_and(|now| Some(now) == App::archive_stamp(&spare));
        if note != MOVED && !still_there && fs::hard_link(&spare, archive).is_err() {
            return kept();
        }
        break;
    }
    // Never remove the last name of the file.
    if !has_another_name(&spare) {
        return kept();
    }
    let removed = (0..5).any(|attempt| {
        std::thread::sleep(Duration::from_millis(attempt * 100));
        fs::remove_file(&spare).is_ok()
    });
    if removed { note } else { kept() }
}

/// Another name for the same file in the same folder. Nothing is copied.
fn second_name(archive: &Path) -> std::io::Result<PathBuf> {
    let mut n = 2;
    loop {
        let spare = archive.with_file_name(numbered(&filename(archive), n));
        match fs::hard_link(archive, &spare) {
            Ok(()) => return Ok(spare),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// The status line of an extraction together with a note. One text, because it is
/// translated as a whole. A narrow window has room for the note only. Any other line
/// is about the copy for Undo: it goes below, where the mouse shows it.
fn joined(ctx: &Context, line: &str, note: &str) -> String {
    let parts = line.strip_prefix("Extracted ");
    match parts.and_then(|rest| rest.split_once(" items in ")) {
        Some((count, time)) if ctx.content_rect().width() >= 1000. => {
            format!("Extracted {count} items in {time}   ·   {note}")
        }
        Some(_) => note.to_owned(),
        None => format!("{note}\n{line}"),
    }
}

impl App {
    /// In the windows for an extraction. Not offered for a selection.
    pub(super) fn recycle_option(&mut self, ui: &mut Ui, archives: &[PathBuf], whole: bool) {
        if !cfg!(windows) || !whole {
            return;
        }
        let label = match archives.len() {
            1 => "Move the archive to the Recycle Bin afterwards",
            _ => "Move the archives to the Recycle Bin afterwards",
        };
        rtl::row(ui, |ui| {
            ui.checkbox(&mut self.recycle.chosen, tr(ui.ctx(), label))
        });
    }

    /// Every frame, for the answer of a thread that moves an archive.
    pub(super) fn recycle_poll(&mut self, ctx: &Context) {
        let mut at = 0;
        while let Some(moving) = self.recycle.moving.get(at) {
            let note = match moving.answer.try_recv() {
                Err(TryRecvError::Empty) => {
                    at += 1;
                    continue;
                }
                Ok(note) => note,
                Err(TryRecvError::Disconnected) => NOT_MOVED.into(),
            };
            let Moving { archive, line, .. } = self.recycle.moving.remove(at);
            self.recycle.set_note(&archive, &note);
            if archive.symlink_metadata().is_err() {
                self.recent.retain(|path| *path != archive);
                self.recycle.gone.push((archive.clone(), note.clone()));
            }
            match line {
                Some((line, now)) if self.message == now => {
                    self.message = joined(ctx, &line, &note);
                }
                // The user has gone on. Only what needs attention may interrupt.
                _ if note != MOVED && !self.batch.is_open() => {
                    self.message = format!("Archive {}   ·   {note}", filename(&archive));
                }
                _ => (),
            }
        }
        if self.recycle.gone.is_empty() || !self.browser_ready() {
            return;
        }
        let gone = std::mem::take(&mut self.recycle.gone);
        // The user may have opened it again during the move.
        let open = gone.iter().find(|(path, _)| {
            self.archive.as_ref() == Some(path) && path.symlink_metadata().is_err()
        });
        if let Some((archive, note)) = open {
            let notice = self.leave_archive(archive);
            self.message = notice.map_or(note.clone(), |line| joined(ctx, &line, note));
        } else if gone
            .iter()
            .any(|(path, _)| path.parent() == Some(&self.folder))
        {
            self.read_folder_again();
        }
    }

    /// Shows the folder of the open archive. Returns what the user has to know
    /// about the copy for Undo.
    fn leave_archive(&mut self, archive: &Path) -> Option<String> {
        let destination = self.destination.take();
        self.browse(archive.parent().unwrap_or(&self.folder).to_owned());
        self.destination = destination;
        (self.archive.is_none() && self.message != "Ready").then(|| self.message.clone())
    }

    /// The same folder without the archive. Everything else stays as it is.
    fn read_folder_again(&mut self) {
        if self.archive.is_some() || !self.folder.is_dir() {
            return;
        }
        let chosen = self.selected.iter().map(|&i| self.rows[i].name.clone());
        let chosen = chosen.collect::<BTreeSet<_>>();
        let search = std::mem::take(&mut self.search);
        let (message, destination) = (self.message.clone(), self.destination.take());
        self.browse(self.folder.clone());
        let rows = self.rows.iter().enumerate();
        self.selected = rows
            .filter(|(_, row)| chosen.contains(&row.name))
            .map(|(i, _)| i)
            .collect();
        (self.search, self.message, self.destination) = (search, message, destination);
    }

    /// Called for each extraction, before the next one starts. The status line
    /// already has its message.
    pub(crate) fn recycle_after(&mut self, ctx: &Context, done: Extraction) {
        let noted = self.recycle.noted.take();
        if let Some((archive, before)) = noted
            && done.archive.as_ref() == Some(&archive)
        {
            self.recycle_archive(ctx, archive, before, &done);
        }
        #[cfg(test)]
        self.recycle.ended.push((self.recycle.started.take(), done));
    }

    fn recycle_archive(
        &mut self,
        ctx: &Context,
        archive: PathBuf,
        before: Option<Stamp>,
        done: &Extraction,
    ) {
        let now = Self::archive_stamp(&archive);
        let mut answer = may_recycle(done, before, now, is_split(&archive));
        // A new archive that is being made from it.
        let mut sources = self.queue.active.iter().flat_map(|r| &r.creation_inputs);
        if answer.is_ok() && sources.any(|path| archive.starts_with(path)) {
            answer = Err(NEEDED);
        }
        // Asked before the archive is left, because that costs Undo.
        if answer.is_ok() && !self.recycle.shell.has_bin(&archive) {
            answer = Err(NO_BIN);
        }
        // A batch has its own list instead of the status line.
        let mut line = (!self.batch.is_open()).then(|| self.message.clone());
        let note = answer.err().unwrap_or(MOVING);
        if note.is_empty() {
            return;
        }
        if answer.is_ok() && self.archive.as_ref() == Some(&archive) {
            // Leave it first: nothing may read it now, and it cannot be undone later.
            let notice = self.leave_archive(&archive);
            if self.archive.is_some() {
                return; // The folder is gone, and the window says so.
            }
            line = line.map(|line| notice.unwrap_or(line));
        }
        self.recycle.set_note(&archive, note);
        let line = line.map(|line| {
            // An earlier move no longer owns the status line.
            for earlier in &mut self.recycle.moving {
                earlier.line = None;
            }
            self.message = joined(ctx, &line, note);
            (line, self.message.clone())
        });
        if answer.is_err() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (path, shell, ctx) = (archive.clone(), self.recycle.shell.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(send(&path, before, &shell));
            ctx.request_repaint();
        });
        self.recycle.moving.push(Moving {
            archive,
            line,
            answer: rx,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::secret_tests::{click, enter, finish, frame, settled, shown};
    use super::*;
    use quarkfold_engine::create;
    use std::io::{Error, ErrorKind};
    use std::sync::Mutex;

    type Calls = Arc<Mutex<Vec<PathBuf>>>;

    /// Stands in for Windows: notes each call, then does this to the file.
    fn stand_in(
        act: impl Fn(&Path) -> std::io::Result<()> + Send + Sync + 'static,
    ) -> (Shell, Calls) {
        let calls = Calls::default();
        let noted = calls.clone();
        let to_bin = Arc::new(move |path: &Path| {
            noted.lock().unwrap().push(path.to_owned());
            act(path)
        });
        let drive_type = |_: &Path| 3;
        (Shell { drive_type, to_bin }, calls)
    }

    /// A bin that is only a folder.
    fn bin(folder: &Path) -> (Shell, Calls) {
        let folder = folder.to_owned();
        stand_in(move |path| fs::rename(path, folder.join(filename(path))))
    }

    fn names(dir: &Path) -> Vec<String> {
        let rows = App::directory(dir, Path::new("")).unwrap();
        rows.into_iter().map(|row| row.name).collect()
    }

    fn pack(dir: &Path, name: &str, password: &str) -> anyhow::Result<PathBuf> {
        let input = tempfile::tempdir()?;
        let file = input.path().join("file.txt");
        fs::write(&file, name)?;
        let mut job = Job::default();
        if !password.is_empty() {
            job.set_password(password.into())?;
        }
        let archive = dir.join(name);
        create(&archive, &[file], &job)?;
        Ok(archive)
    }

    fn tick(app: &mut App, ctx: &Context, label: &str) {
        // The option is on screen only where there is a bin.
        if cfg!(windows) {
            click(app, ctx, label);
        } else {
            app.recycle.chosen = true;
        }
        assert!(app.recycle.chosen);
    }

    /// The window for one archive, with or without the tick, and its button.
    fn extract(app: &mut App, ctx: &Context, archive: &Path, out: &str, ticked: bool) {
        app.begin_restore(ctx, archive.to_owned(), archive.with_file_name(out));
        assert!(!app.recycle.chosen, "off each time");
        let limit = std::time::Instant::now() + Duration::from_secs(30);
        // Both lines move everything below them when they go.
        let waits = |output: &FullOutput| {
            shown(output, "Reading archive") || shown(output, "Checking folder…")
        };
        while waits(&settled(app, ctx)) {
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
        if ticked {
            tick(app, ctx, "Move the archive to the Recycle Bin afterwards");
        }
        while app.restore.is_some() {
            assert!(std::time::Instant::now() < limit);
            // Without the button of the same name behind the window.
            let mut draw = |events| {
                let input = RawInput {
                    events,
                    ..compact_input(1.)
                };
                ctx.run(input, |ctx| {
                    app.restore_dialog(ctx, Palette::new(false));
                })
            };
            for _ in 0..3 {
                draw(vec![]);
            }
            let pos = visible_label(&draw(vec![]), "Extract all");
            for pressed in [true, false] {
                draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        }
        assert!(app.running.is_some(), "{:?}", app.error);
    }

    /// Until the thread has answered.
    fn answered(app: &mut App, ctx: &Context) {
        let limit = std::time::Instant::now() + Duration::from_secs(30);
        while !app.recycle.moving.is_empty() {
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(2));
            app.recycle_poll(ctx);
        }
        app.recycle_poll(ctx);
    }

    #[test]
    fn only_a_clean_extraction_of_a_whole_archive_lets_it_go() {
        let time = std::time::SystemTime::UNIX_EPOCH;
        let stamp = Some((7, time));
        let clean = || Extraction {
            archive: None,
            whole: true,
            cancelled: false,
            failed: false,
            links: 0,
        };
        assert_eq!(may_recycle(&clean(), stamp, stamp, false), Ok(()));
        for (done, reason) in [
            (
                Extraction {
                    whole: false,
                    ..clean()
                },
                INCOMPLETE,
            ),
            (
                Extraction {
                    links: 1,
                    ..clean()
                },
                INCOMPLETE,
            ),
            (
                Extraction {
                    cancelled: true,
                    ..clean()
                },
                "",
            ),
            (
                Extraction {
                    failed: true,
                    ..clean()
                },
                "",
            ),
        ] {
            assert_eq!(may_recycle(&done, stamp, stamp, false), Err(reason));
        }
        let later = Some((7, time + Duration::from_secs(1)));
        for (before, now) in [
            (stamp, Some((8, time))),
            (stamp, later),
            (stamp, None),
            (None, stamp),
            (None, None),
        ] {
            let answer = may_recycle(&clean(), before, now, false);
            assert_eq!(answer, Err(CHANGED), "{before:?} {now:?}");
        }
        assert_eq!(may_recycle(&clean(), stamp, stamp, true), Err(SPLIT));
    }

    #[test]
    fn parts_of_a_split_archive_are_known() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, more, split) in [
            ("a.part1.rar", "", true),
            ("b.PART003.RAR", "", true),
            ("c.rar", "c.r00", true),
            ("d.zip", "d.z01", true),
            ("e.rar", "other.r00", false),
            ("f.party.rar", "", false),
            ("g.part.rar", "", false),
            ("none.rar", "", true),
            ("h.part1.zip", "", false),
            ("i.7z", "i.z01", false),
        ] {
            if !more.is_empty() {
                fs::write(dir.path().join(more), "")?;
            }
            if name != "none.rar" {
                let whole = b"Rar!\x1a\x07\x00\xcf\x90\x73\x00\x00\x0d\x00";
                fs::write(dir.path().join(name), whole)?;
            }
            assert_eq!(is_split(&dir.path().join(name)), split, "{name}");
        }
        // The main header, with and without an extra area and data.
        let archive = dir.path().join("set.rar");
        for (start, block, split) in [
            (
                &b"Rar!\x1a\x07\x00"[..],
                &b"..\x73\x11\x01\x0d\x00"[..],
                true,
            ),
            (b"Rar!\x1a\x07\x00", b"..\x74\x00\x00\x0d\x00", true),
            (b"Rar!\x1a\x07\x00", b"..", true),
            (b"Rar!\x1a\x07\x01\x00", b"....\x03\x01\x00\x00", false),
            (b"Rar!\x1a\x07\x01\x00", b"....\x03\x01\x00\x01", true),
            (
                b"Rar!\x1a\x07\x01\x00",
                b"....\x8a\x00\x01\x05\x86\x00\x04",
                false,
            ),
            (
                b"Rar!\x1a\x07\x01\x00",
                b"....\x0a\x01\x05\x06\x03\x05",
                true,
            ),
            (
                b"Rar!\x1a\x07\x01\x00",
                b"....\x0a\x01\x03\x06\x81\x01\x00",
                false,
            ),
            // The names are encrypted, or nothing is there.
            (b"Rar!\x1a\x07\x01\x00", b"....\x21\x04\x00\x00", true),
            (b"Rar!\x1a\x07\x01\x00", b"....\x0a\x01", true),
            (b"MZ", b"", true),
        ] {
            fs::write(&archive, [start, block].concat())?;
            assert_eq!(is_split(&archive), split, "{block:?}");
        }
        fs::write(&archive, RAR_PART)?;
        assert!(is_split(&archive));
        Ok(())
    }

    #[test]
    fn only_a_fixed_drive_is_asked() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.zip", "")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        // Unknown, missing, USB stick, network, disc and memory.
        let types: [fn(&Path) -> u32; 6] = [|_| 0, |_| 1, |_| 2, |_| 4, |_| 5, |_| 6];
        for drive_type in types {
            let (shell, calls) = stand_in(|path| fs::remove_file(path));
            app.recycle.shell = Shell {
                drive_type,
                ..shell
            };
            app.recycle.chosen = true;
            app.recycle.begin(&archive);
            let done = Extraction {
                archive: Some(archive.clone()),
                whole: true,
                cancelled: false,
                failed: false,
                links: 0,
            };
            app.recycle_after(&ctx, done);
            answered(&mut app, &ctx);
            assert_eq!(app.recycle.notes, [(archive.clone(), NO_BIN.to_owned())]);
            assert!(calls.lock().unwrap().is_empty());
        }
        assert_eq!(names(dir.path()), ["a.zip"]);
        Ok(())
    }

    #[test]
    fn the_archive_survives_whatever_windows_does() -> anyhow::Result<()> {
        let gone = |path: &Path, kind: ErrorKind| {
            fs::remove_file(path)?;
            Err(Error::from(kind))
        };
        type Act = Box<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;
        let cases: [(Act, &str); 6] = [
            // Too large for the bin: deleted for good, and only then reported.
            (Box::new(move |p| gone(p, ErrorKind::Unsupported)), FOR_GOOD),
            (
                Box::new(move |p| gone(p, ErrorKind::PermissionDenied)),
                DENIED,
            ),
            (Box::new(|_| Err(ErrorKind::Unsupported.into())), FOR_GOOD),
            (Box::new(|_| Ok(())), NOT_MOVED),
            (Box::new(|_| Err(Error::from_raw_os_error(32))), IN_USE),
            (
                Box::new(|_| Err(Error::other("No reason."))),
                "The archive stays. No reason.",
            ),
        ];
        for (act, note) in cases {
            let dir = tempfile::tempdir()?;
            let archive = dir.path().join("a.zip");
            fs::write(&archive, "data")?;
            fs::write(dir.path().join("a (2).zip"), "another file")?;
            let (shell, calls) = stand_in(act);
            assert_eq!(send(&archive, App::archive_stamp(&archive), &shell), note);
            let tries = if note == IN_USE { 5 } else { 1 };
            assert_eq!(*calls.lock().unwrap(), vec![archive.clone(); tries]);
            assert_eq!(names(dir.path()), ["a (2).zip", "a.zip"]);
            assert_eq!(fs::read(&archive)?, b"data");
        }

        // The place of the deleted archive is taken: it keeps its second name.
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("a.zip");
        fs::write(&archive, "data")?;
        let (shell, _) = stand_in(|path| {
            fs::remove_file(path)?;
            fs::write(path, "newer file")?;
            Err(ErrorKind::Unsupported.into())
        });
        let note = send(&archive, App::archive_stamp(&archive), &shell);
        assert_eq!(note, "The archive stays as a (2).zip.");
        assert_eq!(fs::read(dir.path().join("a (2).zip"))?, b"data");
        assert_eq!(fs::read(&archive)?, b"newer file");
        Ok(())
    }

    #[test]
    fn a_file_that_is_free_again_goes_and_a_changed_one_stays() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let archive = dir.path().join("a.zip");
        fs::write(&archive, "data")?;
        // Write protection does not leave the second name behind.
        let mut access = fs::metadata(&archive)?.permissions();
        access.set_readonly(true);
        fs::set_permissions(&archive, access)?;
        let stamp = App::archive_stamp(&archive);
        let (tries, folder) = (Mutex::new(0), target.path().to_owned());
        let (shell, _) = stand_in(move |path| {
            let mut tries = tries.lock().unwrap();
            *tries += 1;
            if *tries < 3 {
                return Err(Error::from_raw_os_error(32));
            }
            fs::rename(path, folder.join("a.zip"))
        });
        assert_eq!(send(&archive, stamp, &shell), MOVED);
        assert!(names(dir.path()).is_empty(), "no second name is left");
        assert_eq!(fs::read(target.path().join("a.zip"))?, b"data");

        // Directly before the move, the archive is compared once more.
        fs::write(&archive, "changed data")?;
        let (shell, calls) = bin(target.path());
        assert_eq!(send(&archive, stamp, &shell), CHANGED);
        assert!(calls.lock().unwrap().is_empty());
        assert_eq!(names(dir.path()), ["a.zip"]);
        Ok(())
    }

    #[test]
    fn a_ticked_archive_goes_once_and_the_folder_is_shown() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.zip", "")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        assert_eq!(app.archive.as_ref(), Some(&archive));
        let (shell, calls) = bin(target.path());
        app.recycle.shell = shell;

        extract(&mut app, &ctx, &archive, "one", false);
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        assert!(app.archive.is_some() && archive.exists());
        assert!(calls.lock().unwrap().is_empty());
        assert!(!app.message.contains("Recycle Bin"));

        extract(&mut app, &ctx, &archive, "two", true);
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        assert_eq!(*calls.lock().unwrap(), std::slice::from_ref(&archive));
        assert!(app.archive.is_none() && app.recent.is_empty());
        assert_eq!(app.folder, dir.path());
        assert_eq!(app.destination, Some(dir.path().join("two")));
        assert_eq!(app.message, MOVED);
        let listed = app.rows.iter().map(|row| row.name.as_str());
        assert_eq!(listed.collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!(names(dir.path()), ["one", "two"]);
        assert_eq!(names(target.path()), ["a.zip"]);
        Ok(())
    }

    #[test]
    fn a_wrong_password_moves_nothing_and_the_right_one_moves_it_once() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.7z", "correct horse")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let (shell, calls) = bin(target.path());
        app.recycle.shell = shell;
        extract(&mut app, &ctx, &archive, "out", true);
        finish(&mut app, &ctx);
        enter(&mut app, &ctx, "wrong");
        assert!(app.password_prompt.is_some() && app.recycle.moving.is_empty());
        enter(&mut app, &ctx, "correct horse");
        answered(&mut app, &ctx);
        assert_eq!(*calls.lock().unwrap(), std::slice::from_ref(&archive));
        assert_eq!(names(dir.path()), ["out"]);

        // Closing the question ends the extraction, so the archive stays.
        let archive = pack(dir.path(), "b.7z", "another")?;
        extract(&mut app, &ctx, &archive, "none", true);
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "Cancel");
        answered(&mut app, &ctx);
        assert_eq!(app.message, "Cancelled");
        assert_eq!(calls.lock().unwrap().len(), 1);
        assert!(archive.exists());
        Ok(())
    }

    #[test]
    fn an_archive_that_was_replaced_meanwhile_stays() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.zip", "")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let (shell, calls) = stand_in(|path| fs::remove_file(path));
        app.recycle.shell = shell;
        extract(&mut app, &ctx, &archive, "out", true);
        while Arc::strong_count(&app.running.as_ref().unwrap().job) > 1 {
            std::thread::sleep(Duration::from_millis(2));
        }
        fs::write(&archive, "another file")?;
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        assert!(app.message.ends_with(CHANGED), "{}", app.message);
        assert!(calls.lock().unwrap().is_empty());
        assert_eq!(fs::read(&archive)?, b"another file");

        // A running job still reads this one.
        let archive = pack(dir.path(), "b.zip", "")?;
        let job = Job::default();
        job.pause();
        let task = Task::Create(vec![archive.clone()], dir.path().join("new.zip"));
        extract(&mut app, &ctx, &archive, "more", true);
        app.queue.active = Some(Running::start(&ctx, task, job));
        finish(&mut app, &ctx);
        assert!(app.message.ends_with(NEEDED), "{}", app.message);
        assert!(calls.lock().unwrap().is_empty() && archive.exists());
        app.queue.active.as_ref().unwrap().job.cancel();
        Ok(())
    }

    #[test]
    fn each_archive_of_several_is_judged_on_its_own() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let good = pack(dir.path(), "a.zip", "")?;
        let bad = dir.path().join("b.zip");
        fs::write(&bad, "not an archive")?;
        let locked = pack(dir.path(), "c.zip", "correct horse")?;
        let part = pack(dir.path(), "d.zip", "")?;
        fs::write(dir.path().join("d.z01"), "")?;
        let last = pack(dir.path(), "e.zip", "")?;
        let all = vec![good.clone(), bad, locked, part, last.clone()];
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let (shell, calls) = bin(target.path());
        app.recycle.shell = shell;
        app.open_batch(all.clone());
        assert!(!app.recycle.chosen);
        tick(
            &mut app,
            &ctx,
            "Move the archives to the Recycle Bin afterwards",
        );
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        click(&mut app, &ctx, "Skip this archive");
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        let mut moved = calls.lock().unwrap().clone();
        moved.sort();
        assert_eq!(moved, [good, last]);
        assert_eq!(names(target.path()), ["a.zip", "e.zip"]);
        let notes = all.iter().map(|path| app.recycle.note(&ctx, path));
        let notes = notes.collect::<Vec<_>>();
        let notes = notes.iter().map(Option::as_deref).collect::<Vec<_>>();
        let expected = [Some(MOVED), None, None, Some(SPLIT), Some(MOVED)];
        assert_eq!(notes, expected);
        assert_eq!(app.message, "Some archives were not extracted");
        assert!(app.rows.iter().any(|row| row.name == "a.zip"));
        click(&mut app, &ctx, "Close");
        frame(&mut app, &ctx, vec![]);
        assert!(!app.rows.iter().any(|row| row.name == "a.zip"));
        assert!(app.destination.is_some());

        // The next window starts without the tick and without old results.
        app.open_batch(vec![dir.path().join("b.zip"), dir.path().join("c.zip")]);
        assert!(!app.recycle.chosen && app.recycle.notes.is_empty());
        app.batch.close();

        let more = [
            pack(dir.path(), "f.zip", "")?,
            pack(dir.path(), "g.zip", "")?,
        ];
        app.recycle.shell = bin(target.path()).0;
        app.open_batch(more.to_vec());
        tick(
            &mut app,
            &ctx,
            "Move the archives to the Recycle Bin afterwards",
        );
        click(&mut app, &ctx, "Extract");
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        assert!(shown(&settled(&mut app, &ctx), MOVED));
        Ok(())
    }

    #[test]
    fn the_folder_is_read_again_without_losing_anything() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for name in ["a.txt", "b.txt", "c.txt"] {
            fs::write(dir.path().join(name), "")?;
        }
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.selected = [0, 2].into();
        app.search = "txt".into();
        app.message = "A message".into();
        fs::remove_file(dir.path().join("a.txt"))?;
        let gone = (dir.path().join("a.zip"), MOVED.to_owned());
        app.recycle.gone.push(gone);
        app.about = true;
        app.recycle_poll(&ctx);
        assert_eq!(app.rows.len(), 3, "not below an open window");
        app.about = false;
        app.recycle_poll(&ctx);
        assert_eq!(app.rows.len(), 2);
        assert_eq!(app.selected, [1].into());
        assert_eq!((&*app.search, &*app.message), ("txt", "A message"));
        Ok(())
    }

    /// The first part of an old RAR set. Its main header says so, and the end
    /// says that more follows. It holds `one.txt` as a whole.
    const RAR_PART: &[u8] = b"Rar!\x1a\x07\x00\
        \x5a\x6e\x73\x11\x01\x0d\x00\x00\x00\x00\x00\x00\x00\
        \xea\xc9\x74\x00\x80\x27\x00\x0b\x00\x00\x00\x0b\x00\x00\x00\x02\
        \xdf\x30\xdb\xf4\x00\x00\x2f\x4e\x1d\x30\x07\x00\x20\x00\x00\x00\
        one.txtfirst file\n\xa1\x5a\x7b\x01\x40\x07\x00";

    #[test]
    fn a_part_without_the_others_stays_under_any_name() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("set.rar");
        fs::write(&archive, RAR_PART)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let (shell, calls) = stand_in(|path| fs::remove_file(path));
        app.recycle.shell = shell;
        app.begin_restore(&ctx, archive.clone(), dir.path().join("out"));
        let limit = std::time::Instant::now() + Duration::from_secs(30);
        while app.restore.is_some() {
            assert!(std::time::Instant::now() < limit);
            settled(&mut app, &ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        // The reader notices it first. The header would keep the archive too.
        let error = app.error.clone().unwrap_or_default();
        assert!(
            error.starts_with("A part of this archive is missing"),
            "{error}"
        );
        assert!(is_split(&archive));
        assert!(calls.lock().unwrap().is_empty() && archive.exists());
        Ok(())
    }

    #[test]
    fn closing_waits_once_for_all_moves() {
        let mut recycle = Recycle::default();
        let mut silent = vec![];
        for name in ["a.zip", "b.zip", "c.zip"] {
            let (tx, answer) = mpsc::channel();
            silent.push(tx);
            recycle.moving.push(Moving {
                archive: name.into(),
                line: None,
                answer,
            });
        }
        let start = std::time::Instant::now();
        recycle.close();
        assert!(start.elapsed() < Duration::from_secs(9));
    }

    #[test]
    fn an_archive_that_the_user_takes_away_does_not_come_back() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("a.zip");
        let target = tempfile::tempdir()?;
        let moved = target.path().join("b.zip");
        // Moved, then deleted for good, while the first try finds it in use.
        for delete in [false, true] {
            fs::write(&archive, "data")?;
            let to = moved.clone();
            let (shell, calls) = stand_in(move |path| {
                fs::rename(path, &to)?;
                if delete {
                    fs::remove_file(&to)?;
                }
                Err(Error::from_raw_os_error(32))
            });
            let note = send(&archive, App::archive_stamp(&archive), &shell);
            assert_eq!(calls.lock().unwrap().len(), 1);
            if delete {
                // The second name is the last one.
                assert_eq!(note, "The archive stays as a (2).zip.");
                assert_eq!(fs::read(dir.path().join("a (2).zip"))?, b"data");
            } else {
                assert_eq!(note, CHANGED);
                assert!(names(dir.path()).is_empty());
                assert_eq!(fs::read(&moved)?, b"data");
            }
        }
        Ok(())
    }

    #[test]
    fn undo_is_given_up_only_where_there_is_a_bin() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let input = tempfile::tempdir()?;
        let files = ["a.txt", "b.txt"].map(|name| input.path().join(name));
        for file in &files {
            fs::write(file, "data")?;
        }
        let archive = dir.path().join("a.zip");
        create(&archive, &files, &Job::default())?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
        finish(&mut app, &ctx);
        app.selected = [0].into();
        let delete = Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, &ctx, vec![delete]);
        click(&mut app, &ctx, "Save changes");
        finish(&mut app, &ctx);
        let copy = dir.path().join("a - before edit.zip");
        assert!(app.undo.is_some() && copy.exists());

        let (shell, calls) = stand_in(|_| Err(ErrorKind::Unsupported.into()));
        app.recycle.shell = Shell {
            drive_type: |_| 2,
            ..shell.clone()
        };
        extract(&mut app, &ctx, &archive, "one", true);
        finish(&mut app, &ctx);
        answered(&mut app, &ctx);
        assert!(app.message.ends_with(NO_BIN), "{}", app.message);
        assert!(calls.lock().unwrap().is_empty());
        assert_eq!(app.archive.as_ref(), Some(&archive));
        assert!(app.undo.is_some() && copy.exists());

        // The copy cannot be removed, and the user still hears of it.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let mut access = fs::File::options();
            let in_use = access.read(true).share_mode(1).open(&copy)?;
            app.recycle.shell = shell;
            extract(&mut app, &ctx, &archive, "two", true);
            finish(&mut app, &ctx);
            answered(&mut app, &ctx);
            assert_eq!(calls.lock().unwrap().len(), 1);
            assert!(app.archive.is_none() && app.undo.is_none());
            let busy = "a - before edit.zip is in use. QuarkFold will try again to remove it.";
            assert_eq!(app.message, format!("{FOR_GOOD}\n{busy}"));
            drop(in_use);
        }
        Ok(())
    }

    #[test]
    fn an_archive_opened_again_during_the_move_is_left_afterwards() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let archive = pack(dir.path(), "a.zip", "")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let gate = Arc::new(Mutex::new(()));
        let (wait, folder) = (gate.clone(), target.path().to_owned());
        let closed = gate.lock().unwrap();
        app.recycle.shell = stand_in(move |path| {
            let _open = wait.lock();
            fs::rename(path, folder.join("a.zip"))
        })
        .0;
        extract(&mut app, &ctx, &archive, "out", true);
        finish(&mut app, &ctx);
        app.start(&ctx, Task::Open(archive.clone()));
        finish(&mut app, &ctx);
        assert_eq!(app.archive.as_ref(), Some(&archive));
        drop(closed);
        app.about = true;
        answered(&mut app, &ctx);
        assert!(app.archive.is_some(), "not below an open window");
        app.about = false;
        app.recycle_poll(&ctx);
        assert!(app.archive.is_none());
        assert_eq!(app.message, MOVED);
        assert_eq!(app.rows.len(), 1);
        Ok(())
    }

    #[test]
    fn a_late_answer_names_its_archive() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let gate = Arc::new(Mutex::new(()));
        let (wait, folder) = (gate.clone(), target.path().to_owned());
        let closed = gate.lock().unwrap();
        app.recycle.shell = stand_in(move |path| {
            let _open = wait.lock();
            if filename(path) == "a.zip" {
                return Err(ErrorKind::PermissionDenied.into());
            }
            fs::rename(path, folder.join("b.zip"))
        })
        .0;
        for (name, out) in [("a.zip", "one"), ("b.zip", "two")] {
            let archive = pack(dir.path(), name, "")?;
            extract(&mut app, &ctx, &archive, out, true);
            finish(&mut app, &ctx);
            assert_eq!(app.message, MOVING);
        }
        drop(closed);
        // Whichever of the two answers first.
        answered(&mut app, &ctx);
        assert_eq!(app.message, format!("Archive a.zip   ·   {DENIED}"));
        assert_eq!(names(dir.path()), ["one", "two", "a.zip"]);
        Ok(())
    }

    #[test]
    fn a_wide_status_line_has_room_for_both() {
        let ctx = Context::default();
        for (width, text) in [
            (830., MOVED.to_owned()),
            (1280., format!("Extracted 12 items in 0.10 s   ·   {MOVED}")),
        ] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 480.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |_| {});
            assert_eq!(joined(&ctx, "Extracted 12 items in 0.10 s", MOVED), text);
        }
    }

    #[test]
    fn a_selection_cannot_be_ticked() {
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::empty());
        for (whole, offered) in [(true, cfg!(windows)), (false, false)] {
            let mut draw = || {
                ctx.run(compact_input(1.), |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        app.recycle_option(ui, &["a.zip".into()], whole);
                    });
                })
            };
            let _ = draw();
            assert_eq!(shown(&draw(), "Recycle Bin"), offered);
        }
    }
}

#[cfg(test)]
mod together_tests;
