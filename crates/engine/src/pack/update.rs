//! What changed in a folder since a QFold v6 archive was made from it, and the
//! edits that bring the archive up to date.
use super::*;
use crate::indexed::{Directory, Record, V6, stored_date};
use std::collections::HashMap;

/// Archive paths by what happened to them on disk. Folders count too. A folder
/// with nothing but a new date counts as unchanged, but the edits store its date.
#[derive(Default)]
pub struct Changes {
    pub added: Vec<String>,
    /// Also names with other upper and lower case letters, and everything in a
    /// folder that is a file now, because the two cannot stay side by side.
    pub changed: Vec<String>,
    /// In the archive, but no longer on disk. Never lists what is a link now.
    pub removed: Vec<String>,
    pub unchanged: usize,
    pub skipped_links: Vec<PathBuf>,
    /// What else the chosen folder holds, if the archive has several entries at
    /// the top. It was never part of the archive, so the edits leave it out.
    pub not_compared: Vec<String>,
    files: Vec<(PathBuf, String)>,
    folders: Vec<(PathBuf, String)>,
    /// Entries that others replace.
    replaced: Vec<String>,
    renamed: Vec<(String, String)>,
}

impl Changes {
    /// `remove`: also delete from the archive what is gone from disk.
    pub fn is_empty(&self, remove: bool) -> bool {
        self.added.is_empty() && self.changed.is_empty() && (!remove || self.removed.is_empty())
    }

    pub fn edits(&self, remove: bool) -> Edits {
        let gone = if remove { &self.removed[..] } else { &[] };
        Edits {
            add_as: self.files.clone(),
            folders: self.folders.clone(),
            remove: [outermost(&self.replaced), outermost(gone)].concat(),
            rename: self.renamed.clone(),
            ..Edits::default()
        }
    }
}

/// Leave out what is below another path of the list.
fn outermost(names: &[String]) -> Vec<String> {
    let all: HashSet<_> = names.iter().map(String::as_str).collect();
    let inside = |name: &str| parents(name).any(|parent| all.contains(parent));
    names.iter().filter(|name| !inside(name)).cloned().collect()
}

fn parents(name: &str) -> impl Iterator<Item = &str> {
    name.match_indices('/').map(|(n, _)| &name[..n])
}

/// Compare a QFold v6 archive with the files and folders that it was made from.
/// A single folder stands for the only folder at the top of the archive, also
/// under another name, or else it must hold everything at the top. Several
/// sources are found by their names. A missing or empty source is an error, and
/// never means that everything in it was deleted.
pub fn changes(archive: &Path, sources: &[PathBuf], job: &Job) -> Result<Changes> {
    ensure!(
        job.options.links != LinkPolicy::Preserve,
        "Preserving symbolic links requires TAR or compressed TAR"
    );
    job.reset_links();
    job.begin("Scanning", Qf);
    let file = BufReader::new(File::open(archive).with_context(|| archive.display().to_string())?);
    let mut file = protection::reader(file, job)?;
    let mut signature = [0; 8];
    ensure!(
        file.read_exact(&mut signature).is_ok() && &signature == V6,
        "Only current .qfold archives can be updated. {} has another format.",
        archive.display()
    );
    let dir = Directory::load(&mut file, job)?;
    let records = &dir.records;
    let archive = archive.canonicalize()?;
    let (roots, not_compared) = roots(records, sources, &archive)?;
    let places = roots.iter().map(|(path, name)| (path, Some(name.as_str())));
    let found = collect_as(places, Some(&archive), job)?.0;
    for (root, name) in &roots {
        // The place of a drive that is not connected can be an empty folder.
        let below = format!("{}/", fold(name));
        ensure!(
            !root.is_dir()
                || fs::read_dir(root)?.next().is_some()
                || !records
                    .iter()
                    .any(|r| !r.entry.dir && fold(&r.entry.name).starts_with(&below)),
            "{} is empty, but the archive holds files from it. Check that its drive is connected.",
            root.display()
        );
    }
    let mut changes = Changes {
        skipped_links: job.skipped_links(),
        not_compared,
        ..Changes::default()
    };

    let mut old: HashMap<String, usize> = records
        .iter()
        .enumerate()
        .map(|(i, r)| (fold(&r.entry.name), i))
        .collect();
    // An edited archive can have files in folders without an entry.
    let mut implied = HashSet::new();
    for r in records {
        let mut path = r.entry.name.as_str();
        while let Some((folder, _)) = path.rsplit_once('/')
            && implied.insert(fold(folder))
        {
            path = folder;
        }
    }
    let date = |source: &Source| -> Result<i64> {
        let time = filetime::FileTime::from_system_time(source.metadata.modified()?);
        Ok(stored_date(time.unix_seconds()))
    };
    let mut same = HashMap::new();
    for (n, source) in found.iter().enumerate() {
        let Some(&i) = old.get(&fold(&source.entry.name)) else {
            continue;
        };
        let Record { entry, mtime, .. } = &records[i];
        if entry.dir == source.entry.dir
            && (entry.dir
                || (entry.size == source.entry.size && stored_date(*mtime) == date(source)?))
        {
            same.insert(n, i);
        }
    }
    if job.options.compare_contents {
        let files = same.iter().filter(|&(_, &i)| !records[i].entry.dir);
        let files = files.map(|(&n, &i)| (i, found[n].path.as_path())).collect();
        let different = carry::different(file, records, dir.frames, files, job)?;
        same.retain(|_, i| !different.contains(i));
    }

    let mut files = HashSet::new();
    let mut renamed = Vec::new();
    for (n, source) in found.iter().enumerate() {
        job.check()?;
        let name = &source.entry.name;
        let key = fold(name);
        let known = old.remove(&key);
        let place = (source.path.clone(), name.clone());
        if let Some(&i) = same.get(&n) {
            let Record { entry, mtime, .. } = &records[i];
            if entry.dir && stored_date(*mtime) != date(source)? {
                changes.folders.push(place);
            }
            if entry.name != *name {
                renamed.push((entry.name.as_str(), name.as_str()));
            }
            if entry.name.rsplit('/').next() == name.rsplit('/').next() {
                changes.unchanged += 1;
            } else {
                changes.changed.push(name.clone());
            }
            continue;
        }
        if let Some(i) = known {
            changes.replaced.push(records[i].entry.name.clone());
            changes.changed.push(name.clone());
        } else if source.entry.dir && implied.contains(&key) {
            changes.unchanged += 1;
        } else {
            changes.added.push(name.clone());
        }
        if source.entry.dir {
            changes.folders.push(place);
        } else {
            changes.files.push(place);
            files.insert(key);
        }
    }

    let mut links = HashSet::new();
    for path in &changes.skipped_links {
        for (root, name) in &roots {
            if let Ok(rest) = path.strip_prefix(root) {
                let rest = rest.to_string_lossy();
                let rest = rest.replace(std::path::MAIN_SEPARATOR, "/");
                links.insert(fold(&format!("{name}/{rest}")));
            }
        }
    }
    for r in records {
        let name = &r.entry.name;
        let key = fold(name);
        if !old.contains_key(&key) {
            continue;
        }
        if parents(&key).any(|parent| files.contains(parent)) {
            changes.replaced.push(name.clone());
            changes.changed.push(name.clone());
        } else if !parents(&key)
            .chain([key.as_str()])
            .any(|path| links.contains(path))
        {
            changes.removed.push(name.clone());
        }
    }

    // A renamed folder takes its contents along. Folders sort before them.
    renamed.sort_unstable();
    let mut actions = edit::Actions::new();
    for (from, to) in renamed {
        if edit::relocate(from, &actions, &mut HashSet::new()).as_deref() != Some(to) {
            actions.insert(from, Some(to));
            changes.renamed.push((from.to_owned(), to.to_owned()));
        }
    }
    Ok(changes)
}

