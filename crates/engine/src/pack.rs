use super::*;
use io::{BufReader, BufWriter, Cursor, Seek, SeekFrom};
use rayon::prelude::*;
use recovery::{Amount, RepairData};
use zip::{ZipArchive, ZipWriter, write::FileOptions};

mod auto;
mod carry;
mod preview;
pub use preview::{Preview, preview, preview_presets};
mod dedup;
mod edit;
pub use edit::{Edits, edit};
mod replace;
pub use replace::{FileStamp, discard_backup, edit_in_place, undo_edit};
mod sections;
mod seven;
mod similar;
mod source_order;
mod unpacked;
pub(crate) use unpacked::{create_unpacked, workspace};
mod update;
mod v5;
mod zip_neighbors;
pub use auto::{Recommendation, recommend};
pub use update::{Changes, changes};

struct Source {
    path: PathBuf,
    entry: Entry,
    // Reuse the scan's metadata for TAR headers, avoiding a second filesystem
    // query for every item. We still recheck every source file before commit.
    metadata: fs::Metadata,
    link: Option<String>,
    /// Unix permissions of an entry in the archive that is edited or repacked.
    mode: Option<u32>,
    /// An unpacked file of another archive, whose owner and whose creation and
    /// access dates say nothing.
    unpacked: bool,
}

/// The system's message about a file in use or without access does not name it.
fn open_source(path: &Path) -> Result<File> {
    File::open(path).with_context(|| path.display().to_string())
}

fn scan_link(path: &Path, meta: &fs::Metadata, job: &Job) -> Result<Option<String>> {
    match job.options.links {
        LinkPolicy::Reject => anyhow::bail!(
            "Link or reparse point at {}. Choose Skip to omit links or use TAR to preserve supported file symlinks.",
            path.display()
        ),
        LinkPolicy::Skip => {
            job.skip_link(path)?;
            Ok(None)
        }
        LinkPolicy::Preserve => {
            ensure!(
                meta.is_symlink(),
                "Cannot preserve reparse point {}",
                path.display()
            );
            #[cfg(windows)]
            {
                use std::os::windows::fs::FileTypeExt;
                ensure!(
                    meta.file_type().is_symlink_file(),
                    "Cannot preserve junction or directory link {}",
                    path.display()
                );
            }
            let target =
                fs::read_link(path).with_context(|| format!("Reading link {}", path.display()))?;
            let target = target
                .to_str()
                .with_context(|| format!("Non-UTF-8 link {}", path.display()))?;
            Ok(Some(target.replace(std::path::MAIN_SEPARATOR, "/")))
        }
    }
}

fn collect(inputs: &[PathBuf], output: Option<&Path>, job: &Job) -> Result<(Vec<Source>, Index)> {
    collect_as(inputs.iter().map(|path| (path, None)), output, job)
}

/// An input can have another path in the archive than its own name.
fn collect_as<'a>(
    inputs: impl IntoIterator<Item = (&'a PathBuf, Option<&'a str>)>,
    output: Option<&Path>,
    job: &Job,
) -> Result<(Vec<Source>, Index)> {
    job.check()?;
    let mut index = Index::default();
    let mut sources = Vec::new();
    for (input, place) in inputs {
        let initial = input
            .symlink_metadata()
            .with_context(|| input.display().to_string())?;
        let root = if links::is_link(&initial) {
            // Skipping it would lose the entry that it was to replace.
            ensure!(
                place.is_none() || job.options.links != LinkPolicy::Skip,
                "{} is a link. Choose the file or folder it points to.",
                input.display()
            );
            // Canonicalizing the last component would follow it before policy
            // validation. Resolve only the directory chosen by the user.
            let absolute = std::path::absolute(input)?;
            absolute
                .parent()
                .context("Missing parent")?
                .canonicalize()?
                .join(absolute.file_name().context("Missing link name")?)
        } else {
            input
                .canonicalize()
                .with_context(|| input.display().to_string())?
        };
        ensure!(
            !output.is_some_and(|path| path.starts_with(&root)),
            "Choose an output outside the input folder"
        );
        let parent = root
            .parent()
            .context("Choose a file or folder below the drive root")?;
        let mut stack = vec![root.clone()];
        while let Some(path) = stack.pop() {
            job.check()?;
            let meta = path
                .symlink_metadata()
                .with_context(|| path.display().to_string())?;
            let link = if links::is_link(&meta) {
                let Some(target) = scan_link(&path, &meta, job)? else {
                    continue;
                };
                Some(target)
            } else {
                ensure!(
                    meta.is_file() || meta.is_dir(),
                    "Unsupported special file {}",
                    path.display()
                );
                None
            };
            let name = path
                .strip_prefix(if place.is_some() { &root } else { parent })?
                .to_str()
                .context("Filename is not UTF-8")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let name = match place {
                Some(place) if name.is_empty() => place.to_owned(),
                Some(place) => format!("{place}/{name}"),
                None => name,
            };
            let dir = meta.is_dir() && link.is_none();
            let entry = Entry {
                name,
                dir,
                size: if dir || link.is_some() { 0 } else { meta.len() },
            };
            index.register(&entry, job)?;
            job.item(sources.len(), &entry.name);
            // Inspect reparse attributes before opening the directory, even
            // for Windows junctions which may otherwise appear as directories.
            if dir {
                let first = stack.len();
                for child in
                    fs::read_dir(&path).with_context(|| format!("Scanning {}", path.display()))?
                {
                    job.check()?;
                    stack.push(child?.path());
                }
                stack[first..].sort_unstable_by(|a, b| b.cmp(a));
            }
            sources.push(Source {
                path,
                entry,
                metadata: meta,
                link,
                mode: None,
                unpacked: false,
            });
        }
    }
    ensure!(!sources.is_empty(), "No inputs remain to archive");
    if sources.iter().any(|s| s.link.is_some()) {
        let files: std::collections::HashMap<_, _> = sources
            .iter()
            .filter(|s| !s.entry.dir && s.link.is_none())
            .map(|s| (s.entry.name.as_str(), &s.path))
            .collect();
        for s in &sources {
            if let Some(target) = &s.link {
                let member = links::resolve(&s.entry.name, target)?;
                let expected = s.path.parent().unwrap().join(target);
                ensure!(
                    files.get(member.as_str()).is_some_and(|&p| *p == expected),
                    "Link {} must target a selected regular file in its directory or below",
                    s.path.display()
                );
            }
        }
    }
    Ok((sources, index))
}
// Count the extent of the staged file below the write buffer. ZIP and
// 7Z can seek backwards to patch headers. Rewrites must not inflate the ratio.
struct Output<'a, W> {
    inner: W,
    job: &'a Job,
    pos: u64,
    extent: u64,
}

