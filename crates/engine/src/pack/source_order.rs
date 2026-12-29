//! Bring matching paths in different source trees into the same compression
//! window. Path similarity affects order only. The writer verifies all copies.
use super::*;

fn code(name: &str) -> bool {
    matches!(
        name.rsplit_once('.').map(|(_, ext)| ext),
        Some(
            "rs" | "c"
                | "cc"
                | "cpp"
                | "h"
                | "hpp"
                | "cs"
                | "java"
                | "js"
                | "ts"
                | "jsx"
                | "tsx"
                | "py"
                | "go"
                | "swift"
                | "kt"
                | "rb"
                | "php"
                | "scala"
        )
    )
}

fn suffix(name: &str) -> (&str, &str) {
    let mut parts = name.rsplit('/');
    (parts.next().unwrap(), parts.next().unwrap_or_default())
}

pub(super) fn reorder(sources: &mut [Source], job: &Job) -> Result<()> {
    job.check()?;
    // Bound the permutation to 512 KiB on 64-bit machines. No copied names,
    // content reads, or extra file buffers are needed for this decision.
    if sources.len() > 65_536 || job.options.preset != Preset::Balanced {
        return Ok(());
    }
    let (mut files, mut total, mut code_bytes) = (0usize, 0u128, 0u128);
    for s in sources.iter() {
        if s.link.is_some() {
            return Ok(());
        }
        if !s.entry.dir {
            files += 1;
            total += u128::from(s.entry.size);
            if code(&s.entry.name) {
                code_bytes += u128::from(s.entry.size);
            }
        }
    }
    if files < 16 || total == 0 || 10 * code_bytes < 9 * total {
        return Ok(());
    }
    let mut order: Vec<_> = (0..sources.len()).collect();
    let entry = |i: usize| &sources[i].entry;
    // Keep the original relative order of directories, including empty ones.
    // Reverse paths sort by extension, basename, parent, then earlier ancestors.
    order.sort_unstable_by(|&a, &b| {
        let (left, right) = (entry(a), entry(b));
        right.dir.cmp(&left.dir).then_with(|| {
            if left.dir {
                a.cmp(&b)
            } else {
                left.name.chars().rev().cmp(right.name.chars().rev())
            }
        })
    });
    job.check()?;
    // A few recurring names (e.g. src/main.rs) alone are weak evidence.
    // Require several repeated suffixes covering at least a third of files
    // and two thirds of bytes. Small, unique helper files are common.
    let mut groups = 0;
    let mut matched = 0;
    let mut bytes = 0u128;
    let regular = &order[sources.len() - files..];
    for group in regular.chunk_by(|&a, &b| suffix(&entry(a).name) == suffix(&entry(b).name)) {
        if group.len() > 1 && code(&entry(group[0]).name) {
            groups += 1;
            matched += group.len();
            bytes += group
                .iter()
                .map(|&i| u128::from(entry(i).size))
                .sum::<u128>();
        }
    }
    if groups < 4 || matched * 3 < files || bytes * 3 < total * 2 {
        return Ok(());
    }
    arrange(sources, order);
    Ok(())
}

/// order[destination] is the original index. Follow each cycle in place.
pub(super) fn arrange(sources: &mut [Source], mut order: Vec<usize>) {
    for start in 0..order.len() {
        let mut here = start;
        while order[here] != start {
            let next = order[here];
            sources.swap(here, next);
            order[here] = here;
            here = next;
        }
        order[here] = here;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trees(versions: usize) -> Vec<Source> {
        let metadata = fs::metadata(".").unwrap();
        let mut sources = Vec::new();
        for v in 0..versions {
            let root = format!("proj-{v}");
            let mut add = |name: String, dir| {
                sources.push(Source {
                    path: PathBuf::from(&name),
                    entry: Entry {
                        name,
                        dir,
                        size: if dir { 0 } else { 1024 },
                    },
                    metadata: metadata.clone(),
                    link: None,
                    mode: None,
                    unpacked: false,
                });
            };
            add(root.clone(), true);
            add(format!("{root}/src"), true);
            for i in 0..16 {
                add(format!("{root}/src/file_{i}.rs"), false);
            }
            add(format!("{root}/empty"), true);
        }
        sources
    }

    fn names(sources: &[Source]) -> Vec<String> {
        sources.iter().map(|s| s.entry.name.clone()).collect()
    }

    #[test]
    fn pairs_paths_across_versions_preserving_directories_and_sources() -> Result<()> {
        let mut sources = trees(3);
        let mut expected = names(&sources);
        expected.sort_by(|a, b| match (a.ends_with(".rs"), b.ends_with(".rs")) {
            (true, true) => a.chars().rev().cmp(b.chars().rev()),
            (l, r) => l.cmp(&r),
        });
        for _ in 0..2 {
            reorder(&mut sources, &Job::default())?;
            assert_eq!(names(&sources), expected);
            assert!(sources.iter().all(|s| s.path == Path::new(&s.entry.name)));
            for group in sources[9..].as_chunks::<3>().0 {
                assert!(
                    group
                        .iter()
                        .all(|s| suffix(&s.entry.name) == suffix(&group[0].entry.name))
                );
            }
        }
        Ok(())
    }

    #[test]
    fn leaves_single_tree_mixed_data_and_links_alone() -> Result<()> {
        let mut mixed = trees(2);
        mixed[2].entry.name = "proj-0/image.jpg".into();
        mixed[2].entry.size = 1 << 24;
        let mut linked = trees(2);
        linked[2].link = Some("file_1.rs".into());
        for mut sources in [trees(1), mixed, linked] {
            let original = names(&sources);
            reorder(&mut sources, &Job::default())?;
            assert_eq!(names(&sources), original);
        }
        Ok(())
    }

    #[test]
    fn skips_other_presets_and_honors_cancellation() -> Result<()> {
        let mut sources = trees(2);
        let original = names(&sources);
        let mut job = Job::default();
        job.options.preset = Preset::Small;
        reorder(&mut sources, &job)?;
        assert_eq!(names(&sources), original);
        job.options.preset = Preset::Balanced;
        job.cancel();
        assert!(reorder(&mut sources, &job).is_err());
        assert_eq!(names(&sources), original);
        Ok(())
    }
}
