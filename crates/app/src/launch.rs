use super::*;
use anyhow::{Context as _, Result, ensure};

impl App {
    pub(super) fn launch(
        &mut self,
        ctx: &Context,
        mut args: impl Iterator<Item = PathBuf>,
    ) -> Result<()> {
        let first = args.next().unwrap_or_else(home);
        let create = first == Path::new("--create");
        let extract = first == Path::new("--extract");
        let path = if create || extract {
            args.next().context("Choose a file or folder")?
        } else {
            first
        };
        ensure!(
            args.next().is_none(),
            "Select one item in Explorer, or use Add in QuarkFold to select several."
        );
        let path = std::path::absolute(path)?;
        let metadata = path
            .metadata()
            .with_context(|| format!("Cannot access {}", path.display()))?;
        if !create && !extract && metadata.is_dir() {
            self.browse(path);
            return Ok(());
        }
        let parent = path
            .parent()
            .context("Choose an item below the drive root")?;
        if extract {
            ensure!(
                metadata.is_file() && Format::detect(&path).is_ok(),
                "Choose a supported archive to extract."
            );
        }
        self.browse(parent.to_owned());
        if let Some(i) = self
            .rows
            .iter()
            .position(|e| Some(e.name.as_ref()) == path.file_name())
        {
            self.selected.insert(i);
        }
        // Explorer verbs only prepare a dialog. A user action is required to write files.
        if create {
            self.pending.push(path);
        } else if extract {
            self.extract_prompt = Some(path);
        } else {
            self.start(ctx, Task::Open(path));
        }
        Ok(())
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
