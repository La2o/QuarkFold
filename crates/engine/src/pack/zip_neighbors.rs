//! Place related ZIP containers within reach of the existing v6 copy window.
//! Metadata only affects order. The normal matcher checks the actual bytes.
use super::*;

const TAIL: usize = 64 << 10;
const MIN_SHARED: u64 = 8 << 20;
const MAX_FILES: usize = 64;
const MAX_HINTS: usize = 256;
// A candidate mask holds one bit per file. Member masks use whole words.
const _: () = assert!(MAX_FILES <= u64::BITS as usize);
const _: () = assert!(MAX_HINTS.is_multiple_of(u64::BITS as usize));
const MAX_SCAN_FILE: u64 = 64 << 20;
const SCAN_BYTES: u64 = 2 * MAX_SCAN_FILE;
const MAX_SCANNED: usize = (SCAN_BYTES / MIN_SHARED) as usize;

// At most 16 qualifying files fit the existing two-file read budget. Keep
// original entry IDs, not paths or ZIP metadata, through the sampling phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Scans([usize; MAX_SCANNED]);

impl Scans {
    pub(super) fn contains(&self, id: &usize) -> bool {
        self.0.contains(id)
    }
}

#[derive(Clone, Copy)]
struct Hint {
    key: (u32, u32, u32, u16),
    offset: u32,
}

struct Container {
    index: usize,
    start: u64,
    size: u64,
    hints: Vec<Hint>,
}

fn short(data: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([data[i], data[i + 1]])
}

fn word(data: &[u8], i: usize) -> u32 {
    u32::from(short(data, i)) | (u32::from(short(data, i + 2)) << 16)
}

// Only consider ordinary, single-disk central directories fitting in one tail
// read. Never follow ZIP offsets, allocate from entry counts, or open members.
fn hints(tail: &[u8], size: u64) -> Option<Vec<Hint>> {
    let end = memchr::memmem::rfind(tail, b"PK\x05\x06")?;
    let footer = &tail[end..];
    if footer.len() < 22
        || footer.len() != 22 + usize::from(short(footer, 20))
        || word(footer, 4) != 0
        || short(footer, 8) != short(footer, 10)
    {
        return None;
    }
    let offset = word(footer, 16);
    let len = word(footer, 12) as usize;
    if u64::from(offset) + len as u64 + footer.len() as u64 != size {
        return None;
    }
    let mut dir = &tail[end.checked_sub(len)?..end];
    let mut entries = Vec::new();
    for _ in 0..short(footer, 10) {
        let header = dir.get(..46)?;
        if !header.starts_with(b"PK\x01\x02") || short(header, 34) != 0 {
            return None;
        }
        let packed = word(header, 20);
        let local = word(header, 42);
        if local.checked_add(packed)? > offset {
            return None;
        }
        if packed >= 4096 && short(header, 8) & 1 == 0 {
            if entries.len() >= MAX_HINTS {
                return None;
            }
            entries.push(Hint {
                key: (
                    word(header, 16),
                    packed,
                    word(header, 24),
                    short(header, 10),
                ),
                offset: local,
            });
        }
        let variable = [28, 30, 32]
            .iter()
            .map(|&i| usize::from(short(header, i)))
            .sum::<usize>();
        dir = dir.get(46 + variable..)?;
    }
    if !dir.is_empty() || entries.is_empty() {
        return None;
    }
    entries.sort_unstable_by_key(|h| (h.key, h.offset));
    entries.dedup_by_key(|h| h.key);
    Some(entries)
}

fn eligible(source: &Source) -> bool {
    !source.entry.dir
        && source.link.is_none()
        && (MIN_SHARED..u64::from(u32::MAX)).contains(&source.entry.size)
        && source
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                [
                    "zip", "docx", "pptx", "xlsx", "apk", "msix", "jar", "odt", "ods", "odp",
                ]
                .iter()
                .any(|suffix| ext.eq_ignore_ascii_case(suffix))
            })
}

#[derive(Debug, PartialEq)]
enum Strategy {
    Forward,
    Reverse,
    Scan,
}

