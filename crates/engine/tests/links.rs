use anyhow::Result;
use quarkfold_engine::{Edits, Job, LinkPolicy, create, edit, extract, list, test};
use std::{fs, path::Path};

fn fixture(path: &Path, target: &str) -> Result<()> {
    let mut tar = tar::Builder::new(fs::File::create(path)?);
    let mut link = tar::Header::new_gnu();
    link.set_size(0);
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_mode(0o777);
    link.set_mtime(1_700_000_000);
    tar.append_link(&mut link, "dir/alias", target)?;
    let mut file = tar::Header::new_gnu();
    file.set_size(4);
    file.set_mode(0o6755);
    file.set_mtime(1_700_000_000);
    tar.append_data(&mut file, "dir/target", b"data".as_slice())?;
    tar.finish()?;
    Ok(())
}

#[test]
fn tar_links_are_explicit_and_skips_are_reported() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("input.tar");
    let dest = tmp.path().join("out");
    fixture(&archive, "target")?;
    let mut job = Job::default();
    assert_eq!(list(&archive, &job)?.len(), 2);
    assert_eq!(test(&archive, &job)?.count, 2);
    let err = extract(&archive, &dest, &job).unwrap_err();
    assert!(format!("{err:#}").contains("dir/alias"));
    assert!(!dest.exists());
    job.options.links = LinkPolicy::Skip;
    let summary = extract(&archive, &dest, &job)?;
    assert_eq!(summary.count, 1);
    assert_eq!(summary.bytes, 4);
    assert_eq!(job.skipped_links(), [Path::new("dir/alias")]);
    assert!(dest.join("dir/alias").symlink_metadata().is_err());
    assert_eq!(fs::read(dest.join("dir/target"))?, b"data");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            dest.join("dir/target").metadata()?.permissions().mode() & 0o7777,
            0o755
        );
        job.options.links = LinkPolicy::Preserve;
        let linked = tmp.path().join("linked");
        assert_eq!(extract(&archive, &linked, &job)?.count, 2);
        assert_eq!(
            fs::read_link(linked.join("dir/alias"))?,
            Path::new("target")
        );
        assert!(job.skipped_links().is_empty());
    }
    Ok(())
}

#[test]
fn preserve_needs_a_regular_member_inside_the_same_subtree() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("links.tar");
    let dest = tmp.path().join("result");
    let mut job = Job::default();
    job.options.links = LinkPolicy::Preserve;
    for target in ["missing", "alias", "../target"] {
        fixture(&archive, target)?;
        assert!(extract(&archive, &dest, &job).is_err());
        assert!(test(&archive, &job).is_err());
        assert!(!dest.exists());
    }
    Ok(())
}

#[test]
fn directory_times_are_restored_after_children() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("source");
    fs::create_dir(&source)?;
    let script = source.join("script");
    fs::write(&script, b"abc")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o750))?;
        fs::set_permissions(&source, fs::Permissions::from_mode(0o710))?;
    }
    let timestamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    fs::set_times(&source, fs::FileTimes::new().set_modified(timestamp))?;
    for ext in ["tar", "zip", "tar.zst"] {
        let archive = tmp.path().join(format!("archive.{ext}"));
        let dest = tmp.path().join(format!("out-{ext}"));
        let job = Job::default();
        create(&archive, std::slice::from_ref(&source), &job)?;
        extract(&archive, &dest, &job)?;
        let folder = dest.join("source");
        assert_eq!(folder.metadata()?.modified()?, timestamp);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(folder.metadata()?.permissions().mode() & 0o777, 0o710);
            assert_eq!(
                folder.join("script").metadata()?.permissions().mode() & 0o777,
                0o750
            );
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn selecting_a_link_directly_never_archives_its_target() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let selected = root.join("selected");
    let alias = root.join("shortcut");
    fs::write(&selected, b"keep")?;
    fs::write(root.join("outside"), b"unselected contents")?;
    std::os::unix::fs::symlink("outside", &alias)?;
    let inputs = [selected, alias.clone()];
    let archive = root.join("result.qfold");
    let mut job = Job::default();
    let err = create(&archive, &inputs, &job).unwrap_err();
    assert!(format!("{err:#}").contains("shortcut"));
    assert!(!archive.exists());

    job.options.links = LinkPolicy::Skip;
    assert_eq!(create(&archive, &inputs, &job)?.count, 1);
    assert_eq!(job.skipped_links(), [alias]);
    let dest = root.join("restored");
    assert_eq!(extract(&archive, &dest, &job)?.count, 1);
    assert_eq!(fs::read(dest.join("selected"))?, b"keep");
    assert_eq!(fs::read_dir(dest)?.count(), 1);
    Ok(())
}

