//! QF v2 with backward-compatible v1 decoding.
use std::io::{self, Read};

mod branch;
mod checkpoint;
pub(super) use checkpoint::Cache;
mod delta;
mod dense;
mod encoder;
mod four;
mod hybrid;
#[cfg(feature = "v7-lab")]
pub mod v7_lab;
pub(crate) const LARGE: usize = 4 << 20;
pub(crate) use hybrid::{RETAIN, diverse, redirect, use_window};
mod rows;
mod shuffle;
pub(super) use encoder::{COMPACT_LIMIT, Encoder, encode, encode_tracked, single};
const V1: &[u8; 8] = b"QFAR\r\n\x1a\x01";
pub(super) const MAGIC: &[u8; 8] = b"QFAR\r\n\x1a\x02";
const V5: &[u8; 8] = b"QFAR\r\n\x1a\x05";
const V4: &[u8; 8] = b"QFAR\r\n\x1a\x04";
const V3: &[u8; 8] = b"QFAR\r\n\x1a\x03";
const BLOCK: usize = 2 << 20;
const RAW: u8 = 0;
const ROWS: u8 = 1;
const ZSTD: u8 = 2;
const DELTA16: u8 = 3;
const SHUFFLE: u8 = 4;
pub(super) const END: u8 = 255;

pub(super) fn has_signature(path: &std::path::Path) -> bool {
    path.is_file()
        && std::fs::File::open(path)
            .and_then(|mut f| take::<8>(&mut f))
            .is_ok_and(|magic| {
                &magic == V1
                    || &magic == MAGIC
                    || &magic == V3
                    || &magic == V4
                    || crate::indexed::signature(&magic)
            })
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

pub(crate) fn is_dense(kind: u8) -> bool {
    (dense::LZMA..=dense::SHUFFLED).contains(&kind)
}

mod decoder;
pub(super) use decoder::{Decoder, decode_frame};
pub(crate) use decoder::{Selection, describe};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn roundtrip(raw: &[u8], threads: usize) -> Vec<u8> {
        let mut output = Vec::new();
        encode(&mut output, 3, threads, raw.len() as u64, 2, |out| {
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
        encode(&mut archive, 3, 8, 0, 2, |out| {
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
        for threads in [2, 8] {
            let mut reader = Decoder::with_threads(parallel.as_slice(), threads).unwrap();
            let mut restored = vec![];
            reader.read_to_end(&mut restored).unwrap();
            assert!(restored == data);
        }
        let mut corrupt = parallel.clone();
        let second = 21 + u32::from_le_bytes(corrupt[13..17].try_into().unwrap()) as usize;
        corrupt[second + 9] ^= 1;
        let mut reader = Decoder::with_threads(corrupt.as_slice(), 4).unwrap();
        let mut restored = vec![];
        assert!(reader.read_to_end(&mut restored).is_err());
        assert_eq!(restored.len(), BLOCK);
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
    fn binary_filters_all_delta16_residues() {
        // Accumulate differences so every residue occurs in a single block.
        let mut samples = Vec::new();
        let mut sample = 0u16;
        for delta in i16::MIN..=i16::MAX {
            sample = sample.wrapping_add_signed(delta);
            samples.extend_from_slice(&sample.to_le_bytes());
        }
        samples.push(0xa5);
        let mut encoded = delta::forward(&samples);
        let (lo, hi) = encoded.split_at(samples.len() / 2);
        for (i, delta) in (i16::MIN..=i16::MAX).enumerate() {
            let d = i32::from(delta);
            let expected = if d < 0 { -2 * d - 1 } else { 2 * d };
            assert_eq!(u16::from_le_bytes([lo[i], hi[i]]), expected as u16);
        }
        assert_eq!(encoded.last(), Some(&0xa5));
        delta::inverse(&mut encoded);
        assert_eq!(encoded, samples);
    }

    #[test]
    fn binary_filters_roundtrip() {
        let data = noise(1025);
        for end in 0..=data.len() {
            let part = &data[..end];
            let mut encoded = delta::forward(part);
            delta::inverse(&mut encoded);
            assert_eq!(encoded, part);
        }
        // Distinct bytes expose any misplaced position in a partial last row.
        let positions: Vec<u8> = (0..192).collect();
        for stride in 2..=64 {
            for tail in 0..stride {
                let part = &positions[..2 * stride + tail];
                assert_eq!(
                    shuffle::inverse(&shuffle::forward(part, stride), stride),
                    part
                );
            }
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
