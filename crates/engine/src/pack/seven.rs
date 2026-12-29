use super::*;
use crate::read::seven_error;
use sevenz_rust2::{
    ArchiveEntry, ArchiveWriter, SourceReader,
    encoder_options::{AesEncoderOptions, Lzma2Options},
};

const SOLID_BYTES: u64 = 32 << 20;
const SOLID_ENTRIES: usize = 256;

// Retain input order, including metadata-only entries. An oversized file
// streams alone and cannot share its block with the next file.
fn group_len(sizes: impl Iterator<Item = u64>) -> usize {
    let mut bytes = 0;
    let mut count = 0;
    for size in sizes.take(SOLID_ENTRIES) {
        if size > SOLID_BYTES - bytes {
            break;
        }
        bytes += size;
        count += 1;
    }
    count.max(1)
}

// The 7Z writer consumes these sequentially. Open just the current file
// and close it at EOF, even though the writer retains all readers for CRCs.
struct Input<'a> {
    source: &'a Source,
    index: usize,
    job: &'a Job,
    file: Option<Tracked<'a, File>>,
    remaining: u64,
}

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.file.is_none() {
            self.job.check()?;
            self.job
                .file_item(self.index, &self.source.entry.name, self.source.entry.size);
            if self.remaining == 0 {
                return Ok(0);
            }
            self.file = Some(Tracked(File::open(&self.source.path)?, self.job));
        }
        let n = self.file.as_mut().unwrap().read(buf)?;
        if n as u64 > self.remaining || (n == 0 && self.remaining != 0) {
            return Err(io::Error::other(format!(
                "Source size changed during compression: {}",
                self.source.path.display()
            )));
        }
        self.remaining -= n as u64;
        if n == 0 {
            self.file = None;
        }
        Ok(n)
    }
}

fn entry(source: &Source) -> ArchiveEntry {
    let mut entry = ArchiveEntry::from_path(&source.path, source.entry.name.clone());
    entry.is_directory = source.entry.dir;
    entry.has_stream = source.entry.size != 0;
    if let Some(mode) = source.mode {
        // As 7-Zip writes them on Unix, next to the DOS attributes.
        let (kind, dos) = if source.entry.dir {
            (0o040000, 0x10)
        } else {
            (0o100000, 0x20)
        };
        let read_only = u32::from(mode & 0o222 == 0);
        entry.has_windows_attributes = true;
        entry.windows_attributes = (kind | mode) << 16 | 0x8000 | dos | read_only;
    }
    if source.unpacked {
        entry.has_creation_date = false;
        entry.has_access_date = false;
    }
    entry
}

pub(super) fn write(out: impl Write + Seek, sources: &[Source], job: &Job) -> Result<()> {
    let mut archive = ArchiveWriter::new(out)?;
    let header = job.password().map(|password| {
        let mut aes = AesEncoderOptions::new(password.into());
        aes.num_cycles_power = 19;
        aes
    });
    let level = job.options.level_for(Seven)?;
    if header.is_none() {
        archive.set_content_methods(vec![Lzma2Options::from_level(level).into()]);
    }
    let mut at = 0;
    while at < sources.len() {
        job.check()?;
        let count = if job.options.preset == Preset::Small {
            group_len(sources[at..].iter().map(|s| s.entry.size))
        } else {
            1
        };
        let group = &sources[at..at + count];
        let streams = group.iter().filter(|s| s.entry.size > 0).count();
        if streams > 0
            && let Some(header) = &header
        {
            // Reuse the per-archive salt, but never the IV, for each
            // independent block and for the separately encrypted header.
            let mut aes = AesEncoderOptions::new(header.password.clone());
            aes.salt = header.salt;
            aes.num_cycles_power = header.num_cycles_power;
            archive.set_content_methods(vec![aes.into(), Lzma2Options::from_level(level).into()]);
        }
        let inputs = group.iter().enumerate().map(|(i, source)| Input {
            source,
            index: at + i,
            job,
            file: None,
            remaining: source.entry.size,
        });
        if streams > 1 {
            let entries = group.iter().map(entry).collect();
            let readers = inputs.map(SourceReader::new).collect();
            archive
                .push_archive_entries(entries, readers)
                .map_err(seven_error)?;
        } else {
            // A directory or zero-byte file gets no compressed stream.
            for input in inputs {
                job.check()?;
                let item = entry(input.source);
                if !item.has_stream {
                    job.item(input.index, &item.name);
                }
                archive
                    .push_archive_entry(item, (input.remaining > 0).then_some(input))
                    .map_err(seven_error)?;
            }
        }
        at += count;
    }
    job.check()?;
    job.phase("Writing archive", sources.len());
    if let Some(header) = header {
        archive.set_content_methods(vec![header.into(), Lzma2Options::from_level(level).into()]);
        archive.set_encrypt_header(true);
    }
    archive.finish()?;
    Ok(())
}

#[test]
fn solid_group_limits() {
    assert_eq!(group_len([1, SOLID_BYTES - 1, 1].into_iter()), 2);
    assert_eq!(group_len([1, SOLID_BYTES].into_iter()), 1);
    assert_eq!(group_len([u64::MAX, 1].into_iter()), 1);
    assert_eq!(group_len(std::iter::repeat(0)), SOLID_ENTRIES);
}