impl<W: Write> Write for Output<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Compression can still be draining queued frames after the last
        // source read. Respect cancellation during that phase as well.
        self.job.check()?;
        let n = self.inner.write(buf)?;
        self.pos += n as u64;
        if self.pos > self.extent {
            self.extent = self.pos;
            self.job.archive_bytes(self.extent);
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<W: Seek> Seek for Output<'_, W> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.pos = self.inner.seek(from)?;
        Ok(self.pos)
    }
}

#[test]
fn output_counts_extent_across_header_patches() -> Result<()> {
    let mut job = Job::default();
    job.track_items();
    let mut out = Output {
        inner: Cursor::new(Vec::new()),
        job: &job,
        pos: 0,
        extent: 0,
    };
    out.write_all(&[1; 128])?;
    out.rewind()?;
    out.write_all(&[2; 10])?;
    assert_eq!(job.progress().unwrap().archive_bytes, Some(128));
    out.seek(SeekFrom::Start(120))?;
    out.write_all(&[3; 16])?;
    assert_eq!(job.progress().unwrap().archive_bytes, Some(136));
    job.begin("Verifying", Zip);
    assert_eq!(job.progress().unwrap().archive_bytes, None);
    job.cancel();
    assert!(out.write_all(&[1; 128]).is_err());
    assert_eq!(out.inner.get_ref().len(), 136);
    Ok(())
}

pub fn create(output: &Path, inputs: &[PathBuf], job: &Job) -> Result<Summary> {
    *job.repair.lock().unwrap() = None;
    let format = Format::for_creation(output)?;
    let (mode, repair) = (job.options.qfold_mode, job.options.repair);
    build(output, inputs, job, format, mode, repair, None, None)
}

pub(super) fn create_mode(
    output: &Path,
    inputs: &[PathBuf],
    job: &Job,
    format: Format,
    mode: QfoldMode,
) -> Result<Summary> {
    build(output, inputs, job, format, mode, None, None, None)
}

