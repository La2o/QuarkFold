use super::*;
use anyhow::{Context as _, Result, bail, ensure};
use std::collections::HashSet;

const EXTRACT_HERE: &str = "--extract-here";

fn creation_input(path: PathBuf) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let name = path
        .file_name()
        .context("Choose an item below the drive root")?;
    ensure!(name.to_str().is_some(), "Filename is not UTF-8");
    let metadata = path
        .symlink_metadata()
        .with_context(|| format!("Cannot access {}", path.display()))?;
    // Let the creation dialog choose how to handle links. Do not
    // canonicalize the selection or inspect the target on launch.
    #[cfg(windows)]
    let link = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let link = metadata.is_symlink();
    ensure!(
        link || metadata.is_file() || metadata.is_dir(),
        "Unsupported special file {}",
        path.display()
    );
    Ok(path)
}

/// Validate the whole selection first, so that nothing is left out unseen and
/// nothing is written if one of the paths is wrong.
fn selected_archives(ctx: &Context, args: impl Iterator<Item = PathBuf>) -> Result<Vec<PathBuf>> {
    let paths = args.map(std::path::absolute);
    let paths = paths.collect::<std::io::Result<Vec<_>>>()?;
    ensure!(!paths.is_empty(), "Choose an archive to extract.");
    for path in &paths {
        let metadata = path
            .metadata()
            .with_context(|| format!("Cannot access {}", path.display()))?;
        if metadata.is_file() && Format::detect(path).is_ok() {
            continue;
        }
        ensure!(paths.len() > 1, "Choose a supported archive to extract.");
        let reason = "{0} is not a supported archive. Choose only archives.";
        bail!(locale::render(ctx, reason, &[&filename(path)]));
    }
    Ok(paths)
}

pub(super) fn app_icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/quarkfold.png"))
        .expect("Embedded app icon")
}

fn arguments() -> Vec<PathBuf> {
    std::env::args_os().skip(1).map(PathBuf::from).collect()
}

/// Whether the program starts with the small window instead of the main one.
fn is_small(args: &[PathBuf]) -> bool {
    args.first()
        .is_some_and(|verb| verb == Path::new(EXTRACT_HERE))
}

/// The app in the small window. It neither looks for updates nor cleans up,
/// because it only does this one thing.
fn small_app(ctx: &Context, args: Vec<PathBuf>) -> Option<App> {
    is_small(&args).then(|| App::with_args(ctx, args.into_iter()))
}

pub(super) fn options() -> eframe::NativeOptions {
    let mut options = main_options();
    if is_small(&arguments()) {
        // It has its own size and leaves the place of the main window alone.
        options.persist_window = false;
        options.centered = true;
        options.viewport = ViewportBuilder::default()
            .with_title("QuarkFold")
            .with_icon(app_icon())
            .with_inner_size(view::SMALL)
            .with_min_inner_size(view::SMALL);
    }
    options
}

fn main_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        persist_window: !cfg!(windows),
        // Monitor layouts belong to this PC, even with roaming profiles.
        #[cfg(windows)]
        persistence_path: std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|root| root.join("QuarkFold").join("window.ron")),
        viewport: ViewportBuilder::default()
            .with_title(concat!("QuarkFold ", env!("CARGO_PKG_VERSION")))
            .with_icon(app_icon())
            .with_inner_size([1050., 660.])
            .with_min_inner_size([830., 480.])
            .with_drag_and_drop(true),
        ..Default::default()
    }
}

pub(super) fn app(cc: &eframe::CreationContext<'_>) -> App {
    if let Some(app) = small_app(&cc.egui_ctx, arguments()) {
        return app;
    }
    #[cfg(windows)]
    placement::restore(cc);
    App::new(&cc.egui_ctx)
}

