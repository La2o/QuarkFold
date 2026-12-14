//! Experimental QF v2 with backward-compatible v1 decoding.
use std::io::{self, Read};

mod delta;
mod encoder;
mod rows;
mod shuffle;
pub(super) use encoder::encode;
const V1: &[u8; 8] = b"QFAR\r\n\x1a\x01";
const MAGIC: &[u8; 8] = b"QFAR\r\n\x1a\x02";
const BLOCK: usize = 2 << 20;
const RAW: u8 = 0;
const ROWS: u8 = 1;
const ZSTD: u8 = 2;
const DELTA16: u8 = 3;
const SHUFFLE: u8 = 4;
const END: u8 = 255;

pub(super) fn has_signature(path: &std::path::Path) -> bool {
    path.is_file()
        && std::fs::File::open(path)
            .and_then(|mut f| take::<8>(&mut f))
            .is_ok_and(|magic| &magic == V1 || &magic == MAGIC)
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or damaged QuarkFold archive",
    )
}

fn take<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) struct Decoder<R> {
    legacy: bool,
    zstd: zstd::bulk::Decompressor<'static>,
    payload: Vec<u8>,
    input: R,
    buf: Vec<u8>,
    pos: usize,
    checksum: crc32fast::Hasher,
    bytes: u64,
    ended: bool,
}

impl<R: Read> Decoder<R> {
    pub(super) fn new(mut input: R) -> io::Result<Self> {
        let magic = take::<8>(&mut input)?;
        if &magic != MAGIC && &magic != V1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized QuarkFold signature or unsupported version",
            ));
        }
        Ok(Self {
            legacy: &magic == V1,
            zstd: zstd::bulk::Decompressor::new()?,
            payload: Vec::new(),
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
        let limit = if self.legacy { 256 << 10 } else { BLOCK };
        if !(1..=limit).contains(&len) || !(1..=len).contains(&packed) {
            return Err(invalid());
        }
        self.payload.resize(packed, 0);
        self.input.read_exact(&mut self.payload)?;
        match kind {
            RAW => std::mem::swap(&mut self.buf, &mut self.payload),
            ROWS => self.buf = rows::decode(&self.payload, len)?,
            ZSTD | DELTA16 | SHUFFLE if !self.legacy || kind == ZSTD => {
                let (stride, data) = if kind == SHUFFLE {
                    let stride = usize::from(self.payload[0]);
                    if !(2..=64).contains(&stride) || stride > len {
                        return Err(invalid());
                    }
                    (stride, &self.payload[1..])
                } else {
                    (0, self.payload.as_slice())
                };
                self.buf.resize(len, 0);
                if self
                    .zstd
                    .decompress_to_buffer(data, self.buf.as_mut_slice())?
                    != len
                {
                    return Err(invalid());
                }
                if kind == DELTA16 {
                    self.buf = delta::inverse(&self.buf);
                } else if kind == SHUFFLE {
                    self.buf = shuffle::inverse(&self.buf, stride);
                }
            }
            _ => return Err(invalid()),
        };
        if self.buf.len() != len || crc32fast::hash(&self.buf) != crc {
            return Err(invalid());
        }
        self.checksum
            .combine(&crc32fast::Hasher::new_with_initial_len(crc, len as u64));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(raw: &[u8], threads: usize) -> Vec<u8> {
        let mut output = Vec::new();
        encode(&mut output, 3, threads, raw.len() as u64, |out| {
            for chunk in raw.chunks(7919) {
                out.write_all(chunk)?;
            }
            Ok(())
        })
        .unwrap();
        // Check against an independent CRC of the original sequence, not
        // just a second application of the encoder's CRC combination logic.
        assert_eq!(
            &output[output.len() - 4..],
            &crc32fast::hash(raw).to_le_bytes()
        );
        assert!(decode(&output).unwrap() == raw);
        output
    }

    fn decode(input: &[u8]) -> io::Result<Vec<u8>> {
        let mut data = vec![];
        Decoder::new(input)?.read_to_end(&mut data)?;
        Ok(data)
    }

    fn noise(n: usize) -> Vec<u8> {
        let mut state = 111u32;
        (0..n)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    }

    #[test]
    fn compact_inputs_and_metadata_spill() {
        let data = noise(512 << 10);
        let packed = roundtrip(&data, 8);
        assert_eq!(
            u32::from_le_bytes(packed[9..13].try_into().unwrap()) as usize,
            data.len()
        );
        let mut archive = Vec::new();
        // A directory full of empty files can have a zero-byte source estimate.
        encode(&mut archive, 3, 8, 0, |out| {
            out.write_all(&data)?;
            Ok(())
        })
        .unwrap();
        assert!(decode(&archive).unwrap() == data);
    }

    #[test]
    fn parallel_output_order_and_reuse() {
        let mut data = noise(10 * BLOCK + 17);
        for chunk in data.chunks_mut(BLOCK).step_by(2) {
            chunk.fill(0);
        }
        let serial = roundtrip(&data, 1);
        let parallel = roundtrip(&data, 2);
        assert!(parallel == serial);
        assert!(decode(&parallel[..parallel.len() - 1]).is_err());
    }

    #[test]
    fn previous_version_and_invalid_frames() {
        let mut old = roundtrip(&vec![4; 65536], 1);
        assert_eq!(old[8], ZSTD);
        old[..8].copy_from_slice(V1);
        assert_eq!(decode(&old).unwrap(), vec![4; 65536]);
        old[9..13].copy_from_slice(&262145u32.to_le_bytes());
        assert!(decode(&old).is_err());
        old[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        old[..8].copy_from_slice(MAGIC);
        assert!(decode(&old).is_err());
        old[7] = 99;
        assert!(decode(&old).is_err());
    }

    #[test]
    fn binary_filters_roundtrip() {
        let data = noise(1025);
        for end in 0..=data.len() {
            let part = &data[..end];
            assert_eq!(delta::inverse(&delta::forward(part)), part);
        }
        for stride in 2..=64 {
            assert_eq!(
                shuffle::inverse(&shuffle::forward(&data, stride), stride),
                data
            );
        }
        let mut samples = vec![];
        let mut v = 0u16;
        for n in noise(99000) {
            v = v.wrapping_add_signed((n as i16 % 63) - 31);
            samples.extend_from_slice(&v.to_le_bytes());
        }
        samples.push(42);
        let mut encoded = roundtrip(&samples, 1);
        assert_eq!(encoded[8], DELTA16);
        encoded[..8].copy_from_slice(V1);
        assert!(decode(&encoded).is_err());
        let mut records = noise(200001);
        for row in records.as_chunks_mut::<20>().0 {
            row[..8].copy_from_slice(b"abcdefgh");
        }
        let mut encoded = roundtrip(&records, 1);
        assert_eq!(encoded[8], SHUFFLE);
        for value in [0, 1, 65, 255] {
            encoded[21] = value;
            assert!(decode(&encoded).is_err());
        }
    }
}
