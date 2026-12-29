//! Extracting or testing many entries on several threads.
//!
//! Small files that are streams of their own are decoded side by side. In a solid stream or a big
//! file, the blocks' symbols are decoded side by side, because each block states its length, and
//! one thread performs them in order. Checksums and writing follow on other threads.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use rayon::prelude::*;

use crate::archive::{blame, known, stored, Archive, Check, Sink};
use crate::crypt::Keys;
use crate::entry::{Checksum, Entry, Segment};
use crate::rar5::fast::{self, Repeats, Stop, Tables, Tokens, IN_PAD};
use crate::rar5::{self, Decoder, Done, Header};
use crate::source::Source;
use crate::{Error, Format, LimitKind, Result};

/// Where [`Archive::extract_all`] puts files. Calls for different entries can come from several
/// threads at once and in any order.
pub trait Target: Sync {
    /// An open output file.
    type File: Write + Send;
    /// Creates the output of entry `index`.
    ///
    /// # Errors
    ///
    /// Any error ends the extraction.
    fn open(&self, index: usize) -> io::Result<Self::File>;
    /// Entry `index` is complete and its checksum was right.
    ///
    /// # Errors
    ///
    /// Any error ends the extraction.
    fn close(&self, index: usize, file: Self::File) -> io::Result<()>;
    /// While only verifying: `bytes` more bytes of entry `index` were made. An error ends the work.
    ///
    /// # Errors
    ///
    /// Any error ends the verification.
    fn verified(&self, _index: usize, _bytes: u64) -> io::Result<()> {
        Ok(())
    }
}

/// Files up to this size are decoded as a whole by one thread.
const SMALL: u64 = 4 << 20;
/// Small files next to each other are one piece of work up to this size.
const GROUP: u64 = 1 << 20;
/// Finished data waits for checksums and writing up to this much.
const WAITING: usize = 16 << 20;
const CHUNK: usize = 512 << 10;

type Failure = (usize, Error);

impl<R: Read + Seek + Send> Archive<R> {
    /// Extracts the files `list` (entry numbers, rising) to `to` and verifies their checksums, or
    /// only verifies them if `write` is `false`. Uses the threads of the current rayon pool.
    ///
    /// # Errors
    ///
    /// The number of an entry that failed and an error as from [`Archive::extract`]. Other files
    /// can be complete, incomplete or missing then.
    pub fn extract_all<T: Target>(
        &mut self,
        list: &[usize],
        to: &T,
        write: bool,
    ) -> std::result::Result<(), Failure> {
        let mut sum = self.written;
        for &i in list {
            let e = self.entries.get(i).ok_or((i, Error::NoSuchEntry(i)))?;
            if !e.is_file() {
                return Err((i, Error::NotAFile));
            }
            self.check_limits(e).map_err(|e| (i, e))?;
            sum = sum.saturating_add(e.size);
            if write && sum > self.limits.max_total_size {
                return Err((i, Error::Limit(LimitKind::TotalSize)));
            }
            self.unlock(i).map_err(|e| (i, e))?;
        }
        let threads = rayon::current_num_threads();
        // Solid streams from their first entry on, with entries that nobody asked for but which
        // later ones need. Everything else on its own.
        let mut streams: Vec<Vec<usize>> = Vec::new();
        let mut single = Vec::new();
        let mut serial = Vec::new();
        let mut wanted = vec![false; self.entries.len()];
        list.iter().for_each(|&i| wanted[i] = true);
        if self.solid && threads == 1 {
            serial.extend(list);
        } else if self.solid {
            let mut open = Vec::new();
            let mut end = 0;
            for i in 0..self.entries.len() {
                let e = &self.entries[i];
                if !Self::touches_window(e) {
                    if wanted[i] {
                        self.sort(i, threads, &mut single, &mut streams, &mut serial);
                    }
                    continue;
                }
                if !e.solid {
                    open.truncate(end);
                    streams.extend((end > 0).then(|| std::mem::take(&mut open)));
                    open.clear();
                } else if open.is_empty() && wanted[i] {
                    let e = "declared solid file, but no preceding file starts the stream";
                    return Err((i, Error::Corrupt(e)));
                }
                if !e.solid || !open.is_empty() {
                    if !e.solid {
                        end = 0;
                    }
                    open.push(i);
                    if wanted[i] {
                        end = open.len();
                    }
                }
            }
            open.truncate(end);
            streams.extend((end > 0).then_some(open));
        } else {
            for &i in list {
                self.sort(i, threads, &mut single, &mut streams, &mut serial);
            }
        }
        for &i in streams.iter().flatten() {
            self.unlock(i).map_err(|e| (i, e))?;
        }
        for i in serial {
            let done = match write {
                true => to.open(i).map_err(Error::Output).and_then(|mut f| {
                    self.extract(i, &mut f)?;
                    to.close(i, f).map_err(Error::Output)
                }),
                false => self
                    .test(i)
                    .and_then(|()| to.verified(i, self.entries[i].size).map_err(Error::Output)),
            };
            done.map_err(|e| (i, e))?;
        }
        // One decoder goes from hand to hand, so that a window is not there twice.
        self.rest();
        let spare = self.spare.take();
        let shared = Shared {
            source: Mutex::new(&mut self.source),
            keys: &self.keys,
            entries: &self.entries,
            limits: &self.limits,
            stop: AtomicBool::new(false),
            failure: Mutex::new(None),
            to,
            write,
        };
        let mut memory = Memory {
            decoder: shared.singles(&single, spare),
            ..Memory::default()
        };
        for s in &streams {
            if shared.stop.load(Relaxed) {
                break;
            }
            let size = s
                .iter()
                .fold(0u64, |n, &i| n.saturating_add(self.entries[i].size));
            if let Err((i, e)) = shared.stream(s, size, &wanted, threads, &mut memory) {
                shared.fail(i, e);
            }
        }
        self.spare = memory.decoder.take();
        match shared.failure.into_inner().expect("no thread panicked") {
            Some(f) => Err(f),
            None => {
                if write {
                    self.written = sum;
                }
                Ok(())
            }
        }
    }

