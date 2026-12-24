use anyhow::Result;
use quarkfold_engine::{Job, PasswordRejected, PasswordRequired, create, extract_member, list};
use std::{fs, io::Write, path::Path};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn fixture(path: &Path, sibling: &str) -> Result<()> {
    let mut zip = ZipWriter::new(fs::File::create(path)?);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.add_directory("docs/", stored)?;
    zip.start_file("./docs/file", stored)?;
    zip.write_all(b"chosen")?;
    zip.start_file(sibling, stored)?;
    zip.write_all(b"untouched")?;
    zip.finish()?;
    Ok(())
}

fn change_first(path: &Path, needle: &[u8]) -> Result<()> {
    let mut bytes = fs::read(path)?;
    let offset = bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .unwrap();
    bytes[offset] ^= 1;
    fs::write(path, bytes)?;
    Ok(())
}

#[test]
fn only_the_selected_zip_payload_is_read_and_verified() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("test.zip");
    let out = root.path().join("out");
    fixture(&archive, "other/file")?;
    change_first(&archive, b"untouched")?;
    let job = Job::default();
    assert!(list(&archive, &job)?.iter().any(|e| e.name == "docs/file"));
    #[cfg(windows)]
    fs::write(
        root.path().join("test.zip:Zone.Identifier"),
        b"[ZoneTransfer]\nZoneId=3\n",
    )?;
    let result = extract_member(&archive, &out, "docs/file", 6, &job)?;
    assert_eq!(
        (result.count, result.bytes, result.packed),
        (1, 6, archive.metadata()?.len())
    );
    assert_eq!(fs::read(out.join("docs/file"))?, b"chosen");
    assert_eq!(fs::read_dir(&out)?.count(), 1);
    assert!(!out.join("other").exists());
    #[cfg(windows)]
    assert_eq!(
        fs::read(out.join("docs/file:Zone.Identifier"))?,
        b"[ZoneTransfer]\r\nZoneId=3\r\n"
    );
    change_first(&archive, b"chosen")?;
    let failed = root.path().join("failed");
    assert!(extract_member(&archive, &failed, "docs/file", 6, &job).is_err());
    assert!(!failed.exists());
    assert_eq!(fs::read_dir(root.path())?.count(), 2);
    Ok(())
}

#[test]
fn zip_member_requires_exact_name_size_and_archive_limits() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("test.zip");
    let out = root.path().join("out");
    fixture(&archive, "other")?;
    let mut job = Job::default();
    for (name, size) in [
        ("docs", 0),
        ("Docs/file", 6),
        ("./docs/file", 6),
        ("file", 6),
        ("docs/file", 5),
    ] {
        assert!(extract_member(&archive, &out, name, size, &job).is_err());
    }
    job.options.max_entries = 2;
    assert!(extract_member(&archive, &out, "docs/file", 6, &job).is_err());
    job.options.max_entries = 3;
    job.options.max_bytes = 14;
    assert!(extract_member(&archive, &out, "docs/file", 6, &job).is_err());
    job.options.max_bytes = 15;
    job.cancel();
    assert!(extract_member(&archive, &out, "docs/file", 6, &job).is_err());
    assert_eq!(fs::read_dir(root.path())?.count(), 1);
    Ok(())
}

#[test]
fn zip_member_rejects_unsafe_ambiguous_and_inconsistent_entries() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("test.zip");
    let out = root.path().join("out");
    let job = Job::default();
    for sibling in ["docs/file", "DOCS/file", "../outside"] {
        fixture(&archive, sibling)?;
        assert!(extract_member(&archive, &out, "docs/file", 6, &job).is_err());
    }
    // The writer disallows duplicate raw names. Make both local and central
    // names identical afterwards to exercise the reader's collapsed index.
    fixture(&archive, "./docs/gile")?;
    change_first(&archive, b"gile")?;
    change_first(&archive, b"gile")?;
    assert!(extract_member(&archive, &out, "docs/file", 9, &job).is_err());
    fixture(&archive, "other")?;
    change_first(&archive, b"./docs/file")?;
    assert!(extract_member(&archive, &out, "docs/file", 6, &job).is_err());

    let mut zip = ZipWriter::new(fs::File::create(&archive)?);
    zip.add_symlink("alias", "target", SimpleFileOptions::default())?;
    zip.finish()?;
    assert!(extract_member(&archive, &out, "alias", 6, &job).is_err());
    assert_eq!(fs::read_dir(root.path())?.count(), 1);
    Ok(())
}

#[test]
fn zip_member_preserves_password_errors_and_allows_retry() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("test.zip");
    let out = root.path().join("out");
    let input = root.path().join("note");
    fs::write(&input, b"sample")?;
    let key = root.path().file_name().unwrap().to_string_lossy();
    let mut protected = Job::default();
    protected.set_password(key.to_string())?;
    create(&archive, &[input], &protected)?;
    let open = |job: &Job| extract_member(&archive, &out, "note", 6, job);
    let mut job = Job::default();
    assert!(open(&job).unwrap_err().is::<PasswordRequired>());
    job.set_password(format!("{key}-incorrect"))?;
    assert!(open(&job).unwrap_err().is::<PasswordRejected>());
    assert!(!out.exists());
    open(&protected)?;
    assert_eq!(fs::read(out.join("note"))?, b"sample");
    Ok(())
}