// Estimate reachable matching bytes in both directions. Offsets, including
// the intervening files, matter more than simply putting the smaller ZIP first.
fn improvement(a: &Container, b: &Container, reach: u64) -> Option<(u64, Strategy)> {
    if a.size == b.size {
        return None; // Exact duplicates already use whole-file references.
    }
    let gap = b.start.saturating_sub(a.start).saturating_sub(a.size);
    let mut shared = 0u64;
    let mut current = 0u64;
    let mut forward = 0u64;
    let mut reverse = 0u64;
    // The same byte distance can require one more frame depending on
    // alignment. Leave one frame of slack for a reliable rolling match.
    let safe = reach - reach / 8;
    let mut reliable = [0u64; 2];
    let mut other = b.hints.iter().peekable();
    for left in &a.hints {
        while other.peek().is_some_and(|r| r.key < left.key) {
            other.next();
        }
        let Some(right) = other.peek().filter(|r| r.key == left.key) else {
            continue;
        };
        let bytes = u64::from(left.key.1);
        shared += bytes;
        let x = u64::from(left.offset);
        let y = u64::from(right.offset);
        if (a.size - x + y).saturating_add(gap) <= reach {
            current += bytes;
        }
        if a.size - x + y <= safe {
            reliable[0] += bytes;
        }
        if b.size - y + x <= safe {
            reliable[1] += bytes;
        }
        if a.size - x + y <= reach {
            forward += bytes;
        }
        if b.size - y + x <= reach {
            reverse += bytes;
        }
    }
    if shared * 2 < a.size.min(b.size) {
        return None;
    }
    let reachable = forward.max(reverse);
    // Keep a pair in its original positions if moving it still misses a
    // substantial member. Limit each input to 64 MiB.
    if shared - current >= MIN_SHARED
        && shared - reliable[0].max(reliable[1]) >= MIN_SHARED
        && a.size.max(b.size) <= MAX_SCAN_FILE
    {
        return Some((shared - current, Strategy::Scan));
    }
    let gain = reachable - current;
    if gain < MIN_SHARED {
        return None;
    }
    let direction = if reverse > forward || (reverse == forward && b.size < a.size) {
        Strategy::Reverse
    } else {
        Strategy::Forward
    };
    Some((gain, direction))
}

// A ZIP can participate in several pairs. Count each target member only
// once, even when revisions share the same large member. Local header
// offsets and CRCs are hints only. The section index checks real bytes.
struct Request {
    from: usize,
    to: usize,
    gain: u64,
    members: [u64; MAX_HINTS / 64],
}

fn request(from: usize, to: usize, files: &[Container], reach: u64) -> Option<Request> {
    let a = &files[from];
    let b = &files[to];
    if a.size == b.size || a.size.max(b.size) > MAX_SCAN_FILE {
        return None;
    }
    let mut left = a.hints.iter().peekable();
    let mut members = [0; MAX_HINTS / 64];
    let mut gain = 0;
    for (i, right) in b.hints.iter().enumerate() {
        while left.peek().is_some_and(|h| h.key < right.key) {
            left.next();
        }
        if let Some(h) = left.peek().filter(|h| h.key == right.key) {
            let start = a.start.saturating_add(u64::from(h.offset));
            let end = b.start.saturating_add(u64::from(right.offset));
            if end.saturating_sub(start) > reach {
                members[i / 64] |= 1 << (i % 64);
                gain += u64::from(right.key.1);
            }
        }
    }
    // Avoid paying for another pass over weakly related containers.
    (gain >= MIN_SHARED && gain * 2 >= a.size.min(b.size)).then_some(Request {
        from,
        to,
        gain,
        members,
    })
}

