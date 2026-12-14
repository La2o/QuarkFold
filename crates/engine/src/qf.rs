//! Experimental QF v1. A TAR stream split into independent, checksummed blocks.
use std::io::{self, Read, Write};

mod rows;
const MAGIC: &[u8; 8] = b"QFAR\r\n\x1a\x01";
const BLOCK: usize = 256 * 1024;
const RAW: u8 = 0;
const ROWS: u8 = 1;
const ZSTD: u8 = 2;
const END: u8 = 255;

pub(super) fn has_signature(path: &std::path::Path) -> bool {
    path.is_file()
        && std::fs::File::open(path)
            .and_then(|mut f| take::<8>(&mut f))
            .is_ok_and(|magic| &magic == MAGIC)
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or damaged QuarkFold v1 archive",
    )
}

pub(super) fn encode(
    out: &mut dyn Write,
    level: i32,
    fill: impl FnOnce(&mut dyn Write) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    out.write_all(MAGIC)?;
    let mut encoder = Encoder {
        out,
        level,
        buf: Vec::with_capacity(BLOCK),
        checksum: crc32fast::Hasher::new(),
        bytes: 0,
    };
    fill(&mut encoder)?;
    encoder.block()?;
    encoder.out.write_all(&[END])?;
    encoder.out.write_all(&encoder.bytes.to_le_bytes())?;
    encoder
        .out
        .write_all(&encoder.checksum.finalize().to_le_bytes())?;
    Ok(())
}

struct Encoder<'a> {
    out: &'a mut dyn Write,
    level: i32,
    buf: Vec<u8>,
    checksum: crc32fast::Hasher,
    bytes: u64,
}

impl Write for Encoder<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = data.len().min(BLOCK - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        if self.buf.len() == BLOCK {
            self.block()?;
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.block()?;
        self.out.flush()
    }
}

impl Encoder<'_> {
    fn block(&mut self) -> io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let raw = self.buf.as_slice();
        let compressed = zstd::bulk::compress(raw, self.level)?;
        let (mut kind, mut payload) = if compressed.len() < raw.len() {
            (ZSTD, compressed.as_slice())
        } else {
            (RAW, raw)
        };
        let rows = rows::encode(raw);
        if let Some(ref candidate) = rows
            && candidate.len() < payload.len()
        {
            (kind, payload) = (ROWS, candidate.as_slice());
        }
        self.out.write_all(&[kind])?;
        self.out.write_all(&(raw.len() as u32).to_le_bytes())?;
        self.out.write_all(&(payload.len() as u32).to_le_bytes())?;
        self.out.write_all(&crc32fast::hash(raw).to_le_bytes())?;
        self.out.write_all(payload)?;
        self.checksum.update(raw);
        self.bytes += raw.len() as u64;
        self.buf.clear();
        Ok(())
    }
}

fn take<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) struct Decoder<R> {
    input: R,
    buf: Vec<u8>,
    pos: usize,
    checksum: crc32fast::Hasher,
    bytes: u64,
    ended: bool,
}

impl<R: Read> Decoder<R> {
    pub(super) fn new(mut input: R) -> io::Result<Self> {
        if &take::<8>(&mut input)? != MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized QuarkFold signature or unsupported version",
            ));
        }
        Ok(Self {
            input,
            buf: vec![],
            pos: 0,
            checksum: crc32fast::Hasher::new(),
            bytes: 0,
            ended: false,
        })
    }
    fn next(&mut self) -> io::Result<()> {
        let [kind] = take(&mut self.input)?;
        if kind == END {
            let size = u64::from_le_bytes(take(&mut self.input)?);
            let crc = u32::from_le_bytes(take(&mut self.input)?);
            if self.bytes != size
                || self.checksum.clone().finalize() != crc
                || self.input.read(&mut [0])? != 0
            {
                return Err(invalid());
            }
            self.ended = true;
            return Ok(());
        }
        let len = u32::from_le_bytes(take(&mut self.input)?) as usize;
        let packed = u32::from_le_bytes(take(&mut self.input)?) as usize;
        let crc = u32::from_le_bytes(take(&mut self.input)?);
        if !(1..=BLOCK).contains(&len) || !(1..=len).contains(&packed) {
            return Err(invalid());
        }
        let mut payload = vec![0; packed];
        self.input.read_exact(&mut payload)?;
        self.buf = match kind {
            RAW => payload,
            ROWS => rows::decode(&payload, len)?,
            ZSTD => zstd::bulk::decompress(&payload, len)?,
            _ => return Err(invalid()),
        };
        if self.buf.len() != len || crc32fast::hash(&self.buf) != crc {
            return Err(invalid());
        }
        self.checksum.update(&self.buf);
        self.bytes = self.bytes.checked_add(len as u64).ok_or_else(invalid)?;
        self.pos = 0;
        Ok(())
    }
}

impl<R: Read> Read for Decoder<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.ended || out.is_empty() {
            return Ok(0);
        }
        if self.pos == self.buf.len() {
            self.next()?;
        }
        let n = (self.buf.len() - self.pos).min(out.len());
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
