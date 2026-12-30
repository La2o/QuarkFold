//! Convert an archive to another format or preset. The old archive is only
//! read, and the new one stays in a private folder until it is saved.
use super::*;
use crate::read::Lost;

/// A finished and tested archive. Dropping it removes its temporary files.
pub struct Repacked {
    pub format: Format,
    /// Size of the old archive in bytes. The new size is in the summary.
    pub before: u64,
    pub summary: Summary,
    /// What the new archive does not keep, in English. Job::skipped_links has
    /// the names of the links.
    pub lost: Vec<String>,
    mark: read::Mark,
    path: PathBuf,
    // Holds the archive and removes it.
    _room: tempfile::TempDir,
}

impl Repacked {
    /// Copy the archive to a new file with the extension of its format.
    pub fn save(&self, output: &Path, job: &Job) -> Result<()> {
        ensure!(
            Format::for_creation(output)? == self.format,
            "No saved archive with this extension"
        );
        let output = destination(output)?;
        job.check()?;
        job.begin("Saving archive", self.format);
        job.total.store(self.summary.packed, Relaxed);
        let mut stage = tempfile::NamedTempFile::new_in(output.parent().unwrap())?;
        self.mark.attach(stage.path())?;
        let mut source = Tracked(File::open(&self.path)?, job);
        let copied = io::copy(&mut source, &mut stage)?;
        ensure!(copied == self.summary.packed, "Incomplete archive copy");
        job.check()?;
        stage.persist_noclobber(output)?;
        Ok(())
    }
}

/// Build a new archive with the contents of an existing one. All files are
/// unpacked to temporary storage without encryption for that. The password of
/// the job opens the old archive and protects the new one.
pub fn repack(archive: &Path, format: Format, job: &Job) -> Result<Repacked> {
    repack_in(pack::workspace()?, archive, format, job)
}

fn repack_in(
    room: tempfile::TempDir,
    archive: &Path,
    format: Format,
    job: &Job,
) -> Result<Repacked> {
    job.check()?;
    // Other programs expect a certain layout or a signature in these.
    ensure!(
        Format::package(archive).is_none(),
        "Package and comic book files cannot be repacked: {}",
        archive.display()
    );
    let source = Format::detect(archive)?;
    // Find out before the work of unpacking what the writer would refuse.
    ensure!(format.writable(), ".{} is read-only", format.ext());
    ensure!(
        !job.has_password() || format.supports_password(),
        "Password protection requires ZIP, 7Z or QFold"
    );
    ensure!(
        job.options.links != LinkPolicy::Preserve || format.supports_links(),
        "Preserving symbolic links requires TAR or compressed TAR"
    );
    ensure!(
        job.checkpoint.is_none(),
        "Repacking does not use checkpoints"
    );
    job.options.level_for(format)?;
    let hidden = format == Zip
        && matches!(source, Seven | Qf | Rar)
        && job.has_password()
        && list(archive, &Job::default()).is_err_and(|e| e.is::<PasswordRequired>());

    let tree = room.path().join("contents");
    let (old, mut kept) = read::extract_with_details(archive, &tree, job)?;
    // Building starts a new list.
    let skipped = job.skipped_links();
    let path = room.path().join(format!("archive.{}", format.ext()));
    let summary = pack::create_unpacked(&path, &tree, &kept, job, format)?;
    // Free the space early. What cannot be removed now goes with the room.
    let _ = fs::remove_dir_all(&tree);
    let checked = read::test_fresh(&path, job)?;
    ensure!(
        checked == summary && (summary.count, summary.bytes) == (old.count, old.bytes),
        "Repacked archive differs from the original"
    );
    job.set_links(skipped);
    job.check()?;
    kept.convert(format);
    if hidden {
        kept.lost.insert(Lost::HiddenNames);
    }
    Ok(Repacked {
        format,
        before: old.packed,
        summary,
        lost: kept.lost.iter().map(|lost| lost.text().into()).collect(),
        mark: kept.mark,
        path,
        _room: room,
    })
}

#[test]
fn cancelling_at_any_point_leaves_nothing_behind() -> Result<()> {
    let root = tempfile::tempdir()?;
    let input = root.path().join("input");
    fs::create_dir(&input)?;
    fs::write(input.join("a"), b"some text\n".repeat(1000))?;
    fs::write(input.join("b"), b"more")?;
    let archive = root.path().join("old.zip");
    create(&archive, &[input], &Job::default())?;
    let before = fs::read(&archive)?;
    let temp = tempfile::tempdir()?;
    for format in [Qf, Seven, Gzip] {
        let mut stops = 0;
        for checks in 1.. {
            let job = Job {
                checks: checks.into(),
                ..Job::default()
            };
            let room = tempfile::tempdir_in(temp.path())?;
            let result = repack_in(room, &archive, format, &job);
            if !job.cancelled.load(Relaxed) {
                let new = result?;
                assert_eq!(fs::read_dir(temp.path())?.count(), 1);
                assert!(!new._room.path().join("contents").exists());
                break;
            }
            let error = result.err().context("Cancelled job has a result")?;
            assert!(format!("{error:#}").contains("Cancelled"), "{error:#}");
            assert_eq!(fs::read_dir(temp.path())?.count(), 0);
            stops += 1;
        }
        assert!(stops > 10, "{stops}");
        assert_eq!(fs::read_dir(temp.path())?.count(), 0);
    }
    assert_eq!(fs::read(&archive)?, before);
    Ok(())
}
