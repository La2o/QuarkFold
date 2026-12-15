//! Recovery for bounded revision 3 patches without history dependencies.
//! Schedule writes by the end offset of each requested base range. Nothing
//! leaves the private staging area until both files and all digests pass.
use super::*;
use quarkfold_engine::{Job, extract_v6_file_to};
use std::{
    io,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
};

// Bound random writes as well as the schedule. Larger outputs stay on
// sequential recovery, even for tiny patches containing many repeated spans.
const MAX_OUTPUT: u64 = 512 << 20;
const MAX_SPANS: usize = 16_384;
const MAX_PAYLOAD: usize = 8 << 20;

struct Span {
    end: u64,
    width: usize,
    dst: u64,
    len: usize,
    kind: u8,
    payload: Vec<u8>,
}

pub(super) struct Plan {
    spans: Vec<Span>,
    base_hash: Hash,
    output_hash: Hash,
    size: u64,
}

impl Plan {
    // None requests the existing seekable reader. A malformed plan returns
    // an error. No file data is written or decoded during this pass.
    pub(super) fn read(file: &File) -> Result<Option<Self>> {
        let mut input = Reader {
            stream: BufReader::new(file.try_clone()?),
            checksum: crc32fast::Hasher::new(),
        };
        if &input.field::<8>()? != INCREMENTAL {
            return Ok(None);
        }
        let size = u64::from_le_bytes(input.field()?);
        ensure!(
            size <= LIMIT && input.field::<1>()? == [1],
            "Invalid patch header"
        );
        if size > MAX_OUTPUT {
            return Ok(None);
        }
        let base_hash = input.field()?;
        if input.number()? != 0 {
            return Ok(None);
        }
        let mut spans = Vec::new();
        let (mut dst, mut stored, mut last) = (0, 0, 0);
        while dst < size {
            let [kind] = input.field()?;
            let len = input.number()?;
            let packed = input.number()?;
            let left = size - dst;
            ensure!(
                (1..=MAX).contains(&len)
                    && len as u64 <= left
                    && (len >= MIN || len as u64 == left),
                "Invalid output length"
            );
            stored += packed as u64;
            if kind == HISTORY || spans.len() == MAX_SPANS || stored > MAX_PAYLOAD as u64 {
                return Ok(None);
            }
            let mut payload = Vec::new();
            let (start, width) = if kind == BASE {
                ensure!(packed == 8, "Invalid offset length");
                (u64::from_le_bytes(input.field()?), len)
            } else {
                ensure!((1..=len).contains(&packed), "Invalid stored length");
                payload.resize(packed, 0);
                input.get(&mut payload)?;
                if kind == patch::TAG {
                    patch::span(&payload, len)?
                } else {
                    ensure!(
                        matches!(
                            kind,
                            0..=2 | filters::X86 | filters::SQLITE | filters::RASTER
                        ),
                        "Unexpected literal tag"
                    );
                    (last, 0)
                }
            };
            let end = start.checked_add(width as u64).context("Range overflow")?;
            ensure!(end <= LIMIT, "Invalid base range");
            last = end;
            spans.push(Span {
                end,
                width,
                dst,
                len,
                kind,
                payload,
            });
            dst += len as u64;
        }
        let output_hash = input.finish()?;
        spans.sort_unstable_by_key(|s| (s.end, s.dst));
        Ok(Some(Self {
            spans,
            base_hash,
            output_hash,
            size,
        }))
    }

    pub(super) fn restore(self, path: &Path, out: &mut File, mut job: Job) -> Result<()> {
        // Leave room for the bounded patch schedule and one rolling window.
        job.options.threads = job.options.threads.min(3);
        thread::scope(|scope| {
            let (send, input) = sync_channel::<Vec<u8>>(2);
            let (release, free) = sync_channel(2);
            // Two buffers circulate between the decoder and the digest worker.
            // Each queue can hold both, so errors cannot strand a blocked sender.
            for _ in 0..2 {
                release.send(Vec::with_capacity(HASH_BUFFER))?;
            }
            let worker = thread::Builder::new()
                .name("qfold-base-hash".into())
                .spawn_scoped(scope, move || {
                    let mut digest = Sha256::new();
                    for mut block in input {
                        digest.update(&block);
                        block.clear();
                        if release.send(block).is_err() {
                            break;
                        }
                    }
                    Hash::from(digest.finalize())
                })?;
            self.apply(path, out, &job, DigestQueue { send, free, worker })
        })
    }

