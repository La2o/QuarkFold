//! Opening an archive, listing its entries across volumes, and extracting them.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::Path;

use crate::blake2sp::Blake2sp;
use crate::crypt::{Keys, BLOCK};
use crate::entry::{Checksum, Entry};
use crate::source::{Near, Packed, Source};
use crate::{rar4, rar5, sfx, volume, Error, LimitKind, Limits, Result, Unsupported};

/// The archive format version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// RAR 1.5 to 4.x (signature `Rar!\x1a\x07\x00`).
    Rar4,
    /// RAR 5 and later (signature `Rar!\x1a\x07\x01\x00`).
    Rar5,
}

/// One file header's share of an entry: the whole entry, or one volume's part of a split one.
#[derive(Debug)]
pub(crate) struct Part {
    pub entry: Entry,
    pub split_before: bool,
    pub split_after: bool,
}

/// What one volume holds.
#[derive(Debug, Default)]
pub(crate) struct VolumeScan {
    pub parts: Vec<Part>,
    /// The main header says the archive is a volume of a multi-volume set.
    pub is_volume: bool,
    pub solid: bool,
    /// RAR 5: the volume number (0 for the first).
    pub volume_number: Option<u32>,
    /// The end of archive header says whether another volume follows.
    pub more_volumes: Option<bool>,
    pub end_found: bool,
}

/// The running checksum and size of an entry's data.
#[derive(Default)]
pub(crate) struct Check {
    hash: bool,
    crc: crc32fast::Hasher,
    blake: Option<Box<Blake2sp>>,
    written: u64,
    limit: u64,
}

impl Check {
    /// For an entry of `limit` bytes. Without `hash` it only counts.
    pub(crate) fn new(hash: bool, limit: u64, checksum: Option<Checksum>) -> Self {
        let blake = hash && matches!(checksum, Some(Checksum::Blake2sp(_)));
        Self {
            hash,
            blake: blake.then(|| Box::new(Blake2sp::new())),
            limit,
            ..Self::default()
        }
    }

    pub(crate) fn put(&mut self, data: &[u8]) -> Result<()> {
        if data.len() as u64 > self.limit - self.written {
            return Err(Error::Corrupt("uncompressed data exceeds declared size"));
        }
        if self.hash {
            // Only the stored kind of checksum is compared.
            match &mut self.blake {
                Some(b) => b.update(data),
                None => self.crc.update(data),
            }
        }
        self.written += data.len() as u64;
        Ok(())
    }

    pub(crate) fn written(&self) -> u64 {
        self.written
    }

    /// Checks the size and the checksum of entry `e` once all data is out.
    pub(crate) fn finish(self, e: &Entry, keys: &Keys) -> Result<u64> {
        if self.written != self.limit {
            return Err(Error::Truncated);
        }
        if self.hash {
            let mut sum = match self.blake {
                Some(b) => Checksum::Blake2sp(b.finish()),
                None => Checksum::Crc32(self.crc.finalize()),
            };
            if let Some(key) = e.data.sealed {
                sum = keys.seal(key, sum)?;
            }
            if e.checksum.is_some_and(|c| c != sum) {
                return Err(Error::ChecksumMismatch);
            }
        }
        Ok(self.written)
    }
}

/// Where extracted bytes go, with the running checksums and a hard stop at the declared size.
pub(crate) struct Sink<'a> {
    pub(crate) out: Option<&'a mut dyn Write>,
    pub(crate) check: Check,
}

impl<'a> Sink<'a> {
    pub(crate) fn new(
        out: Option<&'a mut dyn Write>,
        limit: u64,
        checksum: Option<Checksum>,
    ) -> Self {
        Self {
            check: Check::new(out.is_some(), limit, checksum),
            out,
        }
    }

    /// A sink that verifies but writes nowhere.
    pub(crate) fn verify_only(limit: u64, checksum: Option<Checksum>) -> Self {
        Self {
            out: None,
            check: Check::new(true, limit, checksum),
        }
    }

    /// A sink that only counts (data skipped inside a solid stream).
    pub(crate) fn discard(limit: u64) -> Self {
        Self::new(None, limit, None)
    }

