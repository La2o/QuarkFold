//! Candidate transforms for the second revision of the research format.
//! Only their exact encoded cost can justify storing them.
use anyhow::{Result, bail, ensure};

// Reuse the production permutation without changing the production codec.
// Its separate v6 encoding policy and large-frame probe are unused here.
#[allow(dead_code)]
#[path = "../../src/qf/branch.rs"]
mod branch;

pub(super) const X86: u8 = 6;
pub(super) const SQLITE: u8 = 7;
pub(super) const RASTER: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Profile {
    Other,
    X86,
    Sqlite(u8),
}

impl Profile {
    pub fn detect(header: &[u8]) -> Self {
        if header.starts_with(b"SQLite format 3\0") && header.len() >= 18 {
            let page = match u16::from_be_bytes([header[16], header[17]]) {
                1 => 65536,
                n => u32::from(n),
            };
            if page.is_power_of_two() && page >= 512 {
                return Self::Sqlite(page.ilog2() as u8);
            }
        }
        if header.starts_with(b"MZ") && header.len() >= 64 {
            let offset = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
            if let Some(pe) = header.get(offset..)
                && pe.starts_with(b"PE\0\0")
                && pe.len() >= 6
                && matches!(u16::from_le_bytes([pe[4], pe[5]]), 0x14c | 0x8664)
            {
                return Self::X86;
            }
        }
        if header.starts_with(b"\x7fELF")
            && header.len() >= 20
            && header[5] == 1
            && matches!(u16::from_le_bytes([header[18], header[19]]), 3 | 62)
        {
            return Self::X86;
        }
        Self::Other
    }
}

// Columns at identical offsets in adjacent SQLite pages often share bytes.
// This works at any chunk offset, including when a chunk starts mid-page.
fn pages(data: &mut [u8], page: usize, inverse: bool) {
    if inverse {
        for i in page..data.len() {
            data[i] = data[i].wrapping_add(data[i - page]);
        }
    } else {
        for i in (page..data.len()).rev() {
            data[i] = data[i].wrapping_sub(data[i - page]);
        }
    }
}

// Each group of eight little-endian values contributes one byte to each
// of sixteen bit planes. Keep the partial group and unaligned prefix intact.
fn raster(data: &mut [u8], phase: usize, inverse: bool) {
    let groups = (data.len() - phase) / 16;
    let dst = &mut data[phase..phase + groups * 16];
    let src = dst.to_vec();
    dst.fill(0);
    let mut last = 0u16;
    for i in 0..groups * 8 {
        if inverse {
            let mut code = 0u16;
            for bit in 0..16 {
                code |= u16::from((src[bit * groups + i / 8] >> (i % 8)) & 1) << bit;
            }
            let diff = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
            last = last.wrapping_add(diff);
            dst[2 * i..2 * i + 2].copy_from_slice(&last.to_le_bytes());
        } else {
            let value = u16::from_le_bytes([src[2 * i], src[2 * i + 1]]);
            let diff = value.wrapping_sub(last) as i16;
            let code = ((diff << 1) ^ (diff >> 15)) as u16;
            last = value;
            for bit in 0..16 {
                dst[bit * groups + i / 8] |= (((code >> bit) & 1) as u8) << (i % 8);
            }
        }
    }
}

pub(super) fn apply(kind: u8, param: u8, bytes: &mut [u8], inverse: bool) -> Result<()> {
    match kind {
        X86 => branch::transform(bytes, inverse),
        SQLITE => {
            ensure!(
                (9..=16).contains(&param) && bytes.len() > 1usize << param,
                "Invalid SQLite stride"
            );
            pages(bytes, 1usize << param, inverse);
        }
        RASTER => {
            ensure!(
                param <= 1 && bytes.len() >= 16 + usize::from(param),
                "Invalid raster alignment"
            );
            raster(bytes, param.into(), inverse);
        }
        _ => bail!("Invalid filter"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_impossible_parameters_and_unknown_headers() {
        let mut bytes = [0; 1024];
        for (kind, param) in [
            (SQLITE, 8),
            (SQLITE, 10),
            (SQLITE, 255),
            (RASTER, 2),
            (RASTER, 255),
        ] {
            assert!(apply(kind, param, &mut bytes, true).is_err());
        }
        assert!(apply(RASTER, 1, &mut [0; 16], true).is_err());
        assert_eq!(Profile::detect(b"SQLite format 3\0\0\x03"), Profile::Other);
        assert_eq!(
            Profile::detect(b"SQLite format 3\0\0\x01"),
            Profile::Sqlite(16)
        );
        assert_eq!(
            Profile::detect(b"SQLite format 3\0\x10\0"),
            Profile::Sqlite(12)
        );
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].fill(255);
        assert_eq!(Profile::detect(&bytes), Profile::Other);
        bytes[60..64].copy_from_slice(&100u32.to_le_bytes());
        bytes[100..106].copy_from_slice(b"PE\0\0\x64\x86");
        assert_eq!(Profile::detect(&bytes), Profile::X86);
        bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
        bytes[18] = 62;
        assert_eq!(Profile::detect(&bytes), Profile::X86);
    }

    #[test]
    fn filters_reverse_unaligned_tails_and_wrapping_values() -> Result<()> {
        let mut source: Vec<_> = (0..=u16::MAX)
            .flat_map(|v| [v, !v].into_iter().flat_map(u16::to_le_bytes))
            .collect();
        source.push(13);
        for (kind, param) in [
            (RASTER, 0),
            (RASTER, 1),
            (SQLITE, 9),
            (SQLITE, 12),
            (SQLITE, 16),
            (X86, 0),
        ] {
            let mut data = source.clone();
            apply(kind, param, &mut data, false)?;
            apply(kind, param, &mut data, true)?;
            assert!(data == source);
        }
        Ok(())
    }
}