#[allow(clippy::too_many_arguments)]
fn build(
    output: &Path,
    inputs: &[PathBuf],
    job: &Job,
    format: Format,
    mode: QfoldMode,
    repair: Option<Amount>,
    edits: Option<(&Path, &Edits)>,
    unpacked: Option<(Vec<Source>, Index)>,
) -> Result<Summary> {
    job.options.level_for(format)?;
    job.reset_links();
    job.unpacked.store(false, Relaxed);
    *job.repair.lock().unwrap() = None;
    ensure!(
        job.options.links != LinkPolicy::Preserve || format.supports_links(),
        "Preserving symbolic links requires TAR or compressed TAR"
    );
    let legacy_matching = job.options.deduplicate || job.options.deep_deduplicate;
    let indexed = match mode {
        QfoldMode::Auto => format == Qf && !legacy_matching,
        QfoldMode::Indexed | QfoldMode::V6 => true,
        QfoldMode::Legacy => false,
    };
    ensure!(
        !legacy_matching || format == Qf,
        "Deduplication requires a .qfold archive"
    );
    ensure!(
        !job.has_password() || format.supports_password(),
        "Password protection requires ZIP, 7Z or QFold"
    );
    ensure!(
        !indexed || (format == Qf && !legacy_matching),
        "Indexed mode requires .qfold without legacy deduplication flags"
    );
    let v6 = indexed && mode != QfoldMode::Indexed;
    ensure!(
        job.options.restore_overhead == 0
            || (v6 && job.options.preset == Preset::Small && job.options.restore_overhead <= 100),
        "Restore overhead requires QFold v6 Small and a percentage from 0 to 100"
    );
    if job.checkpoint.is_some() {
        ensure!(
            v6 && !job.has_password(),
            "Checkpoints require unencrypted QFold v6"
        );
    }
    ensure!(format.writable(), ".{} is read-only", format.ext());
    ensure!(
        (1..=64).contains(&job.options.threads),
        "Threads must be between 1 and 64"
    );
    let output = destination(output)?;
    let repair = match repair {
        // Refuse a name that is taken or too long before all the work.
        Some(amount) => {
            let records = destination(&recovery::beside(&output))?;
            let name = records.file_name().unwrap().to_string_lossy();
            ensure!(naming::fits(&name), "The file name {name} is too long");
            Some((records, amount))
        }
        None => None,
    };
    job.begin("Scanning", format);
    job.archive_bytes(0);
    // An edit reads the original into a private staging area. Only the final
    // archive is published, after validating the newly encoded output.
    let workspace;
    // Collecting twice would report every skipped link twice.
    let added = match edits {
        Some((_, changes)) => edit::added(changes, Some(&output), job)?,
        None => Vec::new(),
    };
    // Reading an archive starts a new list.
    let mut skipped = job.skipped_links();
    let mut carried = None;
    if let Some((archive, changes)) = edits
        && v6
    {
        carried = carry::plan(archive, changes, &added, job)?;
    }
    let (mut sources, index) = if let Some((_, index)) = &mut carried {
        (added, std::mem::take(index))
    } else if let Some((archive, changes)) = edits {
        workspace = edit::workspace()?;
        let plan = edit::plan(archive, changes, added, &output, workspace.path(), job)?;
        skipped.extend(job.skipped_links());
        plan
    } else if let Some(unpacked) = unpacked {
        unpacked
    } else {
        collect(inputs, Some(&output), job)?
    };
    // The duplicate-path set is needed only while collecting. Do not keep
    // another copy of every normalized path through matching and encoding.
    let mut summary = index.summary(0);
    drop(index);
    let pair =
        if v6 && edits.is_none() && job.options.preset == Preset::Balanced && !job.options.thorough
        {
            source_order::reorder(&mut sources, job)?;
            zip_neighbors::reorder(&mut sources, job)?
        } else {
            None
        };
    let preset = match &carried {
        Some((plan, _)) => plan.preset,
        None => job.options.preset,
    };
    if v6 && preset == Preset::Small {
        similar::reorder(&mut sources, job)?;
    }
    if let Some(cache) = &job.checkpoint {
        ensure!(
            !sources.iter().any(|s| cache.path.starts_with(&s.path))
                && !output.starts_with(&cache.path)
                && cache.path != output,
            "Use a separate checkpoint directory outside the inputs and away from the output"
        );
        cache.prepare()?;
    }
    job.phase("Archiving", sources.len());
    job.total.store(summary.bytes, Relaxed);
    job.done.store(0, Relaxed);
    let parent = output.parent().unwrap();
    let mut stage = if format == Qf
        && !indexed
        && edits.is_none()
        && !job.has_password()
        && let [s] = sources.as_slice()
        && !s.entry.dir
        && s.entry.size <= qf::COMPACT_LIMIT
        && s.entry.name.len() <= 100
    {
        job.item(0, &s.entry.name);
        stage::Stage::Named(compact_archive(s, parent, job)?)
    } else {
        let mut stage = if edits.is_some() {
            stage::Stage::Named(
                tempfile::Builder::new()
                    .suffix(&format!(".{}", format.ext()))
                    .tempfile_in(parent)?,
            )
        } else {
            stage::Stage::new(parent)?
        };
        let target = Output {
            inner: stage.file_mut(),
            job,
            pos: 0,
            extent: 0,
        };
        let mut file = BufWriter::with_capacity(256 << 10, target);
        match format {
            Zip => {
                let comment = match edits {
                    Some((archive, _)) => ZipArchive::new(File::open(archive)?)?.comment().into(),
                    None => Box::default(),
                };
                write_zip(&mut file, &sources, comment, job)?;
            }
            Seven => seven::write(&mut file, &sources, job)?,
            Qf => {
                let mut write = |out: &mut dyn Write| {
                    if let Some((plan, _)) = carried.take() {
                        plan.write(out, &sources, job)
                    } else if indexed {
                        v5::write(out, &sources, job, v6, pair)
                    } else {
                        write_tar(out, &sources, format, job)?;
                        Ok(Vec::new())
                    }
                };
                if job.has_password() {
                    let mut encrypted = protection::writer(&mut file, job)?;
                    write(&mut encrypted)?;
                    encrypted.finish()?;
                } else {
                    let tags = write(&mut file)?;
                    if !tags.is_empty() {
                        // Update only the one-byte tags of actual sources,
                        // in file order, before making the stage visible.
                        file.flush()?;
                        let output = file.get_mut();
                        for (offset, tag) in tags {
                            output.seek(SeekFrom::Start(offset))?;
                            output.write_all(&[tag])?;
                        }
                        output.seek(SeekFrom::End(0))?;
                    }
                }
            }
            _ => write_tar(&mut file, &sources, format, job)?,
        }
        file.flush()?;
        drop(file);
        stage
    };
    // Deterministically exercise cancellation with a complete temporary
    // archive, even when the worker finishes within one UI frame.
    #[cfg(test)]
    if job.cancel_after_staging {
        job.cancel();
    }
    #[cfg(test)]
    if let Some(run) = &job.staged {
        run();
    }
    job.phase("Checking source files", sources.len());
    for (i, s) in sources.iter().enumerate() {
        job.check()?;
        job.item(i, &s.entry.name);
        if let Some(target) = &s.link {
            let meta = s.path.symlink_metadata()?;
            ensure!(
                scan_link(&s.path, &meta, job)?.as_ref() == Some(target),
                "Link changed during compression {}",
                s.path.display()
            );
        } else if !s.entry.dir {
            let meta = s.path.symlink_metadata()?;
            ensure!(
                meta.is_file()
                    && meta.len() == s.entry.size
                    && meta.modified()? == s.metadata.modified()?,
                "Source changed during compression: {}",
                s.entry.name
            );
        }
    }
    job.phase("Saving archive", sources.len());
    job.check()?;
    summary.packed = stage.file_mut().metadata()?.len();
    if edits.is_some() {
        let checked = crate::test(stage.edit_path()?, job)?;
        ensure!(
            checked.bytes == summary.bytes && checked.count == summary.count,
            "Edited archive differs from plan"
        );
        job.set_links(skipped);
        job.check()?;
    }
    // Without its repair data the archive is still complete.
    let records = match repair {
        Some((path, amount)) => {
            let made = recovery::create_from(stage.file_mut(), &path, amount, job);
            job.check()?;
            Some(made)
        }
        None => None,
    };
    stage.publish(&output)?;
    if let Some(made) = records {
        let saved = made.and_then(|records| {
            let size = records.size();
            records.publish().map(|()| size)
        });
        *job.repair.lock().unwrap() = Some(match saved {
            Ok(size) => RepairData::Saved(size),
            Err(error) => RepairData::Failed(format!("{error:#}")),
        });
    }
    Ok(summary)
}

