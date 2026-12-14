use quarkfold_engine::*;
use std::fs;

#[test]
fn packages_open_with_their_container_but_cannot_be_created() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("readme.txt");
    fs::write(&source, b"file bytes")?;
    let job = Job::default();
    for &(suffix, container) in Format::PACKAGES {
        let path = tmp
            .path()
            .join(format!("demo.{}", suffix.to_ascii_uppercase()));
        assert_eq!(Format::detect(&path)?, container);
        assert!(create(&path, std::slice::from_ref(&source), &job).is_err());
        assert!(!path.exists());
        if !container.writable() {
            continue;
        }
        let ordinary = tmp.path().join(format!("{suffix}.{}", container.ext()));
        let expected = create(&ordinary, std::slice::from_ref(&source), &job)?;
        fs::rename(ordinary, &path)?;
        assert_eq!(list(&path, &job)?[0].name, "readme.txt");
        assert_eq!(test(&path, &job)?, expected);
        let out = tmp.path().join(suffix);
        assert_eq!(extract(&path, &out, &job)?, expected);
        assert_eq!(fs::read(out.join("readme.txt"))?, b"file bytes");
    }
    Ok(())
}

#[test]
fn tar_aliases_and_truncated_streams() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("data");
    fs::write(&source, b"file bytes".repeat(4096))?;
    let job = Job::default();
    for (ext, expected) in [
        ("tlz", Format::Lzma),
        ("tar.lz", Format::Lzip),
        ("tzst", Format::Zstd),
        ("tar.zstd", Format::Zstd),
        ("tlz4", Format::Lz4),
        ("tbz", Format::Bzip2),
    ] {
        let path = tmp.path().join(format!("demo.{ext}"));
        assert_eq!(Format::for_creation(&path)?, expected);
        let summary = create(&path, std::slice::from_ref(&source), &job)?;
        assert_eq!(test(&path, &job)?, summary);
        fs::OpenOptions::new()
            .write(true)
            .open(&path)?
            .set_len(summary.packed / 2)?;
        let out = tmp.path().join(ext);
        assert!(extract(&path, &out, &job).is_err());
        assert!(!out.exists());
    }
    Ok(())
}
