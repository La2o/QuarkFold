//! GZ with our own Deflate, which works on several pieces at once.
use super::{
    ordered::{Queue, ordered},
    *,
};
use crc32fast::Hasher;
use qf_deflate::{Encoder, WINDOW};

/// Longer input is cut into pieces of this size, each compressed by one
/// thread. It never depends on their number, so the bytes do not either.
pub(super) const PIECE: usize = 2 << 20;

/// Threads for this level: no more than there is work for, and fewer if the
/// memory target asks for it.
pub(super) fn workers(options: Options, level: u32, tasks: usize, bytes: u64) -> usize {
    // An encoder, two pieces that wait and their results.
    let per_worker = if level <= 3 { 16 } else { 40 };
    let affordable = match options.memory_mib {
        0 => usize::MAX,
        memory => (memory.saturating_sub(16) / per_worker).max(1),
    };
    let useful = usize::try_from(1 + bytes / (128 << 10)).unwrap_or(usize::MAX);
    options.threads.min(affordable).min(tasks).min(useful)
}

/// Compress data[start..], but end with an error soon after a cancel. Waits
/// while the job is paused.
pub(super) fn compress(
    encoder: &mut Encoder,
    data: &[u8],
    start: usize,
    last: bool,
    out: &mut Vec<u8>,
    job: &Job,
) -> io::Result<()> {
    let mut state = Ok(());
    encoder.compress_while(data, start, last, out, &mut || {
        state = job.check();
        state.is_ok()
    });
    state
}

/// Bytes to compress, after up to `WINDOW` bytes that came before them.
struct Piece {
    data: Vec<u8>,
    start: usize,
    last: bool,
}

struct Packed {
    data: Vec<u8>,
    checksum: Hasher,
}

/// Write one GZ member with everything that `fill` writes, about `bytes`.
pub(super) fn write(
    out: &mut dyn Write,
    level: u32,
    job: &Job,
    bytes: u64,
    fill: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    // No name and no time. Two codes stand for the best and the fastest level.
    let speed = match level {
        9.. => 2,
        0..=1 => 4,
        _ => 0,
    };
    out.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, speed, 255])?;
    let tasks = usize::try_from(bytes.div_ceil(PIECE as u64)).unwrap_or(usize::MAX);
    let threads = workers(job.options, level, tasks, bytes);
    let work = |encoder: &mut Encoder, piece: Piece| {
        let mut data = Vec::with_capacity(piece.data.len() / 2);
        compress(
            encoder,
            &piece.data,
            piece.start,
            piece.last,
            &mut data,
            job,
        )?;
        let mut checksum = Hasher::new();
        checksum.update(&piece.data[piece.start..]);
        Ok(Packed { data, checksum })
    };
    ordered(
        threads,
        2 * threads * PIECE,
        || Encoder::new(level),
        work,
        |queue| {
            let mut pieces = Pieces {
                queue,
                out,
                data: Vec::new(),
                start: 0,
                checksum: Hasher::new(),
                size: 0,
            };
            fill(&mut pieces)?;
            pieces.finish()
        },
    )
}

/// Cuts what is written into pieces and writes their results in order.
struct Pieces<'a, 'b> {
    queue: &'a mut Queue<'b, Piece, io::Result<Packed>>,
    out: &'a mut dyn Write,
    /// The next piece with what came before it.
    data: Vec<u8>,
    start: usize,
    checksum: Hasher,
    size: u64,
}

impl Pieces<'_, '_> {
    fn push(&mut self, last: bool) -> Result<()> {
        let history = if last { 0 } else { self.data.len().min(WINDOW) };
        let mut next = Vec::with_capacity(if last { 0 } else { WINDOW + PIECE });
        next.extend_from_slice(&self.data[self.data.len() - history..]);
        let data = std::mem::replace(&mut self.data, next);
        let start = std::mem::replace(&mut self.start, history);
        self.size += (data.len() - start) as u64;
        self.queue.push(Piece { data, start, last }, PIECE);
        while self.queue.is_full() && self.write_next()? {}
        Ok(())
    }

    /// Write the oldest piece. False if there is none.
    fn write_next(&mut self) -> Result<bool> {
        let Some(packed) = self.queue.next()? else {
            return Ok(false);
        };
        let packed = packed?;
        self.checksum.combine(&packed.checksum);
        self.out.write_all(&packed.data)?;
        Ok(true)
    }

