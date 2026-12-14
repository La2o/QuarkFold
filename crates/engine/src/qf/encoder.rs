use super::{BLOCK, DELTA16, END, MAGIC, RAW, ROWS, SHUFFLE, ZSTD, delta, rows, shuffle};
use std::{
    collections::VecDeque,
    io::{self, Write},
    sync::mpsc::{self, Receiver},
};

/// A slot travels with a block until it is written. Recycle its buffers and
/// compression context only after ordered emission, even when jobs finish early.
struct Slot {
    raw: Vec<u8>,
    packed: Vec<u8>,
    encoder: zstd::bulk::Compressor<'static>,
    kind: u8,
    crc: crc32fast::Hasher,
}

impl Slot {
    fn new(size: usize, level: i32) -> io::Result<Self> {
        Ok(Self {
            raw: Vec::with_capacity(size),
            packed: Vec::with_capacity(zstd::zstd_safe::compress_bound(size)),
            encoder: zstd::bulk::Compressor::new(level)?,
            kind: RAW,
            crc: crc32fast::Hasher::new(),
        })
    }

    fn compress(mut self) -> io::Result<Self> {
        let raw = &self.raw;
        self.crc.reset();
        self.crc.update(raw);
        self.packed.clear();
        self.encoder.compress_to_buffer(raw, &mut self.packed)?;
        self.kind = if self.packed.len() < raw.len() {
            ZSTD
        } else {
            RAW
        };
        let best = self.packed.len().min(raw.len());
        // When a block already compresses to <1%, another pass rarely pays.
        if best * 100 > raw.len() {
            if rows::promising(raw, best) {
                if let Some(candidate) = rows::encode(raw)
                    && candidate.len() < best
                {
                    self.kind = ROWS;
                    self.packed.clear();
                    self.packed.extend_from_slice(&candidate);
                }
            } else if delta::promising(raw) {
                let transformed = delta::forward(raw);
                let candidate = self.encoder.compress(&transformed)?;
                if candidate.len() < best {
                    self.kind = DELTA16;
                    self.packed.clear();
                    self.packed.extend_from_slice(&candidate);
                }
            } else if let Some(stride) = shuffle::detect(raw) {
                let transformed = shuffle::forward(raw, stride);
                let candidate = self.encoder.compress(&transformed)?;
                if candidate.len() + 1 < best {
                    self.kind = SHUFFLE;
                    self.packed.clear();
                    self.packed.push(stride as u8);
                    self.packed.extend_from_slice(&candidate);
                }
            }
        }
        Ok(self)
    }

    fn emit(&mut self, out: &mut dyn Write, checksum: &mut crc32fast::Hasher) -> io::Result<()> {
        let payload = if self.kind == RAW {
            &self.raw
        } else {
            &self.packed
        };
        out.write_all(&[self.kind])?;
        out.write_all(&(self.raw.len() as u32).to_le_bytes())?;
        out.write_all(&(payload.len() as u32).to_le_bytes())?;
        out.write_all(&self.crc.clone().finalize().to_le_bytes())?;
        out.write_all(payload)?;
        checksum.combine(&self.crc);
        self.raw.clear();
        Ok(())
    }
}

pub(crate) fn encode(
    out: &mut dyn Write,
    level: i32,
    threads: usize,
    bytes: u64,
    fill: impl FnOnce(&mut dyn Write) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    // Keep several workers busy on small inputs, and preserve a longer
    // history on larger inputs. Align the block boundaries to TAR records.
    let size =
        (bytes.div_ceil(8).clamp(256 << 10, BLOCK as u64) as usize).next_multiple_of(64 << 10);
    let blocks = bytes.div_ceil(size as u64);
    let workers = threads.min(blocks.clamp(1, 16) as usize);
    // Spend spare CPU on a deeper search when balanced mode can finish
    // the selection in just a few waves of parallel blocks.
    let level = if level == 3 && workers >= 4 {
        match blocks.div_ceil(workers as u64) {
            1..=2 => 5,
            3..=4 => 4,
            _ => 3,
        }
    } else {
        level
    };
    // One extra wave overlaps compression with the producer. High levels
    // use larger contexts so cap their number more aggressively.
    let workers = if level >= 10 { workers.min(4) } else { workers };
    let pool = if workers > 1 {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()?,
        )
    } else {
        None
    };
    out.write_all(MAGIC)?;
    let mut writer = Encoder {
        out,
        size,
        level,
        pool,
        limit: workers * 2,
        pending: VecDeque::new(),
        current: Some(Slot::new(size, level)?),
        checksum: crc32fast::Hasher::new(),
    };
    fill(&mut writer)?;
    writer.flush()?;
    writer.out.write_all(&[END])?;
    writer
        .out
        .write_all(&writer.checksum.total_len().to_le_bytes())?;
    writer
        .out
        .write_all(&writer.checksum.finalize().to_le_bytes())?;
    Ok(())
}

struct Encoder<'a> {
    out: &'a mut dyn Write,
    size: usize,
    level: i32,
    pool: Option<rayon::ThreadPool>,
    limit: usize,
    pending: VecDeque<Receiver<io::Result<Slot>>>,
    current: Option<Slot>,
    checksum: crc32fast::Hasher,
}

impl Encoder<'_> {
    fn submit(&mut self) -> io::Result<()> {
        let Some(slot) = self.current.take() else {
            return Ok(());
        };
        if slot.raw.is_empty() {
            return Ok(());
        }
        if let Some(pool) = &self.pool {
            let (tx, rx) = mpsc::channel();
            pool.spawn_fifo(move || {
                let _ = tx.send(slot.compress());
            });
            self.pending.push_back(rx);
        } else {
            let mut done = slot.compress()?;
            done.emit(self.out, &mut self.checksum)?;
            self.current = Some(done);
        }
        Ok(())
    }

    fn receive(&mut self) -> io::Result<Slot> {
        let rx = self
            .pending
            .pop_front()
            .ok_or_else(|| io::Error::other("Missing QF block"))?;
        let mut done = rx
            .recv()
            .map_err(|_| io::Error::other("QF worker stopped"))??;
        done.emit(self.out, &mut self.checksum)?;
        Ok(done)
    }
}

impl Write for Encoder<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.current.is_none() {
            self.current = Some(if self.pending.len() >= self.limit {
                self.receive()?
            } else {
                Slot::new(self.size, self.level)?
            });
        }
        let buf = &mut self.current.as_mut().unwrap().raw;
        let n = data.len().min(self.size - buf.len());
        buf.extend_from_slice(&data[..n]);
        if buf.len() == self.size {
            self.submit()?;
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.submit()?;
        while !self.pending.is_empty() {
            self.receive()?;
        }
        self.out.flush()
    }
}