#[cfg(test)]
mod repair_tests {
    use super::*;

    fn sample(root: &Path) -> Result<PathBuf> {
        let source = root.join("noise.bin");
        let noise = (0..300_000u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8);
        fs::write(&source, noise.collect::<Vec<_>>())?;
        Ok(source)
    }

    fn with_repair() -> Job {
        let mut job = Job::default();
        job.options.repair = Some(Amount::Normal);
        job
    }

    #[test]
    fn cancelling_at_any_point_leaves_neither_file() -> Result<()> {
        let root = tempfile::tempdir()?;
        let source = sample(root.path())?;
        for extension in ["qfold", "zip", "tar.zst"] {
            let mut n = 1;
            loop {
                let folder = tempfile::tempdir_in(root.path())?;
                let archive = folder.path().join("a").with_extension(extension);
                let job = Job {
                    checks: n.into(),
                    ..with_repair()
                };
                let made = create(&archive, std::slice::from_ref(&source), &job);
                let left = fs::read_dir(folder.path())?.count();
                if !job.cancelled.load(Relaxed) {
                    made?;
                    assert_eq!(left, 2);
                    break;
                }
                assert!(made.is_err(), "{extension} {n}");
                assert_eq!((left, job.repair_data()), (0, None), "{extension} {n}");
                n += 1 + n / 25;
            }
            assert!(n > 10, "{extension} {n}");
        }
        Ok(())
    }

    #[test]
    fn a_name_taken_during_the_work_is_never_overwritten() -> Result<()> {
        let root = tempfile::tempdir()?;
        let source = sample(root.path())?;
        let archive = root.path().join("a.zip");
        let records = recovery::beside(&archive);
        let taking = |path: &Path| {
            let path = path.to_owned();
            Job {
                staged: Some(Box::new(move || fs::write(&path, "other").unwrap())),
                ..with_repair()
            }
        };
        // Without its archive the repair data has no use.
        let job = taking(&archive);
        assert!(create(&archive, std::slice::from_ref(&source), &job).is_err());
        assert_eq!(fs::read(&archive)?, b"other");
        assert!(!records.exists() && job.repair_data().is_none());

        // The archive is complete without its repair data.
        fs::remove_file(&archive)?;
        let job = taking(&records);
        create(&archive, &[source], &job)?;
        let Some(RepairData::Failed(reason)) = job.repair_data() else {
            panic!("{:?}", job.repair_data());
        };
        assert!(reason.contains("a.zip.qfr"), "{reason}");
        assert_eq!(fs::read(&records)?, b"other");
        crate::test(&archive, &Job::default())?;
        Ok(())
    }