impl App {
    pub(super) fn launch(
        &mut self,
        ctx: &Context,
        mut args: impl Iterator<Item = PathBuf>,
    ) -> Result<()> {
        let first = args.next().unwrap_or_else(home);
        if first == Path::new("--create") {
            // Validate the whole Explorer selection before changing the visible folder.
            let paths = args.map(creation_input).collect::<Result<Vec<_>>>()?;
            let parent = paths
                .first()
                .context("Choose a file or folder")?
                .parent()
                .context("Choose an item below the drive root")?;
            self.browse(parent.to_owned());
            if self.error.is_some() {
                return Ok(());
            }
            self.highlight(parent, &paths);
            self.pending = paths;
            return Ok(());
        }
        if first == Path::new("--extract") {
            return self.launch_extract(ctx, args);
        }
        if first == Path::new(EXTRACT_HERE) {
            let archives = selected_archives(ctx, args);
            self.open_small(ctx, archives);
            return Ok(());
        }
        ensure!(args.next().is_none(), "Choose one item to open or extract.");
        let path = std::path::absolute(first)?;
        let metadata = path
            .metadata()
            .with_context(|| format!("Cannot access {}", path.display()))?;
        if metadata.is_dir() {
            self.browse(path);
            return Ok(());
        }
        let parent = path
            .parent()
            .context("Choose an item below the drive root")?;
        self.browse(parent.to_owned());
        self.highlight(parent, std::slice::from_ref(&path));
        self.start(ctx, Task::Open(path));
        Ok(())
    }

    /// Only prepares a window. The user still has to choose there.
    fn launch_extract(&mut self, ctx: &Context, args: impl Iterator<Item = PathBuf>) -> Result<()> {
        let paths = selected_archives(ctx, args)?;
        let parent = paths[0]
            .parent()
            .context("Choose an item below the drive root")?;
        self.browse(parent.to_owned());
        self.highlight(parent, &paths);
        self.open_batch(paths);
        Ok(())
    }

    /// Select the rows of these paths. A search result can span folders, but
    /// only the first one is shown.
    fn highlight(&mut self, parent: &Path, paths: &[PathBuf]) {
        let visible: HashSet<_> = paths
            .iter()
            .filter(|p| p.parent() == Some(parent))
            .filter_map(|p| p.file_name()?.to_str())
            .collect();
        self.selected.extend(
            self.rows
                .iter()
                .enumerate()
                .filter_map(|(i, row)| visible.contains(row.name.as_str()).then_some(i)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(verb: &str, path: &Path) -> App {
        let args = [PathBuf::from(verb), path.to_owned()];
        App::with_args(&Context::default(), args.into_iter())
    }

    #[test]
    fn create_prompts_for_files_and_folders() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for input in [root.join("src"), root.join("Cargo.toml")] {
            let app = start("--create", &input);
            assert_eq!(app.pending, [input]);
            assert!(app.running.is_none() && app.error.is_none());
        }
    }

    #[test]
    fn create_keeps_the_full_selection_but_only_highlights_visible_inputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("صور العائلة (1)");
        let file = dir.path().join("notes & résumé.txt");
        let other = dir.path().join("other folder");
        let elsewhere = other.join("報告 2026.txt");
        fs::create_dir(&folder)?;
        fs::create_dir(&other)?;
        fs::write(&file, [])?;
        fs::write(&elsewhere, [])?;
        fs::write(dir.path().join("報告 2026.txt"), [])?;
        let args = [
            PathBuf::from("--create"),
            file.clone(),
            elsewhere.clone(),
            folder.clone(),
        ];
        let app = App::with_args(&Context::default(), args.into_iter());
        assert!(app.error.is_none() && app.running.is_none() && app.extract_prompt.is_none());
        assert_eq!(app.folder, dir.path());
        assert_eq!(app.pending, [file.clone(), elsewhere, folder.clone()]);
        assert_eq!(app.inputs(), [folder, file]);
        Ok(())
    }

    #[test]
    fn invalid_batches_never_prepare_partial_actions() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("one.zip");
        let second = dir.path().join("two.zip");
        fs::write(&archive, [])?;
        fs::write(&second, [])?;
        let text = dir.path().join("notes.txt");
        fs::write(&text, [])?;
        for args in [
            vec![PathBuf::from("--create")],
            vec![
                PathBuf::from("--create"),
                archive.clone(),
                dir.path().join("missing"),
                second.clone(),
            ],
            vec![PathBuf::from("--extract")],
            vec![
                PathBuf::from("--extract"),
                archive.clone(),
                text.clone(),
                second.clone(),
            ],
            vec![
                PathBuf::from("--extract"),
                archive.clone(),
                dir.path().join("missing.zip"),
            ],
            vec![archive, second],
        ] {
            let app = App::with_args(&Context::default(), args.into_iter());
            assert!(app.error.is_some());
            assert!(app.selected.is_empty() && app.pending.is_empty());
            assert!(app.running.is_none() && app.extract_prompt.is_none());
            assert!(!app.batch.is_open());
        }
        Ok(())
    }