    pub(crate) fn put(&mut self, data: &[u8]) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        self.check.put(data)?;
        if let Some(out) = &mut self.out {
            out.write_all(data).map_err(Error::Output)?;
        }
        Ok(())
    }

    pub(crate) fn written(&self) -> u64 {
        self.check.written()
    }
}

/// The RAR 5 decoder kept between the entries of a solid stream.
struct SolidState {
    decoder: rar5::Decoder,
    /// The entry that the stream begins with.
    start: usize,
    /// The entry after the last one decoded.
    next: usize,
}

/// A RAR archive: its entries, listed when it is opened, and the volumes their data is in.
pub struct Archive<R> {
    pub(crate) source: Source<R>,
    pub(crate) keys: Keys,
    pub(crate) entries: Vec<Entry>,
    format: Format,
    pub(crate) solid: bool,
    multi_volume: bool,
    complete: bool,
    sfx_offset: u64,
    pub(crate) limits: Limits,
    pub(crate) written: u64,
    solid_state: Option<SolidState>,
    /// The memory of a decoder whose stream ended.
    pub(crate) spare: Option<rar5::Decoder>,
}

impl<R> std::fmt::Debug for Archive<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Archive")
            .field("format", &self.format)
            .field("entries", &self.entries.len())
            .field("volumes", &self.source.volumes.len())
            .field("solid", &self.solid)
            .finish_non_exhaustive()
    }
}

impl Archive<BufReader<File>> {
    /// Opens the archive at `path`. For a multi-volume set, `path` is the first volume and the
    /// others are found by name next to it ([`volume_path`](crate::volume_path)).
    ///
    /// # Errors
    ///
    /// As [`Archive::with_volumes`], and [`Error::Io`] when the first file cannot be opened.
    pub fn open_path(path: impl AsRef<Path>, limits: Limits) -> Result<Self> {
        let path = path.as_ref();
        let first = BufReader::new(File::open(path).map_err(Error::Io)?);
        Self::with_volumes(
            first,
            |index| {
                let Some(p) = volume::volume_path(path, index) else {
                    return Ok(None);
                };
                match File::open(&p) {
                    Ok(f) => Ok(Some(BufReader::new(f))),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e),
                }
            },
            limits,
        )
    }
}

impl<R> Archive<R> {
    /// The archive's files, directories and links, in archive order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// RAR 4 or RAR 5.
    pub fn format(&self) -> Format {
        self.format
    }

    /// The main header marks the archive solid.
    pub fn is_solid(&self) -> bool {
        self.solid
    }

    /// The main header marks the archive as a volume of a multi-volume set.
    pub fn is_multi_volume(&self) -> bool {
        self.multi_volume
    }

    /// Every volume has an end of archive header. RAR 5 always writes one, so without it the
    /// archive was cut off between two files. RAR 4 archives can lack it.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// How many volumes were read.
    pub fn volume_count(&self) -> usize {
        self.source.volumes.len()
    }

    /// Bytes before the archive in the first volume: the size of a self-extractor's executable
    /// stub, or 0.
    pub fn sfx_offset(&self) -> u64 {
        self.sfx_offset
    }

    /// Bytes written by all extractions so far (counted against `max_total_size`).
    pub fn total_written(&self) -> u64 {
        self.written
    }
}

impl<R: Read + Seek> Archive<R> {
    /// Reads a single-volume archive (or only the first volume of a set) with the default
    /// [`Limits`]. The archive (or the self-extractor holding it) starts at the source's current
    /// position.
    ///
    /// # Errors
    ///
    /// As [`Archive::with_volumes`].
    pub fn new(reader: R) -> Result<Self> {
        Self::with_limits(reader, Limits::default())
    }

    /// Reads a single-volume archive with the given limits.
    ///
    /// # Errors
    ///
    /// As [`Archive::with_volumes`].
    pub fn with_limits(reader: R, limits: Limits) -> Result<Self> {
        Self::with_volumes(reader, |_| Ok(None), limits)
    }

