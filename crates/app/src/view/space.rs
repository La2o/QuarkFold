//! Read-only inspection of the inputs to a new archive.
use super::*;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
};

// Bound both retained paths and work on deep or unusually wide input trees.
const MAX_ENTRIES: usize = 100_000;
const PATH_BUDGET: usize = 16 << 20;
const MAX_DEPTH: usize = 96;
const TOP: usize = 10;

#[derive(Default)]
struct Progress {
    stop: AtomicBool,
    files: AtomicUsize,
    checking: AtomicUsize,
    candidates: AtomicUsize,
}

pub(crate) struct Space {
    progress: Arc<Progress>,
    result: mpsc::Receiver<Report>,
    report: Option<Report>,
}

impl Drop for Space {
    fn drop(&mut self) {
        self.progress.stop.store(true, Relaxed);
    }
}

type Item = (u64, PathBuf);

#[derive(Default)]
struct Report {
    groups: [u64; 3],
    total: u64,
    folders: Vec<Item>,
    largest: Vec<Item>,
    copies: Vec<(u64, PathBuf, PathBuf)>,
    duplicate_bytes: u64,
    duplicate_count: usize,
    skipped: usize,
    partial: bool,
    incomplete: bool,
}

impl Report {
    fn record_copy(&mut self, n: u64, original: &Path, copy: &Path) {
        self.duplicate_count += 1;
        self.duplicate_bytes += n;
        if self.copies.len() < TOP {
            self.copies.push((n, original.to_owned(), copy.to_owned()));
        }
    }
}