    #[test]
    fn extract_prepares_one_window_for_several_archives() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let elsewhere = dir.path().join("other");
        fs::create_dir(&elsewhere)?;
        let archives = [
            dir.path().join("صور (1).zip"),
            dir.path().join("b & c.TAR.ZST"),
            elsewhere.join("d.7z"),
        ];
        for archive in &archives {
            fs::write(archive, [])?;
        }
        let verb = std::iter::once(PathBuf::from("--extract"));
        let app = App::with_args(&Context::default(), verb.chain(archives.clone()));
        assert!(app.error.is_none() && app.running.is_none() && app.extract_prompt.is_none());
        assert_eq!(app.batch.archives, archives);
        assert_eq!(app.folder, dir.path());
        assert_eq!(app.selected.len(), 2);
        assert_eq!(fs::read_dir(dir.path())?.count(), 3);

        let text = dir.path().join("notes.txt");
        fs::write(&text, [])?;
        let args = [PathBuf::from("--extract"), archives[0].clone(), text];
        let app = App::with_args(&Context::default(), args.into_iter());
        assert!(app.error.unwrap().starts_with("notes.txt "));
        Ok(())
    }

    #[test]
    fn extract_here_starts_at_once_or_writes_nothing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("input").join("notes.txt");
        fs::create_dir(dir.path().join("input"))?;
        fs::write(&input, "text")?;
        let work = dir.path().join("work");
        fs::create_dir(&work)?;
        let archives = ["a.zip", "b.7z", "c.TAR.ZST"].map(|name| work.join(name));
        for archive in &archives {
            quarkfold_engine::create(archive, std::slice::from_ref(&input), &Job::default())?;
        }
        let other = work.join("other.txt");
        fs::write(&other, "text")?;
        let ctx = Context::default();
        let start = |paths: &[&PathBuf]| {
            let verb = std::iter::once(PathBuf::from(EXTRACT_HERE));
            small_app(&ctx, verb.chain(paths.iter().map(|&p| p.clone())).collect()).unwrap()
        };
        let missing = work.join("missing.zip");
        for wrong in [&missing, &other] {
            for paths in [vec![wrong], vec![&archives[0], wrong, &archives[1]], vec![]] {
                let app = start(&paths);
                assert!(app.error.is_some() && app.running.is_none());
                assert!(app.here.is_open() && !app.batch.is_open());
                assert!(app.rows.is_empty(), "no folder is read");
            }
        }
        assert_eq!(fs::read_dir(&work)?.count(), 4);
        for (count, name) in [(1, "notes.txt"), (3, "notes (4).txt")] {
            let mut app = start(&archives.iter().take(count).collect::<Vec<_>>());
            assert!(app.running.is_some() && app.error.is_none());
            assert!(app.rows.is_empty());
            while app.running.is_some() {
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(work.join(name).is_file(), "{name}");
            assert!(!app.batch.is_open());
            // Nothing looks for a new version of the program.
            assert!(matches!(app.updates, updates::Updates::Idle));
        }
        assert_eq!(fs::read_dir(&work)?.count(), 8);
        for verb in ["--extract", "--create", "a.zip"] {
            assert!(small_app(&ctx, vec![verb.into()]).is_none());
        }
        Ok(())
    }

    #[test]
    fn extract_waits_for_a_choice_and_preserves_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("ملفات (1) & sample.TAR.ZST");
        fs::write(&input, []).unwrap();
        let app = start("--extract", &input);
        assert_eq!(app.extract_prompt.as_ref(), Some(&input));
        assert!(app.running.is_none() && app.error.is_none());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        let create = start("--create", &input);
        assert_eq!(create.pending, [input]);
        assert!(create.running.is_none());
    }

    #[test]
    fn extract_rejects_unavailable_or_unsupported_inputs() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for input in [root.join("Cargo.toml"), root.join("missing.zip"), root] {
            let app = start("--extract", &input);
            assert!(app.error.is_some());
            assert!(app.extract_prompt.is_none() && app.running.is_none());
        }
    }
}
