//! Opt-in lossless codec experiment for a single byte stream. See QFOLD-V6.md.
//! This is deliberately not a .qfold reader or writer.
#[path = "v6_lab/filters.rs"]
mod filters;
use anyhow::{Context, Result, bail, ensure};
use crc32fast::Hasher;
use fastcdc::v2020::StreamCDC;
use filters::*;
use rayon::prelude::*;
use std::{
    collections::VecDeque,
    env,
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

const MAGIC: &[u8; 8] = b"Q6LAB\r\n\x01";
const MIB: usize = 1 << 20;
const MIN: usize = MIB / 8;
const MAX_STREAM: u64 = 16 << 30;
const LEVEL: i32 = 3;

struct Plan {
    mib: u32,
    lanes: usize,
    window: usize,
}

impl Plan {
    fn new(mib: u32) -> Result<Self> {
        ensure!((64..=1024).contains(&mib), "Budget must be 64..1024 MiB");
        let history = mib as usize / 4;
        let lanes = ((mib as usize - history - 16) / 16).min(8);
        Ok(Self {
            mib,
            lanes,
            window: history * MIB,
        })
    }
}

// A rolling window stores only decoded bytes. CRC is a lookup hint.
// Reuse requires byte equality even on a checksum collision.
#[derive(Default)]
struct History {
    blocks: VecDeque<(u32, Arc<Vec<u8>>)>,
    size: usize,
}

impl History {
    fn distance(&self, crc: u32, raw: &[u8]) -> Option<u32> {
        self.blocks
            .iter()
            .rev()
            .position(|(key, bytes)| *key == crc && bytes.as_slice() == raw)
            .map(|i| (i + 1) as u32)
    }
    fn push(&mut self, crc: u32, raw: Arc<Vec<u8>>, window: usize) {
        self.size += raw.len();
        self.blocks.push_back((crc, raw));
        while self.size > window {
            self.size -= self.blocks.pop_front().unwrap().1.len();
        }
    }
    fn dictionary(&self) -> &[u8] {
        let Some((_, last)) = self.blocks.back() else {
            return &[];
        };
        let bytes = &last[last.len().saturating_sub(64 << 10)..];
        // Avoid interpreting arbitrary raw content as a formatted Zstd dictionary.
        if bytes.starts_with(&0xec30a437u32.to_le_bytes()) {
            &[]
        } else {
            bytes
        }
    }
}

struct Record {
    kind: u8,
    len: usize,
    crc: u32,
    data: Vec<u8>,
}

fn compress(raw: &[u8], dict: &[u8]) -> Result<Vec<u8>> {
    Ok(zstd::bulk::Compressor::with_dictionary(LEVEL, dict)?.compress(raw)?)
}

fn encode_block(raw: &[u8], dict: &[u8], adaptive: bool) -> Result<(u8, Vec<u8>)> {
    let plain = compress(raw, &[])?;
    let (mut kind, mut best) = if plain.len() < raw.len() {
        (PLAIN, plain)
    } else {
        (RAW, raw.to_vec())
    };
    if !adaptive || raw.len() < 512 || best.len() * 100 < raw.len() {
        return Ok((kind, best));
    }
    let sample = &raw[..raw.len().min(16 << 10)];
    let mut choices = candidates(sample);
    if !dict.is_empty() {
        choices.push(SHARED);
    }
    if !choices.is_empty() {
        let mut score = compress(sample, &[])?.len();
        let mut selected = None;
        for candidate in choices {
            let size = if candidate == SHARED {
                compress(sample, dict)?.len()
            } else {
                let mut transformed = sample.to_vec();
                apply(candidate, &mut transformed, false)?;
                compress(&transformed, &[])?.len()
            };
            if size < score {
                selected = Some(candidate);
                score = size;
            }
        }
        if let Some(choice) = selected {
            let coded = if choice == SHARED {
                compress(raw, dict)?
            } else {
                let mut transformed = raw.to_vec();
                apply(choice, &mut transformed, false)?;
                compress(&transformed, &[])?
            };
            if coded.len() < best.len() {
                best = coded;
                kind = choice;
            }
        }
    }
    Ok((kind, best))
}

// Cover block order, parameters and compressed representation, not just plaintext.
struct Checked<T> {
    stream: T,
    crc: Hasher,
}

impl<W: Write> Checked<W> {
    fn put(&mut self, data: &[u8]) -> Result<()> {
        self.stream.write_all(data)?;
        self.crc.update(data);
        Ok(())
    }
}

impl<R: Read> Checked<R> {
    fn get(&mut self, data: &mut [u8]) -> Result<()> {
        self.stream.read_exact(data)?;
        self.crc.update(data);
        Ok(())
    }
    fn field<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut data = [0; N];
        self.get(&mut data)?;
        Ok(data)
    }
    fn number(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.field()?))
    }
}

