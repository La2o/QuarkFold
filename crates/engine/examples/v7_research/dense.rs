//! Revision 4 standalone Small records. No base, dictionary or history.
use super::*;
use quarkfold_engine::v7_lab::{self, FRAME};

pub(super) const MAGIC: &[u8; 8] = b"Q7LAB\r\n\x04";

pub(super) fn pack(src: &Path, dir: &Path) -> Result<NamedTempFile> {
    let mut input = File::open(src)?;
    let mut left = file_size(&input)?;
    let mut output = Candidate::new(dir, left, None, &[], MAGIC)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; left.min(FRAME as u64) as usize];
    while left > 0 {
        let n = left.min(FRAME as u64) as usize;
        let raw = &mut buffer[..n];
        input.read_exact(raw)?;
        hash.update(&*raw);
        let (kind, payload) = v7_lab::encode(raw)?;
        output.emit(&[kind])?;
        output.emit(&(n as u32).to_le_bytes())?;
        output.emit(&(payload.len() as u32).to_le_bytes())?;
        output.emit(&crc32fast::hash(raw).to_le_bytes())?;
        output.emit(&payload)?;
        left -= n as u64;
    }
    ensure!(input.read(&mut [0])? == 0, "Source grew while archiving");
    output.finish(&hash.finalize().into())
}

pub(super) fn unpack(mut input: Reader, out: &mut File) -> Result<()> {
    let mut left = u64::from_le_bytes(input.field()?);
    ensure!(left <= LIMIT, "Oversized archive");
    ensure!(
        input.field::<5>()? == [0; 5],
        "Unexpected base or dictionary"
    );
    let mut hash = Sha256::new();
    while left > 0 {
        let [kind] = input.field()?;
        let n = input.number()?;
        let packed = input.number()?;
        let crc = u32::from_le_bytes(input.field()?);
        ensure!(
            n as u64 == left.min(FRAME as u64) && (1..=n).contains(&packed),
            "Invalid frame"
        );
        let mut data = vec![0; packed];
        input.get(&mut data)?;
        let raw = v7_lab::decode(kind, data, n, crc)?;
        hash.update(&raw);
        out.write_all(&raw)?;
        left -= n as u64;
    }
    ensure!(
        input.finish()? == Hash::from(hash.finalize()),
        "Output digest mismatch"
    );
    Ok(())
}
