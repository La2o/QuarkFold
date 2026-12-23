//! Place related ZIP containers within reach of the existing v6 copy window.
//! Metadata only affects order. The normal matcher checks the actual bytes.
use super::*;

const TAIL: usize = 64 << 10;
const MIN_SHARED: u64 = 8 << 20;
const MAX_FILES: usize = 64;
const MAX_HINTS: usize = 256;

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
    // substantial member. Bound extra section reads to two 64 MiB inputs.
    if shared - current >= MIN_SHARED
        && shared - reliable[0].max(reliable[1]) >= MIN_SHARED
        && a.size.max(b.size) <= 64 << 20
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

pub(super) fn reorder(sources: &mut [Source], job: &Job) -> Result<Option<[usize; 2]>> {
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
        for a in &candidates[..j] {
            if let Some((gain, strategy)) = improvement(a, b, reach)
                && gain > saved
            {
                saved = gain;
                best = Some((a.index, b.index, strategy));
            }
        }
    }
    // Move one file later only. Parents remain before children and every
    // unrelated entry keeps its relative order.
    if let Some((first, last, strategy)) = best {
        if strategy == Strategy::Scan {
            return Ok(Some([first, last]));
        }
        let end = if strategy == Strategy::Reverse {
            last + 1
        } else {
            last
        };
        sources[first..end].rotate_left(1);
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