fn category(path: &Path) -> usize {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    match ext.to_ascii_lowercase().as_str() {
        "txt" | "csv" | "tsv" | "json" | "xml" | "html" | "md" | "log" | "sql" | "rs" | "py"
        | "cpp" | "c" | "h" | "js" | "ts" | "css" | "svg" | "bmp" | "wav" => 0,
        "jpg" | "jpeg" | "png" | "gif" | "avif" | "webp" | "heic" | "mp4" | "mkv" | "webm"
        | "mp3" | "m4a" | "flac" | "zip" | "7z" | "rar" | "qfold" | "gz" | "xz" | "zst"
        | "docx" | "xlsx" | "pptx" | "apk" | "jar" => 1,
        _ => 2,
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

fn rank(list: &mut Vec<Item>, path: &Path, bytes: u64) {
    let index = list.partition_point(|(n, _)| *n >= bytes);
    if index < TOP {
        list.insert(index, (bytes, path.to_owned()));
        list.truncate(TOP);
    }
}

#[derive(Default)]
struct Scan {
    report: Report,
    paths: Vec<Item>,
    entries: usize,
    path_bytes: usize,
}

impl Scan {
    fn walk(&mut self, path: &Path, depth: usize, progress: &Progress) {
        if self.entries >= MAX_ENTRIES || depth >= MAX_DEPTH {
            self.report.partial = true;
            return;
        }
        self.entries += 1;
        let meta = match path.symlink_metadata() {
            Ok(m) if !linked(&m) => m,
            _ => {
                self.report.skipped += 1;
                return;
            }
        };
        if meta.is_dir() {
            let Ok(entries) = path.read_dir() else {
                self.report.skipped += 1;
                return;
            };
            let start = self.report.total;
            for entry in entries {
                if progress.stop.load(Relaxed) || self.report.partial {
                    break;
                }
                if let Ok(entry) = entry {
                    self.walk(&entry.path(), depth + 1, progress);
                } else {
                    self.report.skipped += 1;
                }
            }
            if depth > 0 {
                rank(&mut self.report.folders, path, self.report.total - start);
            }
        } else if meta.is_file() {
            let n = meta.len();
            let Some(total) = self.report.total.checked_add(n) else {
                self.report.partial = true;
                return;
            };
            self.report.total = total;
            self.report.groups[category(path)] += n;
            progress.files.fetch_add(1, Relaxed);
            rank(&mut self.report.largest, path, n);
            if n != 0 {
                self.path_bytes = self.path_bytes.saturating_add(path.as_os_str().len());
                if self.path_bytes <= PATH_BUDGET {
                    self.paths.push((n, path.to_owned()));
                } else {
                    self.report.incomplete = true;
                }
            }
        } else {
            self.report.skipped += 1;
        }
    }

    fn run(mut inputs: Vec<PathBuf>, progress: &Progress) -> Report {
        let mut scan = Self::default();
        inputs.sort_unstable();
        // Exclude descendants of previously selected folders, so e.g. a
        // separately selected child never appears as a duplicate of itself.
        let mut last: Option<PathBuf> = None;
        let depth = usize::from(inputs.len() > 1);
        for path in inputs {
            if progress.stop.load(Relaxed) || scan.report.partial {
                break;
            }
            if last.as_ref().is_some_and(|parent| path.starts_with(parent)) {
                continue;
            }
            if path
                .ancestors()
                .skip(1)
                .filter(|p| !p.as_os_str().is_empty())
                .any(|p| match p.symlink_metadata() {
                    Ok(m) => linked(&m),
                    Err(_) => true,
                })
            {
                scan.report.skipped += 1;
                continue;
            }
            scan.walk(&path, depth, progress);
            last = Some(path);
        }
        scan.paths.sort_unstable_by_key(|p| std::cmp::Reverse(p.0));
        progress.candidates.store(scan.paths.len(), Relaxed);
        let mut buffer = vec![0; 128 << 10];
        let mut checked = 0;
        for group in scan.paths.chunk_by(|a, b| a.0 == b.0) {
            if progress.stop.load(Relaxed) {
                break;
            }
            if group.len() == 1 {
                checked += 1;
                continue;
            }
            // For a pair, compare once and stop at the first differing byte.
            if let [(n, a), (_, b)] = group {
                checked += 2;
                progress.checking.store(checked, Relaxed);
                match identical(a, b, *n, progress, &mut buffer) {
                    Ok(true) => scan.report.record_copy(*n, a, b),
                    Ok(false) => {}
                    Err(_) => scan.report.incomplete = true,
                }
                continue;
            }
            let mut first = HashMap::new();
            for (n, path) in group {
                if progress.stop.load(Relaxed) {
                    return scan.report;
                }
                checked += 1;
                progress.checking.store(checked, Relaxed);
                // Fingerprints only shortlist candidates. Compare both full
                // streams before counting even one byte as a duplicate.
                let Ok(hash) = fingerprint(path, *n, progress, &mut buffer) else {
                    scan.report.incomplete = true;
                    continue;
                };
                let original = first.entry(hash).or_insert(path);
                if *original == path {
                    continue;
                }
                if !identical(original, path, *n, progress, &mut buffer).unwrap_or(false) {
                    scan.report.incomplete = true;
                    continue;
                }
                scan.report.record_copy(*n, original, path);
            }
        }
        scan.report
    }
}

fn open(path: &Path, expected: u64) -> io::Result<fs::File> {
    let metadata = path.symlink_metadata()?;
    if linked(&metadata) || !metadata.is_file() || metadata.len() != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut settings = fs::OpenOptions::new();
    settings.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        settings.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = settings.open(path)?;
    let actual = file.metadata()?;
    if linked(&actual) || !actual.is_file() || actual.len() != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if actual.dev() != metadata.dev() || actual.ino() != metadata.ino() {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(file)
}

fn fingerprint(path: &Path, mut n: u64, progress: &Progress, buf: &mut [u8]) -> io::Result<u64> {
    let mut input = open(path, n)?;
    let mut hash = DefaultHasher::new();
    while n > 0 {
        if progress.stop.load(Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let count = n.min(buf.len() as u64) as usize;
        input.read_exact(&mut buf[..count])?;
        hash.write(&buf[..count]);
        n -= count as u64;
    }
    Ok(hash.finish())
}

fn identical(
    a: &Path,
    b: &Path,
    mut n: u64,
    progress: &Progress,
    buf: &mut [u8],
) -> io::Result<bool> {
    let (mut left, mut right) = (open(a, n)?, open(b, n)?);
    let (x, y) = buf.split_at_mut(buf.len() / 2);
    while n > 0 && !progress.stop.load(Relaxed) {
        let count = n.min(x.len() as u64) as usize;
        left.read_exact(&mut x[..count])?;
        right.read_exact(&mut y[..count])?;
        if x[..count] != y[..count] {
            return Ok(false);
        }
        n -= count as u64;
    }
    Ok(n == 0 && left.read(&mut [0])? == 0 && right.read(&mut [0])? == 0)
}

fn share(bytes: u64, total: u64) -> f32 {
    bytes as f32 / total.max(1) as f32
}

fn top_items(ui: &mut Ui, title: &str, items: &[Item], total: u64, c: Palette) {
    if items.is_empty() {
        return;
    }
    ui.add_space(8.);
    ui.strong(tr(ui.ctx(), title));
    for (bytes, path) in items {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 238.).max(85.);
            ui.add_sized([width, 18.], Label::new(filename(path)).truncate())
                .on_hover_text(path.display().to_string());
            ui.add(
                ProgressBar::new(share(*bytes, total))
                    .desired_width(110.)
                    .desired_height(7.)
                    .fill(c.blue),
            );
            ui.label(size(*bytes));
        });
    }
}

impl Report {
    fn show(&self, ui: &mut Ui, c: Palette) {
        ui.colored_label(c.muted, tr(ui.ctx(), "Estimates by file type"));
        for ((label, color), bytes) in [
            ("Likely to shrink", c.green),
            ("Already compressed", c.blue),
            ("Other files", c.muted),
        ]
        .into_iter()
        .zip(self.groups)
        {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 238.).max(85.);
                ui.add_sized([width, 18.], Label::new(tr(ui.ctx(), label)).truncate())
                    .on_hover_text(tr(ui.ctx(), label));
                ui.add(
                    ProgressBar::new(share(bytes, self.total))
                        .desired_width(110.)
                        .desired_height(7.)
                        .fill(color),
                );
                ui.label(size(bytes));
            });
        }
        ui.add_space(5.);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr(ui.ctx(), "Identical copies"));
            ui.colored_label(
                c.violet,
                format!(
                    "{}  ·  {}",
                    self.duplicate_count,
                    size(self.duplicate_bytes)
                ),
            );
        });
        if self.incomplete {
            ui.colored_label(c.amber, tr(ui.ctx(), "Duplicate check incomplete."));
        }
        if !self.copies.is_empty() {
            ui.collapsing(tr(ui.ctx(), "Matching files"), |ui| {
                for (bytes, first, other) in &self.copies {
                    ui.strong(size(*bytes));
                    for file in [first, other] {
                        ui.add(Label::new(file.display().to_string()).truncate())
                            .on_hover_text(file.display().to_string());
                    }
                }
            });
        }
        top_items(ui, "Largest folders", &self.folders, self.total, c);
        top_items(ui, "Largest files", &self.largest, self.total, c);
    }
}

