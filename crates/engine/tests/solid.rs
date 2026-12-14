use anyhow::Result;
use quarkfold_engine::{Job, PasswordRequired, Preset, create, extract, list, test};
use sevenz_rust2::{ArchiveReader, Password};
use std::{fs, path::Path, process::Command, sync::atomic::Ordering::Relaxed};

fn sample(root: &Path) -> Result<Vec<u8>> {
    fs::create_dir_all(root.join("middle/empty"))?;
    let mut seed = 13u32;
    let data: Vec<u8> = (0..256 << 10)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    fs::write(root.join("first.bin"), &data)?;
    fs::write(root.join("middle/zero"), [])?;
    fs::write(root.join("middle/نسخة.bin"), &data)?;
    fs::write(root.join("third.bin"), &data)?;
    Ok(data)
}

fn check_files(root: &Path, data: &[u8]) -> Result<()> {
    assert!(root.join("middle/empty").is_dir());
    assert!(fs::read(root.join("middle/zero"))?.is_empty());
    for name in ["first.bin", "middle/نسخة.bin", "third.bin"] {
        assert_eq!(fs::read(root.join(name))?, data);
    }
    Ok(())
}

#[test]
fn only_small_shares_a_dictionary_across_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().join("sample");
    let data = sample(&base)?;
    let mut sizes = Vec::new();
    let mut entries = None;
    for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
        let mut job = Job::default();
        job.track_items();
        job.options.preset = preset;
        let archive = tmp.path().join(format!("{preset:?}.7z"));
        let dest = tmp.path().join(format!("{preset:?}"));
        let summary = create(&archive, std::slice::from_ref(&base), &job)?;
        assert_eq!(job.done.load(Relaxed), summary.bytes);
        assert_eq!(summary.bytes, 3 * data.len() as u64);
        sizes.push(summary.packed);
        let reader = ArchiveReader::open(&archive, Password::default())?;
        let solid = preset == Preset::Small;
        assert_eq!(reader.archive().is_solid, solid);
        assert_eq!(reader.archive().blocks.len(), if solid { 1 } else { 3 });
        let current = list(&archive, &job)?;
        assert_eq!(current.len(), 7);
        if let Some(previous) = entries.replace(current.clone()) {
            assert_eq!(current, previous);
        }
        assert_eq!(test(&archive, &job)?, summary);
        assert_eq!(extract(&archive, &dest, &job)?, summary);
        check_files(&dest.join("sample"), &data)?;
    }
    assert!(sizes[2] < sizes[1] / 2);
    Ok(())
}

#[test]
fn solid_groups_are_bounded_and_encrypted() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("files");
    fs::create_dir(&input)?;
    for i in 0..260u16 {
        fs::write(input.join(format!("{i:03}.bin")), i.to_le_bytes())?;
    }
    let archive = tmp.path().join("encrypted.7z");
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    job.set_password("archive test 🔒".to_owned())?;
    let expected = create(&archive, &[input], &job)?;
    assert!(
        list(&archive, &Job::default())
            .unwrap_err()
            .is::<PasswordRequired>()
    );
    let reader = ArchiveReader::open(&archive, "archive test 🔒".into())?;
    let contents = reader.archive();
    assert!(contents.is_solid);
    assert_eq!(contents.blocks.len(), 2);
    for (index, file) in contents.files.iter().enumerate() {
        if file.has_stream {
            assert!(contents.is_file_encrypted(index));
        }
    }
    let out = tmp.path().join("out");
    job.options.max_bytes = expected.bytes - 1;
    assert!(extract(&archive, &out, &job).is_err());
    assert!(!out.exists());
    job.options.max_bytes = expected.bytes;
    assert_eq!(test(&archive, &job)?, expected);
    assert_eq!(extract(&archive, &out, &job)?, expected);
    for i in 0..260u16 {
        assert_eq!(
            fs::read(out.join(format!("files/{i:03}.bin")))?,
            i.to_le_bytes()
        );
    }
    Ok(())
}

#[test]
fn solid_preset_handles_only_empty_entries() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("files");
    fs::create_dir_all(input.join("none"))?;
    fs::write(input.join("zero"), [])?;
    let archive = tmp.path().join("empty.7z");
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    let summary = create(&archive, &[input], &job)?;
    assert_eq!(summary.bytes, 0);
    assert_eq!(summary.count, 3);
    assert_eq!(test(&archive, &job)?, summary);
    let dest = tmp.path().join("out");
    assert_eq!(extract(&archive, &dest, &job)?, summary);
    assert!(dest.join("files/none").is_dir());
    assert!(dest.join("files/zero").is_file());
    Ok(())
}

#[test]
#[ignore = "set QUARKFOLD_TEST_7ZA to the absolute path of 7za"]
fn external_7zip_extracts_solid_archives() -> Result<()> {
    let exe = std::env::var("QUARKFOLD_TEST_7ZA")?;
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("sample");
    let data = sample(&input)?;
    let mut job = Job::default();
    job.options.preset = Preset::Small;
    for protected in [false, true] {
        let archive = tmp.path().join(format!("sample-{protected}.7z"));
        let dest = tmp.path().join(format!("restored-{protected}"));
        if protected {
            job.set_password("interop-test".to_owned())?;
        }
        create(&archive, std::slice::from_ref(&input), &job)?;
        let mut cmd = Command::new(&exe);
        cmd.arg("x")
            .arg(&archive)
            .arg(format!("-o{}", dest.display()));
        if protected {
            cmd.arg("-pinterop-test");
        }
        assert!(cmd.status()?.success());
        check_files(&dest.join("sample"), &data)?;
    }
    Ok(())
}
