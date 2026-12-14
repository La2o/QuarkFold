//! Detect fixed-width binary records from repeated bytes at a common distance.
//! Transpose their fields before compression, retaining any incomplete record.
pub(super) fn detect(raw: &[u8]) -> Option<usize> {
    if raw.len() < 8192 {
        return None;
    }
    let start = raw.len() / 2;
    let sample = &raw[start..start + 1024];
    let adjacent = sample.windows(2).filter(|s| s[0] == s[1]).count();
    if adjacent >= 100 || sample.iter().filter(|b| b.is_ascii()).count() > 990 {
        return None;
    }
    let mut best = (150.max(4 * adjacent), 0);
    for stride in 2..=64 {
        let matches = sample[..960]
            .iter()
            .zip(&sample[stride..])
            .filter(|(a, b)| a == b)
            .count();
        // Prefer the shortest period when its multiples are almost as strong.
        if matches > best.0 + best.0 / 10 {
            best = (matches, stride);
        }
    }
    (best.1 != 0).then_some(best.1)
}

pub(super) fn forward(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    for i in 0..stride {
        out.extend(raw[i..].iter().step_by(stride).copied());
    }
    out
}

pub(super) fn inverse(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = vec![0; raw.len()];
    let mut src = raw.iter();
    for i in 0..stride {
        for dest in out[i..].iter_mut().step_by(stride) {
            *dest = *src.next().unwrap();
        }
    }
    out
}