    fn apply(self, path: &Path, out: &mut File, job: &Job, base: DigestQueue<'_>) -> Result<()> {
        let mut sink = Sink {
            needed: self.spans.last().map_or(0, |s| s.end),
            spans: self.spans.into_iter().peekable(),
            job,
            out,
            decoder: Decoder::new(&[])?,
            window: Vec::new(),
            seen: 0,
            base,
            target: Sha256::new(),
            prefix: 0,
            cursor: 0,
        };
        extract_v6_file_to(path, &mut sink, job)?;
        ensure!(
            sink.base.finish()? == self.base_hash,
            "Base digest mismatch"
        );
        ensure!(
            sink.spans.peek().is_none() && sink.out.metadata()?.len() == self.size,
            "Incomplete output"
        );
        // Already hashed any contiguous prefix as it was written. Out-of-order
        // writes need one final sequential read of the remainder.
        if sink.prefix < self.size {
            sink.out.seek(SeekFrom::Start(sink.prefix))?;
            let mut remaining = self.size - sink.prefix;
            sink.window.resize(MAX, 0);
            while remaining > 0 {
                let n = remaining.min(MAX as u64) as usize;
                sink.out.read_exact(&mut sink.window[..n])?;
                sink.target.update(&sink.window[..n]);
                remaining -= n as u64;
            }
        }
        ensure!(
            Hash::from(sink.target.finalize()) == self.output_hash,
            "Output digest mismatch"
        );
        Ok(())
    }
}

const HASH_BUFFER: usize = 256 << 10;

struct DigestQueue<'a> {
    send: SyncSender<Vec<u8>>,
    free: Receiver<Vec<u8>>,
    worker: thread::ScopedJoinHandle<'a, Hash>,
}

impl DigestQueue<'_> {
    fn update(&self, bytes: &[u8]) -> Result<()> {
        for chunk in bytes.chunks(HASH_BUFFER) {
            let mut buffer = self.free.recv()?;
            buffer.extend_from_slice(chunk);
            self.send.send(buffer)?;
        }
        Ok(())
    }

    fn finish(self) -> Result<Hash> {
        drop(self.send);
        self.worker
            .join()
            .map_err(|_| anyhow::anyhow!("Base checksum worker stopped"))
    }
}

struct Sink<'a> {
    needed: u64,
    spans: std::iter::Peekable<std::vec::IntoIter<Span>>,
    job: &'a Job,
    out: &'a mut File,
    decoder: Decoder,
    window: Vec<u8>,
    seen: u64,
    base: DigestQueue<'a>,
    target: Sha256,
    prefix: u64,
    cursor: u64,
}

impl Sink<'_> {
    fn push(&mut self, bytes: &[u8]) -> Result<()> {
        if self.seen == 0 {
            let size = self.job.total.load(std::sync::atomic::Ordering::Relaxed);
            ensure!(self.needed <= size, "Reference beyond base");
        }
        self.base.update(bytes)?;
        self.seen += bytes.len() as u64;
        self.window.extend_from_slice(bytes);
        while self.spans.peek().is_some_and(|s| s.end <= self.seen) {
            let s = self.spans.next().unwrap();
            let end = self
                .window
                .len()
                .checked_sub((self.seen - s.end) as usize)
                .context("Expired base range")?;
            let start = end.checked_sub(s.width).context("Base window underflow")?;
            let dict = &self.window[start..end];
            let decoded;
            let chunk = if s.kind == BASE {
                dict
            } else {
                decoded = if s.kind == patch::TAG {
                    patch::apply(dict, &s.payload, s.len)?
                } else {
                    self.decoder.decode(s.kind, s.payload, s.len)?
                };
                &decoded[..]
            };
            if s.dst != self.cursor {
                self.out.seek(SeekFrom::Start(s.dst))?;
            }
            self.out.write_all(chunk)?;
            self.cursor = s.dst + s.len as u64;
            if self.prefix == s.dst {
                self.target.update(chunk);
                self.prefix = self.cursor;
            }
        }
        // All pending ranges end later and span at most MAX bytes.
        if self.window.len() >= 2 * MAX {
            let cut = self.window.len() - MAX;
            self.window.copy_within(cut.., 0);
            self.window.truncate(MAX);
        }
        Ok(())
    }
}

