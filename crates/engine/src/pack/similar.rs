//! Put files of one type next to each other, and files that share content
//! right after one another, so that Small can keep them in the same frame.
//! Similarity affects order only.
use super::*;
use std::collections::HashMap;

/// Similar files stay together up to the longest frame.
const GROUP: u64 = qf::LARGE as u64;
/// Remember one position in 1,024 on average.
const RARE: u32 = 10;

/// Random numbers for a rolling hash of the last 32 bytes.
static GEAR: [u64; 256] = {
    let mut table = [0; 256];
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut i = 0;
    while i < table.len() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        table[i] = x;
        i += 1;
    }
    table
};

/// Sample a file at positions that its content selects. Bytes that moved are
/// sampled at the same places.
fn features(source: &Source, job: &Job) -> Result<Vec<u64>> {
    let size = source.entry.size as usize;
    let mut found = Vec::new();
    // A failed optional hint must not prevent normal archiving.
    let Ok(input) = File::open(&source.path) else {
        return Ok(found);
    };
    let mut input = input.take(size as u64);
    let mut data = vec![0; size.min(64 << 10)];
    let mut hash = 0u64;
    loop {
        job.check()?;
        let Ok(n @ 1..) = input.read(&mut data) else {
            break;
        };
        job.done.fetch_add(n as u64, Relaxed);
        for &byte in &data[..n] {
            hash = (hash << 2).wrapping_add(GEAR[usize::from(byte)]);
            // Short patterns can repeat one feature at every position.
            if hash.leading_zeros() >= RARE && found.len() <= size / 256 {
                found.push(hash);
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

pub(super) fn reorder(sources: &mut [Source], job: &Job) -> Result<()> {
    job.check()?;
    let total = sources
        .iter()
        .fold(0u64, |n, s| n.saturating_add(s.entry.size));
    // Restoring one folder of a larger archive should not need most frames.
    // The other limit bounds the temporary tables.
    if total >= 256 << 20 || sources.len() > 65_536 || sources.iter().any(|s| s.link.is_some()) {
        return Ok(());
    }
    // Longer files never share a frame. They keep their original order, like
    // directories and like files of one type.
    let shares = |s: &Source| !s.entry.dir && s.entry.size <= GROUP;
    sources.sort_by_cached_key(|s| {
        let kind = Path::new(&s.entry.name).extension();
        let kind = kind.filter(|_| shares(s));
        (
            !s.entry.dir,
            shares(s),
            kind.map(|ext| ext.to_string_lossy().to_lowercase()),
        )
    });
    // Tiny files gain too little to read them twice.
    let eligible = |s: &&Source| shares(s) && s.entry.size >= 4096;
    let count = sources.iter().filter(eligible).count();
    if count < 2 {
        return Ok(());
    }
    job.phase("Comparing files", count);
    job.done.store(0, Relaxed);
    let bytes = sources.iter().filter(eligible).map(|s| s.entry.size).sum();
    job.total.store(bytes, Relaxed);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(job.options.threads.min(4))
        .build()?;
    let found: Vec<_> = pool.install(|| {
        sources
            .par_iter()
            .enumerate()
            .map(|(i, s)| {
                if !eligible(&s) {
                    return Ok(Vec::new());
                }
                job.parallel_item(i, &s.entry.name);
                let found = features(s, job);
                job.finished_item(i);
                found
            })
            .collect::<Result<_>>()
    })?;
    // Every file joins the group that already has most of its features, if at
    // least a tenth of them, or starts a group of its own.
    let mut sizes = Vec::<u64>::new();
    let mut groups = Vec::with_capacity(sources.len());
    let mut home = HashMap::<u64, usize>::new();
    let mut hits = HashMap::<usize, usize>::new();
    for (s, features) in sources.iter().zip(&found) {
        let fits = |sizes: &[u64], group: usize| sizes[group] + s.entry.size <= GROUP;
        hits.clear();
        for feature in features {
            if let Some(&group) = home.get(feature) {
                *hits.entry(group).or_default() += 1;
            }
        }
        let best = hits
            .iter()
            .filter(|&(&group, &n)| n * 10 >= features.len() && fits(&sizes, group))
            .max_by_key(|&(&group, &n)| (n, group));
        let group = best.map_or(sizes.len(), |(&group, _)| group);
        for &feature in features {
            let known = home.entry(feature).or_insert(group);
            // The next similar file needs a group with room.
            if *known != group && !fits(&sizes, *known) {
                *known = group;
            }
        }
        if group == sizes.len() {
            sizes.push(0);
        }
        sizes[group] = sizes[group].saturating_add(s.entry.size);
        groups.push(group);
    }
    job.check()?;
    let mut order: Vec<_> = (0..sources.len()).collect();
    order.sort_by_key(|&i| groups[i]);
    source_order::arrange(sources, order);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: u64, bytes: usize) -> Vec<u8> {
        let mut x = seed;
        let mut data = Vec::with_capacity(bytes + 8);
        while data.len() < bytes {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            data.extend_from_slice(&x.to_le_bytes());
        }
        data.truncate(bytes);
        data
    }

    /// Collect these files in this order. Names ending in a slash are folders.
    fn ordered(files: &[(&str, &[u8])], job: &Job) -> Result<Vec<String>> {
        let dir = tempfile::tempdir()?;
        let mut inputs = Vec::new();
        for (name, data) in files {
            let path = dir.path().join(name.trim_end_matches('/'));
            if name.ends_with('/') {
                fs::create_dir(&path)?;
            } else {
                fs::write(&path, data)?;
            }
            inputs.push(path);
        }
        let (mut sources, _) = collect(&inputs, None, job)?;
        reorder(&mut sources, job)?;
        // Every entry keeps its own path, and a second pass changes nothing.
        assert!(sources.iter().all(|s| s.path.ends_with(&s.entry.name)));
        let names = |sources: &[Source]| -> Vec<String> {
            sources.iter().map(|s| s.entry.name.clone()).collect()
        };
        let order = names(&sources);
        reorder(&mut sources, job)?;
        assert_eq!(names(&sources), order);
        Ok(order)
    }

    #[test]
    fn puts_types_and_shared_content_together() -> Result<()> {
        let (a, b) = (noise(1, 60_000), noise(2, 50_000));
        let long = vec![0; GROUP as usize + 1];
        // An insertion moves everything after it.
        let edited = [&a[..9_001], b"new", &a[9_001..40_000]].concat();
        // A fifteenth of the content is not enough.
        let quote = [&noise(3, 56_000)[..], &a[..4_000]].concat();
        let files: [(&str, &[u8]); 11] = [
            ("one.dll", &a),
            ("folder/", b""),
            ("z.long", &long),
            ("two.dll", &b),
            ("a.long", &long),
            ("readme.TXT", b"text"),
            ("three.DLL", &edited),
            ("quote.dll", &quote),
            ("empty.dll", b""),
            ("a.txt", b"more text"),
            ("last/", b""),
        ];
        let expected = [
            "folder",
            "last",
            "z.long",
            "a.long",
            "one.dll",
            "three.DLL",
            "two.dll",
            "quote.dll",
            "empty.dll",
            "readme.TXT",
            "a.txt",
        ];
        for threads in [1, 4] {
            let mut job = Job::default();
            job.options.threads = threads;
            assert_eq!(ordered(&files, &job)?, expected);
        }
        Ok(())
    }

    #[test]
    fn starts_another_group_when_one_is_full() -> Result<()> {
        let base = noise(1, 3 << 20);
        let other = noise(2, 1 << 20);
        let cut = |bytes: usize| &base[..bytes];
        let files: [(&str, &[u8]); 6] = [
            ("1.bin", cut(3 << 20)),
            ("2.bin", &other),
            ("3.bin", cut(2 << 20)),
            ("4.bin", cut(1 << 20)),
            ("5.bin", cut(1 << 20)),
            ("6.bin", cut(1 << 20)),
        ];
        let order = ordered(&files, &Job::default())?;
        // 3 does not fit behind 1, so the next similar files follow 3.
        assert_eq!(
            order,
            ["1.bin", "2.bin", "3.bin", "4.bin", "5.bin", "6.bin"]
        );
        let files = [files[0], files[1], files[3], files[2], files[4]];
        let order = ordered(&files, &Job::default())?;
        assert_eq!(order, ["1.bin", "4.bin", "2.bin", "3.bin", "5.bin"]);
        Ok(())
    }

    #[test]
    fn leaves_large_jobs_alone_and_stops_on_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut inputs = Vec::new();
        for name in ["b.txt", "a.bin"] {
            let path = dir.path().join(name);
            fs::write(&path, name)?;
            inputs.push(path);
        }
        let job = Job::default();
        let (mut sources, _) = collect(&inputs, None, &job)?;
        sources[0].entry.size = 256 << 20;
        reorder(&mut sources, &job)?;
        assert_eq!(sources[0].entry.name, "b.txt");
        sources[0].entry.size = 5;
        // A file that disappeared is reported when it is archived.
        fs::remove_file(&inputs[0])?;
        reorder(&mut sources, &job)?;
        assert_eq!(sources[0].entry.name, "a.bin");
        job.cancel();
        assert!(reorder(&mut sources, &job).is_err());
        Ok(())
    }

    #[test]
    fn repeated_patterns_keep_few_features() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("pattern");
        // Find a byte whose endless repetition is a feature at every position.
        let endless = |byte: u8| {
            (0..32).fold(0u64, |hash, _| {
                (hash << 2).wrapping_add(GEAR[usize::from(byte)])
            })
        };
        let byte = (0..=255).find(|&b| endless(b).leading_zeros() >= RARE);
        fs::write(&path, vec![byte.unwrap_or_default(); 1 << 20])?;
        let job = Job::default();
        let (sources, _) = collect(&[path], None, &job)?;
        let found = features(&sources[0], &job)?;
        assert!(found.len() <= 1);
        assert!(found.capacity() <= 16_384);
        Ok(())
    }
}