    #[test]
    fn a_name_without_room_for_the_ending_is_refused_at_once() -> Result<()> {
        let root = tempfile::tempdir()?;
        let source = sample(root.path())?;
        let archive = |length: usize| root.path().join("n".repeat(length - 4) + ".zip");
        for length in [252, 255] {
            let mut job = with_repair();
            job.staged = Some(Box::new(|| panic!("packed first")));
            let made = create(&archive(length), std::slice::from_ref(&source), &job);
            let error = format!("{:#}", made.unwrap_err());
            assert!(error.contains("nnn.zip.qfr"), "{error}");
        }
        let job = with_repair();
        create(&archive(251), std::slice::from_ref(&source), &job)?;
        assert!(matches!(job.repair_data(), Some(RepairData::Saved(_))));
        create(&archive(255), &[source], &Job::default())?;
        Ok(())
    }

    #[test]
    fn a_creation_that_fails_early_says_nothing_about_the_one_before() -> Result<()> {
        let root = tempfile::tempdir()?;
        let source = sample(root.path())?;
        let mut job = with_repair();
        for (n, early) in ["b.zip", "b.unknown"].into_iter().enumerate() {
            job.options.custom_level = None;
            let first = root.path().join(format!("{n}.zip"));
            create(&first, std::slice::from_ref(&source), &job)?;
            assert!(job.repair_data().is_some());
            job.options.custom_level = Some((Zip, 999));
            let second = root.path().join(early);
            assert!(create(&second, std::slice::from_ref(&source), &job).is_err());
            assert_eq!(job.repair_data(), None, "{early}");
        }
        Ok(())
    }
}

fn set_metadata(header: &mut tar::Header, source: &Source) -> Result<()> {
    header.set_metadata(&source.metadata);
    if let Some(mode) = source.mode {
        header.set_mode(mode);
    }
    if source.unpacked {
        // The temporary files belong to the current user, the entries do not.
        header.set_uid(0);
        header.set_gid(0);
    }
    let seconds = filetime::FileTime::from_system_time(source.metadata.modified()?).unix_seconds();
    if seconds < 0 {
        // The tar crate writes this as a huge positive number. GNU TAR marks a
        // negative one by filling the whole field with its sign.
        let field = &mut header.as_old_mut().mtime;
        field[..4].fill(0xff);
        field[4..].copy_from_slice(&seconds.to_be_bytes());
    }
    Ok(())
}

// A regular file with a short name needs exactly one GNU header, its
// 512-byte-aligned payload and two zero records. Long names continue through
// tar::Builder so the GNU extended name records are preserved.
fn compact_archive(s: &Source, parent: &Path, job: &Job) -> Result<tempfile::NamedTempFile> {
    let pack = || -> Result<Vec<u8>> {
        let mut file = File::open(&s.path)?;
        let mut header = tar::Header::new_gnu();
        set_metadata(&mut header, s)?;
        header.set_size(s.entry.size);
        header.set_path(&s.entry.name)?;
        header.set_cksum();
        let n = s.entry.size as usize;
        let length = 512 + n.next_multiple_of(512) + 1024;
        let mut raw = Vec::with_capacity(length);
        raw.extend_from_slice(header.as_bytes());
        job.check()?;
        let count = Read::by_ref(&mut file)
            .take(s.entry.size + 1)
            .read_to_end(&mut raw)?;
        ensure!(count == n, "Source changed during compression");
        job.done.store(s.entry.size, Relaxed);
        raw.resize(length, 0);
        let mut encoded = Vec::with_capacity(length + 34);
        let level = Qf.compression_level(job.options.preset).unwrap() as i32;
        qf::single(&mut encoded, level, s.entry.size, raw)?;
        Ok(encoded)
    };
    let stage = || tempfile::NamedTempFile::new_in(parent);
    // Hide temporary file creation behind the read and compression. For a
    // very short file the thread startup costs more than the work it hides.
    let (mut output, packed) = if job.options.threads > 1 && s.entry.size >= 4 << 10 {
        std::thread::scope(|scope| -> Result<_> {
            let Ok(task) = std::thread::Builder::new().spawn_scoped(scope, stage) else {
                return Ok((stage()?, pack()?));
            };
            let data = pack()?;
            Ok((
                task.join()
                    .map_err(|_| anyhow::anyhow!("Staging worker stopped"))??,
                data,
            ))
        })?
    } else {
        (stage()?, pack()?)
    };
    job.check()?;
    output.write_all(&packed)?;
    job.archive_bytes(packed.len() as u64);
    Ok(output)
}

