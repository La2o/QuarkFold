//! Test-only Small layout trial. The normal application has no split override.
use super::*;
use std::cell::Cell;

thread_local! {
    static SPLITTING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn enabled(size: u64) -> bool {
    (384 << 10..=4 << 20).contains(&size) && SPLITTING.get()
}

// Look for a distribution shift between adjacent 16 KiB windows. Avoid
// severing a small prefix or tail just to capture an unusually strong edge.
pub(super) fn boundary(data: &[u8]) -> usize {
    const W: usize = 16 << 10;
    let mut best = data.len() / 2;
    let mut high = W / 2; // total variation strictly greater than 0.25
    for i in (8 * W..=data.len() - 8 * W).step_by(W) {
        let mut diff = [0i32; 256];
        for &b in &data[i - W..i] {
            diff[usize::from(b)] += 1;
        }
        for &b in &data[i..i + W] {
            diff[usize::from(b)] -= 1;
        }
        let score = diff.iter().map(|v| v.unsigned_abs() as usize).sum();
        if score > high {
            high = score;
            best = i;
        }
    }
    best
}

fn choose(whole: u64, candidate: u64) -> bool {
    candidate <= whole
}

#[test]
fn bounds_and_guard() {
    SPLITTING.set(true);
    assert!(!enabled((384 << 10) - 1));
    assert!(enabled(384 << 10));
    assert!(enabled(4 << 20));
    assert!(!enabled((4 << 20) + 1));
    SPLITTING.set(false);
    assert!(!enabled(1 << 20));
    let mut data = vec![0; (512 << 10) + 1];
    assert_eq!(boundary(&data), data.len() / 2);
    data[160 << 10..].fill(1);
    assert_eq!(boundary(&data), 160 << 10);
    assert!(choose(100, 100));
    assert!(choose(100, 99));
    assert!(!choose(100, 101));
}

#[test]
#[ignore = "run with scripts/v6_split.py on small, public corpus directories"]
fn try_layouts() -> Result<()> {
    let src = PathBuf::from(std::env::var_os("QF_SPLIT_INPUT").context("Missing input")?);
    let out = PathBuf::from(std::env::var_os("QF_SPLIT_WORK").context("Missing output")?);
    let mut sizes = [0; 2];
    for (k, name) in ["whole", "split"].iter().enumerate() {
        let mut job = Job::default();
        job.options.preset = Preset::Small;
        job.options.threads = 8;
        job.options.max_bytes = 16 << 20;
        let start = std::time::Instant::now();
        SPLITTING.set(k == 1);
        let result = create(
            &out.join(format!("{name}.qfold")),
            std::slice::from_ref(&src),
            &job,
        );
        SPLITTING.set(false);
        sizes[k] = result?.packed;
        println!("{name}_ms={:.3}", start.elapsed().as_secs_f64() * 1000.0);
    }
    let selected = if choose(sizes[0], sizes[1]) {
        "split"
    } else {
        "whole"
    };
    println!("selected={selected}");
    Ok(())
}
