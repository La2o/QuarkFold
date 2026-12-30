//! Trying a password without extracting anything.
use anyhow::Result;
use quarkfold_engine::{Job, Unlocks, create, unlocks};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use zip::{
    CompressionMethod, ZipWriter,
    unstable::write::FileOptionsExt,
    write::{FileOptions, SimpleFileOptions},
};

const PASSWORD: &str = "correct horse";

fn attempt(archive: &Path, password: &str) -> Result<Unlocks> {
    unlocks(archive, password, &Job::default())
}

/// A ZIP with the old encryption, which checks one byte of the password.
fn old_zip(path: &Path, files: &[(&str, &[u8])], method: CompressionMethod) -> Result<()> {
    let mut zip = ZipWriter::new(fs::File::create(path)?);
    let options: FileOptions<()> = SimpleFileOptions::default()
        .compression_method(method)
        .with_deprecated_encryption(PASSWORD.as_bytes())?;
    for (name, data) in files {
        zip.start_file(*name, options)?;
        zip.write_all(data)?;
    }
    zip.finish()?;
    Ok(())
}

/// Wrong passwords that pass the check of one byte. About 1 in 256 does.
fn accepted(archive: &Path) -> Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    let guesses = (0..5000).map(|i| format!("guess {i}"));
    let passes = |guess: &String| zip.by_index_decrypt(0, guess.as_bytes()).is_ok();
    let found = guesses.filter(passes).collect::<Vec<_>>();
    assert!(found.len() > 3, "{}", found.len());
    Ok(found)
}

#[test]
fn each_format_tells_right_from_wrong_and_writes_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("file.txt");
    fs::write(&file, b"confidential")?;
    let mut locked = Job::default();
    locked.set_password(PASSWORD.into())?;
    for ext in ["qfold", "zip", "7z"] {
        let archive = dir.path().join(format!("locked.{ext}"));
        create(&archive, std::slice::from_ref(&file), &locked)?;
        assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Yes, "{ext}");
        assert_eq!(attempt(&archive, "wrong")?, Unlocks::No, "{ext}");
        // The password of the job is not the one to try.
        assert_eq!(unlocks(&archive, "wrong", &locked)?, Unlocks::No);

        let plain = dir.path().join(format!("plain.{ext}"));
        create(&plain, std::slice::from_ref(&file), &Job::default())?;
        let error = attempt(&plain, PASSWORD).unwrap_err();
        assert!(format!("{error:#}").ends_with("needs no password"));
        let job = Job::default();
        job.cancel();
        let error = unlocks(&archive, PASSWORD, &job).unwrap_err();
        assert_eq!(error.to_string(), "Cancelled");
    }
    let gone = dir.path().join("gone.zip");
    let error = attempt(&gone, PASSWORD).unwrap_err();
    assert!(error.to_string().contains("gone.zip"), "{error:#}");
    assert_eq!(fs::read_dir(dir.path())?.count(), 7);
    Ok(())
}

#[test]
fn protected_rar_files_and_sets_are_tried_too() -> Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/rar-reader/tests/fixtures/quarkfold");
    for name in [
        "locked.rar",
        "locked-names.rar",
        "locked-split.part1.rar",
        "locked-stored.part1.rar",
    ] {
        assert_eq!(attempt(&folder.join(name), "abc")?, Unlocks::Yes, "{name}");
        assert_eq!(attempt(&folder.join(name), "abd")?, Unlocks::No, "{name}");
    }
    let error = attempt(&folder.join("solid.rar"), "abc").unwrap_err();
    assert!(format!("{error:#}").ends_with("needs no password"));
    Ok(())
}

#[test]
fn a_wrong_password_that_passes_the_short_check_of_an_old_zip_is_refused() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("old.zip");
    let text = b"confidential ".repeat(40);
    for method in [
        CompressionMethod::Stored,
        CompressionMethod::Deflated,
        CompressionMethod::Bzip2,
        CompressionMethod::Zstd,
        CompressionMethod::Xz,
    ] {
        // The first file could not prove anything.
        old_zip(&archive, &[("empty", b""), ("text", &text)], method)?;
        assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Yes, "{method}");
        old_zip(&archive, &[("text", &text)], method)?;
        assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Yes, "{method}");
        for guess in accepted(&archive)? {
            assert_eq!(attempt(&archive, &guess)?, Unlocks::No, "{method} {guess}");
        }
    }
    Ok(())
}

#[test]
fn an_old_zip_without_enough_content_is_only_likely() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("old.zip");
    let stored = CompressionMethod::Stored;
    old_zip(&archive, &[("empty", b"")], stored)?;
    assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Likely);
    for guess in accepted(&archive)? {
        assert_eq!(attempt(&archive, &guess)?, Unlocks::Likely);
    }
    old_zip(&archive, &[("tiny", b"abc")], stored)?;
    assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Likely);
    // Nobody waits for a large file to be read twice.
    let large = vec![7; (64 << 20) + 1];
    old_zip(&archive, &[("large", &large)], stored)?;
    assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Likely);
    old_zip(&archive, &[("large", &large), ("small", b"four")], stored)?;
    assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Yes);
    Ok(())
}

#[test]
fn a_7z_that_shows_its_names_is_tried_on_its_contents() -> Result<()> {
    use sevenz_rust2::{
        ArchiveEntry, ArchiveWriter, EncoderMethod, encoder_options::AesEncoderOptions,
    };
    let dir = tempfile::tempdir()?;
    let write = |name: &str, method, files: &[&[u8]]| -> Result<PathBuf> {
        let path = dir.path().join(name);
        let mut archive = ArchiveWriter::create(&path)?;
        archive.set_content_methods(vec![
            AesEncoderOptions::new(PASSWORD.into()).into(),
            EncoderMethod::into(method),
        ]);
        archive.set_encrypt_header(false);
        for (i, data) in files.iter().enumerate() {
            archive.push_archive_entry(ArchiveEntry::new_file(&i.to_string()), Some(*data))?;
        }
        archive.finish()?;
        Ok(path)
    };
    for method in [
        EncoderMethod::COPY,
        EncoderMethod::LZMA2,
        EncoderMethod::PPMD,
    ] {
        let archive = write("a.7z", method, &[b"ab", b"confidential", b"c"])?;
        assert_eq!(quarkfold_engine::list(&archive, &Job::default())?.len(), 3);
        assert_eq!(attempt(&archive, PASSWORD)?, Unlocks::Yes);
        for i in 0..20 {
            assert_eq!(attempt(&archive, &format!("wrong {i}"))?, Unlocks::No);
        }
        let tiny = write("b.7z", method, &[b"ab"])?;
        assert_eq!(attempt(&tiny, PASSWORD)?, Unlocks::Likely);
        let large = write("c.7z", method, &[&vec![7; (64 << 20) + 1]])?;
        assert_eq!(attempt(&large, PASSWORD)?, Unlocks::Likely);
    }
    Ok(())
}