// Keep a single interoperable Deflate stream per file. For large entries,
// compare real sample sizes before spending extra CPU on a deeper search.
fn zip_level(input: &mut (impl Read + Seek), size: u64, job: &Job) -> Result<Option<u32>> {
    let base = job.options.level_for(Zip)?;
    if job.options.custom_level.is_some() || size < 64 << 10 {
        return Ok(Some(base));
    }
    let mut sample = |parts: usize, width: usize| -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; parts * width];
        let last = size - width as u64;
        for (i, part) in bytes.chunks_mut(width).enumerate() {
            job.check()?;
            let pos = if parts == 3 && i == 1 {
                size / 2
            } else if i + 1 == parts {
                last
            } else {
                last / (parts - 1) as u64 * i as u64
            };
            input.seek(SeekFrom::Start(pos))?;
            input.read_exact(part)?;
        }
        input.rewind()?;
        Ok(bytes)
    };
    let trial = |bytes: &[u8], level| -> io::Result<usize> {
        job.check()?;
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(level));
        encoder.write_all(bytes)?;
        Ok(encoder.finish()?.len())
    };
    // Preserve the cheap Store decision for media and random data.
    let quick = sample(3, 8192)?;
    if trial(&quick, 1)? >= quick.len() {
        return Ok(None);
    }
    if job.options.preset != Preset::Balanced || size < 64 << 20 {
        return Ok(Some(base));
    }
    let sample = sample(8, 64 << 10)?;
    let fast = trial(&sample, 1)?;
    let normal = trial(&sample, base)?;
    if normal.min(fast) >= sample.len() {
        return Ok(None);
    }
    // Allow at most 1% extra bytes on the sample, relative to level 6.
    // This is a prediction only. A file can change character between probes.
    let limit = (normal + normal / 100).min(sample.len() - 1);
    if fast <= limit {
        return Ok(Some(1));
    }
    if trial(&sample, 4)? <= limit {
        return Ok(Some(4));
    }
    Ok(Some(base))
}

#[test]
fn large_zip_selects_on_content_and_rewinds() -> Result<()> {
    let mut job = Job::default();
    let size = 64 << 20;
    let mut data = Cursor::new(vec![0; size as usize]);
    assert!(matches!(zip_level(&mut data, size, &job)?, Some(1 | 4)));
    assert_eq!(data.position(), 0);
    job.options.preset = Preset::Small;
    assert_eq!(zip_level(&mut data, size, &job)?, Some(9));
    job.options.preset = Preset::Fast;
    assert_eq!(zip_level(&mut data, size, &job)?, Some(1));
    job.options.preset = Preset::Balanced;
    let mut seed = 42u32;
    let mut noise = [0u8; 65536];
    for b in &mut noise {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        *b = seed as u8;
    }
    for chunk in data.get_mut().chunks_exact_mut(noise.len()) {
        chunk.copy_from_slice(&noise);
    }
    // A large, incompressible entry needs only the three short probes.
    assert_eq!(zip_level(&mut data, size, &job)?, None);
    assert_eq!(data.position(), 0);
    job.cancel();
    assert!(zip_level(&mut data, size, &job).is_err());
    Ok(())
}

fn zip_entry<W: Write + Seek>(zip: &mut ZipWriter<W>, s: &Source, job: &Job) -> Result<()> {
    job.check()?;
    // ZIP dates begin in 1980 and end in 2107. Use the nearest one.
    let date = time::OffsetDateTime::from_unix_timestamp(
        filetime::FileTime::from_system_time(s.metadata.modified()?)
            .unix_seconds()
            .clamp(315_532_800, 4_354_819_199),
    )?;
    let mut opts = FileOptions::<()>::default().large_file(s.entry.size >= 0xffff_0000);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        opts = opts.unix_permissions(s.metadata.permissions().mode() & 0o777);
    }
    if let Some(mode) = s.mode {
        opts = opts.unix_permissions(mode).system(zip::System::Unix);
    }
    if let Ok(date) = zip::DateTime::from_date_and_time(
        date.year() as u16,
        date.month() as u8,
        date.day(),
        date.hour(),
        date.minute(),
        date.second(),
    ) {
        opts = opts.last_modified_time(date);
    }
    if s.entry.dir {
        zip.add_directory(&s.entry.name, opts)?;
        return Ok(());
    }
    let mut input = File::open(&s.path)?;
    if let Some(level) = zip_level(&mut input, s.entry.size, job)? {
        opts = opts
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(i64::from(level)));
    } else {
        opts = opts.compression_method(zip::CompressionMethod::Stored);
    }
    if let Some(password) = job.password() {
        opts = opts.with_aes_encryption(zip::AesMode::Aes256, password);
    }
    zip.start_file(&s.entry.name, opts)?;
    let n = io::copy(
        &mut BufReader::with_capacity(128 << 10, Tracked(input, job)),
        zip,
    )?;
    ensure!(n == s.entry.size, "Source length changed");
    Ok(())
}

