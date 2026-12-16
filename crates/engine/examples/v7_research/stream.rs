//! Recovery for bounded revision 3 patches without history dependencies.
//! Keep destination order where bounded history can satisfy all requests. Nothing
//! leaves the private staging area until both files and all digests pass.
use super::*;
use quarkfold_engine::{Job, extract_v6_file_to};
use std::{
    collections::BTreeMap,
    io,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
};

// Bound random writes as well as the schedule. Larger outputs stay on
// sequential recovery, even for tiny patches containing many repeated spans.
const MAX_OUTPUT: u64 = 512 << 20;
const MAX_SPANS: usize = 16_384;
const MAX_PAYLOAD: usize = 8 << 20;
const MAX_PENDING: usize = MAX;

struct Span {
    end: u64,
    width: usize,
    keep_from: u64,
    dst: u64,
    ready: u64,
    len: usize,
    kind: u8,
    payload: Vec<u8>,
}

pub(super) struct Plan {
    spans: Vec<Span>,
    needed: u64,
    scatter: bool,
    base_hash: Hash,
    output_hash: Hash,
    size: u64,
}

// Simulate the output cursor before deciding whether random writes are
// necessary. Parsing assigned each span exactly one disjoint destination.
fn fits_pending(spans: &[Span]) -> bool {
    let mut queue = BTreeMap::new();
    let (mut next, mut held) = (0, 0);
    for span in spans {
        if span.dst == next {
            next += span.len as u64;
            while let Some(n) = queue.remove(&next) {
                held -= n;
                next += n as u64;
            }
        } else {
            held += span.len;
            if held > MAX_PENDING {
                return false;
            }
            queue.insert(span.dst, span.len);
        }
    }
    queue.is_empty()
}

// A short tail moved to the front delays hashing everything behind it.
// Read that range from raw frame bodies without trusting the hints. The
// normal v6 decoder must still verify every byte, including this copy.
struct Ahead {
    start: u64,
    prefix: u64,
    bytes: Vec<u8>,
}

