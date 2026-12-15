//! Indexed mode can skip unlikely candidates, never byte validation.
use anyhow::Result;
use quarkfold_engine::{Job, QfoldMode, create, extract, test};
use std::fs;

fn data(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

#[test]
fn sampled_matches_cover_edits_shifts_and_duplicate_copies() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let base = data(411, 2 << 20);
    let mut edit = base.clone();
    // The sampled windows all agree. A full digest must still see this edit.
    edit[377_010] ^= 1;
    let shifted = [b"prefix".as_slice(), &base].concat();
    let originals = [base.clone(), data(120, 2 << 20), edit, shifted, base];
    let files: Vec<_> = (0..originals.len())
        .map(|i| root.join(i.to_string()))
        .collect();
    for (path, original) in files.iter().zip(&originals) {
        fs::write(path, original)?;
    }
    for (threads, thorough) in [(1, false), (4, false), (4, true)] {
        let mut job = Job::default();
        job.options.threads = threads;
        job.options.thorough = thorough;
        job.options.memory_mib = 64;
        let name = format!("{threads}-{thorough}");
        let path = root.join(format!("{name}.qfold"));
        let stats = create(&path, &files, &job)?;
        assert!(stats.packed < 5 << 20);
        assert_eq!(test(&path, &Job::default())?, stats);
        let restored = root.join(name);
        assert_eq!(extract(&path, &restored, &Job::default())?, stats);
        for (i, original) in originals.iter().enumerate() {
            assert_eq!(&fs::read(restored.join(i.to_string()))?, original);
        }
    }
    Ok(())
}

#[test]
fn thorough_finds_shared_data_entirely_outside_the_probes() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let base = data(102, 3 << 20);
    let mut edit = data(304, base.len());
    let hidden = (256 << 10)..(1280 << 10);
    edit[hidden.clone()].copy_from_slice(&base[hidden]);
    let inputs = [root.join("base"), root.join("edit")];
    fs::write(&inputs[0], &base)?;
    fs::write(&inputs[1], &edit)?;
    let mut job = Job::default();
    let mut sizes = Vec::new();
    // V5 needs a thorough scan here. V6 can also find this section
    // through the recent-frame window when sampling misses it.
    for (mode, thorough) in [
        (QfoldMode::Indexed, false),
        (QfoldMode::Indexed, true),
        (QfoldMode::Auto, false),
        (QfoldMode::Auto, true),
    ] {
        job.options.qfold_mode = mode;
        job.options.thorough = thorough;
        let path = root.join(format!("{mode:?}-{thorough}.qfold"));
        let summary = create(&path, &inputs, &job)?;
        let restored = root.join(format!("{mode:?}-{thorough}"));
        assert_eq!(extract(&path, &restored, &Job::default())?, summary);
        assert_eq!(fs::read(restored.join("base"))?, base);
        assert_eq!(fs::read(restored.join("edit"))?, edit);
        sizes.push(summary.packed);
    }
    for size in &sizes[1..] {
        assert!(size + (512 << 10) < sizes[0], "{sizes:?}");
    }
    Ok(())
}
