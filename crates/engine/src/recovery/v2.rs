//! Version 2 of the records.
//!
//! | Part | Bytes |
//! | --- | --- |
//! | Header | 88 |
//! | Tags | 16 for each data piece and each repair piece |
//! | Repair pieces | full pieces, group after group |
//! | Tags again | as above |
//! | Header again | 88 |
//!
//! Header: 8-byte magic, length of the archive (little-endian u64), amount
//! (1 normal, 2 strong), 7 zero bytes, checksum of the archive (32) and SHA-256
//! of the 56 bytes before it. The checksum of the archive is SHA-256 over the
//! first 24 header bytes and the SHA-256 of all data pieces in group order.
//! A tag is the first half of the SHA-256 of a piece. The tags of a group are
//! those of its data pieces, then those of its repair pieces.
//!
//! Everything else follows from length and amount, so records cannot ask for
//! more memory than any archive of that length needs. Pieces have 4 KiB, or up
//! to 32 KiB if there would be more than 16,384. Larger archives have several
//! groups that take turns with 2 MiB each, so a long damaged stretch or a
//! missing end is shared by all groups. [`gf`] describes the repair pieces.
use super::{gf::Coder, *};
use std::ops::Range;

const MAGIC: &[u8; 8] = b"QFR2\r\n\x1a\n";
const HEADER: usize = 88;
const TAG: usize = 16;
const GROUP: u64 = 16_384;
const RUN: usize = 2 << 20;
const MIN_PIECE: usize = 4 << 10;
const MAX_PIECE: usize = 32 << 10;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) length: u64,
    pub(super) amount: Amount,
    checksum: Hash,
    piece: usize,
    pieces: u64,
    groups: u64,
    /// All data and repair pieces.
    tags: u64,
    repair: u64,
    /// One copy of the header was damaged or missing.
    damaged: bool,
}

/// One set of data pieces with its own repair pieces.
#[derive(Clone, Copy)]
struct Group {
    index: u64,
    data: usize,
    repair: usize,
    /// Tags and repair pieces of the groups before this one.
    tags_before: u64,
    repair_before: u64,
}

impl Layout {
    pub(super) fn new(length: u64, amount: Amount, job: &Job) -> Result<Self> {
        ensure!(
            length <= job.options.max_bytes,
            "File exceeds recovery limits"
        );
        let mut piece = MIN_PIECE;
        while piece < MAX_PIECE && length.div_ceil(piece as u64) > GROUP {
            piece *= 2;
        }
        let pieces = length.div_ceil(piece as u64);
        let mut layout = Self {
            length,
            amount,
            checksum: [0; HASH],
            piece,
            pieces,
            groups: 0,
            tags: 0,
            repair: 0,
            damaged: false,
        };
        layout.divide(pieces.div_ceil(GROUP));
        Ok(layout)
    }

    fn divide(&mut self, groups: u64) {
        self.groups = groups;
        if let Some(last) = self.groups().last() {
            self.repair = last.repair_before + last.repair as u64;
            self.tags = self.pieces + self.repair;
        }
    }

    fn start(&self) -> [u8; 24] {
        let mut start = [0; 24];
        start[..8].copy_from_slice(MAGIC);
        start[8..16].copy_from_slice(&self.length.to_le_bytes());
        start[16] = match self.amount {
            Amount::Normal => 1,
            Amount::Strong => 2,
        };
        start
    }

    fn header(&self) -> [u8; HEADER] {
        let mut header = [0; HEADER];
        header[..24].copy_from_slice(&self.start());
        header[24..56].copy_from_slice(&self.checksum);
        let check = Sha256::digest(&header[..56]);
        header[56..].copy_from_slice(&check);
        header
    }

    fn parse(header: &[u8; HEADER], job: &Job) -> Result<Self> {
        let length = u64::from_le_bytes(header[8..16].try_into()?);
        let amount = match header[16] {
            2 => Amount::Strong,
            _ => Amount::Normal,
        };
        ensure!(
            &header[..8] == MAGIC && Sha256::digest(&header[..56])[..] == header[56..],
            "Invalid recovery format or version"
        );
        let mut layout = Self::new(length, amount, job)?;
        layout.checksum.copy_from_slice(&header[24..56]);
        // Rejects unknown amounts and bytes that a later version may use.
        ensure!(
            &layout.header() == header,
            "Invalid recovery format or version"
        );
        Ok(layout)
    }