    /// Chooses how to decode an entry that is a stream of its own.
    fn sort(
        &self,
        i: usize,
        threads: usize,
        single: &mut Vec<usize>,
        streams: &mut Vec<Vec<usize>>,
        serial: &mut Vec<usize>,
    ) {
        let e = &self.entries[i];
        if e.data.format != Format::Rar5 || e.data.method == 0 || e.packed_size == 0 {
            // RAR 4 files share nothing either, but their decoder reads as it goes.
            if e.packed_size <= SMALL && e.data.format == Format::Rar5 {
                single.push(i);
            } else {
                serial.push(i);
            }
        } else if e.packed_size <= SMALL && (e.size <= SMALL || threads == 1) {
            single.push(i);
        } else if threads == 1 {
            serial.push(i);
        } else {
            streams.push(vec![i]);
        }
    }
}

struct Shared<'a, R, T> {
    source: Mutex<&'a mut Source<R>>,
    keys: &'a Keys,
    entries: &'a [Entry],
    limits: &'a crate::Limits,
    stop: AtomicBool,
    failure: Mutex<Option<Failure>>,
    to: &'a T,
    write: bool,
}

/// The block of a stream that some symbols come from.
struct Unit {
    /// Position in the list of the stream's entries.
    member: usize,
    head: Header,
    /// Where the block's data is in the batch.
    at: usize,
    /// Which tables it uses, of the batch's list.
    tables: usize,
    /// The entry ends with this block.
    ends: bool,
}

/// Blocks decoded by one thread, one after the other.
#[derive(Default)]
struct Task {
    units: std::ops::Range<usize>,
    tokens: Tokens,
    /// For each block, how many entries and filters `tokens` has after it.
    marks: Vec<(usize, usize)>,
    /// The repeat cache after them. `None` if they have to be decoded again.
    end: Option<Repeats>,
}