fn write_zip(
    out: impl Write + Seek,
    sources: &[Source],
    comment: Box<[u8]>,
    job: &Job,
) -> Result<()> {
    ensure!(
        job.password().is_none() || sources.iter().any(|s| !s.entry.dir),
        "ZIP cannot encrypt folder names. Add a file or use 7Z."
    );
    let mut zip = ZipWriter::new(out);
    zip.set_raw_comment(comment)?;
    let threads = job.options.threads.min(sources.len());
    // Merge independent ZIP streams in input order. Large entries stay on the streaming path.
    let pool = if threads > 1 {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?,
        )
    } else {
        None
    };
    let mut at = 0;
    while at < sources.len() {
        let mut end = at;
        let mut bytes = 0;
        while end < sources.len()
            && end - at < threads * 4
            && sources[end].entry.size <= 16 << 20
            && bytes + sources[end].entry.size <= 64 << 20
        {
            bytes += sources[end].entry.size;
            end += 1;
        }
        if let Some(pool) = &pool
            && end - at > 1
            && bytes >= 128 << 10
        {
            job.phase("Archiving", sources.len());
            let parts: Vec<_> = pool.install(|| {
                sources[at..end]
                    .par_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        job.parallel_item(at + i, &s.entry.name);
                        let mut part = ZipWriter::new(Cursor::new(Vec::new()));
                        zip_entry(&mut part, s, job)?;
                        let archive = ZipArchive::new(part.finish()?)?;
                        job.finished_item(at + i);
                        Ok(archive)
                    })
                    .collect::<Result<_>>()
            })?;
            job.phase("Writing ZIP entries", sources.len());
            for (i, part) in parts.into_iter().enumerate() {
                job.check()?;
                job.item(at + i, &sources[at + i].entry.name);
                zip.merge_archive(part)?;
            }
            at = end;
        } else {
            job.phase("Archiving", sources.len());
            for (i, s) in sources[at..end.max(at + 1)].iter().enumerate() {
                job.file_item(at + i, &s.entry.name, s.entry.size);
                zip_entry(&mut zip, s, job)?;
            }
            at = end.max(at + 1);
        }
    }
    job.phase("Writing ZIP directory", sources.len());
    zip.finish()?;
    Ok(())
}

fn write_tar(out: &mut dyn Write, sources: &[Source], format: Format, job: &Job) -> Result<()> {
    let logical = job.total.load(Relaxed);
    let mut options = job.options;
    let (refs, recipes) = if format == Qf && (options.deduplicate || options.deep_deduplicate) {
        let (refs, recipes) = if options.deep_deduplicate {
            sections::plan(sources, job)?
        } else {
            (dedup::references(sources, job)?, Default::default())
        };
        job.done.store(0, Relaxed);
        job.total.store(logical, Relaxed);
        job.phase("Archiving", sources.len());
        (refs, recipes)
    } else {
        Default::default()
    };
    options.deep_deduplicate = !recipes.is_empty();
    options.deduplicate = !refs.is_empty();
    let physical = logical - refs.keys().map(|&i| sources[i].entry.size - 8).sum::<u64>();
    let physical = physical
        - recipes
            .iter()
            .map(|(&i, r)| sources[i].entry.size - r.length)
            .sum::<u64>();
    let fill = |writer: &mut dyn Write| -> Result<()> {
        let mut buf = BufWriter::with_capacity(128 << 10, writer);
        let mut tar = tar::Builder::new(&mut buf);
        for (i, s) in sources.iter().enumerate() {
            job.check()?;
            job.file_item(i, &s.entry.name, s.entry.size);
            let mut h = tar::Header::new_gnu();
            set_metadata(&mut h, s)?;
            h.set_size(s.entry.size);
            if let Some(target) = &s.link {
                h.set_entry_type(tar::EntryType::Symlink);
                tar.append_link(&mut h, &s.entry.name, target)?;
            } else if let Some(&original) = refs.get(&i) {
                h.set_entry_type(tar::EntryType::new(b'Q'));
                h.set_size(8);
                let payload = (original as u64).to_le_bytes();
                tar.append_data(&mut h, &s.entry.name, payload.as_slice())?;
                job.done.fetch_add(s.entry.size, Relaxed);
            } else if let Some(recipe) = recipes.get(&i) {
                h.set_entry_type(tar::EntryType::new(b'R'));
                h.set_size(recipe.length);
                tar.append_data(&mut h, &s.entry.name, recipe.reader(s, job)?)?;
            } else if s.entry.dir {
                tar.append_data(&mut h, &s.entry.name, io::empty())?;
            } else {
                let f = Tracked(File::open(&s.path)?, job);
                tar.append_data(
                    &mut h,
                    &s.entry.name,
                    BufReader::with_capacity(s.entry.size.clamp(1, 128 << 10) as usize, f),
                )?;
            }
        }
        job.phase("Finishing compression", sources.len());
        tar.into_inner()?.flush()?;
        Ok(())
    };
    encode(out, format, options, physical, fill)
}