    /// Either header is enough. The second one ends the file.
    pub(super) fn read(side: &mut impl Source, job: &Job) -> Result<Self> {
        let size = side.seek(SeekFrom::End(0))?;
        let mut copy = |start: Option<u64>| {
            let mut header = [0; HEADER];
            let start = start.context("Truncated recovery header")?;
            read_at(side, start, &mut header).context("Truncated recovery header")?;
            Self::parse(&header, job)
        };
        let first = copy(Some(0));
        let second = copy(size.checked_sub(HEADER as u64));
        let agree = matches!((&first, &second), (Ok(a), Ok(b)) if a == b);
        let mut layout = first.or_else(|e| second.map_err(|_| e))?;
        layout.damaged =
            !agree || size != layout.second_tags() + layout.tag_bytes() + HEADER as u64;
        Ok(layout)
    }

    fn tag_bytes(&self) -> u64 {
        self.tags * TAG as u64
    }

    fn repair_start(&self) -> u64 {
        HEADER as u64 + self.tag_bytes()
    }

    fn second_tags(&self) -> u64 {
        self.repair_start() + self.repair * self.piece as u64
    }

    /// Pieces read at once, and taken by one group before the next.
    fn run(&self) -> u64 {
        (RUN / self.piece) as u64
    }

    fn groups(&self) -> impl Iterator<Item = Group> + use<> {
        let (pieces, groups, run) = (self.pieces, self.groups, self.run());
        let (share, least) = match self.amount {
            // A stretch of 2.5% or 9% also touches the pieces at its two ends.
            Amount::Normal => (4, 5),
            Amount::Strong => (13, 9),
        };
        let runs = pieces.div_ceil(run);
        let (mut tags_before, mut repair_before) = (0, 0);
        (0..groups).map(move |index| {
            let mut data = (runs - index).div_ceil(groups) * run;
            if (runs - 1) % groups == index {
                data -= runs * run - pieces;
            }
            let repair = (data * share).div_ceil(128).max(least);
            let group = Group {
                index,
                data: data as usize,
                repair: repair as usize,
                tags_before,
                repair_before,
            };
            tags_before += data + repair;
            repair_before += repair;
            group
        })
    }

    /// First piece and number of pieces of each run of a group.
    fn runs(&self, group: &Group) -> impl Iterator<Item = (u64, usize)> + use<> {
        let (pieces, run) = (self.pieces, self.run());
        (group.index * run..pieces)
            .step_by((self.groups * run) as usize)
            .map(move |first| (first, run.min(pieces - first) as usize))
    }

    fn offset(&self, piece: u64) -> u64 {
        piece * self.piece as u64
    }

    /// Bytes of a run in a file of `length` bytes.
    fn bytes(&self, first: u64, count: usize, length: u64) -> usize {
        let start = self.offset(first).min(length);
        (self.offset(first + count as u64).min(length) - start) as usize
    }

    fn coder(&self) -> Coder {
        let repair = self.groups().map(|g| g.repair).max().unwrap_or(1);
        Coder::new(repair, self.piece)
    }
}

fn tag(digest: &Hash) -> &[u8] {
    &digest[..TAG]
}

