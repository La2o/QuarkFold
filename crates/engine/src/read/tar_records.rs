//! TAR records that describe other entries: PAX headers and GNU long names.
use super::*;
use std::cell::{Cell, RefCell};

const BLOCK: u64 = 512;
/// The tar crate reads such a record into memory as a whole.
const LIMIT: u64 = 1 << 20;

/// What the input and the loop over the entries tell each other.
#[derive(Default)]
pub(super) struct Records {
    /// Position of the next header. The input finds it after a record, the
    /// loop sets it after an entry, whose size a PAX record can change.
    next: Cell<u64>,
    /// The PAX record of the current entry. The tar crate returns it line by
    /// line, which hides what follows a value with line breaks.
    pax: RefCell<Vec<u8>>,
}

impl Records {
    /// Call this for every entry, before anything reads on. Returns its PAX
    /// record and whether any record precedes its header.
    pub(super) fn entry<R: Read>(
        &self,
        item: &tar::Entry<'_, R>,
        end: &mut u64,
    ) -> (Vec<u8>, bool) {
        let described = item.raw_header_position() != *end;
        *end = item
            .raw_file_position()
            .saturating_add(item.size())
            .div_ceil(BLOCK)
            .saturating_mul(BLOCK);
        self.next.set(*end);
        (self.pax.take(), described)
    }
}

/// Checks each header when it passes by, before the tar crate reads on.
pub(super) struct Input<'a, R> {
    pub(super) inner: R,
    records: &'a Records,
    at: u64,
    header: tar::Header,
    /// Bytes of a PAX record that are still to come.
    pax: usize,
}

impl<'a, R> Input<'a, R> {
    pub(super) fn new(inner: R, records: &'a Records) -> Self {
        Self {
            inner,
            records,
            at: 0,
            header: tar::Header::new_old(),
            pax: 0,
        }
    }

    fn check(&mut self) -> io::Result<()> {
        let kind = self.header.entry_type();
        // The tar crate would first collect a list of parts without a limit.
        if kind.is_gnu_sparse() {
            let name = self.header.path_bytes();
            let name = String::from_utf8_lossy(&name);
            return Err(io::Error::other(format!(
                "Unsupported sparse TAR file {name:?}"
            )));
        }
        let pax = kind.is_pax_local_extensions();
        if !pax
            && !kind.is_pax_global_extensions()
            && !kind.is_gnu_longname()
            && !kind.is_gnu_longlink()
        {
            return Ok(());
        }
        // The tar crate reports a size that is not a number.
        let Ok(size) = self.header.entry_size() else {
            return Ok(());
        };
        if size > LIMIT {
            return Err(io::Error::other(
                "TAR name or metadata record is larger than 1 MiB",
            ));
        }
        self.records
            .next
            .set(self.at + size.next_multiple_of(BLOCK));
        if pax {
            self.records.pax.borrow_mut().clear();
            self.pax = size as usize;
        }
        Ok(())
    }
}

impl<R: Read> Read for Input<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let header = self.at.checked_sub(self.records.next.get());
        let Some(start) = header.filter(|&n| n < BLOCK) else {
            let n = self.inner.read(buf)?;
            self.at += n as u64;
            if self.pax > 0 {
                let part = n.min(self.pax);
                self.records.pax.borrow_mut().extend(&buf[..part]);
                self.pax -= part;
            }
            return Ok(n);
        };
        let start = start as usize;
        let block = &mut self.header.as_mut_bytes()[start..];
        let room = buf.len().min(block.len());
        let n = self.inner.read(&mut buf[..room])?;
        block[..n].copy_from_slice(&buf[..n]);
        self.at += n as u64;
        if n > 0 && start + n == BLOCK as usize {
            self.check()?;
        }
        Ok(n)
    }
}

/// The keys and values of a PAX record. A damaged part is skipped up to the
/// next line, as the tar crate does. Both searches stop within the line, so
/// that a record of damaged lines takes no longer than another one.
pub(super) fn values(mut data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        while !data.is_empty() {
            let space = data.iter().position(|b| !b.is_ascii_digit());
            let whole = space.filter(|&n| data[n] == b' ').and_then(|space| {
                let size: usize = std::str::from_utf8(&data[..space]).ok()?.parse().ok()?;
                let text = data.get(space + 1..size)?.strip_suffix(b"\n")?;
                let equals = text.iter().position(|b| b"=\n".contains(b))?;
                (text[equals] == b'=').then_some((size, (&text[..equals], &text[equals + 1..])))
            });
            if let Some((size, value)) = whole {
                data = &data[size..];
                return Some(value);
            }
            let line = data.iter().position(|&b| b == b'\n');
            data = line.map_or(&[], |line| &data[line + 1..]);
        }
        None
    })
}

/// Whether the name and the link target of an entry are Unicode. PAX records
/// say so, except those of a writer that could not convert them.
pub(super) fn marked(pax: &[u8]) -> (bool, bool) {
    let (mut name, mut link, mut binary) = (false, false, false);
    for (key, value) in values(pax) {
        name |= key == b"path";
        link |= key == b"linkpath";
        binary |= key == b"hdrcharset" && value == b"BINARY";
    }
    (name && !binary, link && !binary)
}

