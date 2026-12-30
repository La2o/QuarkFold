//! Preview only. The engine still validates paths and publishes a fresh directory
//! after extraction. Never probe member names on disk.
use super::*;
use std::{collections::HashSet, sync::mpsc};

pub(crate) const ARCHIVE_CHANGED: &str =
    "The archive changed or is unavailable. Open it again before extracting.";

pub(crate) struct Restore {
    archive: PathBuf,
    stamp: (u64, std::time::SystemTime),
    output: PathBuf,
    names: Option<Vec<String>>,
    contents: Contents,
    target: Target,
}

enum Contents {
    Reading(Box<Running>),
    Locked,
    SkipLinks(String),
    Ready {
        // When the archive is open, reuse the browser listing. Only the
        // selected view needs a separate index into that listing.
        listing: Option<Vec<Entry>>,
        subset: Option<Vec<usize>>,
        bytes: u64,
    },
}

const NO_SELECTION: &str = "This older .qfold file has no index, so everything in it is extracted, not only the selected items.";

fn selected_members(rows: &[Entry], names: &[String]) -> Vec<usize> {
    // As the engine selects: a folder includes its contents, also if the
    // archive has no entry for it.
    let wanted: HashSet<_> = names.iter().map(|n| n.trim_end_matches('/')).collect();
    rows.iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let name = &e.name;
            (wanted.contains(name.as_str())
                || name
                    .match_indices('/')
                    .any(|(j, _)| wanted.contains(&name[..j])))
            .then_some(i)
        })
        .collect()
}

fn member_row(ui: &mut Ui, c: Palette, e: &Entry) {
    rtl::row(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
        let (icon, color) = if e.dir {
            (Icon::Folder, c.amber)
        } else {
            (Icon::File, c.muted)
        };
        draw(ui.painter(), rect.center(), icon, 16., color);
        let width = (ui.available_width() - 104.).max(1.);
        ui.add_sized(
            [width, 20.],
            Label::new(e.name.as_str())
                .truncate()
                .halign(Flow::new(ui.ctx()).align().x()),
        )
        .on_hover_text(e.name.as_str());
        if !e.dir {
            ui.with_layout(rtl::trailing(ui.ctx()), |ui| {
                ui.colored_label(c.muted, size(e.size));
            });
        }
    });
}

impl Contents {
    fn show(&self, ui: &mut Ui, c: Palette, browser: &[Entry], target: &Target) -> Option<u64> {
        let ctx = &ui.ctx().clone();
        match self {
            Contents::Ready {
                listing,
                subset,
                bytes,
            } => {
                let rows = listing.as_deref().unwrap_or(browser);
                let count = subset.as_ref().map_or(rows.len(), Vec::len);
                rtl::wrapped(ui, |ui| {
                    ui.label(format!("{}  {count}", tr(ctx, "Items")));
                    ui.separator();
                    ui.label(tr(ctx, "Space needed"));
                    ui.strong(size(*bytes));
                    if let Target::New(free) = target {
                        ui.separator();
                        ui.label(tr(ctx, "Available"));
                        ui.strong(free.map(size).unwrap_or_else(|| tr(ctx, "Unknown").into()));
                    }
                });
                frame(c.paper, 7, c.line).corner_radius(7.).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().interact_size.y = 20.;
                    ScrollArea::vertical().max_height(128.).show_rows(
                        ui,
                        20.,
                        count,
                        |ui, range| {
                            for i in range {
                                member_row(ui, c, &rows[subset.as_ref().map_or(i, |ids| ids[i])]);
                            }
                        },
                    );
                });
                Some(*bytes)
            }
            Contents::Reading(_) => {
                rtl::row(ui, |ui| {
                    ui.spinner();
                    ui.label(tr(ctx, "Reading archive"));
                });
                None
            }
            Contents::Locked => {
                ui.label(tr(ctx, "Open the archive to preview protected files."));
                None
            }
            Contents::SkipLinks(reason) => {
                ui.colored_label(c.amber, tr(ctx, "Preview unavailable. QuarkFold can still check the archive as it extracts, skip links and report them."));
                let reason = messages::translate(ctx, reason);
                let line = rtl::short(ui, &reason, TextStyle::Body.resolve(ui.style()));
                ui.add(Label::new(line).truncate()).on_hover_text(reason);
                None
            }
        }
    }

    fn ready(browser: &[Entry], listing: Option<Vec<Entry>>, names: Option<&[String]>) -> Self {
        let rows = listing.as_deref().unwrap_or(browser);
        let subset = names.map(|names| selected_members(rows, names));
        let bytes = match &subset {
            Some(indices) => indices
                .iter()
                .fold(0u64, |n, &i| n.saturating_add(rows[i].size)),
            None => rows.iter().fold(0u64, |n, e| n.saturating_add(e.size)),
        };
        Self::Ready {
            listing,
            subset,
            bytes,
        }
    }

    fn poll(&mut self) -> anyhow::Result<()> {
        let Self::Reading(run) = self else {
            return Ok(());
        };
        *self = match run.rx.try_recv() {
            Ok(Ok(Done::Open(_, rows, _))) => Self::ready(&[], Some(rows), None),
            Ok(Ok(Done::PasswordNeeded(..))) => Self::Locked,
            Err(TryRecvError::Empty) => return Ok(()),
            // Listings reject links that staged extraction can omit. Offer an
            // explicit retry only under the chosen Skip policy.
            // The extractor still enforces every path and content check.
            Ok(Err(e))
                if run.job.options.links == LinkPolicy::Skip
                    && run
                        .archive
                        .as_deref()
                        .is_some_and(|path| Format::detect(path).is_ok_and(links::skippable)) =>
            {
                Self::SkipLinks(format!("{e:#}"))
            }
            Ok(Err(e)) => return Err(e),
            _ => anyhow::bail!("Archive worker stopped"),
        };
        Ok(())
    }
}

