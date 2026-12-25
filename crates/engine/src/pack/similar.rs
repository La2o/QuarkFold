//! Put files that share content right after one another, so that Small can
//! keep them in the same frame. Similarity affects order only.
use super::*;
use std::collections::HashMap;

/// Larger jobs keep their order. They pack all files without a break, unless
/// memory is tight.
pub(super) const LIMIT: u64 = 1 << 30;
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
/// sampled at the same places. Return a checksum of the whole file as well.
fn features(source: &Source, job: &Job) -> Result<(Vec<u64>, u32)> {
    let size = source.entry.size as usize;
    let mut found = Vec::new();
    let mut checksum = crc32fast::Hasher::new();
    // A failed optional hint must not prevent normal archiving.
    let Ok(input) = File::open(&source.path) else {
        return Ok((found, 0));
    };
    let mut input = input.take(size as u64);
    let mut data = vec![0; 64 << 10];
    let mut hash = 0u64;
    loop {
        job.check()?;
        let Ok(n @ 1..) = input.read(&mut data) else {
            break;
        };
        job.done.fetch_add(n as u64, Relaxed);
        checksum.update(&data[..n]);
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
    Ok((found, checksum.finalize()))
}

pub(super) fn reorder(sources: &mut [Source], job: &Job) -> Result<()> {
    job.check()?;
    let total = sources
        .iter()
        .fold(0u64, |n, s| n.saturating_add(s.entry.size));
    if total >= LIMIT || sources.iter().any(|s| s.link.is_some()) {
        return Ok(());
    }
    // Shorter files stay with their neighbors, which often resemble them more
    // than a file elsewhere with the same boilerplate. A longer file fills
    // frames of its own.
    let eligible = |s: &&Source| !s.entry.dir && (v5::INLINE..=GROUP).contains(&s.entry.size);
    if sources.iter().filter(eligible).nth(1).is_none() {
        return Ok(());
    }
    job.phase("Comparing files", sources.len());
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
                    return Ok(None);
                }
                job.parallel_item(i, &s.entry.name);
                let found = features(s, job)?;
                job.finished_item(i);
                Ok(Some(found))
            })
            .collect::<Result<_>>()
    })?;
    // Every file joins the earlier group that has most of its features, if at
    // least a tenth of them. Anything else starts a group in its old place.
    let mut groups = Vec::with_capacity(sources.len());
    let mut sizes = Vec::<u64>::new();
    let mut home = HashMap::<u64, usize>::new();
    let mut hits = HashMap::<usize, usize>::new();
    let mut first = HashMap::new();
    for (source, found) in sources.iter().zip(&found) {
        let size = source.entry.size;
        let Some((features, checksum)) = found else {
            groups.push(sizes.len());
            sizes.push(0);
            continue;
        };
        // An equal file takes no room in a frame. In the same group, a reader
        // usually finds its content in the frame that it has just decoded.
        if let Some(&group) = first.get(&(size, *checksum)) {
            groups.push(group);
            continue;
        }
        let fits = |sizes: &[u64], group: usize| sizes[group] + size <= GROUP;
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
        sizes[group] += size;
        first.insert((size, *checksum), group);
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
    fn moves_long_files_next_to_similar_ones() -> Result<()> {
        let (a, b) = (noise(1, 160_000), noise(2, 150_000));
        let long = [&a[..], &vec![0; GROUP as usize]].concat();
        // An insertion moves everything after it.
        let edited = [&a[..9_001], b"new", &a[9_001..100_000]].concat();
        // A twentieth of the content is not enough.
        let quote = [&noise(3, 152_000)[..], &a[..8_000]].concat();
        let files: [(&str, &[u8]); 10] = [
            ("one.dll", &a),
            ("folder/", b""),
            ("note.txt", &a[..60_000]),
            ("two.dll", &b),
            ("long.dll", &long),
            ("quote.dll", &quote),
            ("copy.dll", &a),
            ("three.bin", &edited),
            ("empty.dll", b""),
            ("again.txt", &a[..60_000]),
        ];
        let expected = [
            "one.dll",
            "copy.dll",
            "three.bin",
            "folder",
            "note.txt",
            "two.dll",
            "long.dll",
            "quote.dll",
            "empty.dll",
            "again.txt",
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
            ("4.bin", &other[1..]),
            ("5.bin", cut((2 << 20) - 1)),
            ("6.bin", cut(1 << 20)),
        ];
        // 3 does not fit behind 1, so the next similar files follow 3.
        assert_eq!(
            ordered(&files, &Job::default())?,
            ["1.bin", "2.bin", "4.bin", "3.bin", "5.bin", "6.bin"]
        );
        // Equal files take no room.
        let files = [
            files[0],
            ("x", files[0].1),
            files[1],
            ("y", files[0].1),
            files[5],
        ];
        assert_eq!(
            ordered(&files, &Job::default())?,
            ["1.bin", "x", "y", "6.bin", "2.bin"]
        );
        Ok(())
    }

    #[test]
    fn leaves_large_jobs_alone_and_stops_on_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let data = noise(1, 100_000);
        let mut inputs = Vec::new();
        for (name, data) in [("1", &data[..]), ("2", b"text"), ("3", &data[1..])] {
            let path = dir.path().join(name);
            fs::write(&path, data)?;
            inputs.push(path);
        }
        let job = Job::default();
        let (mut sources, _) = collect(&inputs, None, &job)?;
        let names =
            |sources: &[Source]| -> String { sources.iter().map(|s| &s.entry.name[..]).collect() };
        sources[1].entry.size = LIMIT;
        reorder(&mut sources, &job)?;
        assert_eq!(names(&sources), "123");
        sources[1].entry.size = 4;
        reorder(&mut sources, &job)?;
        assert_eq!(names(&sources), "132");
        // A file that disappeared is reported when it is archived.
        fs::remove_file(&inputs[2])?;
        reorder(&mut sources, &job)?;
        assert_eq!(names(&sources), "132");
        job.cancel();
        assert!(reorder(&mut sources, &job).is_err());
        Ok(())
    }

    #[test]
    fn repeated_patterns_keep_few_features() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("pattern");
        // Find two bytes that are a feature after every repetition.
        let endless = |pair: &[usize; 2]| {
            let hash = pair.iter().cycle().take(64);
            hash.fold(0u64, |hash, &byte| (hash << 2).wrapping_add(GEAR[byte]))
        };
        let pair = (0..1 << 16)
            .map(|i| [i >> 8, i & 255])
            .find(|pair| endless(pair).leading_zeros() >= RARE)
            .unwrap();
        fs::write(&path, pair.map(|byte| byte as u8).repeat(512 << 10))?;
        let job = Job::default();
        let (sources, _) = collect(&[path], None, &job)?;
        let (found, _) = features(&sources[0], &job)?;
        assert!((1..=2).contains(&found.len()));
        assert!(found.capacity() <= 16_384);
        Ok(())
    }
}
