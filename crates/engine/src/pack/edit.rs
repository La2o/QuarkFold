//! Copy-on-write edits. Archive member names are logical strings and never
//! used as filesystem paths by the editor. All staging goes through extract().
//! Edits that need no staging are in carry.rs.
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Edits {
    /// Files or folders to add at the archive root.
    pub add: Vec<PathBuf>,
    /// A file or folder on disk and its exact path in the archive, with forward slashes.
    pub add_as: Vec<(PathBuf, String)>,
    /// Exact paths, with forward slashes. Directories include their descendants.
    pub remove: Vec<String>,
    /// Original path and new archive path, applied simultaneously.
    pub rename: Vec<(String, String)>,
    /// Compress everything again with the chosen preset. Otherwise an edit of
    /// a QFold v6 archive copies the compressed data that stays the same.
    pub recompress: bool,
}

pub(super) type Actions<'a> = HashMap<&'a str, Option<&'a str>>;

pub(super) fn actions(changes: &Edits) -> Result<Actions<'_>> {
    let mut actions = HashMap::new();
    for (_, name) in &changes.rename {
        // Longer parts could be written, but never extracted again.
        ensure!(
            name.split('/')
                .all(|part| part.encode_utf16().count() <= 255),
            "Name part longer than 255 characters in {name}"
        );
    }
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
    Ok(actions)
}

pub(super) fn names<'a>(actions: &Actions<'a>) -> HashSet<&'a str> {
    actions.keys().copied().collect()
}

pub(super) fn all_found(missing: &HashSet<&str>) -> Result<()> {
    if let Some(name) = missing.iter().next() {
        anyhow::bail!("Missing archive path: {name}");
    }
    Ok(())
}

/// The new name of an entry, or nothing if it is removed.
pub(super) fn relocate(
    name: &str,
    actions: &Actions<'_>,
    missing: &mut HashSet<&str>,
) -> Option<String> {
    let prefix = name
        .match_indices('/')
        .map(|(n, _)| n)
        .chain([name.len()])
        .find(|&n| actions.contains_key(&name[..n]));
    let Some(n) = prefix else {
        return Some(name.to_owned());
    };
    missing.remove(&name[..n]);
    actions[&name[..n]].map(|to| format!("{to}{}", &name[n..]))
}

pub(super) fn check_tree<'a>(
    entries: impl Iterator<Item = &'a Entry> + Clone,
    index: &Index,
) -> Result<()> {
    ensure!(
        entries.clone().next().is_some(),
        "An edit must leave at least one entry"
    );
    let files: HashSet<_> = entries
        .filter(|entry| !entry.dir)
        .map(|entry| fold(&entry.name))
        .collect();
    for name in &index.names {
        for (n, _) in name.match_indices('/') {
            ensure!(
                !files.contains(&name[..n]),
                "File used as a directory in {name}"
            );
        }
    }
    Ok(())
}

pub fn edit(archive: &Path, output: &Path, changes: &Edits, job: &Job) -> Result<Summary> {
    if let Some((path, name)) = changes.add_as.first() {
        anyhow::bail!("Cannot add {} as {name} yet", path.display());
    }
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
        None,
    )
}

pub(crate) fn workspace() -> Result<tempfile::TempDir> {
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
    mut sources: Vec<Source>,
    output: &Path,
    workspace: &Path,
    job: &Job,
) -> Result<(Vec<Source>, Index)> {
    let actions = actions(changes)?;
    let tree = workspace.join("contents");
    let modes = crate::read::extract_with_modes(archive, &tree, job)?;
    job.unpacked.store(true, Relaxed);
    let mut roots = fs::read_dir(&tree)?
        .map(|item| item.map(|v| v.path()))
        .collect::<io::Result<Vec<_>>>()?;
    roots.sort();
    let existing = if roots.is_empty() {
        vec![]
    } else {
        collect(&roots, None, job)?.0
    };
    let mut missing = names(&actions);
    for mut source in existing {
        source.mode = modes.get(&fold(&source.entry.name)).copied();
        if let Some(name) = relocate(&source.entry.name, &actions, &mut missing) {
            source.entry.name = name;
            sources.push(source);
        }
    }
    all_found(&missing)?;
    let mut index = Index::default();
    for s in &sources {
        index.register(&s.entry, job)?;
    }
    check_tree(sources.iter().map(|s| &s.entry), &index)?;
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
