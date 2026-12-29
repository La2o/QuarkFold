//! Pick plausible v5 matches before running the full section scanner.
//! Sketches never create references: the normal SHA-256 checks still do that.
use super::*;

const WINDOW: usize = 8192;
const WINDOWS: usize = 3;
const ANCHOR: usize = 512;

// Choose the lowest mixed word inside a window, then fingerprint its context.
// Moving a long run by a few bytes tends to preserve the chosen anchor even
// though a digest at an exact offset would change. Collisions cost a scan only.
fn anchor(bytes: &[u8; WINDOW], size: u64) -> u64 {
    let mut min = u64::MAX;
    let mut start = 0;
    for (i, word) in bytes[..WINDOW - ANCHOR + 8].windows(8).enumerate() {
        let value = u64::from_le_bytes(word.try_into().unwrap())
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ 0x85eb_ca77_c2b2_ae63;
        if value < min {
            min = value;
            start = i;
        }
    }
    let context = &bytes[start..start + ANCHOR];
    let digest = Sha256::digest(context);
    let key = u64::from_le_bytes(digest[..8].try_into().unwrap());
    // Padding is common across unrelated formats. Still recognize exact copies.
    if context.iter().all(|&byte| byte == context[0]) {
        key ^ size
    } else {
        key
    }
}

fn source_syntax(bytes: &[u8]) -> bool {
    !bytes.contains(&0)
        && memchr::memchr_iter(b';', bytes).nth(15).is_some()
        && memchr::memchr_iter(b'(', bytes).nth(7).is_some()
        && memchr::memchr_iter(b'\n', bytes).nth(15).is_some()
        // Regular numeric rows already have an efficient independent encoding.
        && bytes.iter().filter(|b| b.is_ascii_digit()).count() < bytes.len() / 3
}

fn sample(source: &Source, job: &Job, fine: bool) -> Result<([u64; WINDOWS], bool)> {
    let mut input = open_source(&source.path)?;
    let tail = source.entry.size - WINDOW as u64;
    // Move inside the edges to avoid shared headers, licenses and trailers.
    let margin = (source.entry.size / 8).min(TARGET as u64);
    let mut data = [0; WINDOW];
    let mut keys = [0; WINDOWS];
    let mut code = 0;
    for (i, offset) in [margin, tail / 2, tail - margin].into_iter().enumerate() {
        job.check()?;
        input.seek(SeekFrom::Start(offset))?;
        input.read_exact(&mut data)?;
        keys[i] = anchor(&data, source.entry.size);
        if fine && source_syntax(&data) {
            code += 1;
        }
        job.done.fetch_add(WINDOW as u64, Relaxed);
    }
    Ok((keys, code >= 2))
}

pub(super) fn shortlist(
    candidates: &mut Vec<(usize, &Source)>,
    job: &Job,
    pool: &rayon::ThreadPool,
    limit: usize,
    mut fine_bytes: u64,
    pair: Option<zip_neighbors::Scans>,
) -> Result<HashSet<usize>> {
    let mut fine = HashSet::new();
    // Use the full scanner if the sketch table itself would be too large.
    if candidates.len() > limit / WINDOWS {
        return Ok(fine);
    }
    job.phase("Sampling shared content", candidates.len());
    job.done.store(0, Relaxed);
    job.total
        .store(candidates.len() as u64 * (WINDOWS * WINDOW) as u64, Relaxed);

    let mut first = HashMap::with_capacity(candidates.len() * WINDOWS);
    let mut keep = vec![false; candidates.len()];
    let mut code = vec![false; candidates.len()];
    for (batch, group) in candidates.chunks(128).enumerate() {
        let start = batch * 128;
        let keys = pool.install(|| {
            group
                .par_iter()
                .enumerate()
                .map(|(k, (_, s))| {
                    job.parallel_item(start + k, &s.entry.name);
                    let keys = sample(s, job, s.entry.size <= fine_bytes);
                    job.finished_item(start + k);
                    keys
                })
                .collect::<Result<Vec<_>>>()
        })?;
        for (k, (sketch, syntax)) in keys.into_iter().enumerate() {
            let here = start + k;
            code[here] = syntax;
            for key in sketch {
                let previous = *first.entry(key).or_insert(here);
                if previous != here {
                    keep[previous] = true;
                    keep[here] = true;
                }
            }
        }
    }
    let mut flags = keep.into_iter().zip(code);
    candidates.retain(|(id, s)| {
        let (matched, syntax) = flags.next().unwrap();
        if matched && syntax && s.entry.size <= fine_bytes {
            fine_bytes -= s.entry.size;
            fine.insert(*id);
        }
        // Shifted ZIP members can miss all three fixed sample positions.
        // Metadata only requests scanning. References still need SHA-256.
        matched || pair.as_ref().is_some_and(|ids| ids.contains(id))
    });
    if fine.len() < 2 {
        fine.clear();
    }
    Ok(fine)
}

#[test]
fn source_sample_requires_statements_and_calls() {
    let mut code = b"call(arg);\n".repeat(700);
    assert!(source_syntax(&code));
    assert!(!source_syntax(&b"call(12345, 789122);\n".repeat(300)));
    code[0] = 0;
    assert!(!source_syntax(&code));
    assert!(!source_syntax(&b"value;name;date\n".repeat(500)));
    assert!(!source_syntax(&b"Words (and notes).\n".repeat(400)));
}
