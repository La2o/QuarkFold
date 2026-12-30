//! Several of the newer features in one go. It is below `recycle`, because only
//! that module can replace the real Recycle Bin.
use super::*;
use crate::view::secret_tests::{click, enter, finish};
use quarkfold_engine::{
    create, extract,
    recovery::{Amount, belonging, beside},
};

const PASSWORD: &str = "correct horse";

fn names(folder: &Path) -> Vec<String> {
    let rows = App::directory(folder, Path::new("")).unwrap();
    let mut names: Vec<_> = rows.into_iter().map(|row| row.name).collect();
    names.sort();
    names
}

/// Bytes that cannot be compressed, so that damage hits them.
fn noise() -> Vec<u8> {
    let mut seed = 1u64;
    let next = std::iter::repeat_with(|| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 56) as u8
    });
    next.take(200_000).collect()
}

#[test]
fn separate_protected_archives_each_get_repair_data() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let items = ["Photos", "Music", "Letters"].map(|name| dir.path().join(name));
    for item in &items {
        fs::create_dir(item)?;
        fs::write(item.join("name.txt"), filename(item))?;
    }
    let target = dir.path().join("Backups");
    fs::create_dir(&target)?;
    let ctx = Context::default();
    let first = std::iter::once(PathBuf::from("--create"));
    let mut app = App::with_args(&ctx, first.chain(items.iter().cloned()));
    app.format = Some(Format::Seven);
    click(&mut app, &ctx, "A separate archive for each item");
    app.protect = true;
    app.repair.chosen = Some(Amount::Strong);
    app.queue_separately(&ctx, Format::Seven, &target);
    let limit = Instant::now() + Duration::from_secs(120);
    let mut asked = 0;
    while app.queue.busy() {
        assert!(Instant::now() < limit, "archives did not end");
        app.poll(&ctx);
        if app.password_prompt.is_some() {
            asked += 1;
            enter(&mut app, &ctx, PASSWORD);
            enter(&mut app, &ctx, PASSWORD);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!((asked, &app.error), (1, &None));
    assert_eq!(names(&target).len(), 6);
    let mut job = Job::default();
    job.set_password(PASSWORD.into())?;
    for item in &items {
        let archive = target.join(filename(item)).with_extension("7z");
        assert_eq!(belonging(&archive)?, Some(Amount::Strong));
        let out = dir.path().join(format!("{} restored", filename(item)));
        extract(&archive, &out, &job)?;
        let text = fs::read_to_string(out.join(filename(item)).join("name.txt"))?;
        assert_eq!(text, filename(item));
        assert!(extract(&archive, &dir.path().join("none"), &Job::default()).is_err());
    }
    Ok(())
}

#[test]
fn extract_here_uses_the_names_of_an_old_archive() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("old.zip");
    // A Japanese name in Shift_JIS, which the archive does not mention.
    let (plain, old) = (b"0123.jpg", b"\x8e\xca\x90^.jpg");
    let file = dir.path().join(std::str::from_utf8(plain)?);
    fs::write(&file, "a picture")?;
    create(&archive, std::slice::from_ref(&file), &Job::default())?;
    fs::remove_file(&file)?;
    let mut bytes = fs::read(&archive)?;
    for at in 0..bytes.len() - plain.len() {
        if bytes[at..].starts_with(plain) {
            bytes[at..at + plain.len()].copy_from_slice(old);
        }
    }
    fs::write(&archive, bytes)?;
    let ctx = Context::default();

    // From a folder, where the names were never shown.
    let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
    app.extract_here(&ctx, vec![archive.clone()]);
    finish(&mut app, &ctx);
    assert_eq!(app.error, None);
    assert_eq!(names(dir.path()), ["old.zip", "写真.jpg"]);

    // From the open archive, with the reading that is chosen there.
    let mut app = App::with_args(&ctx, std::iter::once(archive));
    finish(&mut app, &ctx);
    click(&mut app, &ctx, "Not right?");
    click(&mut app, &ctx, "Simplified Chinese (GBK)");
    finish(&mut app, &ctx);
    let name = app.rows[0].name.clone();
    assert_ne!(name, "写真.jpg");
    click(&mut app, &ctx, "Extract here");
    finish(&mut app, &ctx);
    assert_eq!(app.error, None);
    assert_eq!(fs::read(dir.path().join(&name))?, b"a picture");
    assert_eq!(names(dir.path()).len(), 3);
    Ok(())
}