/// The names of a stream that depend on the reading, in the order of the
/// stream. Without separate allocations, because UTF-8 names are here too.
#[derive(Default)]
pub(super) struct OldNames {
    bytes: Vec<u8>,
    ends: Vec<usize>,
    /// A name does not fit the present reading.
    pub(super) found: bool,
}

impl OldNames {
    pub(super) fn note(
        &mut self,
        name: &[u8],
        marked: bool,
        dir: bool,
        reader: &names::Reader,
    ) -> Result<()> {
        if names::is_old(name, marked) {
            // A small packed archive can hold very many names of 1 MiB.
            let name = names::path(name)?;
            self.found |= !reader.fits(name);
            self.bytes.extend_from_slice(name);
            if dir {
                self.bytes.push(b'/');
            }
            self.ends.push(self.bytes.len());
        }
        Ok(())
    }

    /// A target is not a name of its own, but it has to fit as well. One that
    /// is too long is refused later, unless the link is left out.
    pub(super) fn note_target(
        &mut self,
        target: &[u8],
        marked: bool,
        reader: &names::Reader,
    ) -> Result<()> {
        if target.len() <= names::LONGEST && names::is_old(target, marked) && !reader.fits(target) {
            for part in target.split(|&b| b == b'/') {
                self.note(part, false, false, reader)?;
            }
        }
        Ok(())
    }

    pub(super) fn any(&self) -> bool {
        !self.ends.is_empty()
    }

    pub(super) fn names(&self) -> Vec<&[u8]> {
        let starts = std::iter::once(0).chain(self.ends.iter().copied());
        let ranges = starts.zip(&self.ends);
        ranges
            .map(|(start, &end)| &self.bytes[start..end])
            .collect()
    }
}

fn sparse(key: &[u8]) -> bool {
    key.starts_with(b"GNU.sparse.")
}

/// Refuse a sparse file, whose data does not have the form of a plain file.
/// Return the exact date if there is one.
pub(super) fn check<R: Read>(
    pax: &[u8],
    item: &tar::Entry<'_, R>,
    raw: &[u8],
    path: &str,
) -> Result<Option<FileTime>> {
    let mut time = None;
    let (mut name, mut link, mut size) = (None, None, None);
    for (key, value) in values(pax) {
        if sparse(key) {
            let name = values(pax).find(|(key, _)| *key == b"GNU.sparse.name");
            let name = name.map_or(path.into(), |(_, name)| String::from_utf8_lossy(name));
            anyhow::bail!("Unsupported sparse TAR file {name:?}");
        }
        match key {
            b"mtime" => time = seconds(value).or(time),
            b"path" => name = Some(value),
            b"linkpath" => link = Some(value),
            b"size" => size = Some(value),
            _ => {}
        }
    }
    // The tar crate can miss a value behind one with line breaks, and it takes
    // the first of several values, not the last.
    let number = |value| std::str::from_utf8(value).ok()?.parse().ok();
    ensure!(
        name.is_none_or(|value| value == raw)
            && link.is_none_or(|value| item.link_name_bytes().as_deref() == Some(value))
            && size.is_none_or(|value| number(value) == Some(item.size())),
        "Contradictory PAX values for {path:?}"
    );
    Ok(time)
}

/// The tar crate does not apply global values. Most of them, such as the
/// commit that git stores, do not change what a file is.
pub(super) fn check_global(pax: &[u8]) -> Result<()> {
    for (key, _) in values(pax) {
        ensure!(
            !sparse(key) && !matches!(key, b"path" | b"linkpath" | b"size"),
            "Unsupported global TAR value {:?}",
            String::from_utf8_lossy(key)
        );
    }
    Ok(())
}

/// A decimal number of seconds since 1970.
fn seconds(value: &[u8]) -> Option<FileTime> {
    let (negative, value) = match value.strip_prefix(b"-") {
        Some(value) => (true, value),
        None => (false, value),
    };
    let point = value.iter().position(|&b| b == b'.');
    let (whole, part) = value.split_at(point.unwrap_or(value.len()));
    let part = part.strip_prefix(b".").unwrap_or(part);
    let mut digits = whole.iter().chain(part);
    if value.len() == point.map_or(0, |_| 1) || !digits.all(u8::is_ascii_digit) {
        return None;
    }
    let whole = whole.iter().fold(0i64, |n, &b| {
        n.saturating_mul(10).saturating_add(i64::from(b - b'0'))
    });
    let nanos = part.iter().chain(std::iter::repeat(&b'0')).take(9);
    let nanos = nanos.fold(0, |n, &b| n * 10 + u32::from(b - b'0'));
    // The part after the point counts forward from a whole second.
    Some(match (negative, nanos) {
        (false, _) => date(whole, nanos),
        (true, 0) => date(-whole, 0),
        (true, _) => date(-whole - 1, 1_000_000_000 - nanos),
    })
}