#[cfg(unix)]
#[test]
fn filesystem_links_can_be_rejected_skipped_or_preserved() -> Result<()> {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("tree");
    fs::create_dir(&root)?;
    fs::write(root.join("target"), b"original")?;
    let alias = root.join("alias");
    symlink("target", &alias)?;
    let inputs = std::slice::from_ref(&root);
    let mut job = Job::default();
    let archive = tmp.path().join("result.qfold");
    let err = create(&archive, inputs, &job).unwrap_err();
    assert!(format!("{err:#}").contains("tree/alias"));
    job.options.links = LinkPolicy::Preserve;
    assert!(create(&archive, inputs, &job).is_err());
    let tar = tmp.path().join("safe.tar.gz");
    assert_eq!(create(&tar, inputs, &job)?.count, 3);
    let dest = tmp.path().join("restored");
    extract(&tar, &dest, &job)?;
    assert_eq!(fs::read_link(dest.join("tree/alias"))?, Path::new("target"));
    assert_eq!(fs::read(dest.join("tree/alias"))?, b"original");
    symlink(tmp.path(), root.join("loop"))?;
    assert!(create(&tmp.path().join("loop.tar"), inputs, &job).is_err());
    job.options.links = LinkPolicy::Skip;
    assert_eq!(create(&archive, inputs, &job)?.count, 2);
    assert_eq!(job.skipped_links().len(), 2);
    assert_eq!(test(&archive, &job)?.bytes, 8);
    assert_eq!(job.skipped_links().len(), 2);
    Ok(())
}

fn zip_with_link(path: &Path) -> Result<()> {
    use std::io::Write;
    let mut writer = zip::ZipWriter::new(fs::File::create(path)?);
    let options = zip::write::FileOptions::<()>::default();
    writer.add_symlink("alias", "target", options)?;
    writer.start_file("target", options)?;
    writer.write_all(b"original")?;
    writer.finish()?;
    Ok(())
}

#[test]
fn zip_links_can_be_skipped_without_publishing_the_target_text() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("links.zip");
    zip_with_link(&archive)?;
    let dest = tmp.path().join("restored");
    let mut job = Job::default();
    let err = extract(&archive, &dest, &job).unwrap_err();
    assert!(format!("{err:#}").contains("alias"));
    assert!(!dest.exists());
    job.options.links = LinkPolicy::Skip;
    assert_eq!(extract(&archive, &dest, &job)?.count, 1);
    assert_eq!(job.skipped_links(), [Path::new("alias")]);
    assert_eq!(fs::read(dest.join("target"))?, b"original");
    assert!(dest.join("alias").symlink_metadata().is_err());

    // An edit leaves the link out of the new archive and reports it.
    let edited = tmp.path().join("edited.zip");
    let changes = Edits {
        rename: vec![("target".into(), "renamed".into())],
        ..Edits::default()
    };
    assert_eq!(edit(&archive, &edited, &changes, &job)?.count, 1);
    assert_eq!(job.skipped_links(), [Path::new("alias")]);
    Ok(())
}

#[cfg(windows)]
#[test]
fn junctions_are_named_and_never_followed() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("source");
    let outside = tmp.path().join("outside");
    fs::create_dir(&source)?;
    fs::create_dir(&outside)?;
    fs::write(source.join("readme"), b"include")?;
    fs::write(outside.join("separate"), b"exclude")?;
    let junction = source.join("external");
    let setup = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command",
               "New-Item -ItemType Junction -Path $env:QF_LINK -Target $env:QF_TARGET -ErrorAction Stop | Out-Null"])
        .env("QF_LINK", &junction)
        .env("QF_TARGET", &outside)
        .output()?;
    assert!(
        setup.status.success(),
        "{}",
        String::from_utf8_lossy(&setup.stderr)
    );

    let archive = tmp.path().join("backup.qfold");
    let inputs = [source];
    let mut job = Job::default();
    for paths in [&inputs[..], std::slice::from_ref(&junction)] {
        let error = create(&archive, paths, &job).unwrap_err();
        assert!(format!("{error:#}").contains("external"));
        assert!(!archive.exists());
    }
    job.options.links = LinkPolicy::Skip;
    create(&archive, &inputs, &job)?;
    let skipped = job.skipped_links();
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].ends_with("source/external"));
    let restored = tmp.path().join("out");
    extract(&archive, &restored, &job)?;
    assert_eq!(fs::read(restored.join("source/readme"))?, b"include");
    assert!(restored.join("source/external").symlink_metadata().is_err());
    assert_eq!(fs::read(outside.join("separate"))?, b"exclude");

    let other = tmp.path().join("other");
    fs::write(&other, b"other")?;
    let original = tmp.path().join("original.qfold");
    create(&original, &[other], &job)?;
    // Each link is reported once, whether or not the archive is rebuilt.
    for recompress in [false, true] {
        let output = tmp.path().join(format!("{recompress}.qfold"));
        let changes = Edits {
            add: inputs.to_vec(),
            recompress,
            ..Edits::default()
        };
        job.options.links = LinkPolicy::Reject;
        assert!(edit(&original, &output, &changes, &job).is_err());
        assert!(!output.exists());
        job.options.links = LinkPolicy::Skip;
        assert_eq!(edit(&original, &output, &changes, &job)?.count, 3);
        assert_eq!(job.unpacked(), recompress);
        assert_eq!(job.skipped_links(), skipped);
    }
    // Links in the archive are reported as well.
    let original = tmp.path().join("original.zip");
    zip_with_link(&original)?;
    let changes = Edits {
        add: inputs.to_vec(),
        ..Edits::default()
    };
    edit(&original, &tmp.path().join("out.zip"), &changes, &job)?;
    let all = [skipped[0].as_path(), Path::new("alias")];
    assert_eq!(job.skipped_links(), all);
    Ok(())
}
