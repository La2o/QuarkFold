//! Test-only Small layout trial. The normal application has no split override.
use super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    static PROBES: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
    static SCAN: Cell<bool> = const { Cell::new(false) };
    static SELECTED: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static SPLITTING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn enabled(size: u64) -> bool {
    ((384 << 10..=4 << 20).contains(&size) && SPLITTING.get())
        || ((128 << 10..=16 << 20).contains(&size) && (SCAN.get() || SELECTED.get().is_some()))
}

// Keep the first strongest shift above the given histogram distance.
// Total variation is this distance divided by twice the window length.
fn strongest(
    data: &[u8],
    window: usize,
    margin: usize,
    stride: usize,
    mut high: usize,
) -> Option<usize> {
    let mut best = None;
    for i in (margin..=data.len().saturating_sub(margin)).step_by(stride) {
        let mut diff = [0i32; 256];
        for &b in &data[i - window..i] {
            diff[usize::from(b)] += 1;
        }
        for &b in &data[i..i + window] {
            diff[usize::from(b)] -= 1;
        }
        let score = diff.iter().map(|v| v.unsigned_abs() as usize).sum();
        if score > high {
            high = score;
            best = Some(i);
        }
    }
    best
}

// First trial. A weak shift still gets the midpoint split.
fn boundary(data: &[u8]) -> usize {
    const W: usize = 16 << 10;
    strongest(data, W, 8 * W, W, W / 2).unwrap_or(data.len() / 2)
}

// Second trial. No split unless total variation exceeds 20 percent.
fn shift(data: &[u8]) -> Option<usize> {
    const W: usize = 8 << 10;
    strongest(data, W, 32 << 10, 2 << 10, 2 * W / 5)
}

pub(super) fn cuts(entry: usize, raw: &[u8]) -> Vec<usize> {
    const FRAME: usize = qf::LARGE;
    if SPLITTING.get() {
        return vec![boundary(raw)];
    }
    if SCAN.get() {
        for (index, chunk) in raw.chunks(FRAME).enumerate() {
            if let Some(i) = shift(chunk) {
                PROBES.with_borrow_mut(|p| p.push((entry, index * FRAME + i)));
            }
        }
    }
    if let Some((id, cut)) = SELECTED.get()
        && id == entry
        && cut < raw.len()
    {
        // Reset at the next ordinary boundary to keep later frames identical.
        let end = cut.next_multiple_of(FRAME);
        if end < raw.len() {
            return vec![cut, end];
        }
        return vec![cut];
    }
    vec![]
}

#[test]
fn isolate_one_shift_without_moving_later_frames() {
    assert_eq!(shift(&[]), None);
    let mut data = vec![0; (9 << 20) + 1];
    assert_eq!(shift(&data), None);
    data[6 << 20..].fill(1);
    SCAN.set(true);
    assert!(cuts(5, &data).is_empty());
    SCAN.set(false);
    assert_eq!(PROBES.take(), vec![(5, 6 << 20)]);
    SELECTED.set(Some((5, 6 << 20)));
    assert!(cuts(6, &data).is_empty());
    assert_eq!(cuts(5, &data), [6 << 20, 8 << 20]);
    SELECTED.set(None);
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
    let encode = |name: &str| -> Result<u64> {
        let mut job = Job::default();
        job.options.preset = Preset::Small;
        job.options.threads = 8;
        job.options.max_bytes = 16 << 20;
        let start = std::time::Instant::now();
        let size = create(
            &out.join(format!("{name}.qfold")),
            std::slice::from_ref(&src),
            &job,
        )?
        .packed;
        println!("{name}_ms={:.3}", start.elapsed().as_secs_f64() * 1000.0);
        Ok(size)
    };
    let individual = std::env::var_os("QF_SPLIT_LOCAL").is_some();
    SCAN.set(individual);
    let mut best = encode("whole")?;
    SCAN.set(false);
    let mut selected = String::from("whole");
    if individual {
        for (entry, cut) in PROBES.take() {
            SELECTED.set(Some((entry, cut)));
            let name = format!("file{entry}_at{cut}");
            let size = encode(&name)?;
            SELECTED.set(None);
            if size < best {
                best = size;
                selected = name;
            }
        }
    } else {
        SPLITTING.set(true);
        let size = encode("split")?;
        SPLITTING.set(false);
        if choose(best, size) {
            selected = "split".into();
        }
    }
    println!("selected={selected}");
    Ok(())
}