enum Target {
    Checking(mpsc::Receiver<Target>),
    Exists,
    Unavailable,
    New(Option<u64>),
}

impl Target {
    fn check(ctx: &Context, output: &Path) -> Self {
        // Removable disks and network shares can take several seconds to reply.
        // Changing the destination drops the old receiver and its result.
        let (tx, rx) = mpsc::channel();
        let path = output.to_owned();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Self::inspect(&path));
            wake.request_repaint();
        });
        Self::Checking(rx)
    }

    fn inspect(output: &Path) -> Self {
        match fs::symlink_metadata(output) {
            Ok(_) => return Self::Exists,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Self::Unavailable,
        }
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if parent.is_dir() {
            Self::New(available(parent))
        } else {
            Self::Unavailable
        }
    }

    fn poll(&mut self) {
        if let Self::Checking(rx) = self {
            match rx.try_recv() {
                Ok(result) => *self = result,
                Err(TryRecvError::Disconnected) => *self = Self::Unavailable,
                Err(TryRecvError::Empty) => (),
            }
        }
    }

    fn warning(&self, bytes: Option<u64>) -> Option<&'static str> {
        Some(match self {
            Self::Checking(_) => "Checking folder…",
            Self::Exists => "Choose a new folder. The destination already exists.",
            Self::Unavailable => "This location is unavailable. Choose a different folder.",
            Self::New(Some(free)) if bytes.is_some_and(|n| n > *free) => {
                "There is not enough free space."
            }
            Self::New(_) => return None,
        })
    }
}