// The previous winner gets first call on the budget. For the remaining
// requests, prefer the largest marginal gain, breaking ties in source order.
// The pool is bounded by 64 C 2 requests with four words per member mask.
fn scans(
    files: &[Container],
    reach: u64,
    seed: Option<(usize, usize)>,
    job: &Job,
) -> Result<Option<Scans>> {
    let mut out = Scans([usize::MAX; MAX_SCANNED]);
    let mut n = 0;
    let mut remaining = SCAN_BYTES;
    let mut requests = Vec::new();
    for to in 1..files.len() {
        job.check()?;
        for from in 0..to {
            if let Some(pair) = request(from, to, files, reach) {
                requests.push(pair);
            }
        }
    }
    let mut origins = 0u64;
    let mut targets = 0u64;
    // A winning Scan can share less than half a file *outside* the
    // window. Preserve it even when it fails the stricter extra-pair gate.
    let mut next = seed;
    while let Some((from, to)) = next.take().or_else(|| {
        requests
            .iter()
            .filter(|r| {
                let cost = [r.from, r.to]
                    .iter()
                    .filter(|&&k| !out.contains(&files[k].index))
                    .map(|&k| files[k].size)
                    .sum::<u64>();
                cost != 0
                    && cost <= remaining
                    && r.gain >= MIN_SHARED
                    && targets & (1 << r.from) == 0
                    && origins & (1 << r.to) == 0
            })
            .max_by_key(|r| (r.gain, std::cmp::Reverse((r.to, r.from))))
            .map(|r| (r.from, r.to))
    }) {
        job.check()?;
        origins |= 1 << from;
        targets |= 1 << to;
        for k in [from, to] {
            if !out.contains(&files[k].index) {
                out.0[n] = files[k].index;
                n += 1;
                remaining -= files[k].size;
            }
        }
        if remaining < MIN_SHARED {
            break;
        }
        // A recipe cannot itself serve as a source. For every target,
        // discount members present in any of the selected origins.
        for r in requests.iter_mut().filter(|r| r.to == to && r.gain > 0) {
            let a = &files[from];
            for (i, h) in files[to].hints.iter().enumerate() {
                let word = &mut r.members[i / 64];
                let bit = 1 << (i % 64);
                if *word & bit != 0 && a.hints.binary_search_by_key(&h.key, |v| v.key).is_ok() {
                    *word &= !bit;
                    r.gain -= u64::from(h.key.1);
                }
            }
        }
    }
    Ok((n > 0).then_some(out))
}

