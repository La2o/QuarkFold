//! The headers of a ZIP archive (PKWARE's APPNOTE), with ZIP64 where needed.
use super::*;

const STORED: u16 = 0;
const DEFLATED: u16 = 8;
/// The real method is in a field of its own.
const ENCRYPTED: u16 = 99;
/// A value that does not fit is in the ZIP64 field instead.
const ELSEWHERE: u32 = u32::MAX;
/// Files of this size get ZIP64 fields before their packed size is known. It
/// can be greater: by 5 bytes for every 64 KiB, and the encryption.
pub(super) const LARGE: u64 = (4 << 30) - (1 << 20);
const DIRECTORY: u32 = 0o40000;
const FILE: u32 = 0o100000;

/// What the headers say about an entry.
pub(super) struct Head {
    name: String,
    dir: bool,
    /// Date and time in the form of DOS.
    time: u32,
    /// Permissions, and whether to say that they come from Unix.
    mode: Option<u32>,
    unix: bool,
    pub(super) deflated: bool,
    pub(super) encrypted: bool,
    pub(super) checksum: u32,
    pub(super) size: u64,
    /// With what the encryption adds.
    pub(super) packed: u64,
    offset: u64,
}

impl Head {
    pub(super) fn new(s: &Source) -> Result<Self> {
        // ZIP dates begin in 1980 and end in 2107. Use the nearest one.
        let modified = filetime::FileTime::from_system_time(s.metadata.modified()?);
        let seconds = modified.unix_seconds().clamp(315_532_800, 4_354_819_199);
        let t = time::OffsetDateTime::from_unix_timestamp(seconds)?;
        let date = (t.year() as u32 - 1980) << 9 | (t.month() as u32) << 5 | t.day() as u32;
        let seconds = u32::from(t.second() / 2);
        let hours = (t.hour() as u32) << 11 | (t.minute() as u32) << 5 | seconds;
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            Some(s.metadata.permissions().mode() & 0o777)
        };
        #[cfg(not(unix))]
        let mode = None;
        let mut name = s.entry.name.clone();
        if s.entry.dir && !name.ends_with('/') {
            name.push('/');
        }
        Ok(Self {
            name,
            dir: s.entry.dir,
            time: date << 16 | hours,
            mode: s.mode.map(|mode| mode & 0o777).or(mode),
            unix: cfg!(unix) || s.mode.is_some(),
            deflated: false,
            encrypted: false,
            checksum: 0,
            size: s.entry.size,
            packed: 0,
            offset: 0,
        })
    }

    fn large(&self) -> bool {
        self.size >= LARGE
    }

    /// The checksum of very few bytes would tell them, so it is left out.
    fn has_checksum(&self) -> bool {
        !self.encrypted || self.size >= 20
    }

    fn method(&self) -> u16 {
        if self.deflated { DEFLATED } else { STORED }
    }

    /// The version that a reader needs.
    fn version(&self) -> u16 {
        if self.encrypted {
            51
        } else if self.large() {
            45
        } else if self.deflated || self.dir {
            20
        } else {
            10
        }
    }

    /// Everything both headers have in the same order: from the version to the
    /// length of the name.
    fn common(&self) -> Vec<u8> {
        let flags = u16::from(self.encrypted) | u16::from(!self.name.is_ascii()) << 11;
        let method = if self.encrypted {
            ENCRYPTED
        } else {
            self.method()
        };
        let checksum = if self.has_checksum() {
            self.checksum
        } else {
            0
        };
        let size = |n: u64| if self.large() { ELSEWHERE } else { n as u32 };
        let mut bytes = Vec::with_capacity(26);
        for v in [self.version(), flags, method] {
            bytes.extend(v.to_le_bytes());
        }
        for v in [self.time, checksum, size(self.packed), size(self.size)] {
            bytes.extend(v.to_le_bytes());
        }
        bytes.extend((self.name.len() as u16).to_le_bytes());
        bytes
    }

    /// The extra fields of a header.
    fn extra(&self, with_offset: bool) -> Vec<u8> {
        let mut large = Vec::new();
        if self.large() {
            large.extend(self.size.to_le_bytes());
            large.extend(self.packed.to_le_bytes());
        }
        if with_offset && self.offset >= ELSEWHERE as u64 {
            large.extend(self.offset.to_le_bytes());
        }
        let mut extra = Vec::new();
        if !large.is_empty() {
            extra.extend(1u16.to_le_bytes());
            extra.extend((large.len() as u16).to_le_bytes());
            extra.extend(large);
        }
        if self.encrypted {
            extra.extend(0x9901u16.to_le_bytes());
            extra.extend(7u16.to_le_bytes());
            // Version 2 has no checksum.
            extra.extend(if self.has_checksum() { 1u16 } else { 2 }.to_le_bytes());
            // The strength 3 is AES-256.
            extra.extend(*b"AE\x03");
            extra.extend(self.method().to_le_bytes());
        }
        extra
    }

    /// The header before the data.
    fn local(&self) -> Result<Vec<u8>> {
        ensure!(
            self.large() || self.packed < ELSEWHERE as u64,
            "{} grew beyond 4 GiB",
            self.name
        );
        ensure!(
            self.name.len() < 65_000,
            "The name is too long for ZIP: {}",
            self.name
        );
        let extra = self.extra(false);
        let mut bytes = b"PK\x03\x04".to_vec();
        bytes.extend(self.common());
        bytes.extend((extra.len() as u16).to_le_bytes());
        bytes.extend(self.name.as_bytes());
        bytes.extend(extra);
        Ok(bytes)
    }

    /// The header in the list at the end of the archive.
    fn central(&self) -> Vec<u8> {
        let kind = if self.dir { DIRECTORY } else { FILE };
        let mode = self.mode.unwrap_or(if self.dir { 0o755 } else { 0o644 });
        let mut attributes = (kind | mode) << 16;
        if !self.unix {
            // The bits of DOS for a folder and a file without write access.
            attributes |= if self.dir { 0x10 } else { 0 };
            attributes |= u32::from(self.mode.is_some_and(|mode| mode & 0o444 == 0));
        }
        let extra = self.extra(true);
        let mut bytes = b"PK\x01\x02".to_vec();
        // The version that wrote it, and the system in the high byte.
        bytes.extend((self.version() | if self.unix { 3 << 8 } else { 0 }).to_le_bytes());
        bytes.extend(self.common());
        bytes.extend((extra.len() as u16).to_le_bytes());
        // No comment, the first disk, no attributes inside.
        bytes.extend([0; 6]);
        bytes.extend(attributes.to_le_bytes());
        bytes.extend((self.offset.min(ELSEWHERE as u64) as u32).to_le_bytes());
        bytes.extend(self.name.as_bytes());
        bytes.extend(extra);
        bytes
    }
}