/// Files and folders on disk with their paths in the archive.
type Roots = Vec<(PathBuf, String)>;

/// What to compare, and the names of what is left out.
fn roots(records: &[Record], sources: &[PathBuf], archive: &Path) -> Result<(Roots, Vec<String>)> {
    let mut seen = HashSet::new();
    let mut tops = Vec::new();
    for r in records {
        let (top, dir) = match r.entry.name.split_once('/') {
            Some((top, _)) => (top, true),
            None => (r.entry.name.as_str(), r.entry.dir),
        };
        if seen.insert(fold(top)) {
            tops.push((top, dir));
        }
    }
    // A link that is skipped would leave nothing to compare with.
    let resolve = |path: &Path| -> Result<PathBuf> {
        let meta = path
            .symlink_metadata()
            .with_context(|| path.display().to_string())?;
        ensure!(
            !links::is_link(&meta),
            "{} is a link. Choose the file or folder it points to.",
            path.display()
        );
        Ok(path.canonicalize()?)
    };
    let name = |path: &Path| -> Result<String> {
        let name = path
            .file_name()
            .context("Choose a file or folder below the drive root")?;
        Ok(name.to_str().context("Filename is not UTF-8")?.to_owned())
    };
    if let [folder] = sources
        && folder.is_dir()
    {
        let root = resolve(folder)?;
        if let [(top, true)] = tops[..] {
            let own = name(&root)?;
            let own = if fold(&own) == fold(top) {
                own
            } else {
                // The folder around the right one would become a second level.
                ensure!(
                    !root.join(top).is_dir(),
                    "{} has another name than the folder in the archive, but contains one called {top}. Choose that one or rename the outer folder.",
                    folder.display()
                );
                top.to_owned()
            };
            return Ok((vec![(root, own)], Vec::new()));
        }
        let mut others = Vec::new();
        for item in fs::read_dir(&root).with_context(|| format!("Scanning {}", root.display()))? {
            let path = item?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path != archive && !seen.contains(&fold(&name)) {
                others.push(name.into_owned());
            }
        }
        others.sort_unstable();
        let roots = tops
            .into_iter()
            .map(|(top, _)| {
                let path = root.join(top);
                ensure!(
                    path.symlink_metadata().is_ok(),
                    "{top} is in the archive, but not in {}. Choose the folder that the archive was made from.",
                    folder.display()
                );
                let path = resolve(&path)?;
                let name = name(&path)?;
                Ok((path, name))
            })
            .collect::<Result<_>>()?;
        return Ok((roots, others));
    }
    ensure!(!sources.is_empty(), "No inputs remain to archive");
    let roots = sources
        .iter()
        .map(|source| {
            let path = resolve(source)?;
            let name = name(&path)?;
            Ok((path, name))
        })
        .collect::<Result<Vec<_>>>()?;
    let names: HashSet<_> = roots.iter().map(|(_, name)| fold(name)).collect();
    for (top, _) in tops {
        ensure!(
            names.contains(&fold(top)),
            "{top} is in the archive, but not among the chosen files and folders"
        );
    }
    Ok((roots, Vec::new()))
}