pub(super) fn write(
    input: &mut impl Source,
    out: &mut File,
    layout: &Layout,
    job: &Job,
) -> Result<()> {
    begin(job, "Creating recovery records", layout.length);
    let mut checksum = Sha256::new().chain_update(layout.start());
    let mut coder = layout.coder();
    let mut data = vec![0; RUN];
    for group in layout.groups() {
        let mut tags = Vec::with_capacity((group.data + group.repair) * TAG);
        coder.start();
        for (first, count) in layout.runs(&group) {
            job.check()?;
            let data = &mut data[..layout.bytes(first, count, layout.length)];
            read_at(input, layout.offset(first), data)?;
            for digest in digests(data, layout.piece) {
                checksum.update(digest);
                tags.extend(tag(&digest));
            }
            for piece in data.chunks(layout.piece) {
                coder.push(piece);
            }
            job.done.fetch_add(data.len() as u64, Relaxed);
        }
        job.check()?;
        coder.finish();
        out.seek(SeekFrom::Start(
            layout.repair_start() + layout.offset(group.repair_before),
        ))?;
        let piece = &mut data[..layout.piece];
        for row in 0..group.repair {
            coder.repair(row, piece);
            tags.extend(tag(&Sha256::digest(&*piece).into()));
            out.write_all(piece)?;
        }
        out.seek(SeekFrom::Start(
            HEADER as u64 + group.tags_before * TAG as u64,
        ))?;
        out.write_all(&tags)?;
    }
    let mut start = 0;
    while start < layout.tag_bytes() {
        job.check()?;
        let part = &mut data[..(layout.tag_bytes() - start).min(RUN as u64) as usize];
        read_at(out, HEADER as u64 + start, part)?;
        out.seek(SeekFrom::Start(layout.second_tags() + start))?;
        out.write_all(part)?;
        start += part.len() as u64;
    }
    let header = Layout {
        checksum: checksum.finalize().into(),
        ..*layout
    }
    .header();
    out.seek(SeekFrom::Start(layout.second_tags() + layout.tag_bytes()))?;
    out.write_all(&header)?;
    out.rewind()?;
    out.write_all(&header)?;
    out.flush()?;
    Ok(())
}

/// Both copies of the tags of one group. A piece is good if either fits, so
/// they need no checksum of their own.
struct Tags([Vec<u8>; 2]);

impl Tags {
    fn read(side: &mut impl Source, layout: &Layout, group: &Group) -> Self {
        Self([HEADER as u64, layout.second_tags()].map(|start| {
            let mut tags = vec![0; (group.data + group.repair) * TAG];
            let start = start + group.tags_before * TAG as u64;
            if read_at(side, start, &mut tags).is_err() {
                // Unreadable or cut off. No piece has a tag of zeros.
                tags.fill(0);
            }
            tags
        }))
    }

    fn fits(&self, i: usize, digest: &Hash) -> bool {
        self.0
            .iter()
            .any(|tags| &tags[i * TAG..(i + 1) * TAG] == tag(digest))
    }
}

/// Read one repair piece. False if it is damaged itself.
fn stored(
    side: &mut impl Source,
    layout: &Layout,
    group: &Group,
    tags: &Tags,
    row: usize,
    piece: &mut [u8],
) -> bool {
    let start = layout.repair_start() + layout.offset(group.repair_before + row as u64);
    read_at(side, start, piece).is_ok()
        && tags.fits(group.data + row, &Sha256::digest(&*piece).into())
}

pub(super) fn scan(
    input: &mut impl Source,
    side: &mut impl Source,
    layout: &Layout,
    job: &Job,
) -> Result<Found> {
    begin(job, CHECKING, layout.length);
    let length = input.seek(SeekFrom::End(0))?;
    let mut found = Found {
        extra: length > layout.length,
        same_length: length == layout.length,
        records_damaged: layout.damaged,
        ..Found::default()
    };
    let mut checksum = Sha256::new().chain_update(layout.start());
    let mut data = vec![0; RUN];
    let mut unreadable = false;
    for group in layout.groups() {
        let tags = Tags::read(side, layout, &group);
        found.records_damaged |= tags.0[0] != tags.0[1];
        let mut lost = Vec::new();
        let mut index = 0;
        for (first, count) in layout.runs(&group) {
            let bytes = layout.bytes(first, count, layout.length);
            let here = layout.bytes(first, count, layout.length.min(length));
            let data = &mut data[..here];
            let bad = read_pieces(input, layout.offset(first), data, layout.piece, job)?;
            unreadable |= !bad.is_empty();
            job.done.fetch_add((bytes - here) as u64, Relaxed);
            let mut hashes = digests(data, layout.piece);
            if here < bytes {
                // The last piece of a shortened file can be incomplete.
                hashes.truncate(here / layout.piece);
            }
            found.present += hashes.len() as u64;
            for i in 0..count {
                let hash = hashes.get(i);
                if let Some(hash) = hash {
                    checksum.update(hash);
                }
                if hash.is_some_and(|hash| !bad.contains(&i) && tags.fits(index, hash)) {
                    found.matched += 1;
                } else {
                    lost.push(first + i as u64);
                }
                index += 1;
            }
        }
        let mut good = 0;
        for row in 0..group.repair {
            job.check()?;
            good += usize::from(stored(
                side,
                layout,
                &group,
                &tags,
                row,
                &mut data[..layout.piece],
            ));
        }
        found.records_damaged |= good < group.repair;
        if lost.len() > good {
            found.hopeless = true;
            found.lost = Vec::new();
        }
        if !found.hopeless {
            found.lost.append(&mut lost);
        }
    }
    found.whole =
        length == layout.length && !unreadable && checksum.finalize()[..] == layout.checksum;
    // Good pieces look lost if both of their tags are damaged.
    found.records_damaged |= found.whole && (found.hopeless || !found.lost.is_empty());
    found.lost.sort_unstable();
    ensure!(
        found.whole || found.hopeless || found.extra || !found.lost.is_empty(),
        "Damaged recovery file checksum"
    );
    Ok(found)
}