    /// Reads an archive and, for a multi-volume set, the rest of its volumes: `next_volume(n)`
    /// is called with `n` = 1, 2, ... (0 is `first`) and returns the volume's source, or `None`
    /// when there is no such volume. It is only called while the archive says more volumes
    /// follow, or, when a volume has no end of archive header, while the set is marked
    /// multi-volume (its last volume is found when the callback returns `None`).
    ///
    /// All headers of all volumes are read now; nothing is decompressed.
    ///
    /// # Errors
    ///
    /// [`Error::NotRar`] when there is no archive; [`Error::Corrupt`] or [`Error::Truncated`]
    /// for damaged headers; [`Error::PasswordRequired`] for encrypted headers;
    /// [`Error::NotFirstVolume`], [`Error::MissingVolume`] and [`Error::WrongVolume`] for
    /// volume sets; [`Error::Limit`] when an archive exceeds `limits`.
    pub fn with_volumes<F>(first: R, next_volume: F, limits: Limits) -> Result<Self>
    where
        F: FnMut(u32) -> io::Result<Option<R>>,
    {
        Self::with_password(first, next_volume, limits, None)
    }

    /// As [`Archive::with_volumes`], with the password for encrypted headers and files. Only RAR 5
    /// archives can be decrypted.
    ///
    /// Making a key takes a while. A source can end that with an error: it is asked for no bytes
    /// now and then.
    ///
    /// # Errors
    ///
    /// As [`Archive::with_volumes`], and [`Error::WrongPassword`] if the headers are encrypted
    /// with another one. That of a file is only tried when the file is read.
    pub fn with_password<F>(
        mut first: R,
        mut next_volume: F,
        limits: Limits,
        password: Option<&str>,
    ) -> Result<Self>
    where
        F: FnMut(u32) -> io::Result<Option<R>>,
    {
        let mut keys = Keys::new(password, limits.max_key_rounds);
        let base = first.stream_position()?;
        let (format, start) = sfx::locate(&mut first, base, limits.sfx_search)?;
        let mut scan = |src: &mut R, start: u64, index: u32, count: u32| {
            let src = &mut Near::new(src);
            match format {
                Format::Rar4 => rar4::header::scan_volume(src, start, index, &limits, count),
                Format::Rar5 => {
                    rar5::header::scan_volume(src, start, index, &limits, count, &mut keys)
                }
            }
        };
        let mut volumes = vec![first];
        let scan0 = scan(&mut volumes[0], start, 0, 0)?;
        if scan0.parts.first().is_some_and(|p| p.split_before)
            || scan0.volume_number.unwrap_or(0) != 0
        {
            return Err(Error::NotFirstVolume);
        }
        let solid = scan0.solid;
        let multi_volume = scan0.is_volume;
        let mut count = scan0.parts.len() as u32;
        let mut scans = vec![scan0];
        while let Some(last) = scans.last() {
            let pending = last.parts.last().is_some_and(|p| p.split_after);
            let more = last.is_volume && last.more_volumes.unwrap_or(true);
            if !pending && !more {
                break;
            }
            let index = volumes.len() as u32;
            if index >= limits.max_volumes {
                return Err(Error::Limit(LimitKind::Volumes));
            }
            let must = pending || last.more_volumes == Some(true);
            let Some(mut src) = next_volume(index).map_err(Error::Io)? else {
                if must {
                    return Err(Error::MissingVolume(index));
                }
                break;
            };
            let vbase = src.stream_position()?;
            let mut sig = [0u8; 8];
            let n = read_some(&mut src, &mut sig)?;
            if sfx::signature_at(&sig[..n]) != Some(format) {
                return Err(Error::Corrupt(
                    "next volume is not a volume of this archive",
                ));
            }
            let s = scan(&mut src, vbase, index, count)?;
            if let Some(found) = s.volume_number {
                if found != index {
                    return Err(Error::WrongVolume {
                        expected: index,
                        found,
                    });
                }
            }
            if !s.is_volume {
                return Err(Error::Corrupt("next volume is not marked as a volume"));
            }
            count += s.parts.len() as u32;
            volumes.push(src);
            scans.push(s);
        }
        let complete = scans.iter().all(|s| s.end_found);
        let entries = merge(scans)?;
        Ok(Self {
            source: Source::new(volumes),
            keys,
            entries,
            format,
            solid,
            multi_volume,
            complete,
            sfx_offset: start - base,
            limits,
            written: 0,
            solid_state: None,
            spare: None,
        })
    }

