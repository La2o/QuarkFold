//! QFold v4 partial copies. Only regular files already visited can be sources.
use super::*;
use io::{Seek, SeekFrom};

pub(super) type Originals = std::collections::HashMap<u64, Original>;

pub(super) struct Original {
    pub size: u64,
    pub clean: Option<Box<str>>,
}

impl Original {
    pub(super) fn open(&self, base: &Path) -> Result<File> {
        let path = base.join(self.clean.as_deref().context("Missing QFold source")?);
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() == self.size,
            "Invalid staged QFold source"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                meta.file_attributes() & 0x400 == 0,
                "Invalid staged reparse point"
            );
        }
        Ok(File::open(path)?)
    }
}

pub(super) fn read_u64(input: &mut impl Read) -> io::Result<u64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

// A Target also checks cancellation, bounds and progress. Keep those checks
// on every write while reading contiguous staged ranges in larger pieces.
pub(super) fn copy_range(file: &mut File, mut len: u64, to: &mut Target) -> Result<()> {
    if len <= 16 << 10 {
        ensure!(
            io::copy(&mut file.take(len), to)? == len,
            "Truncated staged QFold source"
        );
        return Ok(());
    }
    let mut buf = vec![0; len.min(256 << 10) as usize];
    while len != 0 {
        let n = len.min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..n])
            .context("Truncated staged QFold source")?;
        to.write_all(&buf[..n])?;
        len -= n as u64;
    }
    Ok(())
}

pub(super) fn restore(
    input: io::Take<impl Read>,
    originals: &Originals,
    stage: Option<&Path>,
    to: &mut Target,
) -> Result<()> {
    // Adjacent copy operations often use the same file. Keep at most one open.
    let mut cached: Option<(u64, File)> = None;
    process(input, to, |index, offset, len, to| {
        let source = originals.get(&index).context("Invalid QFold copy target")?;
        ensure!(
            offset
                .checked_add(len)
                .is_some_and(|end| end <= source.size),
            "Invalid QFold copy range"
        );
        if let Some(base) = stage {
            if cached.as_ref().is_none_or(|(id, _)| *id != index) {
                cached = Some((index, source.open(base)?));
            }
            let (_, file) = cached.as_mut().context("Missing staged QFold source")?;
            file.seek(SeekFrom::Start(offset))?;
            copy_range(file, len, to)?;
        } else {
            to.job.done.fetch_add(len, Relaxed);
            to.remaining -= len;
        }
        Ok(())
    })
}

pub(super) fn process(
    mut input: io::Take<impl Read>,
    to: &mut Target,
    mut copy: impl FnMut(u64, u64, u64, &mut Target) -> Result<()>,
) -> Result<()> {
    let mut operations = 0;
    let mut has_copy = false;
    while to.remaining > 0 {
        to.job.check()?;
        operations += 1;
        ensure!(operations <= 1_000_000, "Too many QFold recipe operations");
        let mut tag = [0];
        let mut length = [0; 4];
        input.read_exact(&mut tag)?;
        input.read_exact(&mut length)?;
        let len = u64::from(u32::from_le_bytes(length));
        ensure!(
            len > 0 && len <= to.remaining,
            "Invalid QFold operation length"
        );
        match tag[0] {
            0 => {
                ensure!(len <= input.limit(), "Truncated QFold literal");
                let copied = io::copy(&mut input.by_ref().take(len), to)?;
                ensure!(copied == len, "Truncated QFold literal");
            }
            1 => {
                let index = read_u64(&mut input)?;
                let offset = read_u64(&mut input)?;
                ensure!(len >= 16 << 10, "Invalid QFold copy length");
                copy(index, offset, len, to)?;
                has_copy = true;
            }
            _ => anyhow::bail!("Unknown QFold recipe operation"),
        }
    }
    ensure!(
        has_copy && input.limit() == 0,
        "Invalid QFold recipe payload"
    );
    Ok(())
}