impl Ahead {
    fn raw(path: &Path, start: u64, end: u64, prefix: u64) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut magic = [0; 8];
        file.read_exact(&mut magic).ok()?;
        if magic != *b"QFAR\r\n\x1a\x06" {
            return None;
        }
        let mut bytes = vec![0; (end - start) as usize];
        let mut at = 0;
        // A short, bounded probe. Unsupported layouts use scatter as usual.
        for _ in 0..256 {
            let mut header = [0; 13];
            file.read_exact(&mut header).ok()?;
            let raw = u32::from_le_bytes(header[1..5].try_into().ok()?) as u64;
            let packed = u32::from_le_bytes(header[5..9].try_into().ok()?) as u64;
            if !(1..=4 << 20).contains(&raw) || !(1..=raw).contains(&packed) {
                return None;
            }
            let next = at + raw;
            if next <= start {
                file.seek_relative(packed as i64).ok()?;
            } else {
                if header[0] & 0x7f != 0 || packed != raw {
                    return None;
                }
                let left = start.max(at);
                let right = end.min(next);
                file.seek_relative((left - at) as i64).ok()?;
                file.read_exact(&mut bytes[(left - start) as usize..(right - start) as usize])
                    .ok()?;
                if right == end {
                    return Some(Self {
                        start,
                        prefix,
                        bytes,
                    });
                }
            }
            at = next;
        }
        None
    }

    fn check(&self, at: u64, bytes: &[u8]) -> Result<()> {
        let left = self.start.max(at);
        let right = (self.start + self.bytes.len() as u64).min(at + bytes.len() as u64);
        if left < right {
            ensure!(
                self.bytes[(left - self.start) as usize..(right - self.start) as usize]
                    == bytes[(left - at) as usize..(right - at) as usize],
                "Read-ahead differs from decoded base"
            );
        }
        Ok(())
    }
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
        input.check_records(size, true, 0)?;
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
                keep_from: 0,
                dst,
                ready: 0,
                len,
                kind,
                payload,
            });
            dst += len as u64;
        }
        let output_hash = input.finish()?;
        // Ordering by the last required base byte always needs at most
        // MAX bytes of history. Briefly hold early results if they fit a
        // one-block queue, even when their base offsets are far apart.
        spans.sort_unstable_by_key(|s| (s.end, s.dst));
        let needed = spans.last().map_or(0, |s| s.end);
        // The earliest byte required by any remaining dictionary lets us
        // release completed ranges without copying a full MAX-byte window.
        let mut keep_from = needed;
        for span in spans.iter_mut().rev() {
            keep_from = keep_from.min(span.end - span.width as u64);
            span.keep_from = keep_from;
        }
        let scatter = !fits_pending(&spans);
        if scatter {
            // Every destination byte belongs to exactly one span. After a
            // write, the smallest remaining destination marks the end of
            // the completed prefix, even for repeated base references.
            let mut ready = size;
            for span in spans.iter_mut().rev() {
                span.ready = ready;
                ready = ready.min(span.dst);
            }
        }
        Ok(Some(Self {
            spans,
            needed,
            scatter,
            base_hash,
            output_hash,
            size,
        }))
    }

    // Detect exactly two ascending destination runs, with the short run
    // last. Only switch if the whole permutation can be written in order.
    fn ahead(&mut self, path: &Path) -> Option<Ahead> {
        if !self.scatter || self.size < 8 << 20 {
            return None;
        }
        let prefix = self.spans.first()?.dst;
        if prefix == 0 || prefix > self.size / 4 {
            return None;
        }
        let cut = self.spans.iter().position(|s| s.dst == 0)?;
        let (late, early) = self.spans.split_at(cut);
        if !late.is_sorted_by_key(|s| s.dst)
            || !early.is_sorted_by_key(|s| s.dst)
            || early.last()?.dst >= prefix
        {
            return None;
        }
        let start = early.iter().map(|s| s.end - s.width as u64).min()?;
        let bytes = self.needed - start;
        if bytes == 0 || bytes > (8 << 20).min(self.size / 4) {
            return None;
        }
        let ahead = Ahead::raw(path, start, self.needed, prefix)?;
        self.spans.rotate_left(cut);
        for span in &mut self.spans {
            span.ready = span.dst + span.len as u64;
        }
        Some(ahead)
    }

    pub(super) fn restore(self, path: &Path, out: &mut File, mut job: Job) -> Result<u64> {
        // Two base workers keep decoding overlapped with verification
        // without reserving another pair of frame buffers.
        job.options.threads = job.options.threads.min(2);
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
            // Only the worker touches this file position until it is joined.
            // Overlap output hashing and writes on larger ordered recoveries.
            let staged = if self.scatter || self.size >= 2 << 20 {
                Some(Writes::new(scope, out.try_clone()?)?)
            } else {
                None
            };
            self.apply(path, out, &job, DigestQueue { send, free, worker }, staged)
        })
    }

    fn apply<'a>(
        mut self,
        path: &Path,
        out: &mut File,
        job: &Job,
        base: DigestQueue<'a>,
        staged: Option<Writes<'a>>,
    ) -> Result<u64> {
        let ahead = self.ahead(path);
        let mut sink = Sink {
            ahead,
            scatter: self.scatter,
            needed: self.needed,
            pending: BTreeMap::new(),
            patches: patch::Reader::new()?,
            staged,
            spans: self.spans.into_iter().peekable(),
            job,
            out,
            decoder: Decoder::new(&[])?,
            window: Vec::new(),
            seen: 0,
            base,
            target: Sha256::new(),
            prefix: 0,
        };
        extract_v6_file_to(path, &mut sink, job)?;
        let result = if let Some(writer) = sink.staged.take() {
            writer.finish()?
        } else {
            (Hash::from(sink.target.finalize()), sink.prefix, 0)
        };
        ensure!(
            sink.base.finish()? == self.base_hash,
            "Base digest mismatch"
        );
        ensure!(
            sink.spans.peek().is_none()
                && sink.pending.is_empty()
                && sink.out.metadata()?.len() == self.size,
            "Incomplete output"
        );
        let (hash, hashed, reread) = result;
        ensure!(
            hashed == self.size && hash == self.output_hash,
            "Output digest mismatch"
        );
        Ok(reread)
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
        debug_assert!(bytes.len() <= HASH_BUFFER);
        if !bytes.is_empty() {
            let mut buffer = self.free.recv()?;
            buffer.extend_from_slice(bytes);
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

// Coalesce adjacent chunks before passing ownership to the output worker.
struct Block {
    offset: u64,
    ready: u64,
    bytes: Vec<u8>,
}

struct Writes<'a> {
    send: SyncSender<Block>,
    free: Receiver<Vec<u8>>,
    worker: thread::ScopedJoinHandle<'a, io::Result<(Hash, u64, u64)>>,
    pending: Option<Block>,
}

impl<'a> Writes<'a> {
    fn new(scope: &'a thread::Scope<'a, '_>, mut file: File) -> Result<Self> {
        // Each buffer circulates from the decoder to the writer, then
        // through the checksum worker if it completed the next output range.
        // Every channel can hold all buffers so errors cannot strand a sender.
        const SLOTS: usize = 3;
        let (send, inbox) = sync_channel::<Block>(SLOTS);
        let (release, free) = sync_channel(SLOTS);
        let (hash, ready_bytes) = sync_channel::<(Vec<u8>, bool)>(SLOTS + 2);
        let (reuse, spare) = sync_channel(2);
        for _ in 0..2 {
            reuse.send(Vec::new())?;
        }
        for _ in 0..SLOTS {
            release.send(Vec::with_capacity(MAX))?;
        }
        let recycle = release.clone();
        let digest = thread::Builder::new()
            .name("qfold-target-hash".into())
            .spawn_scoped(scope, move || {
                let mut target = Sha256::new();
                for (mut data, staged) in ready_bytes {
                    target.update(&data);
                    data.clear();
                    if staged {
                        let _ = reuse.send(data);
                    } else {
                        let _ = recycle.send(data);
                    }
                }
                Hash::from(target.finalize())
            })?;
        let worker = thread::Builder::new()
            .name("qfold-output".into())
            .spawn_scoped(scope, move || {
                let (mut pos, mut hashed, mut reread) = (0, 0, 0);
                for Block {
                    offset,
                    ready,
                    mut bytes,
                } in inbox
                {
                    if pos != offset {
                        file.seek(SeekFrom::Start(offset))?;
                    }
                    file.write_all(&bytes)?;
                    pos = offset + bytes.len() as u64;
                    if offset == hashed {
                        hashed = pos;
                        hash.send((bytes, false))
                            .map_err(|_| io::Error::other("Checksum worker stopped"))?;
                        while hashed < ready {
                            let n = (ready - hashed).min(HASH_BUFFER as u64) as usize;
                            let mut staged = spare.recv().map_err(io::Error::other)?;
                            staged.resize(n, 0);
                            file.read_exact(&mut staged)?;
                            hash.send((staged, true))
                                .map_err(|_| io::Error::other("Checksum worker stopped"))?;
                            hashed += n as u64;
                            pos = hashed;
                            reread += n as u64;
                        }
                    } else {
                        bytes.clear();
                        if release.send(bytes).is_err() {
                            break;
                        }
                    }
                    debug_assert_eq!(hashed, ready);
                }
                file.flush()?;
                drop(hash);
                let hash = digest
                    .join()
                    .map_err(|_| io::Error::other("Checksum worker stopped"))?;
                Ok((hash, hashed, reread))
            })?;
        Ok(Self {
            send,
            free,
            worker,
            pending: None,
        })
    }
    fn write(&mut self, dst: u64, ready: u64, chunk: &[u8]) -> Result<()> {
        if let Some(block) = self.pending.as_mut()
            && block.offset + block.bytes.len() as u64 == dst
            && block.bytes.len() + chunk.len() <= block.bytes.capacity()
        {
            block.bytes.extend_from_slice(chunk);
            block.ready = ready;
            return Ok(());
        }
        if let Some(block) = self.pending.take() {
            self.send.send(block)?;
        }
        let mut data = self.free.recv()?;
        data.extend_from_slice(chunk);
        self.pending = Some(Block {
            offset: dst,
            ready,
            bytes: data,
        });
        Ok(())
    }
    fn finish(mut self) -> Result<(Hash, u64, u64)> {
        if let Some(block) = self.pending.take() {
            self.send.send(block)?;
        }
        drop(self.send);
        Ok(self
            .worker
            .join()
            .map_err(|_| anyhow::anyhow!("Output thread stopped"))??)
    }
}
struct Sink<'a> {
    scatter: bool,
    ahead: Option<Ahead>,
    staged: Option<Writes<'a>>,
    pending: BTreeMap<u64, Box<[u8]>>,
    patches: patch::Reader,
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
}