// Trials and real archives use identical encoders and levels.
fn encode(
    out: &mut dyn Write,
    format: Format,
    options: Options,
    bytes: u64,
    fill: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    let level = options.level_for(format)?;
    match format {
        Tar => fill(out)?,
        Qf => {
            qf::encode(
                out,
                level as i32,
                options.qfold_workers(false),
                bytes,
                if options.deep_deduplicate {
                    4
                } else if options.deduplicate {
                    3
                } else {
                    2
                },
                |stream| fill(stream),
            )?;
        }
        Zstd => {
            let mut encoder = zstd::Encoder::new(out, level as i32)?;
            encoder.include_checksum(true)?;
            if bytes >= 8 << 20 && options.threads > 1 {
                encoder.multithread(options.threads as u32)?;
            }
            fill(&mut encoder)?;
            encoder.finish()?;
        }
        Gzip => {
            let mut e = flate2::write::GzEncoder::new(out, flate2::Compression::new(level));
            fill(&mut e)?;
            e.finish()?;
        }
        Bzip2 => {
            let mut e = bzip2::write::BzEncoder::new(out, bzip2::Compression::new(level));
            fill(&mut e)?;
            e.finish()?;
        }
        Lzma => {
            let options = lzma_rust2::LzmaOptions::with_preset(level);
            let mut e = lzma_rust2::LzmaWriter::new_use_header(out, &options, None)?;
            fill(&mut e)?;
            e.finish()?;
        }
        Lzip => {
            let options = lzma_rust2::LzipOptions::with_preset(level);
            let mut e = lzma_rust2::LzipWriter::new(out, options);
            fill(&mut e)?;
            e.finish()?;
        }
        Xz => {
            let mut e = lzma_rust2::XzWriter::new(out, lzma_rust2::XzOptions::with_preset(level))?;
            fill(&mut e)?;
            e.finish()?;
        }
        Lz4 => {
            use lz4_flex::frame::*;
            let mut e = FrameEncoder::with_frame_info(FrameInfo::new().content_checksum(true), out);
            fill(&mut e)?;
            e.finish()?;
        }
        Snappy => {
            let mut e = snap::write::FrameEncoder::new(out);
            fill(&mut e)?;
            e.into_inner().map_err(|err| err.into_error())?;
        }
        Brotli => {
            let checked = CheckedWriter {
                writer: out,
                failed: false,
            };
            let mut e = brotli::CompressorWriter::new(checked, 128 << 10, level, 22);
            fill(&mut e)?;
            let mut checked = e.into_inner();
            ensure!(!checked.failed, "Error finishing Brotli stream");
            checked.flush()?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

// CompressorWriter::into_inner discards finalization errors. Remember downstream
// write failures so a truncated Brotli frame can never be published as success.
struct CheckedWriter<W> {
    writer: W,
    failed: bool,
}
impl<W: Write> Write for CheckedWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let result = self.writer.write(data);
        self.failed |= result.is_err() || matches!(result,Ok(0) if !data.is_empty());
        result
    }
    fn flush(&mut self) -> io::Result<()> {
        let result = self.writer.flush();
        self.failed |= result.is_err();
        result
    }
}

/// Compare the production encoders on identical bytes, excluding source I/O,
/// TAR creation, output allocation, verification and process startup.
#[test]
#[ignore = "set QF_BENCH_INPUT to the absolute path of a file that fits in memory"]
fn compare_in_memory() -> Result<()> {
    let input = std::fs::read(std::env::var_os("QF_BENCH_INPUT").context("Set QF_BENCH_INPUT")?)?;
    let mut output = Vec::with_capacity(input.len() + input.len() / 16 + 4096);
    let mut methods = [Qf, Zstd];
    for threads in [1, 8] {
        for preset in [Preset::Fast, Preset::Balanced] {
            let options = Options {
                threads,
                preset,
                ..Options::default()
            };
            let mut times = [Vec::new(), Vec::new()];
            let mut sizes = [0; 2];
            for round in 0..8 {
                for method in methods {
                    let index = usize::from(method == Zstd);
                    output.clear();
                    let start = std::time::Instant::now();
                    encode(&mut output, method, options, input.len() as u64, |out| {
                        for chunk in input.chunks(128 << 10) {
                            out.write_all(chunk)?;
                        }
                        out.flush()?;
                        Ok(())
                    })?;
                    let elapsed = start.elapsed();
                    if round == 0 {
                        let mut restored = Vec::with_capacity(input.len());
                        if method == Qf {
                            qf::Decoder::new(output.as_slice())?.read_to_end(&mut restored)?;
                        } else {
                            zstd::stream::copy_decode(output.as_slice(), &mut restored)?;
                        }
                        ensure!(restored == input, "Compression round trip failed");
                    } else {
                        times[index].push(elapsed);
                    }
                    sizes[index] = output.len();
                }
                methods.reverse();
            }
            for (i, method) in [Qf, Zstd].into_iter().enumerate() {
                times[i].sort_unstable();
                let seconds = times[i][3].as_secs_f64();
                println!(
                    "{threads} {preset:?} {method:?} {} bytes {:.2} ms {:.1} MB/s",
                    sizes[i],
                    seconds * 1000.0,
                    input.len() as f64 / seconds / 1e6
                );
            }
        }
    }
    Ok(())
}

#[test]
fn compact_file_matches_streaming_encoder() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("short file.txt");
    for n in [0, 1, 511, 512, 513, 4096, 32768, 196609, 768 << 10] {
        let data: Vec<_> = (0..n).map(|i| (i % 251) as u8).collect();
        fs::write(&input, &data)?;
        for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
            let mut job = Job::default();
            job.options.preset = preset;
            job.options.qfold_mode = QfoldMode::Legacy;
            job.options.threads = 2;
            let inputs = std::slice::from_ref(&input);
            let output = tmp.path().join(format!("{n}-{preset:?}.qfold"));
            create(&output, inputs, &job)?;
            let (sources, _) = collect(inputs, None, &job)?;
            let mut expected = vec![];
            write_tar(&mut expected, &sources, Qf, &job)?;
            ensure!(
                fs::read(output)? == expected,
                "Framing differs at {n} bytes"
            );
        }
    }
    Ok(())
}
