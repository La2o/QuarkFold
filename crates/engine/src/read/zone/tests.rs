use super::*;
use crate::{Job, create, extract, extract_member, extract_selected, list};
use std::fs;

#[test]
fn only_a_recognized_low_zone_skips_the_mark() {
    assert_eq!(Origin::parse(INTERNET), Origin::Internet);
    assert_eq!(Origin::parse(RESTRICTED), Origin::Restricted);
    assert_eq!(Origin::parse(b"[ZoneTransfer]\nZoneId=1"), Origin::Local);
    let wide: Vec<_> = "\u{feff}[zonetransfer]\r\nzoneid = 3\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(Origin::parse(&wide), Origin::Internet);
    assert_eq!(Origin::parse(b"bad data"), Origin::Restricted);
    assert_eq!(
        Origin::parse(b"[ZoneTransfer]\nZoneId=3\nZoneId=0"),
        Origin::Restricted
    );
    let mut oversized = INTERNET.to_vec();
    oversized.resize(MAX_MARK as usize + 1, b' ');
    assert_eq!(Origin::parse(&oversized), Origin::Restricted);
}

#[test]
fn staged_extraction_propagates_download_zones_only() -> Result<()> {
    let root = tempfile::tempdir()?;
    let input = root.path().join("folder");
    fs::create_dir(&input)?;
    fs::write(input.join("notes.txt"), b"read me")?;
    fs::write(input.join("empty"), b"")?;
    fs::write(input.join("sample.cmd"), b"rem inert test fixture\r\n")?;
    let job = Job::default();
    for format in ["zip", "7z", "tar.gz", "qfold"] {
        let archive = root.path().join(format!("files.{format}"));
        create(&archive, std::slice::from_ref(&input), &job)?;
        let local = root.path().join(format!("local-{format}"));
        extract(&archive, &local, &job)?;
        assert!(!stream(&local.join("folder/notes.txt")).try_exists()?);

        let source = b"[ZoneTransfer]\nZoneId=3\nHostUrl=https://example.org/archive";
        fs::write(stream(&archive), source)?;
        let out = root.path().join(format!("download-{format}"));
        extract(&archive, &out, &job)?;
        for name in ["folder/notes.txt", "folder/empty", "folder/sample.cmd"] {
            assert_eq!(fs::read(stream(&out.join(name)))?, INTERNET);
        }
        assert_eq!(fs::read(out.join("folder/notes.txt"))?, b"read me");
        assert_eq!(fs::read(stream(&archive))?, source);
        let member = root.path().join(format!("member-{format}"));
        extract_member(&archive, &member, "folder/notes.txt", 7, &job)?;
        assert_eq!(
            fs::read(stream(&member.join("folder/notes.txt")))?,
            INTERNET
        );
        assert_eq!(fs::read_dir(member.join("folder"))?.count(), 1);
    }
    Ok(())
}

#[test]
fn download_zone_survives_nested_extraction() -> Result<()> {
    let root = tempfile::tempdir()?;
    let document = root.path().join("notes.txt");
    fs::write(&document, b"sample")?;
    let inner = root.path().join("inner.zip");
    let outer = root.path().join("outer.qfold");
    let job = Job::default();
    create(&inner, &[document], &job)?;
    create(&outer, &[inner], &job)?;
    fs::write(stream(&outer), INTERNET)?;
    let first = root.path().join("first");
    let second = root.path().join("second");
    extract(&outer, &first, &job)?;
    extract(&first.join("inner.zip"), &second, &job)?;
    assert_eq!(fs::read(stream(&second.join("notes.txt")))?, INTERNET);
    Ok(())
}

#[test]
fn encrypted_selection_keeps_the_restricted_zone() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("sealed.qfold");
    let file = root.path().join("notes.txt");
    let skip = root.path().join("other.txt");
    fs::write(&file, b"one")?;
    fs::write(&skip, b"two")?;
    let mut job = Job::default();
    job.set_password("test example".to_owned())?;
    create(&archive, &[file, skip], &job)?;
    fs::write(stream(&archive), RESTRICTED)?;
    let output = root.path().join("selected");
    extract_selected(&archive, &output, &["notes.txt".into()], &job)?;
    assert_eq!(fs::read(stream(&output.join("notes.txt")))?, RESTRICTED);
    assert!(!output.join("other.txt").try_exists()?);
    let member = root.path().join("member");
    extract_member(&archive, &member, "notes.txt", 3, &job)?;
    assert_eq!(fs::read(stream(&member.join("notes.txt")))?, RESTRICTED);
    assert!(!member.join("other.txt").try_exists()?);
    Ok(())
}

#[test]
fn unreadable_mark_does_not_publish_unmarked_files() -> Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("download.zip");
    let file = root.path().join("notes.txt");
    fs::write(&file, b"one")?;
    let job = Job::default();
    create(&archive, &[file], &job)?;
    fs::write(stream(&archive), INTERNET)?;
    let lock = File::options()
        .read(true)
        .share_mode(0)
        .open(stream(&archive))?;
    assert_eq!(list(&archive, &job)?.len(), 1);
    let out = root.path().join("restored");
    let err = extract(&archive, &out, &job).unwrap_err();
    assert!(format!("{err:#}").contains("Windows download mark"));
    assert_eq!(fs::read_dir(root.path())?.count(), 2);
    drop(lock);
    extract(&archive, &out, &job)?;
    assert_eq!(fs::read(stream(&out.join("notes.txt")))?, INTERNET);
    Ok(())
}

#[test]
fn indexed_files_create_implicit_parents_and_never_replace_outputs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("missing/nested/file");
    assert!(Origin::Local.create(&path).is_err());
    Origin::Internet
        .create_indexed(&path)?
        .write_all(b"first")?;
    assert!(Origin::Local.create_indexed(&path).is_err());
    assert!(Origin::Restricted.create_indexed(&path).is_err());
    assert_eq!(fs::read(&path)?, b"first");
    assert_eq!(fs::read(stream(&path))?, INTERNET);
    Ok(())
}
