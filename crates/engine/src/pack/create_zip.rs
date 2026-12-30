//! Creates ZIP archives. Small files and pieces of large ones are compressed on
//! all threads and written in the order of the list.
use super::{
    gzip::{PIECE, compress, workers},
    ordered::ordered,
    *,
};
use crc32fast::Hasher;
use qf_deflate::{Encoder, WINDOW};
use std::collections::VecDeque;

mod aes;
mod container;
use aes::Cipher;
use container::{Container, Head};

/// The Deflate level for a large file, or `None` if samples do not shrink. The
/// file is read from its start afterwards.
pub(super) fn zip_level(
    input: &mut (impl Read + Seek),
    size: u64,
    job: &Job,
) -> Result<Option<u32>> {
    const WIDTH: usize = 8 << 10;
    let level = job.options.level_for(Zip)?;
    if job.options.custom_level.is_some() || size <= PIECE as u64 {
        return Ok(Some(level));
    }
    // Media and random data are not worth the work.
    let mut sample = vec![0; 3 * WIDTH];
    let last = size - WIDTH as u64;
    for (part, at) in sample.chunks_mut(WIDTH).zip([0, last / 2, last]) {
        job.check()?;
        input.seek(SeekFrom::Start(at))?;
        input.read_exact(part)?;
    }
    input.rewind()?;
    let mut packed = Vec::new();
    Encoder::new(1).compress(&sample, 0, true, &mut packed);
    Ok((packed.len() < sample.len()).then_some(level))
}

/// The whole of a file, or the piece that starts here.
#[derive(Clone, Copy)]
enum Part {
    Whole,
    Piece { at: u64, deflate: bool },
}

struct Packed {
    data: Vec<u8>,
    deflated: bool,
    checksum: Hasher,
}

struct Worker {
    encoder: Encoder,
    /// Input, kept to use its memory again.
    data: Vec<u8>,
    /// The large file whose pieces this thread reads.
    file: Option<(usize, File)>,
}

impl Worker {
    /// Read data[start..end] of the file and compress it.
    fn pack(&mut self, i: usize, s: &Source, part: Part, job: &Job) -> Result<Packed> {
        job.check()?;
        let size = s.entry.size;
        let (at, deflate) = match part {
            Part::Whole => (0, true),
            Part::Piece { at, deflate } => (at, deflate),
        };
        if self.file.as_ref().is_none_or(|(open, _)| *open != i) {
            self.file = Some((i, open_source(&s.path)?));
        }
        let (_, file) = self.file.as_mut().unwrap();
        let end = size.min(at.saturating_add(PIECE as u64));
        let end = if matches!(part, Part::Whole) {
            size
        } else {
            end
        };
        // The bytes before a piece are its history. They count only once.
        let history = if deflate { at.min(WINDOW as u64) } else { 0 };
        self.data.clear();
        if at > 0 {
            file.seek(SeekFrom::Start(at - history))?;
            file.take(history).read_to_end(&mut self.data)?;
        }
        // One more byte shows that the file has grown.
        let more = end - at + u64::from(end == size);
        self.data.reserve_exact((history + more) as usize);
        Tracked(file, job).take(more).read_to_end(&mut self.data)?;
        ensure!(
            self.data.len() as u64 == history + end - at,
            "Source length changed: {}",
            s.entry.name
        );
        if matches!(part, Part::Whole) {
            self.file = None;
        }
        let history = history as usize;
        let mut checksum = Hasher::new();
        checksum.update(&self.data[history..]);
        let mut data = Vec::new();
        if deflate && size > 0 {
            data.reserve(self.data.len() / 2);
            let last = end == size;
            compress(&mut self.encoder, &self.data, history, last, &mut data, job)?;
            // Pieces of one file must all have the same form.
            if !matches!(part, Part::Whole) || data.len() < self.data.len() {
                return Ok(Packed {
                    data,
                    deflated: true,
                    checksum,
                });
            }
        }
        Ok(Packed {
            data: std::mem::take(&mut self.data),
            deflated: false,
            checksum,
        })
    }
}

