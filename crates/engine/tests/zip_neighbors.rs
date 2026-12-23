use anyhow::Result;
use quarkfold_engine::{Job, create, extract, extract_selected};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn container(path: &Path, prefix_mib: usize, fill: u8, shared: &[u8]) -> Result<()> {
    let mut zip = ZipWriter::new(File::create(path)?);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let padding = vec![fill; 1 << 20];
    zip.start_file("prefix", stored)?;
    for _ in 0..prefix_mib {
        zip.write_all(&padding)?;
    }
    zip.start_file("shared", stored)?;
    zip.write_all(shared)?;
    zip.start_file("suffix", stored)?;
    for _ in 0..9 {
        zip.write_all(&padding)?;
    }
    zip.finish()?;
    Ok(())
}

fn check_bytes(expected: &Path, restored: &Path) -> Result<()> {
    let mut original = File::open(expected)?;
    let mut copy = File::open(restored)?;
    assert_eq!(original.metadata()?.len(), copy.metadata()?.len());
    let mut a = vec![0; 64 << 10];
    let mut b = vec![0; a.len()];
    loop {
        let n = original.read(&mut a)?;
        if n == 0 {
            return Ok(());
        }
        copy.read_exact(&mut b[..n])?;
        assert!(a[..n] == b[..n]);
    }
}

fn random_member(mib: usize, mut seed: u64) -> Vec<u8> {
    let mut shared = vec![0; mib << 20];
    for word in shared.as_chunks_mut::<8>().0 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        word.copy_from_slice(&seed.to_le_bytes());
    }
    shared
}

#[test]
fn interleaved_zip_families_reuse_both_members() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let paths = ["a.zip", "b.zip", "c.zip", "d.zip"].map(|name| root.join(name));
    // Two unrelated 15 MiB members occur twice, at different offsets. Both
    // pairs span more than the 32 MiB history and fit one 128 MiB scan budget.
    for (i, seed) in [131, 277].into_iter().enumerate() {
        let member = random_member(15, seed);
        container(&paths[i], 7, 1 + i as u8, &member)?;
        container(&paths[i + 2], 5, 3 + i as u8, &member)?;
    }
    let job = Job::default();
    let archive = root.join("backup.qfold");
    let summary = create(&archive, &paths, &job)?;
    assert!(summary.packed < 33 << 20, "{} bytes", summary.packed);
    let out = root.join("selected");
    let selection = extract_selected(&archive, &out, &["c.zip".into(), "d.zip".into()], &job)?;
    assert_eq!(selection.count, 2);
    assert_eq!(fs::read_dir(&out)?.count(), 2);
    for path in &paths[2..] {
        check_bytes(path, &out.join(path.file_name().unwrap()))?;
    }
    Ok(())
}

#[test]
fn shifted_zip_members_beyond_history_support_selective_restore() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let shared = random_member(18, 131);
    // Both ZIPs have different edge samples. Their middle samples land 1 MiB
    // apart within the shared member. Even side by side the member starts are
    // 34 or 36 MiB apart, beyond the largest rolling history in either order.
    let paths = ["large.zip", "note", "small.zip"].map(|name| root.join(name));
    container(&paths[0], 9, 1, &shared)?;
    fs::write(&paths[1], b"unrelated")?;
    container(&paths[2], 7, 2, &shared)?;
    drop(shared);

    let job = Job::default();
    let archive = root.join("backup.qfold");
    let summary = create(&archive, &paths, &job)?;
    assert!(summary.packed < 20 << 20, "{} bytes", summary.packed);
    let full = root.join("full");
    assert_eq!(extract(&archive, &full, &job)?, summary);
    for path in &paths {
        check_bytes(path, &full.join(path.file_name().unwrap()))?;
    }

    // Neither order improves reach, so the second ZIP references the first.
    let out = root.join("selected");
    let selection = extract_selected(&archive, &out, &["small.zip".into()], &job)?;
    assert_eq!(selection.count, 1);
    assert_eq!(fs::read_dir(&out)?.count(), 1);
    check_bytes(&paths[2], &out.join("small.zip"))
}