pub(super) fn reorder(sources: &mut [Source], job: &Job) -> Result<Option<Scans>> {
    if (1..64).contains(&job.options.memory_mib)
        || sources.iter().any(|s| s.link.is_some())
        || sources.iter().filter(|s| eligible(s)).nth(1).is_none()
    {
        return Ok(None);
    }
    let total = sources
        .iter()
        .fold(0u64, |n, s| n.saturating_add(s.entry.size));
    let mut start = 0u64;
    let mut candidates = Vec::new();
    let mut tail = vec![0; TAIL];
    let mut probes = 0;
    let mut wide = 0;
    let mut wide_bytes = 0;
    let minimum = if total < 96 << 20 { 16 << 20 } else { 24 << 20 };
    for (index, source) in sources.iter().enumerate() {
        let size = source.entry.size;
        let pos = start;
        start = start.saturating_add(size);
        if !eligible(source) {
            continue;
        }
        job.check()?;
        if probes == MAX_FILES {
            break;
        }
        probes += 1;
        // A failed optional hint must not prevent normal archiving.
        let Ok(mut input) = File::open(&source.path) else {
            continue;
        };
        if input.seek(SeekFrom::Start(size - TAIL as u64)).is_err()
            || input.read_exact(&mut tail).is_err()
        {
            continue;
        }
        if let Some(hints) = hints(&tail, size) {
            if (minimum..=32 << 20).contains(&size) {
                wide += 1;
                wide_bytes += size;
            }
            candidates.push(Container {
                index,
                start: pos,
                size,
                hints,
            });
        }
    }
    // Match the eight-frame budget and the existing ZIP widening rule.
    let reach = if total >= 256 << 20 || (wide >= 2 && wide_bytes >= total / 2) {
        32 << 20
    } else if total >= 96 << 20 {
        24 << 20
    } else {
        16 << 20
    };
    let mut best = None;
    let mut saved = 0;
    for (j, b) in candidates.iter().enumerate() {
        job.check()?;
        for (i, a) in candidates[..j].iter().enumerate() {
            if let Some((gain, strategy)) = improvement(a, b, reach)
                && gain > saved
            {
                saved = gain;
                best = Some((i, j, strategy));
            }
        }
    }
    // Move one file later only. Parents remain before children and every
    // unrelated entry keeps its relative order.
    if let Some((i, j, strategy)) = best {
        if strategy == Strategy::Scan {
            return scans(&candidates, reach, Some((i, j)), job);
        }
        let first = candidates[i].index;
        let last = candidates[j].index;
        let end = if strategy == Strategy::Reverse {
            last + 1
        } else {
            last
        };
        sources[first..end].rotate_left(1);
        if candidates.len() >= 4 {
            // Do not disturb the pair already covered by the rolling
            // window. Rebase every shifted source before matching others.
            candidates.remove(j);
            let moved = candidates.remove(i);
            for file in &mut candidates {
                if (first..end).contains(&file.index) {
                    file.index -= 1;
                    file.start = file.start.saturating_sub(moved.size);
                }
            }
            return scans(&candidates, reach, None, job);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;

    fn footer(size: u64) -> Vec<u8> {
        let mut bytes = vec![0; 46 + 22];
        let (dir, end) = bytes.split_at_mut(46);
        dir[..4].copy_from_slice(b"PK\x01\x02");
        dir[20..24].copy_from_slice(&(12u32 << 20).to_le_bytes());
        dir[24..28].copy_from_slice(&(16u32 << 20).to_le_bytes());
        end[..4].copy_from_slice(b"PK\x05\x06");
        end[8..12].copy_from_slice(&[1, 0, 1, 0]);
        end[12..16].copy_from_slice(&46u32.to_le_bytes());
        end[16..20].copy_from_slice(&(size as u32 - 68).to_le_bytes());
        bytes
    }

    #[test]
    fn invalid_or_encrypted_metadata_gives_no_hint() {
        let size = 20 * MIB;
        let bytes = footer(size);
        assert_eq!(hints(&bytes, size).unwrap().len(), 1);
        for n in 0..bytes.len() {
            assert!(hints(&bytes[..n], size).is_none());
        }
        for index in [8, 28, 34, 45, 50, 54, 58, 62, 66] {
            let mut bad = bytes.clone();
            bad[index] = 255;
            assert!(hints(&bad, size).is_none());
        }
    }

    #[test]
    fn offsets_decide_which_container_goes_first() {
        let hint = |id, size: u32, offset: u32| Hint {
            key: (id, size << 20, size << 20, 8),
            offset: offset << 20,
        };
        let mut a = Container {
            index: 0,
            start: 0,
            size: 28 * MIB,
            hints: vec![hint(1, 15, 11), hint(2, 5, 0)],
        };
        let b = Container {
            index: 2,
            start: 50 * MIB,
            size: 21 * MIB,
            hints: vec![hint(1, 15, 0), hint(2, 5, 15)],
        };
        assert_eq!(
            improvement(&a, &b, 32 * MIB),
            Some((20 * MIB, Strategy::Reverse))
        );
        a.hints = vec![hint(1, 15, 12)];
        assert_eq!(
            improvement(&a, &b, 32 * MIB),
            Some((15 * MIB, Strategy::Forward))
        );
        assert_eq!(improvement(&a, &b, 64 * MIB), None);
    }

    fn fake(index: usize, size: u64, hints: &[(u32, u32)]) -> Container {
        Container {
            index,
            start: index as u64 * (64 * MIB),
            size: size * MIB,
            hints: hints
                .iter()
                .map(|&(id, mb)| Hint {
                    key: (id, mb << 20, mb << 20, 8),
                    offset: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn additional_pairs_share_a_fixed_read_budget() -> Result<()> {
        // The first pair keeps its reservation. Only one other pair fits,
        // so the higher-gain one wins even though it appears last.
        let candidates = [
            fake(0, 40, &[(1, 22)]),
            fake(1, 30, &[(1, 22)]),
            fake(2, 23, &[(2, 12)]),
            fake(3, 24, &[(2, 12)]),
            fake(4, 29, &[(3, 16)]),
            fake(5, 28, &[(3, 16)]),
        ];
        let ids = scans(&candidates, 16 * MIB, Some((0, 1)), &Job::default())?.unwrap();
        assert_eq!(&ids.0[..4], &[0, 1, 4, 5]);
        assert_eq!(ids.0[4], usize::MAX);
        Ok(())
    }

    #[test]
    fn repeated_members_count_once_per_target_and_sources_can_be_shared() -> Result<()> {
        let candidates = [
            fake(0, 22, &[(1, 16)]),
            fake(1, 22, &[(1, 16)]),
            fake(2, 24, &[(2, 12)]),
            fake(3, 32, &[(1, 16), (2, 12)]),
            fake(4, 27, &[(1, 16)]),
        ];
        let ids = scans(&candidates, 16 * MIB, Some((0, 3)), &Job::default())?.unwrap();
        assert!(ids.contains(&0) && ids.contains(&3));
        assert!(ids.contains(&2) && ids.contains(&4));
        assert!(!ids.contains(&1));
        Ok(())
    }

    #[test]
    fn full_primary_budget_cannot_be_displaced() -> Result<()> {
        let candidates = [
            fake(0, 64, &[(1, 12)]),
            fake(1, 63, &[(1, 12)]),
            fake(2, 34, &[(2, 32)]),
            fake(3, 35, &[(2, 32)]),
        ];
        let ids = scans(&candidates, 16 * MIB, Some((0, 1)), &Job::default())?.unwrap();
        assert_eq!(&ids.0[..3], &[0, 1, usize::MAX]);
        Ok(())
    }

    #[test]
    fn scan_ids_follow_the_primary_rotation() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut paths = Vec::new();
        for (name, mib, family) in [
            ("a.zip", 28, 1),
            ("b.zip", 20, 2),
            ("c.zip", 21, 1),
            ("d.zip", 19, 2),
        ] {
            let path = temp.path().join(name);
            let mut file = File::create(&path)?;
            let size = mib * MIB;
            let mut bytes = footer(size);
            bytes[16] = family;
            file.seek(SeekFrom::Start(size - bytes.len() as u64))?;
            file.write_all(&bytes)?;
            paths.push(path);
        }
        let job = Job::default();
        let (mut sources, _) = collect(&paths, None, &job)?;
        let ids = reorder(&mut sources, &job)?.unwrap();
        let names: Vec<_> = sources.iter().map(|s| s.entry.name.as_str()).collect();
        assert_eq!(names, ["b.zip", "c.zip", "a.zip", "d.zip"]);
        assert_eq!(&ids.0[..3], &[0, 3, usize::MAX]);
        Ok(())
    }

    #[test]
    fn reorder_moves_only_one_file_later_and_respects_low_memory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut paths = Vec::new();
        for (name, size) in [
            ("a.ZIP", 28 * MIB),
            ("b.bin", 20 * MIB),
            ("c.docx", 21 * MIB),
        ] {
            let path = temp.path().join(name);
            let mut file = File::create(&path)?;
            let bytes = footer(size);
            file.seek(SeekFrom::Start(size - bytes.len() as u64))?;
            file.write_all(&bytes)?;
            paths.push(path);
        }
        let mut job = Job::default();
        let (mut sources, _) = collect(&paths, None, &job)?;
        job.options.memory_mib = 32;
        assert_eq!(reorder(&mut sources, &job)?, None);
        assert_eq!(sources[0].entry.name, "a.ZIP");
        job.options.memory_mib = 0;
        assert_eq!(reorder(&mut sources, &job)?, None);
        let names: Vec<_> = sources.iter().map(|s| s.entry.name.as_str()).collect();
        assert_eq!(names, ["b.bin", "c.docx", "a.ZIP"]);
        Ok(())
    }
}