/// A group with the lost pieces in it: position in the group and in the archive.
struct Damaged {
    group: Group,
    lost: Vec<(usize, u64)>,
    bytes: u64,
}

/// The groups that have to be solved to know the original bytes of `range`.
fn damaged(layout: &Layout, lost: &[u64], range: &Range<u64>) -> Vec<Damaged> {
    let touches = |&(_, piece): &(usize, u64)| {
        layout.offset(piece) < range.end && layout.offset(piece + 1) > range.start
    };
    layout
        .groups()
        .map(|group| Damaged {
            group,
            lost: layout
                .runs(&group)
                .flat_map(|(first, count)| first..first + count as u64)
                .enumerate()
                .filter(|(_, piece)| lost.binary_search(piece).is_ok())
                .collect(),
            bytes: layout
                .runs(&group)
                .map(|(first, count)| layout.bytes(first, count, layout.length) as u64)
                .sum(),
        })
        .filter(|damaged| damaged.lost.iter().any(touches))
        .collect()
}

/// Bytes to read again, and as much for the calculation.
fn work(damaged: &[Damaged]) -> u64 {
    damaged.iter().map(|d| 2 * d.bytes).sum()
}

/// Pass on the original content of lost pieces, at least of those in `range`.
pub(super) fn originals(
    input: &mut impl Source,
    side: &mut impl Source,
    layout: &Layout,
    lost: &[u64],
    range: &Range<u64>,
    original: impl FnMut(u64, &[u8]) -> Result<()>,
    job: &Job,
) -> Result<()> {
    let damaged = damaged(layout, lost, range);
    if damaged.is_empty() {
        return Ok(());
    }
    begin(job, CHECKING, work(&damaged));
    solve(input, side, layout, lost, &damaged, original, job)
}

fn solve(
    input: &mut impl Source,
    side: &mut impl Source,
    layout: &Layout,
    lost: &[u64],
    damaged: &[Damaged],
    mut original: impl FnMut(u64, &[u8]) -> Result<()>,
    job: &Job,
) -> Result<()> {
    let mut data = vec![0; RUN];
    let mut coder = layout.coder();
    for damaged in damaged {
        let (group, missing) = (&damaged.group, &damaged.lost);
        coder.start();
        let mut index = 0;
        for (first, count) in layout.runs(group) {
            job.check()?;
            let data = &mut data[..layout.bytes(first, count, layout.length)];
            read_rest(input, layout, lost, first, data)?;
            for piece in data.chunks(layout.piece) {
                let gone = missing.binary_search_by_key(&index, |m| m.0).is_ok();
                coder.push(if gone { &[] } else { piece });
                index += 1;
            }
            job.done.fetch_add(data.len() as u64, Relaxed);
        }
        coder.finish();
        let tags = Tags::read(side, layout, group);
        let piece = &mut data[..layout.piece];
        let mut from = Vec::with_capacity(missing.len());
        for row in 0..group.repair {
            job.check()?;
            if from.len() < missing.len() && stored(side, layout, group, &tags, row, piece) {
                coder.compare(row, piece);
                from.push(row);
            }
        }
        ensure!(
            from.len() == missing.len(),
            "Input changed during recovery operation"
        );
        let positions: Vec<_> = missing.iter().map(|m| m.0).collect();
        coder.solve(&positions, &from, damaged.bytes, job)?;
        for (i, &(_, number)) in missing.iter().enumerate() {
            let piece = &mut data[..layout.bytes(number, 1, layout.length)];
            coder.solved(i, piece);
            original(layout.offset(number), piece)?;
        }
    }
    Ok(())
}