#[derive(Default)]
struct Batch {
    data: Vec<u8>,
    units: Vec<Unit>,
    /// Beginnings of blocks with tables, and sizes of those.
    tables: Vec<(usize, usize)>,
    tasks: Vec<Task>,
    /// How many of them belong to this batch. The others only keep their memory.
    used: usize,
}

/// Longer than any code lengths can be.
const TABLE_BYTES: usize = 2048;

impl<R: Read + Seek + Send, T: Target> Shared<'_, R, T> {
    fn fail(&self, i: usize, e: Error) {
        self.stop.store(true, Relaxed);
        let e = blame(&self.entries[i], e);
        let mut f = self.failure.lock().expect("no thread panicked");
        // Report the first one in the archive, if there are several.
        if f.as_ref().is_none_or(|f| i < f.0) {
            *f = Some((i, e));
        }
    }

    /// Returns a decoder for later use.
    fn singles(&self, list: &[usize], decoder: Option<Decoder>) -> Option<Decoder> {
        let mut groups: Vec<std::ops::Range<usize>> = Vec::new();
        let mut size = 0;
        for (k, &i) in list.iter().enumerate() {
            let n = self.entries[i].size + 4096;
            match groups.last_mut() {
                Some(g) if size + n <= GROUP => {
                    g.end = k + 1;
                    size += n;
                }
                _ => {
                    groups.push(k..k + 1);
                    size = n;
                }
            }
        }
        let spare = Mutex::new(vec![(decoder, Vec::new())]);
        groups.into_par_iter().with_max_len(1).for_each(|g| {
            let mut have = spare
                .lock()
                .expect("no thread panicked")
                .pop()
                .unwrap_or_default();
            if let Err((i, e)) = self.group(&list[g], &mut have) {
                return self.fail(i, e);
            }
            spare.lock().expect("no thread panicked").push(have);
        });
        let spare = spare.into_inner().expect("no thread panicked");
        spare.into_iter().find_map(|s| s.0)
    }

    fn group(
        &self,
        list: &[usize],
        (decoder, data): &mut (Option<Decoder>, Vec<u8>),
    ) -> std::result::Result<(), Failure> {
        // The packed data of files next to each other is read at once, with the headers between.
        let place = |i: usize| match self.entries[i].data.segments[..] {
            [s] => Some((s.volume, s.offset, s.offset.checked_add(s.length)?)),
            _ => None,
        };
        let span = list.iter().try_fold(None, |span, &i| {
            let (volume, from, to) = place(i)?;
            match span {
                None => Some(Some((volume, from, to))),
                Some((v, a, b)) if v == volume && b <= from && from - b <= 4096 => {
                    Some(Some((v, a, to)))
                }
                _ => None,
            }
        });
        let together = span.flatten().filter(|s| s.2 - s.1 <= 2 * SMALL);
        if let Some((volume, offset, end)) = together {
            let length = end - offset;
            let segment = Segment {
                volume,
                offset,
                length,
            };
            data.clear();
            let mut source = self.source.lock().expect("no thread panicked");
            let read = source.raw(&[segment], 0, length as usize, data);
            drop(source);
            // If the archive ends too early, find out in which file.
            if !matches!(read, Err(Error::Truncated)) {
                read.map_err(|e| (list[0], e))?;
                data.resize(length as usize + IN_PAD, 0);
                for &i in list {
                    if self.stop.load(Relaxed) {
                        return Ok(());
                    }
                    let (_, from, to) = place(i).expect("checked above");
                    let (from, to) = ((from - offset) as usize, (to - offset) as usize);
                    if let Some(c) = self.entries[i].data.crypt {
                        let done = self.keys.decrypt(c.key, &c.iv, &mut data[from..to]);
                        done.map_err(|e| (i, e))?;
                    }
                    let part = &data[from..to + IN_PAD];
                    self.single(i, part, decoder).map_err(|e| (i, e))?;
                }
                return Ok(());
            }
        }
        for &i in list {
            if self.stop.load(Relaxed) {
                return Ok(());
            }
            let e = &self.entries[i];
            let mut one = || {
                let n = e.packed_size;
                let n = usize::try_from(n).map_err(|_| Error::Limit(LimitKind::Memory))?;
                data.clear();
                let mut source = self.source.lock().expect("no thread panicked");
                source.read(self.keys, &e.data, 0, n, data)?;
                drop(source);
                data.resize(n + IN_PAD, 0);
                self.single(i, data, decoder)
            };
            one().map_err(|e| (i, e))?;
        }
        Ok(())
    }

    /// Decodes a file from its packed data, which has [`IN_PAD`] more bytes.
    fn single(&self, i: usize, data: &[u8], decoder: &mut Option<Decoder>) -> Result<()> {
        let e = &self.entries[i];
        let n = data.len() - IN_PAD;
        let mut file = match self.write {
            true => Some(self.to.open(i).map_err(Error::Output)?),
            false => None,
        };
        let mut sink = match &mut file {
            Some(f) => Sink::new(Some(f), e.size, e.checksum),
            None => Sink::verify_only(e.size, e.checksum),
        };
        known(e)?;
        if e.data.method == 0 || n == 0 {
            stored(e)?;
            sink.put(&data[..e.size as usize])?;
        } else {
            let d = match decoder {
                Some(d) => {
                    d.restart(e.data.window, e.size, self.limits)?;
                    d
                }
                None => decoder.insert(Decoder::new(e.data.window, e.size, self.limits)?),
            };
            d.decode_slice(data, e.size, e.data.window, &mut sink)?;
        }
        sink.check.finish(e, self.keys)?;
        match file {
            Some(f) => self.to.close(i, f),
            None => self.to.verified(i, e.size),
        }
        .map_err(Error::Output)
    }

    fn stream(
        &self,
        list: &[usize],
        size: u64,
        wanted: &[bool],
        threads: usize,
        memory: &mut Memory,
    ) -> std::result::Result<(), Failure> {
        for &i in list {
            let e = &self.entries[i];
            known(e).map_err(|e| (i, e))?;
            // Those before a wanted one were not checked yet.
            if !wanted[i] && e.size > self.limits.max_entry_size {
                return Err((i, Error::Limit(LimitKind::EntrySize)));
            }
        }
        let first = &self.entries[list[0]];
        let Memory {
            decoder,
            now,
            next,
            writer,
        } = memory;
        let decoder = match decoder {
            Some(d) => d.restart(first.data.window, size, self.limits).map(|()| d),
            None => Decoder::new(first.data.window, size, self.limits).map(|d| decoder.insert(d)),
        };
        let decoder = decoder.map_err(|e| (list[0], e))?;
        let writer = &*writer;
        let mut blocks = Blocks {
            list,
            member: 0,
            at: 0,
            table: Vec::new(),
        };
        let goal = threads * (192 << 10);
        let mut state = self.fill(&mut blocks, now, goal);
        let mut open: Option<Open<T::File>> = None;
        rayon::scope(|scope| loop {
            if self.stop.load(Relaxed) {
                return Ok(());
            }
            let more = state.is_ok() && blocks.member < list.len();
            let (did, filled) = rayon::join(
                || self.perform(list, wanted, now, decoder, &mut open, writer, scope),
                || match more {
                    true => self.fill(&mut blocks, next, goal),
                    false => Ok(()),
                },
            );
            did?;
            // The blocks before damaged data were good.
            std::mem::replace(&mut state, filled)?;
            if !more {
                return Ok(());
            }
            std::mem::swap(now, next);
        })
    }

    /// Reads the next blocks and decodes their symbols on all threads.
    fn fill(
        &self,
        b: &mut Blocks,
        batch: &mut Batch,
        goal: usize,
    ) -> std::result::Result<(), Failure> {
        batch.data.clear();
        batch.units.clear();
        batch.tables.clear();
        let read = self.read(b, batch, goal);
        // Give every thread several tasks, but none that is too short to be worth it.
        let part = (goal / 64).max(24 << 10);
        let mut used = 0;
        let mut from = 0;
        while from < batch.units.len() {
            let mut to = from;
            let mut size = 0;
            while to < batch.units.len() && size < part {
                size += batch.units[to].head.size;
                to += 1;
            }
            if used == batch.tasks.len() {
                batch.tasks.push(Task::default());
            }
            batch.tasks[used].units = from..to;
            used += 1;
            from = to;
        }
        batch.used = used;
        let Batch {
            data,
            units,
            tables,
            tasks,
            ..
        } = batch;
        let spare = Mutex::new(Vec::<Box<Tables>>::new());
        tasks[..used].par_iter_mut().with_max_len(1).for_each(|t| {
            let own = spare.lock().expect("no thread panicked").pop();
            let mut own = own.unwrap_or_else(Tables::new);
            t.decode(data, units, tables, &mut own);
            spare.lock().expect("no thread panicked").push(own);
        });
        read
    }

    /// Reads whole blocks into `batch` until it holds `goal` bytes.
    fn read(
        &self,
        b: &mut Blocks,
        batch: &mut Batch,
        goal: usize,
    ) -> std::result::Result<(), Failure> {
        let mut source = self.source.lock().expect("no thread panicked");
        if !b.table.is_empty() {
            // The first blocks may use tables from the batch before.
            batch.tables.push((0, b.table.len()));
            batch.data.extend_from_slice(&b.table);
            batch.data.resize(b.table.len() + IN_PAD, 0);
        }
        let mut head = Vec::new();
        while b.member < b.list.len() && batch.data.len() < goal {
            let i = b.list[b.member];
            let e = &self.entries[i];
            let left = e.packed_size - b.at;
            let mut one = || -> Result<()> {
                head.clear();
                source.read(self.keys, &e.data, b.at, left.min(5) as usize, &mut head)?;
                let h = rar5::header(&head)?.ok_or(Error::Truncated)?;
                if h.size as u64 > left - h.skip as u64 {
                    return Err(Error::Truncated);
                }
                let at = batch.data.len();
                source.read(
                    self.keys,
                    &e.data,
                    b.at + h.skip as u64,
                    h.size,
                    &mut batch.data,
                )?;
                // What follows a block is not looked at, only readable.
                batch.data.resize(at + h.size + IN_PAD, 0);
                if h.tables {
                    batch.tables.push((at, h.size));
                    b.table.clear();
                    let n = h.size.min(TABLE_BYTES);
                    b.table.extend_from_slice(&batch.data[at..at + n]);
                } else if batch.tables.is_empty() {
                    return Err(Error::Corrupt("no huffman tables before the first block"));
                }
                b.at += (h.skip + h.size) as u64;
                let ends = h.last || b.at == e.packed_size;
                batch.units.push(Unit {
                    member: b.member,
                    head: h,
                    at,
                    tables: batch.tables.len() - 1,
                    ends,
                });
                if ends {
                    b.member += 1;
                    b.at = 0;
                }
                Ok(())
            };
            one().map_err(|e| (i, e))?;
        }
        Ok(())
    }

    /// Performs a batch in order.
    #[allow(clippy::too_many_arguments)]
    fn perform<'s>(
        &'s self,
        list: &[usize],
        wanted: &[bool],
        batch: &Batch,
        decoder: &mut Decoder,
        open: &mut Option<Open<T::File>>,
        writer: &'s Writer,
        scope: &rayon::Scope<'s>,
    ) -> std::result::Result<(), Failure> {
        // The tables of this batch that the decoder itself has.
        let mut loaded = None;
        for t in &batch.tasks[..batch.used] {
            let mut done = Done::default();
            for (k, u) in batch.units[t.units.clone()].iter().enumerate() {
                if self.stop.load(Relaxed) {
                    return Ok(());
                }
                let i = list[u.member];
                let e = &self.entries[i];
                let mut one = || -> Result<()> {
                    let (check, job) = match open {
                        Some(o) => o,
                        None => {
                            decoder.begin(e.size, e.data.window)?;
                            open.insert(self.open(i, wanted[i]))
                        }
                    };
                    let before = check.written();
                    let mut feed;
                    let mut sink = Sink {
                        out: None,
                        check: std::mem::take(check),
                    };
                    if let Some((job, chunk)) = job {
                        feed = Feed {
                            shared: self,
                            job,
                            chunk,
                            writer,
                            scope,
                            left: (e.size - sink.written()) as usize,
                        };
                        sink.out = Some(&mut feed);
                    }
                    if t.end.is_some() {
                        decoder.replay(&t.tokens, &mut done, t.marks[k], &mut sink)?;
                    } else {
                        // Damaged or unusual. Do it again in order to stop at the right place.
                        let (at, size) = batch.tables[u.tables];
                        if !u.head.tables && loaded != Some(u.tables) {
                            decoder.tables(&batch.data[at..at + size + IN_PAD], size)?;
                        }
                        loaded = Some(u.tables);
                        decoder.block(
                            &u.head,
                            &batch.data[u.at..u.at + u.head.size + IN_PAD],
                            &mut sink,
                        )?;
                    }
                    if u.ends {
                        decoder.finish(&mut sink)?;
                    }
                    let made = sink.written() - before;
                    *check = sink.check;
                    if !self.write && wanted[i] {
                        self.to.verified(i, made).map_err(Error::Output)?;
                    }
                    if u.ends {
                        let (check, job) = open.take().expect("the open file");
                        check.finish(e, self.keys)?;
                        if let Some((job, chunk)) = job {
                            writer.push(self, &job, chunk, true, scope);
                        }
                    }
                    Ok(())
                };
                one().map_err(|e| (i, e))?;
            }
            if let Some(end) = &t.end {
                decoder.settle(end);
            }
        }
        Ok(())
    }

    fn open(&self, i: usize, wanted: bool) -> Open<T::File> {
        let e = &self.entries[i];
        if !wanted {
            return (Check::new(false, e.size, None), None);
        }
        let blake = matches!(e.checksum, Some(Checksum::Blake2sp(_)));
        if !self.write && !blake {
            return (Check::new(true, e.size, e.checksum), None);
        }
        let job = Job {
            index: i,
            queue: Mutex::new(Queue::default()),
            work: Mutex::new((None, Check::new(true, e.size, e.checksum))),
        };
        let count = Check::new(false, e.size, None);
        (count, Some((Arc::new(job), Vec::new())))
    }

    /// Checks and writes the chunks of a file until none waits.
    fn work(&self, job: &Job<T::File>, writer: &Writer) {
        let mut work = job.work.lock().expect("no thread panicked");
        loop {
            let (chunk, last) = {
                let mut q = job.queue.lock().expect("no thread panicked");
                match q.chunks.pop_front() {
                    Some(c) => {
                        let last = q.closed && q.chunks.is_empty();
                        (c, last)
                    }
                    None => {
                        q.running = false;
                        return;
                    }
                }
            };
            let n = chunk.len();
            if !self.stop.load(Relaxed) {
                if let Err(e) = self.put(job.index, &mut work, &chunk, last) {
                    self.fail(job.index, e);
                }
            }
            writer.waiting.fetch_sub(n, Relaxed);
            if chunk.capacity() >= CHUNK {
                writer.free.lock().expect("no thread panicked").push(chunk);
            }
        }
    }

    fn put(&self, i: usize, work: &mut Work<T::File>, chunk: &[u8], last: bool) -> Result<()> {
        let (file, check) = work;
        if file.is_none() && self.write {
            *file = Some(self.to.open(i).map_err(Error::Output)?);
        }
        check.put(chunk)?;
        if let Some(f) = file {
            f.write_all(chunk).map_err(Error::Output)?;
        }
        if last {
            std::mem::take(check).finish(&self.entries[i], self.keys)?;
            if let Some(f) = file.take() {
                self.to.close(i, f).map_err(Error::Output)?;
            }
        }
        Ok(())
    }
}