/// Writes entries one after another and the list of them at the end.
pub(super) struct Container<W> {
    out: W,
    /// The position in the archive.
    at: u64,
    list: Vec<u8>,
    entries: u64,
    /// The greatest version of all entries.
    version: u16,
}

impl<W: Write + Seek> Container<W> {
    /// Start at the beginning of `out`.
    pub(super) fn new(out: W) -> Self {
        Self {
            out,
            at: 0,
            list: Vec::new(),
            entries: 0,
            version: 10,
        }
    }

    pub(super) fn write(&mut self, data: &[u8]) -> Result<()> {
        self.out.write_all(data)?;
        self.at += data.len() as u64;
        Ok(())
    }

    /// Begin an entry. Its data follows with `write`.
    pub(super) fn start(&mut self, head: &mut Head) -> Result<()> {
        head.offset = self.at;
        self.write(&head.local()?)
    }

    /// End an entry whose head was complete at the start.
    pub(super) fn finish_entry(&mut self, head: &Head) {
        self.version = self.version.max(head.version());
        self.list.extend(head.central());
        self.entries += 1;
    }

    /// Write the header of an entry again, now with its sizes and checksum.
    pub(super) fn complete(&mut self, head: &Head) -> Result<()> {
        let header = head.local()?;
        self.out.seek(SeekFrom::Start(head.offset))?;
        self.out.write_all(&header)?;
        self.out.seek(SeekFrom::Start(self.at))?;
        Ok(())
    }