impl App {
    pub(super) fn open_space(&mut self, ctx: &Context, inputs: Vec<PathBuf>) {
        if self.space.is_some() || inputs.is_empty() {
            return;
        }
        let (send, result) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        let worker = Arc::clone(&progress);
        let wake = ctx.clone();
        // On a failed spawn the sender is dropped and the dialog reports it.
        let _ = std::thread::Builder::new()
            .name("space-breakdown".into())
            .spawn(move || {
                let report = Scan::run(inputs, &worker);
                if send.send(report).is_ok() {
                    wake.request_repaint();
                }
            });
        self.space = Some(Space {
            progress,
            result,
            report: None,
        });
    }

    pub(super) fn space_dialog(&mut self, ctx: &Context) {
        let Some(space) = self.space.as_mut() else {
            return;
        };
        let c = Palette::new(self.dark);
        let mut pending = false;
        if space.report.is_none() {
            match space.result.try_recv() {
                Ok(report) => space.report = Some(report),
                Err(TryRecvError::Empty) => {
                    pending = true;
                    ctx.request_repaint_after(Duration::from_millis(125));
                }
                Err(TryRecvError::Disconnected) => {}
            }
        }
        let mut close = false;
        let response = dialog(ctx, "space-breakdown", c).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 80.).clamp(365., 540.));
            dialog_title(ui, Icon::Bench, "Space breakdown", c);
            let files = space.progress.files.load(Relaxed);
            if let Some(report) = &space.report {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "{}  ·  {} {}",
                        size(report.total),
                        files,
                        tr(ctx, "Files")
                    ));
                    if report.skipped > 0 {
                        ui.colored_label(
                            c.amber,
                            format!("{}  {}", tr(ctx, "Skipped items"), report.skipped),
                        );
                    }
                });
                if report.partial {
                    ui.colored_label(c.amber, tr(ctx, "Scan limit reached. Results are partial."));
                }
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 234.).clamp(90., 455.))
                    .show(ui, |ui| report.show(ui, c));
            } else if pending {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let checking = space.progress.checking.load(Relaxed);
                    if checking == 0 {
                        ui.label(format!("{}  ·  {files}", tr(ctx, "Scanning files")));
                    } else {
                        let candidates = space.progress.candidates.load(Relaxed);
                        ui.label(format!(
                            "{}  ·  {checking}/{candidates}",
                            tr(ctx, "Checking for duplicates")
                        ));
                    }
                });
            } else {
                ui.label(tr(ctx, "Scan failed"));
            }
            action_row(ui, |ui| {
                close = primary(ui, if pending { "Cancel" } else { "Close" })
            });
        });
        if close || response.should_close() {
            self.space = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_roots_and_identical_files_are_counted_once() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let sub = root.join("sub");
        fs::create_dir(&sub)?;
        fs::write(sub.join("file.txt"), b"abc")?;
        fs::write(sub.join("copy.log"), b"abc")?;
        fs::write(sub.join("not-the-same.txt"), b"cba")?;
        fs::write(root.join("image.JPEG"), b"12345")?;
        fs::write(root.join("unknown"), b"123456")?;
        let progress = Progress::default();
        let report = Scan::run(vec![sub.clone(), root, sub.clone()], &progress);
        assert_eq!(progress.files.load(Relaxed), 5);
        assert_eq!(report.total, 20);
        assert_eq!(report.groups, [9, 5, 6]);
        assert_eq!(report.duplicate_count, 1);
        assert_eq!(report.duplicate_bytes, 3);
        assert_eq!(report.copies.len(), 1);
        assert!(report.folders.contains(&(9, sub)));
        assert_eq!(report.largest[0].0, 6);
        assert!(!report.incomplete);
        Ok(())
    }

    #[test]
    fn full_stream_comparison_checks_tail_and_obeys_cancellation() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let a = root.join("a");
        let b = root.join("b");
        fs::write(&a, b"abcdefgh")?;
        fs::write(&b, b"abcdefgz")?;
        let progress = Progress::default();
        let mut buf = [0; 6];
        assert!(!identical(&a, &b, 8, &progress, &mut buf)?);
        let report = Scan::run(vec![root.clone()], &progress);
        assert_eq!(report.duplicate_count, 0);
        assert!(!report.incomplete);
        fs::write(&b, b"abcdefgh")?;
        assert!(identical(&a, &b, 8, &progress, &mut buf)?);
        assert_eq!(Scan::run(vec![root], &progress).duplicate_bytes, 8);
        progress.stop.store(true, Relaxed);
        assert!(!identical(&a, &b, 8, &progress, &mut buf)?);
        assert_eq!(Scan::run(vec![a, b], &progress).total, 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinks_including_intermediate_selected_components() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let real = root.join("real");
        let link = root.join("link");
        fs::create_dir(&real)?;
        fs::write(real.join("data"), b"123")?;
        std::os::unix::fs::symlink(&real, &link)?;
        let report = Scan::run(vec![root], &Progress::default());
        assert_eq!((report.total, report.skipped), (3, 1));
        let report = Scan::run(vec![link.join("data")], &Progress::default());
        assert_eq!((report.total, report.skipped), (0, 1));
        Ok(())
    }

    #[test]
    fn space_breakdown_keeps_close_visible_with_long_lists() {
        for dark in [true, false] {
            let ctx = Context::default();
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.space = Some(Space {
                progress: Arc::default(),
                result: mpsc::channel().1,
                report: Some(Report {
                    total: 100,
                    groups: [50, 20, 30],
                    folders: vec![(50, root.clone()); TOP],
                    largest: vec![(30, root); TOP],
                    ..Report::default()
                }),
            });
            for _ in 0..2 {
                let _ = ctx.run(compact_input(1.5), |ctx| app.space_dialog(ctx));
            }
            let output = ctx.run(compact_input(1.5), |ctx| app.space_dialog(ctx));
            for label in [
                "Space breakdown",
                "Likely to shrink",
                "Identical copies",
                "Close",
            ] {
                visible_label(&output, label);
            }
        }
    }
}
