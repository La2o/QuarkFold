//! Copy-on-write edits. Archive member names are logical strings and never
//! used as filesystem paths by the editor. All staging goes through extract().
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Edits {
    /// Files or folders to add at the archive root.
    pub add: Vec<PathBuf>,
    /// Exact paths, with forward slashes. Directories include their descendants.
    pub remove: Vec<String>,
    /// Original path and new archive path, applied simultaneously.
    pub rename: Vec<(String, String)>,
}

pub fn edit(archive: &Path, output: &Path, changes: &Edits, job: &Job) -> Result<Summary> {
    ensure!(
        !changes.add.is_empty() || !changes.remove.is_empty() || !changes.rename.is_empty(),
        "Choose at least one change"
    );
    let format = Format::for_creation(output)?;
    ensure!(
        matches!(format, Zip | Seven | Qf) && Format::detect(archive)? == format,
        "Edit requires matching ZIP, 7Z or .qfold input and output"
    );
    ensure!(job.checkpoint.is_none(), "Editing does not use checkpoints");
    build(
        output,
        &[],
        job,
        format,
        job.options.qfold_mode,
        Some((archive, changes)),
    )
}

pub(super) fn workspace() -> Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    Ok(builder.prefix("quarkfold-edit-").tempdir()?)
}

pub(super) fn plan(
    archive: &Path,
    changes: &Edits,
    output: &Path,
    workspace: &Path,
    job: &Job,
) -> Result<(Vec<Source>, Index)> {
    let mut actions = HashMap::new();
    for (name, target) in changes
        .remove
        .iter()
        .map(|n| (n, None))
        .chain(changes.rename.iter().map(|(a, b)| (a, Some(b.as_str()))))
    {
        ensure!(
            actions.insert(name.as_str(), target).is_none(),
            "Conflicting edits for {name}"
        );
    }
    for path in actions.keys() {
        for (n, _) in path.match_indices('/') {
            ensure!(
                !actions.contains_key(&path[..n]),
                "Overlapping edits for {path}"
            );
        }
    }
    let mut sources = if changes.add.is_empty() {
        vec![]
    } else {
        collect(&changes.add, Some(output), job)?.0
    };
    let tree = workspace.join("contents");
    crate::extract(archive, &tree, job)?;
    let mut roots = fs::read_dir(&tree)?
        .map(|item| item.map(|v| v.path()))
        .collect::<io::Result<Vec<_>>>()?;
    roots.sort();
    let existing = if roots.is_empty() {
        vec![]
    } else {
        collect(&roots, None, job)?.0
    };
    let mut missing: HashSet<_> = actions.keys().copied().collect();
    for mut source in existing {
        let name = &source.entry.name;
        missing.remove(name.as_str());
        let prefix = name
            .match_indices('/')
            .map(|(n, _)| n)
            .chain([name.len()])
            .find(|&n| actions.contains_key(&name[..n]));
        if let Some(n) = prefix {
            let Some(to) = actions[&name[..n]] else {
                continue;
            };
            source.entry.name = format!("{to}{}", &name[n..]);
        }
        sources.push(source);
    }
    if let Some(name) = missing.iter().next() {
        anyhow::bail!("Missing archive path: {name}");
    }
    ensure!(!sources.is_empty(), "An edit must leave at least one entry");
    let mut index = Index::default();
    let mut files = HashSet::new();
    for s in &sources {
        index.register(&s.entry, job)?;
        if !s.entry.dir {
            files.insert(s.entry.name.nfc().collect::<String>().to_lowercase());
        }
    }
    for name in &index.names {
        for (n, _) in name.match_indices('/') {
            ensure!(
                !files.contains(&name[..n]),
                "File used as a directory in {name}"
            );
        }
    }
    job.begin("Rebuilding", Format::detect(output)?);
    job.archive_bytes(0);
    Ok((sources, index))
}

#[test]
fn cancellation_after_rebuilding_discards_the_staged_archive() -> Result<()> {
    let root = tempfile::tempdir()?;
    let file = root.path().join("sample");
    fs::write(&file, b"sample content")?;
    for suffix in ["qfold", "7z", "zip"] {
        let original = root.path().join(format!("original.{suffix}"));
        let output = root.path().join(format!("updated.{suffix}"));
        create(&original, std::slice::from_ref(&file), &Job::default())?;
        let before = fs::read(&original)?;
        let count = fs::read_dir(root.path())?.count();
        let changes = Edits {
            rename: vec![("sample".into(), "renamed".into())],
            ..Edits::default()
        };
        let job = Job {
            cancel_after_staging: true,
            ..Job::default()
        };
        let result = edit(&original, &output, &changes, &job);
        assert!(
            job.cancelled.load(Relaxed),
            "Edit failed before staging: {:?}",
            result.err()
        );
        assert!(result.is_err());
        assert!(!output.exists());
        assert_eq!(fs::read(&original)?, before);
        assert_eq!(fs::read_dir(root.path())?.count(), count);
    }
    Ok(())
}