#[cfg(windows)]
pub(super) fn available(parent: &Path) -> Option<u64> {
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut path: Vec<u16> = parent.as_os_str().encode_wide().collect();
    if !path.ends_with(&[u16::from(b'\\')]) && !path.ends_with(&[u16::from(b'/')]) {
        path.push(u16::from(b'\\')); // UNC shares need a trailing separator.
    }
    path.push(0);
    let mut free = 0;
    // SAFETY: The NUL-terminated buffer and writable u64 live through the
    // call. The two optional volume-wide totals are unused.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null_mut(), null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(unix)]
pub(super) fn available(parent: &Path) -> Option<u64> {
    // POSIX 1 KiB units. Use an absolute path so no name is parsed as an option.
    let output = std::process::Command::new("/bin/df")
        .arg("-Pk")
        .arg(parent.canonicalize().ok()?)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.lines().nth(1)?.split_ascii_whitespace();
    let mut prev = fields.next()?;
    for field in fields {
        if field
            .strip_suffix('%')
            .is_some_and(|n| n.parse::<u32>().is_ok())
        {
            return prev.parse::<u64>().ok()?.checked_mul(1024);
        }
        prev = field;
    }
    None
}

#[cfg(not(any(windows, unix)))]
pub(super) fn available(_: &Path) -> Option<u64> {
    None
}

impl App {
    pub(crate) fn archive_stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
        let metadata = fs::metadata(path).ok()?;
        Some((metadata.len(), metadata.modified().ok()?))
    }

    pub(crate) fn begin_restore(&mut self, ctx: &Context, archive: PathBuf, output: PathBuf) {
        self.recycle.reset();
        self.extract_prompt = None;
        let opened = self.archive.as_ref() == Some(&archive);
        let Some(stamp) = Self::archive_stamp(&archive)
            .filter(|stamp| !opened || self.archive_stamp == Some(*stamp))
        else {
            self.links = LinkPolicy::Reject;
            self.error = Some(tr(ctx, ARCHIVE_CHANGED).to_owned());
            ctx.request_repaint();
            return;
        };
        let task = self.extract_task(archive.clone(), output.clone());
        let job = self.job_for(&task);
        let names = match task {
            Task::ExtractSelected(_, _, names) => Some(names),
            _ => None,
        };
        let contents = if opened {
            Contents::ready(&self.rows, None, names.as_deref())
        } else {
            Contents::Reading(Box::new(Running::start(
                ctx,
                Task::Open(archive.clone()),
                job,
            )))
        };
        let target = Target::check(ctx, &output);
        self.restore = Some(Restore {
            archive,
            stamp,
            output,
            names,
            contents,
            target,
        });
        ctx.request_repaint();
    }

    pub(crate) fn restore_dialog(&mut self, ctx: &Context, c: Palette) {
        let Some(mut restore) = self.restore.take() else {
            return;
        };
        if let Err(e) = restore.contents.poll() {
            self.links = LinkPolicy::Reject;
            self.error = Some(format!("{e:#}"));
            ctx.request_repaint();
            return;
        }
        restore.target.poll();
        let mut extract = false;
        let mut open = false;
        let mut here = false;
        let mut cancel = false;
        let response = dialog(ctx, "restore-preview", c).show(ctx, |ui| {
            ui.set_width(580.);
            dialog_title(ui, Icon::Extract, "Restore preview", c);
            selection(ui, std::slice::from_ref(&restore.archive), c);
            rtl::row(ui, |ui| {
                ui.strong(tr(ctx, "Destination"));
                if ui.button(tr(ctx, "Change folder…")).clicked()
                    && let Some(path) = FileDialog::new()
                        .set_directory(restore.output.parent().unwrap_or(&self.folder))
                        .set_file_name(filename(&restore.output))
                        .set_title(locale::native(ctx, "Choose destination…"))
                        .save_file()
                {
                    restore.target = Target::check(ctx, &path);
                    restore.output = path;
                }
            });
            let path = restore.output.display().to_string();
            ui.add(Label::new(RichText::new(&path).color(c.blue)).truncate())
                .on_hover_text(path);
            ui.add_space(5.);
            let needed = restore.contents.show(ui, c, &self.rows, &restore.target);
            let warning = restore.target.warning(needed);
            if let Some(key) = warning {
                ui.colored_label(c.amber, tr(ctx, key));
            }
            let whole = restore.names.is_none();
            if whole && !self.selected.is_empty() && self.archive.as_ref() == Some(&restore.archive)
            {
                ui.colored_label(c.amber, tr(ctx, NO_SELECTION));
            }
            self.recycle_option(ui, std::slice::from_ref(&restore.archive), whole);
            let can_start = warning.is_none() && !matches!(restore.contents, Contents::Reading(_));
            action_row(ui, |ui| {
                let label = if matches!(restore.contents, Contents::SkipLinks(_)) {
                    "Extract and skip links"
                } else if restore.names.is_some() {
                    "Extract selected"
                } else {
                    "Extract all"
                };
                extract = ui.add_enabled_ui(can_start, |ui| primary(ui, label)).inner;
                here = whole && self.here_choice(ui);
                if matches!(restore.contents, Contents::Locked) {
                    open = ui.button(tr(ctx, "View contents")).clicked();
                }
                cancel = ui.button(tr(ctx, "Cancel")).clicked();
            });
        });
        if cancel || response.should_close() {
            if let Contents::Reading(run) = &restore.contents {
                run.job.cancel();
            }
        } else if extract && Self::archive_stamp(&restore.archive) != Some(restore.stamp) {
            self.error = Some(tr(ctx, ARCHIVE_CHANGED).to_owned());
            ctx.request_repaint();
        } else if extract {
            if matches!(restore.contents, Contents::SkipLinks(_)) {
                self.links = LinkPolicy::Skip;
            }
            self.recycle.begin(&restore.archive);
            let task = match restore.names {
                Some(names) => Task::ExtractSelected(restore.archive, restore.output, names),
                None => Task::Extract(restore.archive, restore.output),
            };
            self.start(ctx, task);
            if self.running.is_none() {
                self.recycle.reset(); // It was refused.
            }
        } else if open {
            self.start(ctx, Task::Open(restore.archive));
        } else if here {
            self.extract_here(ctx, vec![restore.archive]);
        } else {
            self.restore = Some(restore);
            return;
        }
        self.links = LinkPolicy::Reject;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        [
            ("docs", true, 0),
            ("docs/one", false, 7),
            ("docs2/two", false, 11),
            ("docs/sub", true, 0),
            ("docs/sub/three", false, 19),
            ("readme", false, 23),
        ]
        .into_iter()
        .map(|(name, dir, size)| Entry {
            name: name.to_owned(),
            dir,
            size,
        })
        .collect()
    }

    #[test]
    fn selection_counts_children_once_without_matching_sibling_prefixes() {
        let rows = entries();
        let names = ["docs/".into(), "docs/sub/three".into(), "readme".into()];
        let Contents::Ready { subset, bytes, .. } = Contents::ready(&rows, None, Some(&names))
        else {
            panic!()
        };
        assert_eq!(subset.unwrap(), [0, 1, 3, 4, 5]);
        assert_eq!(bytes, 49);
        assert!(matches!(
            Contents::ready(&[], Some(rows), None),
            Contents::Ready {
                subset: None,
                bytes: 60,
                ..
            }
        ));
    }

    #[test]
    fn preview_never_creates_or_merges_output() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("restored");
        assert!(matches!(Target::inspect(&path), Target::New(_)));
        assert!(!path.exists());
        assert!(matches!(
            Target::inspect(&path.join("sub")),
            Target::Unavailable
        ));
        fs::create_dir(&path)?;
        assert!(matches!(Target::inspect(&path), Target::Exists));
        let file = path.join("old");
        fs::write(&file, b"original")?;
        assert!(matches!(Target::inspect(&file), Target::Exists));
        assert_eq!(fs::read(&file)?, b"original");
        #[cfg(unix)]
        {
            let link = dir.path().join("broken");
            std::os::unix::fs::symlink(dir.path().join("missing"), &link)?;
            assert!(matches!(Target::inspect(&link), Target::Exists));
        }
        assert!(Target::New(Some(5)).warning(Some(6)).is_some());
        assert!(Target::New(Some(5)).warning(Some(5)).is_none());
        assert!(Target::New(None).warning(Some(6)).is_none());
        Ok(())
    }

    fn wait_preview(app: &mut App) -> anyhow::Result<()> {
        let restore = app.restore.as_mut().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while matches!(restore.contents, Contents::Reading(_))
            || matches!(restore.target, Target::Checking(_))
        {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
            restore.contents.poll()?;
            restore.target.poll();
        }
        Ok(())
    }

    fn click(app: &mut App, ctx: &Context, action: &str) -> FullOutput {
        let mut render = |events| {
            ctx.run(
                RawInput {
                    events,
                    ..compact_input(1.)
                },
                |ctx| app.restore_dialog(ctx, Palette::new(false)),
            )
        };
        let _ = render(vec![]);
        let preview = render(vec![]);
        let pos = visible_label(&preview, action);
        for pressed in [true, false] {
            let _ = render(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        preview
    }

    #[test]
    fn unopened_zip_waits_for_confirmation_then_restores_the_previewed_file() -> anyhow::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("notes.txt");
        let archive = dir.path().join("notes.zip");
        let output = dir.path().join("restored");
        fs::write(&source, b"original")?;
        quarkfold_engine::create(&archive, &[source], &Job::default())?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.links = LinkPolicy::Skip;
        app.begin_restore(&ctx, archive, output.clone());
        wait_preview(&mut app)?;
        assert!(!output.exists());
        visible_label(&click(&mut app, &ctx, "Extract all"), "notes.txt");
        assert_eq!(app.links, LinkPolicy::Reject);
        let run = app.running.take().unwrap();
        assert_eq!(run.job.options.links, LinkPolicy::Skip);
        let Done::Extracted(path, summary) = run.rx.recv_timeout(Duration::from_secs(30))?? else {
            panic!()
        };
        assert_eq!(path, output);
        assert_eq!(summary.bytes, 8);
        assert_eq!(fs::read(output.join("notes.txt"))?, b"original");
        Ok(())
    }

    #[test]
    fn skip_links_can_extract_a_zip_that_disallows_listing() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let alias = dir.path().join("alias");
        let target = dir.path().join("target");
        let archive = dir.path().join("links.zip");
        let output = dir.path().join("restored");
        fs::write(&alias, b"target")?;
        fs::write(&target, b"original")?;
        quarkfold_engine::create(&archive, &[alias, target], &Job::default())?;
        // As in engine/tests/links.rs, store a Unix symlink in the ZIP. Mark
        // the alias's central-directory mode without requiring host symlinks.
        let mut zip = fs::read(&archive)?;
        let i = zip
            .windows(51)
            .position(|w| w.starts_with(b"PK\x01\x02") && &w[46..] == b"alias")
            .unwrap();
        zip[i + 5] = 3;
        zip[i + 38..i + 42].copy_from_slice(&(0o120777_u32 << 16).to_le_bytes());
        fs::write(&archive, zip)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.begin_restore(&ctx, archive.clone(), output.clone());
        assert!(
            wait_preview(&mut app)
                .unwrap_err()
                .to_string()
                .contains("alias")
        );
        app.links = LinkPolicy::Skip;
        app.begin_restore(&ctx, archive, output.clone());
        wait_preview(&mut app)?;
        assert!(app.running.is_none() && !output.exists());
        // A long reason keeps its start in Arabic, which is on the right.
        let Contents::SkipLinks(reason) = &mut app.restore.as_mut().unwrap().contents else {
            panic!("no reason")
        };
        *reason = format!("Unsupported ZIP link {}", "long name ".repeat(9));
        let full = reason.clone();
        locale::initialize(&ctx);
        locale::set_arabic(&ctx, true);
        let mut render = || ctx.run(compact_input(1.), |ctx| app.dialogs(ctx));
        let _ = render();
        let _ = render();
        assert!(rtl::shows_start(
            &render(),
            &messages::translate(&ctx, &full)
        ));
        locale::set_arabic(&ctx, false);
        let _ = click(&mut app, &ctx, "Extract and skip links");
        let run = app.running.take().unwrap();
        let Done::Extracted(_, summary) = run.rx.recv_timeout(Duration::from_secs(30))?? else {
            panic!()
        };
        assert_eq!(summary.count, 1);
        assert_eq!(run.job.skipped_links(), [Path::new("alias")]);
        assert_eq!(fs::read(output.join("target"))?, b"original");
        assert!(output.join("alias").symlink_metadata().is_err());
        Ok(())
    }

    #[test]
    fn skip_links_can_extract_7z_and_rar() -> anyhow::Result<()> {
        // Each archive stores the link "alias" and the file "target".
        let samples: [(&str, &[u8]); 2] = [
            (
                "links.7z",
                b"7z\xbc\xaf'\x1c\0\x04\x09\xd4xp\x0e\0\0\0\0\0\0\0Z\0\0\0\0\0\0\0\x9dO%Ttargetorigina\
          l\x01\x04\x06\0\x02\x09\x06\x08\0\x07\x0b\x02\0\x01\x01\0\x01\x01\0\x0c\x06\x08\0\
          \x08\x0a\x01\xfc/oF\x85pr/\0\0\x05\x02\x19\x05\0\0\0\0\0\x11\x1b\0a\0l\0i\0a\0s\0\0\
          \0t\0a\0r\0g\0e\0t\0\0\0\x19\0\x15\x0a\x01\0\0\x80\xff\xa1 \0\0\0\0\0",
            ),
            (
                "links.rar",
                b"Rar!\x1a\x07\x01\0\xc5\x1a32\x03\x01\0\0|\xcbQB\x14\x02\x02\x06\x04\x06\xff\xc3\x02\
          \xfc/oF\0\x01\x05aliastarget\x88e\xe3x\x15\x02\x02\x08\x04\x08\xa4\x83\x02\x85pr/\0\
          \x01\x06targetoriginal\x19\xb2:5\x03\x05\0\0",
            ),
        ];
        let dir = tempfile::tempdir()?;
        for (name, bytes) in samples {
            let archive = dir.path().join(name);
            let output = dir.path().join(format!("{name}-restored"));
            fs::write(&archive, bytes)?;
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
            app.links = LinkPolicy::Skip;
            app.begin_restore(&ctx, archive, output.clone());
            wait_preview(&mut app)?;
            assert!(app.running.is_none() && !output.exists());
            let _ = click(&mut app, &ctx, "Extract and skip links");
            let run = app.running.take().unwrap();
            let Done::Extracted(_, summary) = run.rx.recv_timeout(Duration::from_secs(30))?? else {
                panic!()
            };
            assert_eq!(summary.count, 1);
            assert_eq!(run.job.skipped_links(), [Path::new("alias")]);
            assert_eq!(fs::read(output.join("target"))?, b"original");
            assert!(output.join("alias").symlink_metadata().is_err());
        }
        Ok(())
    }

    #[test]
    fn every_extraction_that_starts_also_ends() -> anyhow::Result<()> {
        use super::super::secret_tests::{click as press, enter, finish};
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("private.txt");
        fs::write(&file, "confidential")?;
        let archive = dir.path().join("locked.zip");
        let mut job = Job::default();
        job.set_password("correct horse".into())?;
        quarkfold_engine::create(&archive, &[file], &job)?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        let start = |app: &mut App, out: &str| {
            app.begin_restore(&ctx, archive.clone(), dir.path().join(out));
            wait_preview(app).unwrap();
            let _ = click(app, &ctx, "Extract all");
            assert!(app.restore.is_none());
        };
        let end = |app: &mut App| {
            let (started, end) = app.recycle.ended.pop().expect("no end");
            assert!(app.recycle.ended.is_empty() && app.recycle.started.is_none());
            assert_eq!(started.as_ref(), Some(&archive));
            assert_eq!(end.archive.as_ref(), Some(&archive));
            assert!(end.whole && !end.failed);
            end.cancelled
        };
        start(&mut app, "one");
        finish(&mut app, &ctx);
        assert!(app.recycle.ended.is_empty(), "the question is still open");
        press(&mut app, &ctx, "Cancel");
        assert_eq!(app.message, "Cancelled");
        assert!(end(&mut app));

        // Cancel comes when the worker has already asked.
        start(&mut app, "two");
        let run = app.running.as_ref().unwrap();
        while std::sync::Arc::strong_count(&run.job) > 1 {
            std::thread::sleep(Duration::from_millis(2));
        }
        run.job.cancel();
        finish(&mut app, &ctx);
        assert!(app.password_prompt.is_none());
        assert!(end(&mut app));

        start(&mut app, "three");
        finish(&mut app, &ctx);
        enter(&mut app, &ctx, "correct horse");
        assert!(!end(&mut app));
        assert!(dir.path().join("three/private.txt").exists());

        // Nothing is left for the next extraction if this one is refused.
        app.protect = true;
        start(&mut app, "four");
        assert!(app.error.is_some() && app.running.is_none());
        assert!(app.recycle.ended.is_empty() && app.recycle.started.is_none());
        app.recycle.begin(&archive);
        app.extract_here(&ctx, vec![archive.clone()]);
        assert!(app.recycle.started.is_none());
        Ok(())
    }

    #[test]
    fn replaced_archive_invalidates_browser_and_pending_preview() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("bundle.zip");
        let output = dir.path().join("restored");
        fs::write(&archive, b"initial")?;
        let ctx = Context::default();
        let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
        app.archive = Some(archive.clone());
        app.archive_stamp = App::archive_stamp(&archive);
        app.rows = entries();
        app.begin_restore(&ctx, archive.clone(), output.clone());
        wait_preview(&mut app)?;
        fs::write(&archive, b"replacement")?;
        let _ = click(&mut app, &ctx, "Extract all");
        assert_eq!(app.error.take().as_deref(), Some(ARCHIVE_CHANGED));
        assert!(app.running.is_none() && !output.exists());
        app.begin_restore(&ctx, archive, output);
        assert_eq!(app.error.as_deref(), Some(ARCHIVE_CHANGED));
        assert!(app.restore.is_none());
        Ok(())
    }

    #[test]
    fn a_selection_is_extracted_from_archives_without_an_index() -> anyhow::Result<()> {
        use crate::view::secret_tests::finish;
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("projects");
        fs::create_dir_all(folder.join("drafts"))?;
        fs::write(folder.join("drafts/story.txt"), "notes")?;
        fs::write(folder.join("story.txt"), "other")?;
        for ext in ["zip", "7z", "tar", "tar.zst"] {
            let archive = dir.path().join(format!("backup.{ext}"));
            let inputs = std::slice::from_ref(&folder);
            quarkfold_engine::create(&archive, inputs, &Job::default())?;
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
            finish(&mut app, &ctx);
            assert!(!app.archive_indexed && app.archive.as_ref() == Some(&archive));
            // As if there were no entries for the two folders.
            app.rows.retain(|e| !e.dir);
            app.refresh_rows();
            assert!(app.selectable() && app.folders_selectable());
            let name = |i: &usize| app.tree.entry(&app.rows, *i).name == "projects/drafts";
            let id = (0..app.rows.len() + 2).find(name).unwrap();
            app.selected.insert(id);
            let output = dir.path().join(format!("restored {ext}"));
            app.begin_restore(&ctx, archive, output.clone());
            wait_preview(&mut app)?;
            let _ = click(&mut app, &ctx, "Extract selected");
            finish(&mut app, &ctx);
            assert_eq!(app.error, None, "{ext}");
            let story = fs::read(output.join("projects/drafts/story.txt"))?;
            assert_eq!(story, b"notes");
            assert!(!output.join("projects/story.txt").exists());
        }
        Ok(())
    }

    #[test]
    fn the_preview_of_a_selection_says_what_is_extracted() -> anyhow::Result<()> {
        use crate::view::secret_tests::shown;
        let dir = tempfile::tempdir()?;
        for (name, single) in [
            ("a.zip", true),
            ("a.7z", true),
            ("a.tar.gz", true),
            ("a.rar", true),
            ("a.cab", true),
            ("old.qfold", false),
        ] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::empty());
            app.reset();
            let archive = dir.path().join(name);
            fs::write(&archive, b"fixture")?;
            app.archive_stamp = App::archive_stamp(&archive);
            app.archive = Some(archive.clone());
            app.rows = entries();
            app.selected.insert(0);
            app.begin_restore(&ctx, archive, dir.path().join("restored"));
            app.restore.as_mut().unwrap().target = Target::New(Some(1024));
            let mut render = || {
                ctx.run(compact_input(1.5), |ctx| {
                    app.restore_dialog(ctx, Palette::new(false));
                })
            };
            render();
            let output = render();
            assert_eq!(shown(&output, "Extract selected"), single, "{name}");
            assert_eq!(shown(&output, "26 B"), single, "{name}");
            assert_eq!(shown(&output, NO_SELECTION), !single, "{name}");
        }
        Ok(())
    }

    #[test]
    fn selected_preview_is_readable_and_can_be_cancelled_in_both_themes() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::empty());
            app.reset();
            theme::apply(&ctx, dark);
            let archive = dir.path().join("bundle.qfold");
            fs::write(&archive, b"fixture")?;
            app.archive_stamp = App::archive_stamp(&archive);
            app.archive = Some(archive.clone());
            app.archive_indexed = true;
            app.rows = entries();
            app.selected.insert(0);
            app.links = LinkPolicy::Skip;
            app.begin_restore(&ctx, archive, dir.path().join("restored"));
            app.restore.as_mut().unwrap().target = Target::New(Some(1024));
            let mut render = |events| {
                ctx.run(
                    RawInput {
                        events,
                        ..compact_input(1.5)
                    },
                    |ctx| app.restore_dialog(ctx, Palette::new(dark)),
                )
            };
            let _ = render(vec![]);
            let output = render(vec![]);
            for label in [
                "Restore preview",
                "Change folder…",
                "26 B",
                "1.0 KiB",
                "docs/one",
                "Extract selected",
            ] {
                visible_label(&output, label);
            }
            let pos = visible_label(&output, "Cancel");
            for pressed in [true, false] {
                let _ = render(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            assert!(app.restore.is_none() && app.running.is_none());
            assert_eq!(app.links, LinkPolicy::Reject);
        }
        Ok(())
    }
}