impl Sink<'_> {
    fn push(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() {
            return self.push_chunk(bytes);
        }
        // Service ready patch records between checksum submissions instead
        // of blocking on a full digest queue for a whole decoder frame.
        for chunk in bytes.chunks(HASH_BUFFER) {
            self.push_chunk(chunk)?;
        }
        Ok(())
    }
    fn push_chunk(&mut self, bytes: &[u8]) -> Result<()> {
        if self.seen == 0 {
            let size = self.job.total.load(std::sync::atomic::Ordering::Relaxed);
            ensure!(self.needed <= size, "Reference beyond base");
        }
        self.base.update(bytes)?;
        if let Some(ahead) = &self.ahead {
            ahead.check(self.seen, bytes)?;
        }
        self.seen += bytes.len() as u64;
        let buffered = !self.window.is_empty();
        if buffered {
            self.window.extend_from_slice(bytes);
        }
        while let Some(s) = self.spans.peek() {
            let dict = if let Some(ahead) = &self.ahead
                && s.dst < ahead.prefix
            {
                let end = (s.end - ahead.start) as usize;
                &ahead.bytes[end - s.width..end]
            } else {
                if s.end > self.seen {
                    break;
                }
                let data = if buffered {
                    self.window.as_slice()
                } else {
                    bytes
                };
                let end = data
                    .len()
                    .checked_sub((self.seen - s.end) as usize)
                    .context("Expired base range")?;
                let start = end.checked_sub(s.width).context("Base window underflow")?;
                &data[start..end]
            };
            let s = self.spans.next().unwrap();
            let decoded;
            let chunk = if s.kind == BASE {
                dict
            } else if s.kind == patch::TAG {
                self.patches.decode(dict, &s.payload, s.len)?
            } else {
                decoded = self.decoder.decode(s.kind, s.payload, s.len)?;
                &decoded[..]
            };
            if self.scatter {
                self.staged
                    .as_mut()
                    .context("Missing scatter writer")?
                    .write(s.dst, s.ready, chunk)?;
            } else if self.prefix == s.dst {
                let mut emit = |dst: u64, data: &[u8]| -> Result<u64> {
                    let end = dst + data.len() as u64;
                    if let Some(writer) = &mut self.staged {
                        writer.write(dst, end, data)?;
                    } else {
                        self.out.write_all(data)?;
                        self.target.update(data);
                    }
                    Ok(end)
                };
                self.prefix = emit(self.prefix, chunk)?;
                while let Some(ready) = self.pending.remove(&self.prefix) {
                    self.prefix = emit(self.prefix, &ready)?;
                }
            } else {
                // The schedule is immutable, but still guard actual allocations.
                ensure!(
                    chunk.len() + self.pending.values().map(|b| b.len()).sum::<usize>()
                        <= MAX_PENDING,
                    "Pending output over budget"
                );
                self.pending.insert(s.dst, Box::from(chunk));
            }
        }
        // Do not move a large tail on every small input fragment. Disjoint
        // dictionaries contained in this fragment never touch the window.
        let keep = self
            .spans
            .peek()
            .map_or(0, |s| self.seen.saturating_sub(s.keep_from)) as usize;
        ensure!(keep <= MAX, "Dictionary window over budget");
        if keep == 0 {
            self.window.clear();
        } else if !buffered {
            let offset = bytes
                .len()
                .checked_sub(keep)
                .context("Missing dictionary prefix")?;
            self.window.extend_from_slice(&bytes[offset..]);
        } else if self.window.len() >= MAX && self.window.len() - keep >= HASH_BUFFER {
            let cut = self.window.len() - keep;
            self.window.copy_within(cut.., 0);
            self.window.truncate(keep);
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
        // The queued writer flushes its final buffer at finish().
        if self.staged.is_none() {
            self.out.flush()?;
        }
        Ok(())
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
    fn short_rotation_checks_raw_read_ahead_and_falls_back_for_compression() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let dir = dir.path();
        let mut seed = 1984u64;
        let mut base = vec![0; 16 * MAX];
        for byte in &mut base {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *byte = seed as u8;
        }
        for compressed in [false, true] {
            if compressed {
                base.fill(11);
            }
            let path = dir.join(format!("source-{compressed}"));
            let arc = path.with_extension("qfold");
            fs::write(&path, &base)?;
            quarkfold_engine::create(&arc, &[path], &Job::default())?;
            let offsets = (0..16).map(|i| ((i + 13) % 16) * MAX).collect::<Vec<_>>();
            let patch = raw_patch(dir, &base, &offsets)?;
            let plan = || Plan::read(&patch.reopen()?)?.context("Expected plan");
            let probe = plan()?.ahead(&arc);
            if compressed {
                assert!(probe.is_none());
            } else {
                let ahead = probe.context("Expected raw frames")?;
                assert_eq!(ahead.bytes, base[13 * MAX..]);
                ahead.check(12 * MAX as u64, &base[12 * MAX..])?;
                assert!(ahead.check(ahead.start, &[base[13 * MAX] ^ 1]).is_err());
            }
            let mut stage = tempfile::tempfile_in(dir)?;
            let reread = plan()?.restore(&arc, &mut stage, Job::default())?;
            assert_eq!(reread > 0, compressed);
            stage.rewind()?;
            let mut actual = Vec::new();
            stage.read_to_end(&mut actual)?;
            let mut expected = base.clone();
            expected.rotate_right(3 * MAX);
            assert!(actual == expected);
        }
        Ok(())
    }

    #[test]
    fn ordered_reads_keep_only_live_dictionaries_across_gaps() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let base = (0..19 * MAX).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        let raw = dir.join("base");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        let offsets = [
            0,
            MAX,
            5 * MAX + 31,
            5 * MAX + 32,
            6 * MAX - 7,
            12 * MAX,
            17 * MAX + 1,
        ];
        let patch = raw_patch(dir, &base, &offsets)?;
        let plan = Plan::read(&patch.reopen()?)?.context("Missing plan")?;
        assert!(!plan.scatter);
        let mut stage = tempfile::tempfile_in(dir)?;
        assert_eq!(plan.restore(&arc, &mut stage, Job::default())?, 0);
        stage.rewind()?;
        let mut piece = vec![0; MAX];
        for offset in offsets {
            stage.read_exact(&mut piece)?;
            assert!(piece == base[offset..offset + MAX]);
        }
        Ok(())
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
        assert!(plan.scatter);
        let reread = plan.restore(&arc, &mut out, Job::default())?;
        assert!(reread > 0);
        out.rewind()?;
        let mut piece = vec![0; MAX];
        for pos in offsets {
            out.read_exact(&mut piece)?;
            assert!(piece == base[pos..pos + MAX]);
        }
        Ok(())
    }

    #[test]
    fn scatter_hash_resumes_after_each_closed_gap() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let base = (0..10 * MAX).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        let raw = dir.join("raw");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        // Base order delivers two early runs (three and two blocks). The
        // second run closes before the final two blocks arrive. Those final
        // blocks and the middle range are hashed straight from write buffers.
        let offsets = [3, 0, 1, 2, 4, 7, 5, 6, 8, 9].map(|i| i * MAX);
        let patch = raw_patch(dir, &base, &offsets)?;
        let plan = Plan::read(&patch.reopen()?)?.context("Missing plan")?;
        assert!(plan.scatter);
        let mut out = tempfile::tempfile_in(dir)?;
        assert_eq!(
            plan.restore(&arc, &mut out, Job::default())?,
            5 * MAX as u64
        );
        out.rewind()?;
        let mut piece = vec![0; MAX];
        for pos in offsets {
            out.read_exact(&mut piece)?;
            assert!(piece == base[pos..pos + MAX]);
        }
        Ok(())
    }

    #[test]
    fn distant_references_queue_one_block_but_scatter_one_byte_over() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let base = (0..6 * MAX).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        let raw = dir.join("raw");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, &[raw], &Job::default())?;
        for extra in [0, 1] {
            // The first target block is read last. The second and optional
            // third blocks must wait to be written in destination order.
            let mut candidate = Candidate::new(
                dir,
                (2 * MAX + extra) as u64,
                Some(Sha256::digest(&base).into()),
                &[],
                INCREMENTAL,
            )?;
            let mut expected = Vec::new();
            for (start, len) in [(5 * MAX, MAX), (0, MAX), (MAX, extra)] {
                if len == 0 {
                    continue;
                }
                candidate.record(
                    len,
                    &Record {
                        kind: BASE,
                        payload: (start as u64).to_le_bytes().to_vec(),
                    },
                )?;
                expected.extend_from_slice(&base[start..start + len]);
            }
            let patch = candidate.finish(&Sha256::digest(&expected).into())?;
            let plan = Plan::read(&patch.reopen()?)?.context("Missing plan")?;
            assert_eq!(plan.scatter, extra != 0);
            let mut out = tempfile::tempfile_in(dir)?;
            let replay = plan.restore(&arc, &mut out, Job::default())?;
            assert_eq!(replay == 0, extra == 0);
            out.rewind()?;
            let mut restored = Vec::new();
            out.read_to_end(&mut restored)?;
            assert!(restored == expected);
        }
        Ok(())
    }

    #[test]
    fn scatter_worker_stops_on_io_failure_and_late_corruption() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let base = vec![77; 6 * MAX];
        let raw = dir.join("input");
        fs::write(&raw, &base)?;
        let arc = dir.join("base.qfold");
        quarkfold_engine::create(&arc, std::slice::from_ref(&raw), &Job::default())?;
        let patch = raw_patch(dir, &base, &[5 * MAX, 0, MAX, 2 * MAX, 3 * MAX, 4 * MAX])?;
        let plan = || Plan::read(&patch.reopen()?)?.context("Missing plan");
        // An early failed write must not block the producer or checksum worker.
        let mut readonly = File::open(&raw)?;
        assert!(
            plan()?
                .restore(&arc, &mut readonly, Job::default())
                .is_err()
        );
        assert!(fs::read(&raw)? == base);
        let mut late = plan()?;
        late.output_hash[0] ^= 1;
        let mut stage = tempfile::tempfile_in(dir)?;
        assert!(late.restore(&arc, &mut stage, Job::default()).is_err());
        assert_eq!(stage.metadata()?.len(), base.len() as u64);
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