/// Write the repaired archive to an empty file and verify all of it.
pub(super) fn rebuild(
    input: &mut impl Source,
    side: &mut impl Source,
    layout: &Layout,
    lost: &[u64],
    out: &mut File,
    job: &Job,
) -> Result<()> {
    let damaged = damaged(layout, lost, &(0..layout.length));
    let total = layout.length * 2 + work(&damaged);
    begin(job, "Verifying and repairing", total);
    let mut data = vec![0; RUN];
    // Copy all good pieces in order and leave zeros for the others.
    for first in (0..layout.pieces).step_by(layout.run() as usize) {
        job.check()?;
        let data = &mut data[..layout.bytes(first, layout.run() as usize, layout.length)];
        read_rest(input, layout, lost, first, data)?;
        out.write_all(data)?;
        job.done.fetch_add(data.len() as u64, Relaxed);
    }
    let mut copy = &*out;
    let write = |start, piece: &[u8]| {
        let mut out = &*out;
        out.seek(SeekFrom::Start(start))?;
        Ok(out.write_all(piece)?)
    };
    solve(&mut copy, side, layout, lost, &damaged, write, job)?;
    let mut checksum = Sha256::new().chain_update(layout.start());
    for group in layout.groups() {
        for (first, count) in layout.runs(&group) {
            job.check()?;
            let data = &mut data[..layout.bytes(first, count, layout.length)];
            read_at(out, layout.offset(first), data)?;
            for digest in digests(data, layout.piece) {
                checksum.update(digest);
            }
            job.done.fetch_add(data.len() as u64, Relaxed);
        }
    }
    ensure!(
        out.metadata()?.len() == layout.length && checksum.finalize()[..] == layout.checksum,
        "Repaired chunk failed SHA-256 verification"
    );
    Ok(())
}