type Counts = [usize; LAST as usize + 1];

fn encode<R: Read, W: Write>(
    mut source: R,
    length: u64,
    target: W,
    plan: &Plan,
    adaptive: bool,
) -> Result<Counts> {
    ensure!(length <= MAX_STREAM, "Input exceeds 16 GiB");
    let chunks: Box<dyn Iterator<Item = Result<Vec<u8>>> + '_> = if adaptive {
        Box::new(StreamCDC::new(source, MIN, MIB / 2, MIB).map(|c| Ok(c?.data)))
    } else {
        Box::new(std::iter::from_fn(move || {
            let mut block = Vec::with_capacity(MIB);
            match source.by_ref().take(MIB as u64).read_to_end(&mut block) {
                Ok(0) => None,
                Ok(_) => Some(Ok(block)),
                Err(e) => Some(Err(e.into())),
            }
        }))
    };
    let mut chunks = chunks;
    let mut out = Checked {
        stream: target,
        crc: Hasher::new(),
    };
    out.put(MAGIC)?;
    out.put(&length.to_le_bytes())?;
    out.put(&plan.mib.to_le_bytes())?;
    let mut history = History::default();
    let mut remaining = length;
    let mut counts = [0; LAST as usize + 1];
    loop {
        let dict = history.dictionary().to_vec();
        let mut blocks = Vec::with_capacity(plan.lanes);
        for next in chunks.by_ref().take(plan.lanes) {
            let raw = Arc::new(next?);
            remaining = remaining
                .checked_sub(raw.len() as u64)
                .context("Input grew")?;
            let crc = crc32fast::hash(&raw);
            let mut distance = None;
            if adaptive {
                distance = history.distance(crc, &raw);
                history.push(crc, Arc::clone(&raw), plan.window);
            }
            blocks.push((raw, crc, distance));
        }
        out.put(&[blocks.len() as u8])?;
        if blocks.is_empty() {
            break;
        }
        let encoded: Vec<_> = blocks
            .into_par_iter()
            .map(|(raw, crc, distance)| -> Result<Record> {
                let (kind, data) = if let Some(back) = distance {
                    (REPEAT, back.to_le_bytes().to_vec())
                } else {
                    encode_block(&raw, &dict, adaptive)?
                };
                Ok(Record {
                    kind,
                    len: raw.len(),
                    crc,
                    data,
                })
            })
            .collect::<Result<_>>()?;
        for item in encoded {
            counts[item.kind as usize] += 1;
            out.put(&[item.kind])?;
            out.put(&(item.len as u32).to_le_bytes())?;
            out.put(&(item.data.len() as u32).to_le_bytes())?;
            out.put(&item.crc.to_le_bytes())?;
            out.put(&item.data)?;
        }
    }
    ensure!(remaining == 0, "Input shrank");
    out.stream.write_all(&out.crc.finalize().to_le_bytes())?;
    Ok(counts)
}

fn decode_block(mut item: Record, dict: &[u8]) -> Result<Record> {
    match item.kind {
        RAW | REPEAT => {}
        PLAIN | SHARED | PAGE..=LAST => {
            let dictionary = if item.kind == SHARED {
                ensure!(!dict.is_empty(), "Missing history");
                dict
            } else {
                &[]
            };
            ensure!(
                zstd::zstd_safe::find_frame_compressed_size(&item.data) == Ok(item.data.len()),
                "Invalid frame length"
            );
            item.data = zstd::bulk::Decompressor::with_dictionary(dictionary)?
                .decompress(&item.data, item.len)?;
            ensure!(item.data.len() == item.len, "Invalid decoded length");
            if item.kind >= PAGE {
                apply(item.kind, &mut item.data, true)?;
            }
        }
        _ => bail!("Unknown block kind"),
    }
    Ok(item)
}

