//! The volumes of an archive, read in big pieces through one buffer.

use std::io::{self, Read, Seek, SeekFrom};

use crate::crypt::{Keys, BLOCK};
use crate::entry::{DataInfo, Segment};
use crate::{Error, Result};

/// What the buffer reads at once for many small files next to each other.
const PIECE: usize = 1 << 20;
/// The same for one file after the other.
const STEP: usize = 128 << 10;

pub(crate) struct Source<R> {
    pub volumes: Vec<R>,
    buf: Vec<u8>,
    /// Where the buffer begins: volume and offset.
    from: (u32, u64),
}

impl<R> Source<R> {
    pub(crate) fn new(volumes: Vec<R>) -> Self {
        Self {
            volumes,
            buf: Vec::new(),
            from: (0, 0),
        }
    }
}

impl<R: Read + Seek> Source<R> {
    /// The bytes that are there from offset `at` of a segment on, at least one. The buffer takes
    /// up to `step` bytes when it has to be filled.
    fn have(&mut self, s: &Segment, at: u64, step: usize) -> Result<&[u8]> {
        debug_assert!(at < s.length);
        let offset = s.offset + at;
        let mut inside = offset.wrapping_sub(self.from.1);
        if self.from.0 != s.volume || inside >= self.buf.len() as u64 {
            self.buf.clear();
            let v = self.volumes.get_mut(s.volume as usize);
            let v = v.ok_or(Error::Truncated)?;
            v.seek(SeekFrom::Start(offset))?;
            self.from = (s.volume, offset);
            if let Err(e) = v.take(step as u64).read_to_end(&mut self.buf) {
                self.buf.clear();
                return Err(e.into());
            }
            inside = 0;
        }
        let have = &self.buf[inside as usize..];
        if have.is_empty() {
            return Err(Error::Truncated);
        }
        let left = usize::try_from(s.length - at).unwrap_or(usize::MAX);
        Ok(&have[..have.len().min(left)])
    }

    /// Adds `n` bytes from `at` on of what the segments hold to `out`.
    pub(crate) fn raw(
        &mut self,
        segments: &[Segment],
        mut at: u64,
        mut n: usize,
        out: &mut Vec<u8>,
    ) -> Result<()> {
        for s in segments {
            if at >= s.length {
                at -= s.length;
                continue;
            }
            while n > 0 && at < s.length {
                let mut here = (s.length - at).min(n as u64) as usize;
                if here >= PIECE / 4 {
                    let v = self.volumes.get_mut(s.volume as usize);
                    let v = v.ok_or(Error::Truncated)?;
                    v.seek(SeekFrom::Start(s.offset + at))?;
                    // This grows with what is there, not with what a header states.
                    if v.take(here as u64).read_to_end(out)? != here {
                        return Err(Error::Truncated);
                    }
                } else {
                    let have = self.have(s, at, PIECE)?;
                    here = here.min(have.len());
                    out.extend_from_slice(&have[..here]);
                }
                at += here as u64;
                n -= here;
            }
            at = 0;
            if n == 0 {
                return Ok(());
            }
        }
        if n > 0 {
            return Err(Error::Truncated);
        }
        Ok(())
    }

    /// Adds `n` bytes from `at` on of an entry's packed data to `out`, decrypted.
    pub(crate) fn read(
        &mut self,
        keys: &Keys,
        data: &DataInfo,
        at: u64,
        n: usize,
        out: &mut Vec<u8>,
    ) -> Result<()> {
        let Some(crypt) = data.crypt else {
            return self.raw(&data.segments, at, n, out);
        };
        // Whole blocks, and the encrypted one before them, to which the first is chained.
        let skip = (at % BLOCK as u64) as usize;
        let first = at - skip as u64;
        let mut before = crypt.iv;
        if first > 0 {
            let mut b = Vec::with_capacity(BLOCK);
            self.raw(&data.segments, first - BLOCK as u64, BLOCK, &mut b)?;
            before.copy_from_slice(&b);
        }
        let start = out.len();
        let blocks = (skip + n).next_multiple_of(BLOCK);
        self.raw(&data.segments, first, blocks, out)?;
        keys.decrypt(crypt.key, &before, &mut out[start..])?;
        if skip > 0 {
            out.copy_within(start + skip.., start);
        }
        out.truncate(start + n);
        Ok(())
    }
}