pub(super) fn write_zip(
    out: impl Write + Seek,
    sources: &[Source],
    comment: &[u8],
    job: &Job,
) -> Result<()> {
    let password = job.password();
    ensure!(
        password.is_none() || sources.iter().any(|s| !s.entry.dir),
        "ZIP cannot encrypt folder names. Add a file or use 7Z."
    );
    let level = job.options.level_for(Zip)?;
    let files = || sources.iter().filter(|s| !s.entry.dir);
    let bytes: u64 = files().map(|s| s.entry.size).sum();
    let tasks = files().map(|s| s.entry.size.div_ceil(PIECE as u64).max(1) as usize);
    let threads = workers(job.options, level, tasks.sum(), bytes);
    job.phase("Archiving", sources.len());

    let worker = || Worker {
        encoder: Encoder::new(level),
        data: Vec::new(),
        file: None,
    };
    let work = |worker: &mut Worker, (i, part): (usize, Part)| -> Result<Ready> {
        let s = &sources[i];
        let mut head = Head::new(s)?;
        // A large file is active from its first piece until the last is written.
        if matches!(part, Part::Whole | Part::Piece { at: 0, .. }) {
            job.parallel_item(i, &s.entry.name);
        }
        if s.entry.dir {
            job.finished_item(i);
            return Ok(Ready::Whole(head, Vec::new()));
        }
        let mut packed = worker.pack(i, s, part, job).map_err(|e| named(e, s))?;
        if !matches!(part, Part::Whole) {
            return Ok(Ready::Piece(packed));
        }
        if let Some(password) = password {
            let (mut cipher, before) = Cipher::new(password)?;
            cipher.apply(&mut packed.data);
            let after = cipher.finish();
            packed.data = [&before[..], &packed.data, &after].concat();
            head.encrypted = true;
        }
        head.deflated = packed.deflated;
        head.checksum = packed.checksum.finalize();
        head.packed = packed.data.len() as u64;
        job.finished_item(i);
        Ok(Ready::Whole(head, packed.data))
    };
    ordered(threads, 2 * threads * PIECE, worker, work, |queue| {
        let mut writer = Writer {
            zip: Container::new(out),
            job,
            large: VecDeque::new(),
        };
        for (i, s) in sources.iter().enumerate() {
            job.check()?;
            let size = s.entry.size;
            let mut push = |part, weight, writer: &mut Writer<_>| -> Result<()> {
                queue.push((i, part), weight);
                while queue.is_full()
                    && let Some(entry) = queue.next()?
                {
                    writer.add(entry?)?;
                }
                Ok(())
            };
            if s.entry.dir || size <= PIECE as u64 {
                // Even an empty file needs some memory.
                push(Part::Whole, 4096 + size as usize, &mut writer)?;
                continue;
            }
            let mut file = open_source(&s.path)?;
            ensure!(
                file.metadata()?.len() == size,
                "Source length changed: {}",
                s.entry.name
            );
            let deflate = zip_level(&mut file, size, job)
                .map_err(|e| named(e, s))?
                .is_some();
            drop(file);
            writer.expect(i, s, deflate)?;
            for at in (0..size).step_by(PIECE) {
                push(Part::Piece { at, deflate }, PIECE, &mut writer)?;
            }
        }
        while let Some(entry) = queue.next()? {
            writer.add(entry?)?;
        }
        job.phase("Writing ZIP directory", sources.len());
        writer.zip.finish(comment)
    })
}

/// Say which file an error of the system belongs to.
fn named(error: anyhow::Error, s: &Source) -> anyhow::Error {
    if error.is::<io::Error>() && error.root_cause().to_string() != "Cancelled" {
        error.context(s.path.display().to_string())
    } else {
        error
    }
}

/// What comes back from the threads.
enum Ready {
    Whole(Head, Vec<u8>),
    Piece(Packed),
}

struct Writer<'a, W> {
    zip: Container<W>,
    job: &'a Job,
    /// Large files that are not complete, in the order of their pieces.
    large: VecDeque<Large<'a>>,
}

struct Large<'a> {
    i: usize,
    s: &'a Source,
    head: Head,
    cipher: Option<Cipher>,
    checksum: Hasher,
    /// Bytes that are still to come.
    left: u64,
}

impl<'a, W: Write + Seek> Writer<'a, W> {
    /// Expect the pieces of a large file.
    fn expect(&mut self, i: usize, s: &'a Source, deflated: bool) -> Result<()> {
        let mut head = Head::new(s)?;
        head.deflated = deflated;
        self.large.push_back(Large {
            i,
            s,
            head,
            cipher: None,
            checksum: Hasher::new(),
            left: s.entry.size,
        });
        Ok(())
    }

    fn add(&mut self, ready: Ready) -> Result<()> {
        self.job.check()?;
        let mut packed = match ready {
            Ready::Whole(mut head, data) => {
                self.zip.start(&mut head)?;
                self.zip.write(&data)?;
                self.zip.finish_entry(&head);
                return Ok(());
            }
            Ready::Piece(packed) => packed,
        };
        let file = self
            .large
            .front_mut()
            .context("Unexpected piece of a file")?;
        let head = &mut file.head;
        if file.left == head.size {
            if let Some(password) = self.job.password() {
                let (cipher, before) = Cipher::new(password)?;
                head.encrypted = true;
                self.zip.start(head)?;
                self.zip.write(&before)?;
                head.packed = before.len() as u64;
                file.cipher = Some(cipher);
            } else {
                self.zip.start(head)?;
            }
        }
        if let Some(cipher) = &mut file.cipher {
            cipher.apply(&mut packed.data);
        }
        self.zip.write(&packed.data)?;
        head.packed += packed.data.len() as u64;
        file.checksum.combine(&packed.checksum);
        file.left -= file.left.min(PIECE as u64);
        self.job.file_part(file.i, head.size - file.left, head.size);
        if file.left > 0 {
            return Ok(());
        }
        // The last piece: now the header can tell everything.
        let mut file = self.large.pop_front().unwrap();
        if let Some(cipher) = file.cipher {
            let after = cipher.finish();
            self.zip.write(&after)?;
            file.head.packed += after.len() as u64;
        }
        file.head.checksum = file.checksum.finalize();
        self.zip
            .complete(&file.head)
            .with_context(|| file.s.entry.name.clone())?;
        self.zip.finish_entry(&file.head);
        self.job.finished_item(file.i);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