impl Write for Sink<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.push(bytes).map_err(io::Error::other)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.push(&[]).map_err(io::Error::other)?;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn raw_patch(dir: &Path, base: &[u8], offsets: &[usize]) -> Result<NamedTempFile> {
        let mut candidate = Candidate::new(
            dir,
            (offsets.len() * MAX) as u64,
            Some(Sha256::digest(base).into()),
            &[],
            INCREMENTAL,
        )?;
        let mut digest = Sha256::new();
        for &start in offsets {
            digest.update(&base[start..start + MAX]);
            candidate.record(
                MAX,
                &Record {
                    kind: BASE,
                    payload: (start as u64).to_le_bytes().to_vec(),
                },
            )?;
        }
        candidate.finish(&digest.finalize().into())
    }

    #[test]
    fn scheduled_reads_cover_overlaps_repeats_and_backward_seeks() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let base = (0..(6 * MAX + 13))
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>();
        let raw = dir.join("raw");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        let offsets = [5 * MAX + 13, 0, 2 * MAX - 1, MAX + 7, 0, 23, MAX + 7];
        let patch = raw_patch(dir, &base, &offsets)?;
        let plan = Plan::read(&patch.reopen()?)?.context("Schedule required")?;
        let mut out = tempfile::tempfile_in(dir)?;
        plan.restore(&arc, &mut out, Job::default())?;
        out.rewind()?;
        let mut piece = vec![0; MAX];
        for pos in offsets {
            out.read_exact(&mut piece)?;
            assert!(piece == base[pos..pos + MAX]);
        }
        Ok(())
    }

    #[test]
    fn checksum_worker_finishes_on_empty_and_aborted_base() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        for len in [0, 3 * HASH_BUFFER + 11] {
            let bytes = vec![37; len];
            let raw = dir.join(format!("input-{len}"));
            fs::write(&raw, &bytes)?;
            let arc = raw.with_extension("qfold");
            quarkfold_engine::create(&arc, &[raw], &Job::default())?;
            // No referenced spans. Verify the whole base, including its tail.
            let patch = raw_patch(dir, &bytes, &[])?;
            let mut out = tempfile::tempfile_in(dir)?;
            let plan = || Plan::read(&patch.reopen()?)?.context("Expected streaming plan");
            plan()?.restore(&arc, &mut out, Job::default())?;
            assert_eq!(out.metadata()?.len(), 0);
            let mut wrong = plan()?;
            wrong.base_hash[0] ^= 1;
            assert!(wrong.restore(&arc, &mut out, Job::default()).is_err());
            // A failed open must drop the queue before joining the worker.
            assert!(
                plan()?
                    .restore(&dir.join("missing"), &mut out, Job::default())
                    .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn bad_schedule_and_late_digest_errors_leave_no_output() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let base = vec![1; MAX + 1];
        let raw = dir.join("raw");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        let patch = dir.join("test.q7lab");
        let out = dir.join("out");
        let good = fs::read(raw_patch(dir, &base, &[1, 0])?.path())?;
        fs::write(&patch, &good)?;
        let count = fs::read_dir(dir)?.count();
        for i in [17, 53, 54, 58, 62, 69, good.len() - 36, good.len() - 4] {
            let mut data = good.clone();
            data[i] ^= 0xff;
            let crc = data.len() - 4;
            if i < crc {
                let hash = crc32fast::hash(&data[..crc]);
                data[crc..].copy_from_slice(&hash.to_le_bytes());
            }
            fs::write(&patch, data)?;
            assert!(retain::recover(&patch, &out, Some(&arc)).is_err());
            assert!(!out.exists());
            assert_eq!(fs::read_dir(dir)?.count(), count);
        }
        fs::write(&patch, &good)?;
        let mut data = fs::read(&arc)?;
        let trailer = data.len() - 56;
        let index = u64::from_le_bytes(data[trailer..trailer + 8].try_into()?) as usize;
        data[trailer - index - 1] ^= 1;
        fs::write(&arc, data)?;
        assert!(retain::recover(&patch, &out, Some(&arc)).is_err());
        assert!(!out.exists());
        assert_eq!(fs::read_dir(dir)?.count(), count);
        Ok(())
    }

    #[test]
    fn history_falls_back_to_verified_seekable_base() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let raw = dir.join("raw");
        fs::write(&raw, [])?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        let mut candidate = Candidate::new(
            dir,
            2 * MIN as u64,
            Some(Sha256::digest([]).into()),
            &[],
            INCREMENTAL,
        )?;
        candidate.record(
            MIN,
            &Record {
                kind: 0,
                payload: vec![77; MIN],
            },
        )?;
        candidate.record(
            MIN,
            &Record {
                kind: HISTORY,
                payload: vec![0; 8],
            },
        )?;
        let expected = vec![77; 2 * MIN];
        let patch = dir.join("test.q7lab");
        candidate
            .finish(&Sha256::digest(&expected).into())?
            .persist_noclobber(&patch)?;
        assert!(Plan::read(&File::open(&patch)?)?.is_none());
        let out = dir.join("out");
        retain::recover(&patch, &out, Some(&arc))?;
        assert!(fs::read(out)? == expected);
        Ok(())
    }
}