/// One entry's packed data as a stream across the volumes it is split over. Ends after the last
/// byte of the last segment. A volume that ends early is an error.
pub(crate) struct Packed<'a, R> {
    source: &'a mut Source<R>,
    keys: &'a Keys,
    data: &'a DataInfo,
    /// The segment to read next, and the position in it.
    segment: usize,
    at: u64,
    left: u64,
    /// Encrypted entries: decrypted bytes, and how many of them were taken.
    plain: Vec<u8>,
    taken: usize,
    /// Position after them.
    end: u64,
}

impl<'a, R: Read + Seek> Packed<'a, R> {
    pub(crate) fn new(source: &'a mut Source<R>, keys: &'a Keys, data: &'a DataInfo) -> Self {
        Self {
            source,
            keys,
            data,
            segment: 0,
            at: 0,
            left: data
                .segments
                .iter()
                .fold(0u64, |a, s| a.saturating_add(s.length)),
            plain: Vec::new(),
            taken: 0,
            end: 0,
        }
    }

    /// Packed bytes not read yet.
    pub(crate) fn remaining(&self) -> u64 {
        self.left
    }

    /// The next bytes, empty at the end.
    fn next(&mut self) -> Result<&[u8]> {
        if self.left == 0 {
            return Ok(&[]);
        }
        if self.data.crypt.is_some() {
            if self.taken == self.plain.len() {
                self.plain.clear();
                self.taken = 0;
                let n = self.left.min(STEP as u64) as usize;
                self.source
                    .read(self.keys, self.data, self.end, n, &mut self.plain)?;
                self.end += n as u64;
            }
            return Ok(&self.plain[self.taken..]);
        }
        while let Some(s) = self.data.segments.get(self.segment) {
            if self.at < s.length {
                return self.source.have(s, self.at, STEP);
            }
            self.at = 0;
            self.segment += 1;
        }
        Ok(&[])
    }
}

impl<R: Read + Seek> Read for Packed<'_, R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let have = self.next().map_err(|e| match e {
            Error::Io(e) => e,
            Error::Truncated => io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "volume ends inside packed data",
            ),
            e => io::Error::new(io::ErrorKind::InvalidData, e),
        })?;
        let n = have.len().min(out.len());
        out[..n].copy_from_slice(&have[..n]);
        self.taken += n;
        self.at += n as u64;
        self.left -= n as u64;
        Ok(n)
    }
}

/// Reads headers. Keeps a few kilobytes, also across a seek, because headers of small files are
/// near each other.
pub(crate) struct Near<'a, R> {
    inner: &'a mut R,
    at: u64,
    start: u64,
    buf: Vec<u8>,
}

impl<'a, R: Read + Seek> Near<'a, R> {
    pub(crate) fn new(inner: &'a mut R) -> Self {
        Self {
            inner,
            at: 0,
            start: 0,
            buf: Vec::new(),
        }
    }
}

impl<R: Read + Seek> Read for Near<'_, R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        const NEAR: usize = 4096;
        if out.is_empty() {
            return self.inner.read(out);
        }
        let inside = self.at.wrapping_sub(self.start);
        if inside >= self.buf.len() as u64 {
            self.buf.clear();
            self.inner.seek(SeekFrom::Start(self.at))?;
            if out.len() >= NEAR {
                let n = self.inner.read(out)?;
                self.at += n as u64;
                return Ok(n);
            }
            self.start = self.at;
            let more = &mut *self.inner;
            if let Err(e) = more.take(NEAR as u64).read_to_end(&mut self.buf) {
                self.buf.clear();
                return Err(e);
            }
        }
        let have = &self.buf[(self.at - self.start) as usize..];
        let n = have.len().min(out.len());
        out[..n].copy_from_slice(&have[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl<R: Read + Seek> Seek for Near<'_, R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.at = match to {
            SeekFrom::Start(n) => n,
            to => self.inner.seek(to)?,
        };
        Ok(self.at)
    }
}
