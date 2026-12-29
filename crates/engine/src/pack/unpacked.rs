//! Create an archive from the unpacked contents of another one.
use super::*;
use crate::read::Kept;
pub(crate) use edit::workspace;

/// The new archive gets the entries of the old one and no others. Extraction
/// also creates folders that the old archive only implies.
pub(crate) fn create_unpacked(
    output: &Path,
    tree: &Path,
    kept: &Kept,
    job: &Job,
    format: Format,
) -> Result<Summary> {
    let mut roots = fs::read_dir(tree)?
        .map(|item| item.map(|v| v.path()))
        .collect::<io::Result<Vec<_>>>()?;
    roots.sort();
    let mut index = Index::default();
    let mut sources = Vec::with_capacity(kept.entries.len());
    for mut source in collect(&roots, None, job)?.0 {
        let key = fold(&source.entry.name);
        let Some(stored) = kept.entries.get(&key) else {
            ensure!(
                source.entry.dir,
                "Unexpected unpacked file {}",
                source.entry.name
            );
            continue;
        };
        source.entry.name.clone_from(&stored.name);
        source.mode = kept.modes.get(&key).copied();
        source.unpacked = true;
        index.register(&source.entry, job)?;
        sources.push(source);
    }
    ensure!(
        sources.len() == kept.entries.len(),
        "Unpacked files are missing"
    );
    let mode = if format == Qf {
        job.options.qfold_mode
    } else {
        QfoldMode::Auto
    };
    build(
        output,
        &[],
        job,
        format,
        mode,
        None,
        None,
        Some((sources, index)),
    )
}