/// Read a run without its lost pieces, which may be unreadable.
fn read_rest(
    input: &mut impl Source,
    layout: &Layout,
    lost: &[u64],
    first: u64,
    data: &mut [u8],
) -> Result<()> {
    let from = lost.partition_point(|&p| p < first);
    let here = &lost[from..lost.partition_point(|&p| p < first + layout.run())];
    if here.is_empty() {
        return Ok(read_at(input, layout.offset(first), data)?);
    }
    for (number, piece) in (first..).zip(data.chunks_mut(layout.piece)) {
        if here.binary_search(&number).is_ok() {
            piece.fill(0);
        } else {
            read_at(input, layout.offset(number), piece)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    /// A drive that cannot read some bytes.
    struct Drive {
        file: File,
        bad: Range<u64>,
    }

    impl Read for Drive {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let start = self.file.stream_position()?;
            if start < self.bad.end && start + buf.len() as u64 > self.bad.start {
                return Err(io::Error::other("Data error (cyclic redundancy check)"));
            }
            self.file.read(buf)
        }
    }

    impl Seek for Drive {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            self.file.seek(to)
        }
    }

    fn noise(len: usize) -> Vec<u8> {
        let mut x = 88_172_645_463_325_252u64;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    }

    fn file(bytes: &[u8]) -> Result<File> {
        let mut file = tempfile::tempfile()?;
        file.write_all(bytes)?;
        Ok(file)
    }

    fn content(mut file: File) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        file.rewind()?;
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    #[test]
    fn unreadable_places_count_as_lost() -> Result<()> {
        let job = Job::default();
        // Zeros, which a buffer could also hold by accident.
        for original in [noise(5 << 20), vec![0; 5 << 20]] {
            let layout = Layout::new(original.len() as u64, Amount::Normal, &job)?;
            let mut side = tempfile::tempfile()?;
            write(&mut file(&original)?, &mut side, &layout, &job)?;
            let layout = Layout::read(&mut side, &job)?;
            let mut drive = Drive {
                file: file(&original)?,
                bad: (3 << 20) - 512..(3 << 20) + 512,
            };
            let found = scan(&mut drive, &mut side, &layout, &job)?;
            assert_eq!(found.lost, [767, 768]);
            assert!(!found.whole && !found.hopeless && !found.records_damaged);
            let mut out = tempfile::tempfile()?;
            rebuild(&mut drive, &mut side, &layout, &found.lost, &mut out, &job)?;
            assert!(content(out)? == original);
            let mut restored = Vec::new();
            let keep = |start, piece: &[u8]| {
                restored.push(start / 4096);
                assert!(piece == &original[start as usize..][..piece.len()]);
                Ok(())
            };
            let lost = &found.lost;
            let range = 3 << 20..(3 << 20) + 1;
            originals(&mut drive, &mut side, &layout, lost, &range, keep, &job)?;
            assert_eq!(restored, [767, 768]);
        }
        Ok(())
    }

    // Real archives have several groups only from 512 MiB on.
    #[test]
    fn several_groups_share_a_long_damaged_stretch() -> Result<()> {
        let job = Job::default();
        let original = noise((23 << 20) + 777);
        let mut layout = Layout::new(original.len() as u64, Amount::Strong, &job)?;
        layout.divide(3);
        let mut side = tempfile::tempfile()?;
        write(&mut file(&original)?, &mut side, &layout, &job)?;
        let mut header = [0; HEADER];
        read_at(&mut side, 0, &mut header)?;
        layout.checksum.copy_from_slice(&header[24..56]);
        // One group alone could repair 208 of the 256 damaged pieces.
        let mut broken = original.clone();
        broken[(4 << 20) - (512 << 10)..(4 << 20) + (512 << 10)].fill(7);
        broken.truncate((23 << 20) - 200_000);
        let mut input = file(&broken)?;
        let found = scan(&mut input, &mut side, &layout, &job)?;
        assert!(!found.hopeless && found.lost.is_sorted());
        let mut out = tempfile::tempfile()?;
        rebuild(&mut input, &mut side, &layout, &found.lost, &mut out, &job)?;
        assert!(content(out)? == original);
        // Two of the three groups were read again and calculated.
        let (done, total) = (job.done.load(Relaxed), job.total.load(Relaxed));
        assert!(done == total && total > 3 * layout.length);
        Ok(())
    }

    #[test]
    fn one_group_always_repairs_the_promised_stretch() -> Result<()> {
        let job = Job::default();
        for pieces in 1..=GROUP {
            for (amount, share) in [(Amount::Normal, 25), (Amount::Strong, 90)] {
                let layout = Layout::new(pieces * 4096, amount, &job)?;
                // From the last byte of a piece, which touches the most pieces.
                let stretch = layout.length * share / 1000;
                let hit = 1 + stretch.saturating_sub(1).div_ceil(4096);
                assert!(hit <= layout.repair, "{pieces} {amount:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn groups_hold_every_piece_once_and_share_long_damage() -> Result<()> {
        let mut job = Job::default();
        job.options.max_bytes = u64::MAX;
        let mib = 1u64 << 20;
        for length in [
            1,
            4096 * GROUP,
            4096 * GROUP + 1,
            512 * mib,
            512 * mib + 1,
            600 * mib + 12_345,
            5 << 30,
            (37 << 30) + 9,
        ] {
            for (amount, percent) in [(Amount::Normal, 25), (Amount::Strong, 90)] {
                let layout = Layout::new(length, amount, &job)?;
                assert!(layout.offset(layout.pieces - 1) < length);
                assert!(length <= layout.offset(layout.pieces));
                let mut seen = vec![false; layout.pieces as usize];
                let (mut tags, mut repair) = (0, 0);
                // The damage starts and ends inside of a run.
                let size = layout.pieces * percent / 1000;
                let start = (layout.pieces - size) / 3;
                for group in layout.groups() {
                    assert_eq!((group.tags_before, group.repair_before), (tags, repair));
                    let mut data = 0;
                    let mut hit = 0;
                    for (first, count) in layout.runs(&group) {
                        for piece in first..first + count as u64 {
                            assert!(!std::mem::replace(&mut seen[piece as usize], true));
                            hit += usize::from((start..=start + size).contains(&piece));
                        }
                        data += count;
                    }
                    assert_eq!(data, group.data);
                    assert!(
                        data as u64 <= GROUP && hit <= group.repair,
                        "{length} {hit}"
                    );
                    tags += (group.data + group.repair) as u64;
                    repair += group.repair as u64;
                }
                assert_eq!((layout.tags, layout.repair), (tags, repair));
                assert!(seen.iter().all(|&seen| seen));
            }
        }
        Ok(())
    }
}