#[test]
fn a_repaired_copy_goes_to_the_bin_and_the_damaged_archive_stays() -> anyhow::Result<()> {
    let (dir, bin) = (tempfile::tempdir()?, tempfile::tempdir()?);
    let input = tempfile::tempdir()?;
    let file = input.path().join("noise.bin");
    fs::write(&file, noise())?;
    let archive = dir.path().join("Photos.zip");
    let mut job = Job::default();
    job.options.repair = Some(Amount::Normal);
    create(&archive, std::slice::from_ref(&file), &job)?;
    let mut bytes = fs::read(&archive)?;
    bytes[100_000] ^= 0xff;
    fs::write(&archive, &bytes)?;

    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(dir.path().to_owned()));
    app.start(&ctx, Task::Test(archive.clone()));
    finish(&mut app, &ctx);
    click(&mut app, &ctx, "Check for damage");
    finish(&mut app, &ctx);
    click(&mut app, &ctx, "Save a repaired copy");
    finish(&mut app, &ctx);
    click(&mut app, &ctx, "Close");
    let copy = dir.path().join("Photos - repaired.zip");
    assert!(copy.is_file());

    let target = bin.path().to_owned();
    app.recycle.shell = Shell {
        drive_type: |_| 3,
        to_bin: Arc::new(move |path| fs::rename(path, target.join(filename(path)))),
    };
    app.open_batch(vec![archive.clone(), copy]);
    if cfg!(windows) {
        let label = "Move the archives to the Recycle Bin afterwards";
        click(&mut app, &ctx, label);
    } else {
        app.recycle.chosen = true;
    }
    click(&mut app, &ctx, "Extract");
    finish(&mut app, &ctx);
    let limit = Instant::now() + Duration::from_secs(30);
    while !app.recycle.moving.is_empty() {
        assert!(Instant::now() < limit);
        app.recycle_poll(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(names(bin.path()), ["Photos - repaired.zip"]);
    assert_eq!(fs::read(&archive)?, bytes);
    assert!(beside(&archive).is_file());
    let restored = dir.path().join("Photos - repaired - extracted/noise.bin");
    assert!(fs::read(restored)? == noise());
    Ok(())
}

#[test]
fn an_edit_keeps_the_password_the_names_and_the_repair_data() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("one.txt");
    fs::write(&file, "one")?;
    let archive = dir.path().join("private.qfold");
    let mut job = Job::default();
    job.set_password(PASSWORD.into())?;
    job.options.repair = Some(Amount::Strong);
    create(&archive, std::slice::from_ref(&file), &job)?;
    let before = [fs::read(&archive)?, fs::read(beside(&archive))?];
    let ctx = Context::default();
    let mut app = App::with_args(&ctx, std::iter::once(archive.clone()));
    finish(&mut app, &ctx);
    enter(&mut app, &ctx, PASSWORD);
    let edits = quarkfold_engine::Edits {
        rename: vec![("one.txt".into(), "写真.txt".into())],
        ..Default::default()
    };
    app.save_in_place(&ctx, edits, |_, _, _| {});
    finish(&mut app, &ctx);
    assert_eq!(app.error, None);
    assert_eq!(belonging(&archive)?, Some(Amount::Strong));
    let mut job = Job::default();
    job.set_password(PASSWORD.into())?;
    extract(&archive, &dir.path().join("out"), &job)?;
    assert!(dir.path().join("out/写真.txt").is_file());
    app.undo_last(&ctx);
    finish(&mut app, &ctx);
    assert_eq!([fs::read(&archive)?, fs::read(beside(&archive))?], before);
    Ok(())
}
