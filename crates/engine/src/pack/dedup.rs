//! Whole-file deduplication. Only equally sized candidates need a second pass.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub(super) fn references(sources: &[Source], job: &Job) -> Result<HashMap<usize, usize>> {
    let mut sizes = HashMap::<u64, usize>::new();
    for s in sources {
        if s.entry.size >= 64 << 10 {
            *sizes.entry(s.entry.size).or_default() += 1;
        }
    }
    let candidates: Vec<_> = sources
        .iter()
        .enumerate()
        .filter(|(_, s)| sizes.get(&s.entry.size).is_some_and(|&n| n > 1))
        .collect();
    if candidates.is_empty() {
        return Ok(HashMap::new());
    }

    job.phase("Checking duplicates", candidates.len());
    job.total
        .store(candidates.iter().map(|(_, s)| s.entry.size).sum(), Relaxed);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(job.options.threads.min(4).min(candidates.len()))
        .build()?;
    // Indexed collection preserves TAR order even if a later copy hashes faster.
    let fingerprints: Vec<_> = pool.install(|| {
        candidates
            .par_iter()
            .enumerate()
            .map_init(
                || vec![0u8; 256 << 10],
                |buffer, (j, (_, s))| {
                    job.check()?;
                    job.parallel_item(j, &s.entry.name);
                    let mut input = Tracked(File::open(&s.path)?, job).take(s.entry.size + 1);
                    let mut digest = Sha256::new();
                    loop {
                        let n = input.read(buffer)?;
                        if n == 0 {
                            break;
                        }
                        digest.update(&buffer[..n]);
                    }
                    ensure!(
                        input.limit() == 1,
                        "Source length changed: {}",
                        s.entry.name
                    );
                    job.finished_item(j);
                    Ok(<[u8; 32]>::from(digest.finalize()))
                },
            )
            .collect::<Result<Vec<_>>>()
    })?;
    let mut first = HashMap::new();
    let mut refs = HashMap::new();
    for ((index, s), hash) in candidates.into_iter().zip(fingerprints) {
        let original = *first.entry((s.entry.size, hash)).or_insert(index);
        if original != index {
            refs.insert(index, original);
        }
    }
    Ok(refs)
}
