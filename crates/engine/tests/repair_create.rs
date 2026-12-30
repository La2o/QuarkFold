//! Repair data that is saved together with a new archive.
use anyhow::{Context, Result};
use quarkfold_engine::{
    Job, create, extract,
    recovery::{self, Amount, RepairData},
};
use std::{fs, path::Path};

fn sample(root: &Path) -> Result<std::path::PathBuf> {
    let source = root.join("sample");
    fs::create_dir(&source)?;
    fs::write(source.join("text.txt"), "one line of text\n".repeat(5000))?;
    let noise = (0..60_000u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8);
    fs::write(source.join("noise.bin"), noise.collect::<Vec<_>>())?;
    Ok(source)
}

fn with_repair(amount: Amount) -> Job {
    let mut job = Job::default();
    job.options.repair = Some(amount);
    job
}

#[test]
fn a_damaged_archive_is_restored_from_its_repair_data() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = sample(root.path())?;
    let small = root.path().join("small.txt");
    fs::write(&small, "a small file")?;
    for (name, input) in [
        ("a.qfold", &source),
        ("a.zip", &source),
        ("a.7z", &source),
        ("a.tar.zst", &source),
        ("small.qfold", &small),
    ] {
        let archive = root.path().join(name);
        let job = with_repair(Amount::Normal);
        create(&archive, std::slice::from_ref(input), &job).context(name)?;
        let records = recovery::beside(&archive);
        assert_eq!(records.file_name().unwrap(), &*format!("{name}.qfr"));
        // What a list of the folder shows, before anything opens the file.
        let listed = fs::read_dir(root.path())?
            .filter_map(|item| item.ok())
            .find(|item| item.path() == records);
        assert!(listed.context("not listed")?.metadata()?.len() > 20_000);
        let size = fs::metadata(&records)?.len();
        assert_eq!(job.repair_data(), Some(RepairData::Saved(size)), "{name}");

        let good = fs::read(&archive)?;
        let mut bad = good.clone();
        let middle = bad.len() / 2;
        bad[middle] ^= 0xff;
        fs::write(&archive, bad)?;
        let repaired = root.path().join(format!("repaired-{name}"));
        recovery::repair(&archive, &records, &repaired, &Job::default())?;
        assert_eq!(fs::read(&repaired)?, good, "{name}");
        extract(
            &repaired,
            &root.path().join(format!("{name}-out")),
            &Job::default(),
        )?;
    }
    Ok(())
}

#[test]
fn the_archive_is_the_same_with_and_without_repair_data() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = sample(root.path())?;
    // Two 7Z files of the same input can differ in how the threads split it.
    for extension in ["qfold", "zip", "tar.gz"] {
        let [plain, safe] = ["plain", "safe"].map(|n| root.path().join(format!("{n}.{extension}")));
        let job = Job::default();
        create(&plain, std::slice::from_ref(&source), &job)?;
        assert_eq!(job.repair_data(), None);
        assert!(!recovery::beside(&plain).exists());
        create(
            &safe,
            std::slice::from_ref(&source),
            &with_repair(Amount::Strong),
        )?;
        assert!(fs::read(&plain)? == fs::read(&safe)?, "{extension}");
    }
    Ok(())
}

#[test]
fn a_taken_name_and_cancel_leave_nothing() -> Result<()> {
    let root = tempfile::tempdir()?;
    let source = sample(root.path())?;
    let folder = root.path().join("new");
    fs::create_dir(&folder)?;
    let archive = folder.join("a.zip");
    let records = recovery::beside(&archive);
    fs::write(&records, "something else")?;
    let error = create(
        &archive,
        std::slice::from_ref(&source),
        &with_repair(Amount::Normal),
    );
    assert!(format!("{:#}", error.unwrap_err()).contains("a.zip.qfr"));
    assert!(!archive.exists());
    assert_eq!(fs::read(&records)?, b"something else");

    fs::remove_file(&records)?;
    let job = with_repair(Amount::Normal);
    job.cancel();
    assert!(create(&archive, &[source], &job).is_err());
    assert_eq!(fs::read_dir(folder)?.count(), 0);
    Ok(())
}
