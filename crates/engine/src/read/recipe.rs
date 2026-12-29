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
        open_source(base, self.clean.as_deref(), self.size)
    }
}

fn open_source(base: &Path, clean: Option<&str>, size: u64) -> Result<File> {
    let path = base.join(clean.context("Missing QFold source")?);
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() == size,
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

pub(super) fn read_u64(input: &mut impl Read) -> io::Result<u64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

// A Target also checks cancellation, bounds and progress. Keep those checks
// on every write while reading contiguous staged ranges in larger pieces.
pub(super) fn copy_range(file: &mut File, len: u64, to: &mut Target) -> Result<()> {
    copy_with_buffer(file, len, to, &mut Vec::new())
}

fn copy_with_buffer(
    file: &mut File,
    mut len: u64,
    to: &mut Target,
    buf: &mut Vec<u8>,
) -> Result<()> {
    if len <= 16 << 10 {
        ensure!(
            io::copy(&mut file.take(len), to)? == len,
            "Truncated staged QFold source"
        );
        return Ok(());
    }
    // A large recipe may alternate literals and many short copy ranges.
    // Grow at most once to each size bucket and keep at most 256 KiB.
    let size = len.min(256 << 10) as usize;
    if buf.len() < size {
        buf.resize(size.next_power_of_two(), 0);
    }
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
    restore_with(input, stage, to, copy_literal, |index| {
        let source = originals.get(&index)?;
        Some((source.size, source.clean.as_deref()))
    })
}

// Streaming formats keep a source map. Indexed readers can instead borrow
// the original names and sizes from the validated prefix of the directory.
pub(super) fn restore_with<'a, R: Read>(
    input: io::Take<R>,
    stage: Option<&Path>,
    to: &mut Target,
    literal: impl Fn(&mut R, u64, &mut Target) -> Result<()>,
    lookup: impl Fn(u64) -> Option<(u64, Option<&'a str>)>,
) -> Result<()> {
    // Adjacent copy operations often use the same file. Keep at most one open.
    let mut cached: Option<(u64, File, u64)> = None;
    let mut scratch = Vec::new();
    process(input, to, literal, |index, offset, len, to| {
        let (size, clean) = lookup(index).context("Invalid QFold copy target")?;
        ensure!(
            offset.checked_add(len).is_some_and(|end| end <= size),
            "Invalid QFold copy range"
        );
        if let Some(base) = stage {
            if cached.as_ref().is_none_or(|(id, _, _)| *id != index) {
                cached = Some((index, open_source(base, clean, size)?, 0));
            }
            let (_, file, cursor) = cached.as_mut().context("Missing staged QFold source")?;
            if offset != *cursor {
                file.seek(SeekFrom::Start(offset))?;
            }
            copy_with_buffer(file, len, to, &mut scratch)?;
            *cursor = offset + len; // checked against the original above
        } else {
            to.job.done.fetch_add(len, Relaxed);
            to.remaining -= len;
        }
        Ok(())
    })
}

pub(super) fn copy_literal(input: &mut impl Read, len: u64, to: &mut Target) -> Result<()> {
    let copied = io::copy(&mut input.take(len), to)?;
    ensure!(copied == len, "Truncated QFold literal");
    Ok(())
}

pub(super) fn process<R: Read>(
    mut input: io::Take<R>,
    to: &mut Target,
    literal: impl Fn(&mut R, u64, &mut Target) -> Result<()>,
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
                // The indexed decoder can write verified slices directly.
                // Bound the transfer before borrowing the inner reader and
                // charge exactly the bytes consumed to this recipe.
                let left = input
                    .limit()
                    .checked_sub(len)
                    .context("Truncated QFold literal")?;
                literal(input.get_mut(), len, to)?;
                input.set_limit(left);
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

#[test]
fn alternating_ranges_use_the_correct_source_position() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut originals = Originals::new();
    let mut inputs = Vec::new();
    for i in 0..2u64 {
        let name = format!("file-{i}");
        let bytes = (0..400_000)
            .map(|n| ((n * 13 + i) % 251) as u8)
            .collect::<Vec<_>>();
        fs::write(root.path().join(&name), &bytes)?;
        originals.insert(
            i,
            Original {
                size: bytes.len() as u64,
                clean: Some(name.into()),
            },
        );
        inputs.push(bytes);
    }
    let mut recipe = Vec::new();
    let mut expected = Vec::new();
    // Sequential, skipped, backward and switched sources, with both sides
    // of the small-copy cutoff and a range larger than the reusable buffer.
    for (i, offset, length) in [
        (0usize, 0usize, 16384usize),
        (0, 16384, 32769),
        (0, 80000, 310000),
        (0, 100, 17000),
        (1, 17100, 20000),
        (1, 37100, 65536),
    ] {
        recipe.push(1);
        recipe.extend((length as u32).to_le_bytes());
        recipe.extend((i as u64).to_le_bytes());
        recipe.extend((offset as u64).to_le_bytes());
        expected.extend_from_slice(&inputs[i][offset..offset + length]);
    }
    let dest = root.path().join("result");
    let job = Job::default();
    let mut target = Target {
        file: Some(BufWriter::new(File::create_new(&dest)?)),
        memory: None,
        receiver: None,
        remaining: expected.len() as u64,
        job: &job,
    };
    restore(
        recipe.as_slice().take(recipe.len() as u64),
        &originals,
        Some(root.path()),
        &mut target,
    )?;
    target.flush()?;
    assert_eq!(target.remaining, 0);
    assert_eq!(fs::read(dest)?, expected);
    Ok(())
}