    /// Extracts entry `index` to `out` and verifies its checksum. Returns the number of bytes
    /// written. In a RAR 5 solid archive the entries before it in the same solid stream are
    /// decoded too (and their output discarded); extracting in archive order decodes each
    /// entry once.
    ///
    /// Nothing is written beyond the entry's declared size. On an error the bytes already
    /// written to `out` are not valid: write to a temporary file and keep it only on `Ok`.
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchEntry`]; [`Error::NotAFile`] for directories and links;
    /// [`Error::PasswordRequired`] and [`Error::WrongPassword`] for encrypted data;
    /// [`Error::Unsupported`] for the features this crate does not read;
    /// [`Error::Limit`] for an entry over the size, ratio, total or memory limits;
    /// [`Error::Corrupt`], [`Error::Truncated`] and [`Error::ChecksumMismatch`] for damaged data;
    /// [`Error::Output`] when writing to `out` fails.
    pub fn extract(&mut self, index: usize, out: &mut dyn Write) -> Result<u64> {
        self.run(index, Some(out))
    }

    /// Extracts entry `index` into memory. See [`Archive::extract`].
    ///
    /// # Errors
    ///
    /// As [`Archive::extract`].
    pub fn extract_to_vec(&mut self, index: usize) -> Result<Vec<u8>> {
        let size = self
            .entries
            .get(index)
            .ok_or(Error::NoSuchEntry(index))?
            .size;
        let mut v = Vec::with_capacity(size.min(64 << 20) as usize);
        self.run(index, Some(&mut v))?;
        Ok(v)
    }

    /// Decodes entry `index` and verifies its checksum without writing it anywhere. Counts
    /// against no output limit except `max_entry_size` and `max_ratio`.
    ///
    /// # Errors
    ///
    /// As [`Archive::extract`].
    pub fn test(&mut self, index: usize) -> Result<()> {
        self.run(index, None).map(|_| ())
    }

    /// Gets the key of entry `i` ready.
    pub(crate) fn unlock(&mut self, i: usize) -> Result<()> {
        let e = &self.entries[i];
        match e.data.crypt {
            Some(c) => {
                let v = &mut self.source.volumes[0];
                self.keys.unlock(c.key, || v.read(&mut []).map(drop))
            }
            None if e.encrypted => Err(Error::Unsupported(Unsupported::EncryptedData)),
            None => Ok(()),
        }
    }

    pub(crate) fn check_limits(&self, e: &Entry) -> Result<()> {
        if e.size > self.limits.max_entry_size {
            return Err(Error::Limit(LimitKind::EntrySize));
        }
        if e.size > self.limits.ratio_floor
            && (e.packed_size == 0 || e.size / e.packed_size > self.limits.max_ratio)
        {
            return Err(Error::Limit(LimitKind::Ratio));
        }
        Ok(())
    }

    fn run(&mut self, index: usize, out: Option<&mut dyn Write>) -> Result<u64> {
        let e = self.entries.get(index).ok_or(Error::NoSuchEntry(index))?;
        if !e.is_file() {
            return Err(Error::NotAFile);
        }
        let writing = out.is_some();
        self.check_limits(e)?;
        if writing
            && e.size > self.limits.max_total_size - self.written.min(self.limits.max_total_size)
        {
            return Err(Error::Limit(LimitKind::TotalSize));
        }
        let (checksum, size) = (e.checksum, e.size);
        self.unlock(index)?;
        let mut sink = match out {
            Some(o) => Sink::new(Some(o), size, checksum),
            None => Sink::verify_only(size, checksum),
        };
        let result = self.decode(index, &mut sink);
        let e = &self.entries[index];
        let n = result.and_then(|()| sink.check.finish(e, &self.keys));
        let n = n.map_err(|error| {
            // A failed decode leaves no state worth continuing from.
            self.solid_state = None;
            blame(e, error)
        })?;
        if writing {
            self.written += n;
        }
        Ok(n)
    }

    fn decode(&mut self, index: usize, sink: &mut Sink<'_>) -> Result<()> {
        let e = &self.entries[index];
        match e.data.format {
            Format::Rar4 => {
                let method = e.data.method;
                match method {
                    0x30 => self.unstore(index, sink),
                    0x31..=0x35 => {
                        if e.solid {
                            return Err(Error::Unsupported(Unsupported::Rar4Solid));
                        }
                        if e.unpack_version < 29 {
                            return Err(Error::Unsupported(Unsupported::OldCompression(
                                e.unpack_version,
                            )));
                        }
                        let size = e.size;
                        let mut input = Packed::new(&mut self.source, &self.keys, &e.data);
                        rar4::decode(&mut input, size, &self.limits, sink)
                    }
                    m => Err(Error::Unsupported(Unsupported::Method(m))),
                }
            }
            Format::Rar5 => match e.data.method {
                0 => self.unstore(index, sink),
                1..=5 => self.rar5_compressed(index, sink),
                m => Err(Error::Unsupported(Unsupported::Method(m))),
            },
        }
    }

    fn unstore(&mut self, index: usize, sink: &mut Sink<'_>) -> Result<()> {
        let e = &self.entries[index];
        stored(e)?;
        let input = Packed::new(&mut self.source, &self.keys, &e.data);
        let mut input = input.take(e.size);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = input.read(&mut buf).map_err(Error::from)?;
            if n == 0 {
                return Ok(());
            }
            sink.put(&buf[..n])?;
        }
    }

    /// A RAR 5 entry decodes the window state of a solid stream when it, or a later entry of the
    /// same stream, is extracted.
    pub(crate) fn touches_window(e: &Entry) -> bool {
        e.data.format == Format::Rar5 && !e.is_dir() && e.data.method != 0 && e.packed_size > 0
    }

    fn rar5_compressed(&mut self, index: usize, sink: &mut Sink<'_>) -> Result<()> {
        let continues = self.solid && self.entries[index].solid;
        if !continues {
            self.rest();
            let e = &self.entries[index];
            let stream = if self.solid {
                self.stream_size(index)
            } else {
                e.size
            };
            let window = e.data.window;
            let mut decoder = self.fresh(window, stream)?;
            self.rar5_one(&mut decoder, index, sink, false)?;
            if self.solid {
                self.solid_state = Some(SolidState {
                    decoder,
                    start: index,
                    next: index + 1,
                });
            } else {
                self.spare = Some(decoder);
            }
            return Ok(());
        }
        // Find where this solid stream starts: the closest compressed entry before this one
        // that does not continue an earlier one. Entries that were decoded are not looked at again.
        let known = self.solid_state.as_ref().filter(|s| s.next <= index);
        let known = known.map(|s| (s.start, s.next));
        let mut new = self.entries[known.map_or(0, |k| k.1)..index].iter();
        let new = new.rposition(|p| Self::touches_window(p) && !p.solid);
        let start = match (new, known) {
            (Some(n), k) => Some(n + k.map_or(0, |k| k.1)),
            (None, k) => k.map(|k| k.0),
        };
        let start = start.ok_or(Error::Corrupt(
            "declared solid file, but no preceding file starts the stream",
        ))?;
        let resume = match &self.solid_state {
            Some(s) if s.start == start && s.next <= index => s.next,
            _ => {
                self.rest();
                let (window, size) = (self.entries[start].data.window, self.stream_size(start));
                let decoder = self.fresh(window, size)?;
                self.solid_state = Some(SolidState {
                    decoder,
                    start,
                    next: start,
                });
                start
            }
        };
        let mut state = self
            .solid_state
            .take()
            .ok_or(Error::Corrupt("solid state"))?;
        for j in resume..index {
            let p = &self.entries[j];
            if !Self::touches_window(p) {
                continue;
            }
            self.check_limits(p)?;
            let size = p.size;
            self.unlock(j)?;
            let mut skip = Sink::discard(size);
            self.rar5_one(&mut state.decoder, j, &mut skip, j != start)?;
            if skip.written() != size {
                return Err(Error::Truncated);
            }
        }
        self.rar5_one(&mut state.decoder, index, sink, index != start)?;
        state.next = index + 1;
        self.solid_state = Some(state);
        Ok(())
    }

    /// A decoder for a new stream, in memory used before if there is some.
    fn fresh(&mut self, window: u64, stream: u64) -> Result<rar5::Decoder> {
        match self.spare.take() {
            Some(mut d) => d.restart(window, stream, &self.limits).map(|()| d),
            None => rar5::Decoder::new(window, stream, &self.limits),
        }
    }

    /// Keeps only the memory of the stream decoded last.
    pub(crate) fn rest(&mut self) {
        if let Some(s) = self.solid_state.take() {
            self.spare = Some(s.decoder);
        }
    }

    /// What the solid stream that begins with entry `start` unpacks to.
    pub(crate) fn stream_size(&self, start: usize) -> u64 {
        let more = self.entries[start + 1..].iter();
        let more = more.take_while(|e| !Self::touches_window(e) || e.solid);
        more.filter(|e| Self::touches_window(e))
            .fold(self.entries[start].size, |sum, e| {
                sum.saturating_add(e.size)
            })
    }

    fn rar5_one(
        &mut self,
        decoder: &mut rar5::Decoder,
        index: usize,
        sink: &mut Sink<'_>,
        solid: bool,
    ) -> Result<()> {
        let e = &self.entries[index];
        known(e)?;
        let window = e.data.window;
        let size = e.size;
        let mut input = Packed::new(&mut self.source, &self.keys, &e.data);
        decoder.decode_file(&mut input, size, window, solid, sink)
    }
}

/// This crate knows five methods of RAR 5, and only the first version of their compression.
pub(crate) fn known(e: &Entry) -> Result<()> {
    let what = match (e.data.method, e.data.version) {
        (0, _) | (1..=5, 0) => return Ok(()),
        (1..=5, v) => Unsupported::Rar5Version(v),
        (m, _) => Unsupported::Method(m),
    };
    Err(Error::Unsupported(what))
}

/// A stored entry has as many bytes as the file, but encrypted ones end with a whole block.
pub(crate) fn stored(e: &Entry) -> Result<()> {
    let ends = if e.encrypted {
        e.size.checked_next_multiple_of(BLOCK as u64)
    } else {
        Some(e.size)
    };
    if ends != Some(e.packed_size) {
        return Err(Error::Corrupt(
            "stored entry's packed and unpacked sizes differ",
        ));
    }
    Ok(())
}

/// Damaged data of an entry whose header does not tell a wrong password usually means just that.
pub(crate) fn blame(e: &Entry, error: Error) -> Error {
    match error {
        Error::Corrupt(_) | Error::ChecksumMismatch if e.encrypted && !e.data.checked => {
            Error::WrongPassword
        }
        error => error,
    }
}

fn read_some<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Error::Io(e)),
        }
    }
    Ok(n)
}

/// Joins the parts of split entries and drops nothing else.
fn merge(scans: Vec<VolumeScan>) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut pending: Option<Entry> = None;
    for scan in scans {
        for part in scan.parts {
            if part.split_before {
                let Some(mut e) = pending.take() else {
                    return Err(Error::Corrupt("file part without its beginning"));
                };
                if e.raw_name != part.entry.raw_name {
                    return Err(Error::Corrupt(
                        "mismatch of file parts split across multi-volume archive",
                    ));
                }
                let p = part.entry;
                e.data.segments.extend(p.data.segments);
                e.packed_size = e.packed_size.saturating_add(p.packed_size);
                e.last_volume = p.last_volume;
                (e.checksum, e.data.sealed) = (p.checksum, p.data.sealed);
                e.size = p.size;
                if part.split_after {
                    pending = Some(e);
                } else {
                    entries.push(e);
                }
            } else {
                if let Some(e) = pending.take() {
                    // The file was announced to continue but did not: keep it listed; its data
                    // will fail to decode or to match its checksum.
                    entries.push(e);
                }
                if part.split_after {
                    pending = Some(part.entry);
                } else {
                    entries.push(part.entry);
                }
            }
        }
    }
    if let Some(e) = pending {
        entries.push(e);
    }
    Ok(entries)
}
