//! Archiving two versions. The existing v6 base is common to both choices.
//! Always emit one ordinary v6 archive or a revision 3 delta, never a wrapper.
use super::*;
use quarkfold_engine::{self as engine, Job};
use std::{fs, path::PathBuf};
use tempfile::TempPath;

fn single() -> Job {
    let mut job = Job::default();
    job.options.max_entries = 1;
    job.options.max_bytes = LIMIT;
    job
}

fn scratch(dst: &Path) -> Result<tempfile::TempDir> {
    let parent = dst.parent().context("Invalid destination")?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    Ok(builder.prefix(".retain-").tempdir_in(parent)?)
}

fn extract_one(archive: &Path, folder: &Path) -> Result<PathBuf> {
    let mut header = [0; 8];
    File::open(archive)?.read_exact(&mut header)?;
    ensure!(
        header == *b"QFAR\r\n\x1a\x06",
        "Expected an unprotected v6 archive"
    );
    let summary = engine::extract(archive, folder, &single())?;
    ensure!(summary.count == 1, "Expected one entry");
    let entry = fs::read_dir(folder)?.next().context("Missing entry")??;
    ensure!(entry.file_type()?.is_file(), "Expected one root file");
    Ok(entry.path())
}

fn same_bytes(a: &Path, b: &Path) -> Result<()> {
    let (mut source, mut copy) = (File::open(a)?, File::open(b)?);
    let n = file_size(&source)?;
    ensure!(n == file_size(&copy)?, "Size mismatch");
    let (mut left, mut right) = (vec![0; MAX], vec![0; MAX]);
    for start in (0..n).step_by(MAX) {
        let count = (n - start).min(MAX as u64) as usize;
        source.read_exact(&mut left[..count])?;
        copy.read_exact(&mut right[..count])?;
        ensure!(left[..count] == right[..count], "Byte mismatch");
    }
    ensure!(
        file_size(&source)? == n,
        "Input changed during verification"
    );
    Ok(())
}

fn suffix(stem: &Path, ext: &str) -> PathBuf {
    let mut path = stem.as_os_str().to_owned();
    path.push(ext);
    path.into()
}

pub(super) fn retain(src: &Path, stem: &Path, base: Option<&Path>) -> Result<()> {
    file_size(&File::open(src)?)?;
    let target = suffix(stem, ".qfold");
    let delta = suffix(stem, ".q7lab");
    ensure!(
        !target.try_exists()? && !delta.try_exists()?,
        "Choose an unused output stem"
    );
    let dir = scratch(stem)?;
    let here = dir.path();
    let full = here.join("current.qfold");
    let whole = engine::create(&full, &[src.to_owned()], &single())?.packed;
    let mut candidate = full;
    let mut choice = &target;
    let mut patch_bytes = None;
    if let Some(base) = base {
        let temp = scratch(&candidate)?;
        let raw = extract_one(base, &temp.path().join("base"))?;
        let (patch, _) = pack(src, here, Some(File::open(raw)?), "pack")?;
        let size = patch.as_file().metadata()?.len();
        patch_bytes = Some(size);
        if size < whole {
            fs::remove_file(&candidate)?;
            candidate = here.join("chosen.q7lab");
            patch.persist_noclobber(&candidate)?;
            choice = &delta;
        }
    }
    // Verify through the actual recovery path. Reopening the stored base
    // checks that it still restores the exact bytes used to create the patch.
    let restored = here.join("checked");
    recover(&candidate, &restored, base.filter(|_| choice == &delta))?;
    same_bytes(src, &restored)?;
    TempPath::try_from_path(candidate)?.persist_noclobber(choice)?;
    println!(
        "saved={} full_bytes={whole} delta_bytes={}",
        choice.display(),
        patch_bytes
            .map(|n| n.to_string())
            .unwrap_or_else(|| "none".into())
    );
    Ok(())
}

pub(super) fn recover(src: &Path, dst: &Path, base: Option<&Path>) -> Result<()> {
    ensure!(!dst.try_exists()?, "Choose a new destination");
    let dir = scratch(dst)?;
    let restored = if let Some(base) = base {
        ensure!(
            src.extension().is_some_and(|e| e == "q7lab"),
            "Expected a delta"
        );
        let raw = extract_one(base, &dir.path().join("base"))?;
        let mut out = NamedTempFile::new_in(dir.path())?;
        unpack(File::open(src)?, out.as_file_mut(), Some(File::open(raw)?))?;
        out.into_temp_path()
    } else {
        ensure!(
            src.extension().is_some_and(|e| e == "qfold"),
            "Supply the matching .qfold base"
        );
        TempPath::try_from_path(extract_one(src, &dir.path().join("full"))?)?
    };
    restored.persist_noclobber(dst)?;
    Ok(())
}