    fn finish(mut self) -> Result<()> {
        self.push(true)?;
        while self.write_next()? {}
        self.out
            .write_all(&self.checksum.finalize().to_le_bytes())?;
        // The size counts modulo 4 GiB.
        self.out.write_all(&(self.size as u32).to_le_bytes())?;
        Ok(())
    }
}

impl Write for Pieces<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Only when more follows, a full piece is not the last one.
        if self.data.len() == self.start + PIECE && !bytes.is_empty() {
            self.push(false).map_err(io::Error::other)?;
        }
        let n = bytes.len().min(self.start + PIECE - self.data.len());
        self.data.extend_from_slice(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::MultiGzDecoder;

    fn job(threads: usize) -> Job {
        let mut job = Job::default();
        job.options.threads = threads;
        job
    }

    #[test]
    fn a_cancel_does_not_wait_for_the_end_of_a_piece() {
        let data: Vec<u8> = (0..PIECE).map(|i| (i * i % 251) as u8).collect();
        for threads in [1, 4] {
            let job = job(threads);
            // Only the encoder checks here, and this is not the first time.
            job.checks.store(4, Relaxed);
            let error = write(&mut Vec::new(), 9, &job, 100, |w| Ok(w.write_all(&data)?));
            assert_eq!(error.unwrap_err().root_cause().to_string(), "Cancelled");
        }
    }

    #[test]
    fn pieces_make_one_member_for_any_number_of_threads() -> Result<()> {
        let line = |i: usize| format!("{} line {}\n", i * i % 9973, i % 177).into_bytes();
        let text: Vec<u8> = (0..500_000).flat_map(line).collect();
        assert!(text.len() > 3 * PIECE);
        for (level, size) in [
            (1, text.len()),
            (6, text.len()),
            (6, PIECE),
            (6, PIECE + 1),
            (6, 0),
        ] {
            let data = &text[..size];
            let pack = |threads, step| -> Result<Vec<u8>> {
                let mut out = Vec::new();
                write(&mut out, level, &job(threads), size as u64, |w| {
                    data.chunks(step).try_for_each(|c| w.write_all(c))?;
                    Ok(())
                })?;
                Ok(out)
            };
            let packed = pack(1, 1000)?;
            assert!(packed == pack(3, 70_001)? && packed == pack(8, 5 << 20)?);
            let mut decoder = flate2::read::GzDecoder::new(&packed[..]);
            let mut restored = Vec::new();
            decoder.read_to_end(&mut restored)?;
            // One member that ends with the file.
            assert!(restored == data && decoder.into_inner().is_empty());
            restored.clear();
            MultiGzDecoder::new(&packed[..]).read_to_end(&mut restored)?;
            assert!(restored == data);
        }
        Ok(())
    }

    #[test]
    fn an_error_of_the_source_or_the_target_ends_all_threads() {
        struct Full(usize);
        impl Write for Full {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0 = self
                    .0
                    .checked_sub(data.len())
                    .ok_or_else(|| io::Error::other("full"))?;
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        for threads in [1, 4] {
            let run = |room, bad| {
                write(&mut Full(room), 1, &job(threads), 40 << 20, |w| {
                    for i in 0..20 {
                        ensure!(i != bad, "source");
                        w.write_all(&vec![i as u8; PIECE])?;
                    }
                    Ok(())
                })
                .unwrap_err()
            };
            assert!(format!("{:#}", run(20_000, 99)).contains("full"));
            assert_eq!(run(1 << 20, 9).to_string(), "source");
        }
    }

    #[test]
    fn the_memory_target_and_little_work_reduce_the_threads() {
        let mut o = Options {
            threads: 8,
            ..Options::default()
        };
        assert_eq!(workers(o, 6, 100, 1 << 30), 8);
        assert_eq!(workers(o, 6, 3, 1 << 30), 3);
        assert_eq!(workers(o, 6, 100, 200 << 10), 2);
        o.memory_mib = 100;
        assert_eq!(workers(o, 6, 100, 1 << 30), 2);
        assert_eq!(workers(o, 1, 100, 1 << 30), 5);
        o.memory_mib = 1;
        assert_eq!(workers(o, 1, 100, 1 << 30), 1);
    }
}