/// How far the blocks of a stream were read.
struct Blocks<'a> {
    list: &'a [usize],
    member: usize,
    /// Position in the packed data of that entry.
    at: u64,
    /// The beginning of the last block with tables.
    table: Vec<u8>,
}

impl Task {
    fn decode(&mut self, data: &[u8], units: &[Unit], tables: &[(usize, usize)], own: &mut Tables) {
        let packed = units[self.units.clone()].iter().map(|u| u.head.size);
        self.tokens.clear(packed.sum());
        self.marks.clear();
        self.end = None;
        let mut rep = Repeats {
            dist: std::array::from_fn(|i| fast::UNKNOWN + i as u32),
            len: fast::UNKNOWN_LEN,
        };
        let mut last = usize::MAX;
        for u in &units[self.units.clone()] {
            let mut bit = 0;
            if u.tables != last {
                last = u.tables;
                let (at, size) = tables[last];
                match own.read(&data[at..at + size + IN_PAD], size) {
                    Ok(b) if u.head.tables => bit = b,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
            let block = &data[u.at..u.at + u.head.size + IN_PAD];
            let done = fast::run(own, block, &mut bit, u.head.end, &mut rep, &mut self.tokens);
            if done != Ok(Stop::End) || !self.tokens.end_run() {
                return;
            }
            self.marks
                .push((self.tokens.seqs().len(), self.tokens.filters.len()));
        }
        self.end = Some(rep);
    }
}

/// A file that the decoder is making: what it checks itself, and for a file that is checked and
/// written on other threads the chunk being filled.
type Open<F> = (Check, Option<(Arc<Job<F>>, Vec<u8>)>);

/// The output file, and the checksum so far.
type Work<F> = (Option<F>, Check);

struct Job<F> {
    index: usize,
    queue: Mutex<Queue>,
    work: Mutex<Work<F>>,
}

#[derive(Default)]
struct Queue {
    chunks: VecDeque<Vec<u8>>,
    closed: bool,
    running: bool,
}

/// What one stream can take over from the one before it.
#[derive(Default)]
struct Memory {
    decoder: Option<Decoder>,
    now: Batch,
    next: Batch,
    writer: Writer,
}

#[derive(Default)]
struct Writer {
    waiting: AtomicUsize,
    free: Mutex<Vec<Vec<u8>>>,
}

impl Writer {
    fn push<'s, R: Read + Seek + Send, T: Target>(
        &'s self,
        shared: &'s Shared<'_, R, T>,
        job: &Arc<Job<T::File>>,
        chunk: Vec<u8>,
        last: bool,
        scope: &rayon::Scope<'s>,
    ) {
        let waiting = self.waiting.fetch_add(chunk.len(), Relaxed) + chunk.len();
        let start = {
            let mut q = job.queue.lock().expect("no thread panicked");
            q.chunks.push_back(chunk);
            q.closed = last;
            !std::mem::replace(&mut q.running, true)
        };
        if start {
            let job = job.clone();
            scope.spawn(move |_| shared.work(&job, self));
        }
        if waiting > WAITING {
            // Help instead of making more.
            shared.work(job, self);
        }
    }

    /// An empty chunk for a file with `left` bytes to come.
    fn chunk(&self, left: usize) -> Vec<u8> {
        if left < CHUNK / 4 {
            return Vec::with_capacity(left);
        }
        let old = self.free.lock().expect("no thread panicked").pop();
        old.map_or_else(
            || Vec::with_capacity(CHUNK),
            |mut c| {
                c.clear();
                c
            },
        )
    }
}

/// Collects what the decoder makes into chunks.
struct Feed<'a, 's, 'e, R, T: Target> {
    shared: &'s Shared<'e, R, T>,
    job: &'a Arc<Job<T::File>>,
    chunk: &'a mut Vec<u8>,
    writer: &'s Writer,
    scope: &'a rayon::Scope<'s>,
    left: usize,
}

impl<R: Read + Seek + Send, T: Target> Write for Feed<'_, '_, '_, R, T> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.chunk.capacity() == 0 {
            *self.chunk = self.writer.chunk(self.left);
        }
        let n = data.len().min(self.chunk.capacity() - self.chunk.len());
        self.chunk.extend_from_slice(&data[..n]);
        self.left -= n;
        if self.chunk.len() == self.chunk.capacity() && self.left > 0 {
            let full = std::mem::take(self.chunk);
            self.writer
                .push(self.shared, self.job, full, false, self.scope);
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
