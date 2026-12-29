//! Copy-on-write edits. Archive member names are logical strings and never
//! used as filesystem paths by the editor. All staging goes through extract().
//! Edits that need no staging are in carry.rs.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Edits {
    /// Files or folders to add at the archive root.
    pub add: Vec<PathBuf>,
    /// A file or folder on disk and its exact path in the archive, with forward slashes.
    pub add_as: Vec<(PathBuf, String)>,
    /// A folder on disk and its exact path in the archive. Stores the folder
    /// without its contents, or its present date if the archive has it already.
    pub folders: Vec<(PathBuf, String)>,
    /// Exact paths, with forward slashes. Directories include their descendants.
    pub remove: Vec<String>,
    /// Original path and new archive path, applied simultaneously. Edits below
    /// a renamed folder use the original path too.
    pub rename: Vec<(String, String)>,
    /// Compress everything again with the chosen preset. Otherwise an edit of
    /// a QFold v6 archive copies the compressed data that stays the same.
    pub recompress: bool,
}

pub(super) type Actions<'a> = HashMap<&'a str, Option<&'a str>>;

pub(super) fn actions(changes: &Edits) -> Result<Actions<'_>> {
    let mut actions = HashMap::new();
    let added = changes.add_as.iter().chain(&changes.folders);
    let names = changes.rename.iter().map(|(_, name)| name);
    for name in names.chain(added.map(|(_, name)| name)) {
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
                !matches!(actions.get(&path[..n]), Some(None)),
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
    // The edit of the entry itself or of its nearest folder counts.
    let mut prefix = None;
    for n in name.match_indices('/').map(|(n, _)| n).chain([name.len()]) {
        if actions.contains_key(&name[..n]) {
            missing.remove(&name[..n]);
            prefix = Some(n);
        }
    }
    let Some(n) = prefix else {
        return Some(name.to_owned());
    };
    actions[&name[..n]].map(|to| format!("{to}{}", &name[n..]))
}

/// The entries that an edit adds.
pub(super) fn added(changes: &Edits, output: Option<&Path>, job: &Job) -> Result<Vec<Source>> {
    let mut sources = Vec::new();
    for (path, name) in &changes.folders {
        job.check()?;
        let metadata = path
            .symlink_metadata()
            .with_context(|| path.display().to_string())?;
        ensure!(
            metadata.is_dir() && !links::is_link(&metadata),
            "Unexpected file type or link: {}",
            path.display()
        );
        sources.push(Source {
            path: path.clone(),
            entry: Entry {
                name: name.clone(),
                size: 0,
                dir: true,
            },
            metadata,
            link: None,
            mode: None,
            unpacked: false,
        });
    }
    if !changes.add.is_empty() || !changes.add_as.is_empty() {
        let root = changes.add.iter().map(|path| (path, None));
        let places = changes.add_as.iter();
        let places = places.map(|(path, name)| (path, Some(name.as_str())));
        sources.extend(collect_as(root.chain(places), output, job)?.0);
    }
    Ok(sources)
}

/// Archive paths whose folder entry an added one replaces.
pub(super) fn folders(changes: &Edits) -> HashSet<&str> {
    let names = changes.folders.iter();
    names.map(|(_, name)| name.as_str()).collect()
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
    ensure!(
        !changes.add.is_empty()
            || !changes.add_as.is_empty()
            || !changes.folders.is_empty()
            || !changes.remove.is_empty()
            || !changes.rename.is_empty(),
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
        None,
        Some((archive, changes)),
        None,
    )
}

pub(crate) fn workspace() -> Result<tempfile::TempDir> {
    Ok(workspace_in(&tempfile::env::temp_dir())?)
}

/// A new folder that only this user can open.
pub(super) fn workspace_in(folder: &Path) -> io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    builder.prefix("quarkfold-edit-").tempdir_in(folder)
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
    let (modes, mut stored) = crate::read::extract_with_modes(archive, &tree, job)?;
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
    let folders = folders(changes);
    for mut source in existing {
        let key = fold(&source.entry.name);
        source.mode = modes.get(&key).copied();
        // On many drives, folders whose names differ only in case became one.
        // In the archive they stay apart.
        if let Some(name) = stored.remove(&key) {
            source.entry.name = name;
        }
        if let Some(name) = relocate(&source.entry.name, &actions, &mut missing)
            && !(source.entry.dir && folders.contains(name.as_str()))
        {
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