    /// Write the list of all entries and the end of the archive.
    pub(super) fn finish(mut self, comment: &[u8]) -> Result<()> {
        let (start, size, entries) = (self.at, self.list.len() as u64, self.entries);
        let list = std::mem::take(&mut self.list);
        self.write(&list)?;
        let large = entries >= 0xffff || start.max(size) >= ELSEWHERE as u64;
        if large {
            let mut end = b"PK\x06\x06".to_vec();
            end.extend(44u64.to_le_bytes());
            end.extend(self.version.to_le_bytes());
            end.extend(self.version.to_le_bytes());
            // This disk and the first disk of the list.
            end.extend([0; 8]);
            for v in [entries, entries, size, start] {
                end.extend(v.to_le_bytes());
            }
            // Where this record is, on the only disk.
            end.extend(b"PK\x06\x07");
            end.extend(0u32.to_le_bytes());
            end.extend((start + size).to_le_bytes());
            end.extend(1u32.to_le_bytes());
            self.write(&end)?;
        }
        let mut end = b"PK\x05\x06".to_vec();
        end.extend([0; 4]);
        for _ in 0..2 {
            end.extend((entries.min(0xffff) as u16).to_le_bytes());
        }
        end.extend((if large { ELSEWHERE } else { size as u32 }).to_le_bytes());
        end.extend((start.min(ELSEWHERE as u64) as u32).to_le_bytes());
        end.extend((comment.len() as u16).to_le_bytes());
        end.extend(comment);
        self.write(&end)?;
        self.out.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Keeps what was written and reads zeros in between.
    #[derive(Default)]
    struct Sparse {
        parts: BTreeMap<u64, u8>,
        at: u64,
        end: u64,
    }

    impl Write for Sparse {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            for &byte in data {
                self.parts.insert(self.at, byte);
                self.at += 1;
            }
            self.end = self.end.max(self.at);
            Ok(data.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for Sparse {
        fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
            let n = data.len().min((self.end - self.at) as usize);
            for byte in &mut data[..n] {
                *byte = self.parts.get(&self.at).copied().unwrap_or(0);
                self.at += 1;
            }
            Ok(n)
        }
    }

    impl Seek for Sparse {
        fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
            self.at = match from {
                SeekFrom::Start(n) => n,
                SeekFrom::Current(n) => self.at.saturating_add_signed(n),
                SeekFrom::End(n) => self.end.saturating_add_signed(n),
            };
            Ok(self.at)
        }
    }

    #[test]
    fn sizes_and_positions_beyond_4_gib_are_kept() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a");
        fs::write(&path, b"abc")?;
        let (sources, _) = collect(&[path], None, &Job::default())?;
        let mut out = Sparse::default();
        let mut zip = Container::new(&mut out);
        // The packed size does not fit, both sizes do not, and all is small
        // but far behind.
        for (name, size, packed) in [("a", LARGE, 5 << 30), ("b", 6 << 30, 100), ("c", 3, 3)] {
            let mut head = Head::new(&sources[0])?;
            (head.name, head.size) = (name.into(), size);
            zip.start(&mut head)?;
            // Skip the data.
            zip.at += packed;
            zip.out.seek(SeekFrom::Start(zip.at))?;
            (head.packed, head.checksum) = (packed, 7);
            zip.complete(&head)?;
            zip.finish_entry(&head);
        }
        // A size that is unexpectedly great must not be cut off.
        let mut head = Head::new(&sources[0])?;
        zip.start(&mut head)?;
        head.packed = 4 << 30;
        assert_eq!(
            zip.complete(&head).unwrap_err().to_string(),
            "a grew beyond 4 GiB"
        );
        zip.finish(b"end")?;
        let mut zip = ZipArchive::new(out)?;
        assert_eq!(zip.comment(), b"end");
        let mut found = Vec::new();
        for i in 0..zip.len() {
            let entry = zip.by_index_raw(i)?;
            // The data starts where the local header ends.
            found.push((entry.size(), entry.compressed_size(), entry.header_start()));
        }
        // 30 bytes, the name and 20 bytes for the great sizes.
        let second = 51 + (5 << 30);
        let third = second + 51 + 100;
        assert_eq!(
            found,
            [(LARGE, 5 << 30, 0), (6 << 30, 100, second), (3, 3, third)]
        );
        // The local header of the first entry has the same sizes.
        let mut out = zip.into_inner();
        out.rewind()?;
        let mut header = [0; 51];
        out.read_exact(&mut header)?;
        assert_eq!(header[18..26], [255; 8]);
        assert_eq!(header[35..43], LARGE.to_le_bytes());
        assert_eq!(header[43..], (5u64 << 30).to_le_bytes());
        Ok(())
    }

    #[test]
    fn more_entries_than_the_old_counter_can_hold() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a");
        fs::write(&path, b"")?;
        let (sources, _) = collect(&[path], None, &Job::default())?;
        for count in [65_534, 65_535, 65_536] {
            let mut out = Cursor::new(Vec::new());
            let mut zip = Container::new(&mut out);
            for i in 0..count {
                let mut head = Head::new(&sources[0])?;
                head.name = i.to_string();
                zip.start(&mut head)?;
                zip.finish_entry(&head);
            }
            zip.finish(b"")?;
            assert_eq!(ZipArchive::new(out)?.len(), count);
        }
        Ok(())
    }
}