fn decode<R: Read, W: Write>(source: R, mut target: W, budget: &Plan) -> Result<()> {
    let mut input = Checked {
        stream: source,
        crc: Hasher::new(),
    };
    ensure!(&input.field::<8>()? == MAGIC, "Wrong lab signature");
    let mut remaining = u64::from_le_bytes(input.field()?);
    ensure!(remaining <= MAX_STREAM, "Declared size exceeds 16 GiB");
    let plan = Plan::new(input.number()?)?;
    ensure!(
        plan.mib <= budget.mib,
        "Increase memory target to {} MiB",
        plan.mib
    );
    let mut history = History::default();
    loop {
        let count = input.field::<1>()?[0] as usize;
        if count == 0 {
            break;
        }
        ensure!(count <= plan.lanes, "Too many blocks");
        let mut records = Vec::with_capacity(count);
        for _ in 0..count {
            let kind = input.field::<1>()?[0];
            let len = input.number()? as usize;
            let packed = input.number()? as usize;
            let crc = input.number()?;
            ensure!(
                kind <= LAST && (1..=MIB).contains(&len),
                "Invalid block header"
            );
            remaining = remaining
                .checked_sub(len as u64)
                .context("Excess decoded bytes")?;
            ensure!(remaining == 0 || len >= MIN, "Short interior block");
            let valid = match kind {
                RAW => packed == len,
                REPEAT => packed == 4,
                _ => packed > 0 && packed < len,
            };
            ensure!(valid, "Invalid payload size");
            let mut data = vec![0; packed];
            input.get(&mut data)?;
            records.push(Record {
                kind,
                len,
                crc,
                data,
            });
        }
        // All literals in this group depend only on the previous group's tail.
        let dict = history.dictionary();
        let decoded: Vec<_> = records
            .into_par_iter()
            .map(|item| decode_block(item, dict))
            .collect::<Result<_>>()?;
        for item in decoded {
            let raw = if item.kind == REPEAT {
                let distance = u32::from_le_bytes(item.data[..].try_into()?) as usize;
                ensure!(
                    (1..=history.blocks.len()).contains(&distance),
                    "Missing reference"
                );
                Arc::clone(&history.blocks[history.blocks.len() - distance].1)
            } else {
                Arc::new(item.data)
            };
            ensure!(
                raw.len() == item.len && crc32fast::hash(&raw) == item.crc,
                "Block checksum mismatch"
            );
            target.write_all(&raw)?;
            history.push(item.crc, raw, plan.window);
        }
    }
    ensure!(remaining == 0, "Missing decoded bytes");
    let mut footer = [0; 4];
    input.stream.read_exact(&mut footer)?;
    ensure!(
        footer == input.crc.finalize().to_le_bytes(),
        "Frame checksum mismatch"
    );
    ensure!(input.stream.read(&mut [0])? == 0, "Trailing data");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    let [_, op, src, dst, threads, mem] = args.as_slice() else {
        bail!("Usage: v6_lab <control|adaptive|decode> INPUT OUTPUT THREADS MEMORY_MIB")
    };
    let threads = threads.to_string_lossy().parse::<usize>()?;
    ensure!((1..=8).contains(&threads), "Use 1 to 8 threads");
    let plan = Plan::new(mem.to_string_lossy().parse()?)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.min(plan.lanes))
        .build()?;
    let file = File::open(src)?;
    let metadata = file.metadata()?;
    ensure!(metadata.is_file(), "Expected a regular file");
    let source = BufReader::new(file);
    let dst = Path::new(dst);
    ensure!(!dst.exists(), "Choose a new destination");
    let mut tmp = tempfile::NamedTempFile::new_in(dst.parent().context("Invalid destination")?)?;
    let stats = pool.install(|| -> Result<Option<Counts>> {
        let mut target = BufWriter::new(tmp.as_file_mut());
        let result = match op.to_str() {
            Some("decode") => {
                decode(source, &mut target, &plan)?;
                None
            }
            Some("control" | "adaptive") => Some(encode(
                source,
                metadata.len(),
                &mut target,
                &plan,
                op == "adaptive",
            )?),
            _ => bail!("Invalid operation"),
        };
        target.flush()?;
        Ok(result)
    })?;
    tmp.persist_noclobber(dst)?;
    if let Some(c) = stats {
        println!(
            "{},{},{},{},{},{},{},{}",
            c[0],
            c[1],
            c[2],
            c[3],
            c[4],
            c[5],
            c[6] + c[7],
            c[8..].iter().sum::<usize>()
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "v6_lab/tests.rs"]
mod tests;
