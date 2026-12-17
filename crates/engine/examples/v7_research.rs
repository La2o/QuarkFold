//! Isolated file and bundle research example. See QFOLD-V7.md.
#[cfg(feature = "v7-lab")]
#[path = "v7_research/ans.rs"]
mod ans;
#[cfg(feature = "v7-lab")]
#[path = "v7_research/bundle.rs"]
mod bundle;
#[path = "v7_research/codec.rs"]
mod codec;
#[cfg(feature = "v7-lab")]
#[path = "v7_research/dense.rs"]
mod dense;
#[path = "v7_research/filters.rs"]
mod filters;
#[path = "v7_research/patch.rs"]
mod patch;
#[path = "v7_research/retain.rs"]
mod retain;
#[path = "v7_research/stream.rs"]
mod stream;
#[cfg(test)]
#[path = "v7_research/tests.rs"]
mod tests;

use anyhow::{Context, Result, bail, ensure};
use codec::{Codec, Decoder, Record};
use fastcdc::v2020::StreamCDC;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    env,
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const INITIAL: &[u8; 8] = b"Q7LAB\r\n\x01";
const MAGIC: &[u8; 8] = b"Q7LAB\r\n\x02";
const INCREMENTAL: &[u8; 8] = b"Q7LAB\r\n\x03";
const KIB: usize = 1024;
const MIN: usize = 32 * KIB;
const TARGET: usize = 128 * KIB;
const MAX: usize = 512 * KIB;
const LIMIT: u64 = 64 << 30;
const MAX_KEYS: usize = 131_072;
const BASE: u8 = 4;
const HISTORY: u8 = 5;

type Hash = [u8; 32];

// Offsets always address original, uncompressed bytes. A full index stops
// admitting new entries, retaining earlier matches without unbounded growth.
#[derive(Default)]
struct Index(HashMap<Hash, (u8, u64)>);
impl Index {
    fn add(&mut self, key: Hash, kind: u8, offset: u64) {
        if self.0.len() < MAX_KEYS {
            self.0.entry(key).or_insert((kind, offset));
        }
    }
}

fn chunks(f: &mut File) -> StreamCDC<&mut File> {
    StreamCDC::new(f, MIN, TARGET, MAX)
}

fn file_size(f: &File) -> Result<u64> {
    let meta = f.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= LIMIT,
        "Expected a regular file up to 64 GiB"
    );
    Ok(meta.len())
}

fn index_base(
    file: &mut File,
    index: &mut Index,
    mut anchors: Option<&mut patch::Map>,
) -> Result<Hash> {
    let size = file_size(file)?;
    let mut hash = Sha256::new();
    let mut read = 0;
    for part in chunks(file) {
        let c = part?;
        hash.update(&c.data);
        if let Some(map) = anchors.as_deref_mut() {
            map.add(&c.data, c.offset);
        }
        index.add(Sha256::digest(&c.data).into(), BASE, c.offset);
        read += c.length as u64;
    }
    ensure!(read == size, "Base changed size");
    Ok(hash.finalize().into())
}

fn read_range(f: &mut (impl Read + Seek), offset: u64, len: usize, limit: u64) -> Result<Vec<u8>> {
    ensure!(
        offset
            .checked_add(len as u64)
            .is_some_and(|end| end <= limit),
        "Invalid reference"
    );
    f.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; len];
    f.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[derive(Debug, Default)]
struct Stats {
    history_bytes: u64,
    base_bytes: u64,
    dict_bytes: usize,
    delta_bytes: u64,
    longest_distance: u64,
    entries: usize,
}

struct Candidate {
    out: BufWriter<NamedTempFile>,
    checksum: crc32fast::Hasher,
    delta_bytes: u64,
    dict_bytes: usize,
}
impl Candidate {
    fn new(
        dir: &Path,
        len: u64,
        base: Option<Hash>,
        dictionary: &[u8],
        magic: &[u8; 8],
    ) -> Result<Self> {
        let mut this = Self {
            out: BufWriter::new(NamedTempFile::new_in(dir)?),
            checksum: crc32fast::Hasher::new(),
            delta_bytes: 0,
            dict_bytes: dictionary.len(),
        };
        this.emit(magic)?;
        this.emit(&len.to_le_bytes())?;
        this.emit(&[u8::from(base.is_some())])?;
        if let Some(key) = base {
            this.emit(&key)?;
        }
        this.emit(&(dictionary.len() as u32).to_le_bytes())?;
        this.emit(dictionary)?;
        Ok(this)
    }
    fn emit(&mut self, bytes: &[u8]) -> Result<()> {
        self.out.write_all(bytes)?;
        self.checksum.update(bytes);
        Ok(())
    }
    fn record(&mut self, len: usize, block: &Record) -> Result<()> {
        if block.kind == codec::DELTA {
            self.delta_bytes += len as u64;
        }
        self.emit(&[block.kind])?;
        self.emit(&(len as u32).to_le_bytes())?;
        self.emit(&(block.payload.len() as u32).to_le_bytes())?;
        self.emit(&block.payload)
    }
    fn finish(mut self, hash: &Hash) -> Result<NamedTempFile> {
        self.emit(hash)?;
        self.out
            .write_all(&self.checksum.finalize().to_le_bytes())?;
        self.out.flush()?;
        Ok(self.out.into_inner()?)
    }
}

fn write_literal(
    plain: &mut Candidate,
    trial: &mut Option<Candidate>,
    codec: &mut Codec,
    data: &[u8],
    block: Record,
) -> Result<()> {
    plain.record(data.len(), &block)?;
    if let Some(out) = trial {
        let trained = codec.trained(data, block.payload.len())?;
        out.record(data.len(), trained.as_ref().unwrap_or(&block))?;
    }
    Ok(())
}

fn pack(
    src: &Path,
    dir: &Path,
    mut base: Option<File>,
    operation: &str,
) -> Result<(NamedTempFile, Stats)> {
    let mut input = File::open(src)?;
    let size = file_size(&input)?;
    let mut previous = File::open(src)?;
    let mut index = Index::default();
    let current = operation == "pack" || operation == "train";
    let mut anchors = patch::Map::default();
    let key = base
        .as_mut()
        .map(|f| index_base(f, &mut index, current.then_some(&mut anchors)))
        .transpose()?;
    let (profile, magic) = if operation == "control" {
        (None, INITIAL)
    } else {
        let mut header = vec![0; size.min(4096) as usize];
        previous.read_exact(&mut header)?;
        (
            Some(filters::Profile::detect(&header)),
            if current && key.is_some() {
                INCREMENTAL
            } else {
                MAGIC
            },
        )
    };
    let dictionary = if operation == "train" {
        codec::train(&mut previous, size)?
    } else {
        Vec::new()
    };
    let mut codec = Codec::new(&dictionary)?;
    let mut plain = Candidate::new(dir, size, key, &[], magic)?;
    let mut trial = if dictionary.is_empty() {
        None
    } else {
        Some(Candidate::new(dir, size, key, &dictionary, magic)?)
    };
    let mut stats = Stats::default();
    let mut hash = Sha256::new();
    let mut read = 0;
    // Keep CDC offsets for lookup and combine adjacent literals for a
    // larger coding context. Every reference forces a flush of pending data.
    let group = current && base.is_none();
    let mut pending = Vec::new();
    for part in chunks(&mut input) {
        let c = part?;
        read += c.length as u64;
        ensure!(read <= size, "Input grew during creation");
        hash.update(&c.data);
        let key = Sha256::digest(&c.data).into();
        let reference = index.0.get(&key).copied();
        if !pending.is_empty() && (reference.is_some() || pending.len() + c.length > MAX) {
            let block = codec.encode(&pending, profile, c.offset - pending.len() as u64)?;
            write_literal(&mut plain, &mut trial, &mut codec, &pending, block)?;
            pending.clear();
        }
        if let Some((kind, offset)) = reference {
            let original = if kind == BASE {
                stats.base_bytes += c.length as u64;
                let file = base.as_mut().context("Missing base")?;
                read_range(file, offset, c.length, file_size(file)?)?
            } else {
                stats.history_bytes += c.length as u64;
                stats.longest_distance = stats.longest_distance.max(c.offset - offset);
                read_range(&mut previous, offset, c.length, c.offset)?
            };
            ensure!(original == c.data, "Reference mismatch or source changed");
            let block = Record {
                kind,
                payload: offset.to_le_bytes().to_vec(),
            };
            plain.record(c.length, &block)?;
            if let Some(out) = &mut trial {
                out.record(c.length, &block)?;
            }
        } else {
            index.add(key, HISTORY, c.offset);
            if group {
                pending.extend_from_slice(&c.data);
            } else {
                let mut block = codec.encode(&c.data, profile, c.offset)?;
                if current
                    && let Some(file) = base.as_mut()
                    && let Some(patch) = anchors.attempt(file, &c.data, block.payload.len())?
                {
                    block = patch;
                }
                write_literal(&mut plain, &mut trial, &mut codec, &c.data, block)?;
            }
        }
    }
    if !pending.is_empty() {
        let block = codec.encode(&pending, profile, read - pending.len() as u64)?;
        write_literal(&mut plain, &mut trial, &mut codec, &pending, block)?;
    }
    ensure!(read == size, "Input changed size");
    // Dictionary bytes are read after indexing. Recheck the base before
    // publishing in case it changed between these two reads.
    if let (Some(base), Some(expected)) = (base.as_mut(), key) {
        verify_base(base, file_size(base)?, expected)?;
    }
    let hash = hash.finalize().into();
    stats.entries = index.0.len();
    stats.delta_bytes = plain.delta_bytes;
    let mut winner = plain.finish(&hash)?;
    if let Some(candidate) = trial {
        let (dict_bytes, delta_bytes) = (candidate.dict_bytes, candidate.delta_bytes);
        let trained = candidate.finish(&hash)?;
        if trained.as_file().metadata()?.len() < winner.as_file().metadata()?.len() {
            stats.dict_bytes = dict_bytes;
            stats.delta_bytes = delta_bytes;
            winner = trained;
        }
    }
    Ok((winner, stats))
}

struct Reader {
    stream: BufReader<File>,
    checksum: crc32fast::Hasher,
}
impl Reader {
    // Reject impossible lengths before hashing a base, dispatching work or
    // allocating decoded records. The stream still gets a full CRC and EOF
    // check, since the underlying file may change after this point.
    fn check_body(&self, extra_header: u64, min: u64, max: u64) -> Result<()> {
        // Magic, raw length, base flag, dictionary length, SHA-256 and CRC.
        let overhead = 8 + 8 + 1 + 4 + extra_header + 32 + 4;
        let meta = self.stream.get_ref().metadata()?;
        ensure!(
            meta.is_file() && (overhead + min..=overhead + max).contains(&meta.len()),
            "Impossible archive length for declared output"
        );
        Ok(())
    }

    fn check_records(&self, size: u64, has_base: bool, dict_len: usize) -> Result<()> {
        ensure!(size <= LIMIT, "Declared size over 64 GiB");
        ensure!(dict_len <= codec::DICT_LIMIT, "Oversized dictionary");
        let extra = u64::from(has_base) * 32 + dict_len as u64;
        // Each record carries a 9-byte header and at least one payload byte.
        // Only a short final reference can store more than its output length
        // (an 8-byte offset for as little as one byte).
        let min = 10 * size.div_ceil(MAX as u64);
        let max = size + 9 * size.div_ceil(MIN as u64) + 7 * u64::from(size != 0);
        self.check_body(extra, min, max)
    }

    fn get(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.stream.read_exact(bytes)?;
        self.checksum.update(bytes);
        Ok(())
    }
    fn field<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        self.get(&mut bytes)?;
        Ok(bytes)
    }
    fn finish(mut self) -> Result<Hash> {
        let digest = self.field()?;
        let mut check = [0; 4];
        self.stream.read_exact(&mut check)?;
        ensure!(
            check == self.checksum.finalize().to_le_bytes(),
            "Archive checksum mismatch"
        );
        ensure!(self.stream.read(&mut [0])? == 0, "Trailing bytes");
        Ok(digest)
    }
    fn number(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.field()?) as usize)
    }
}

fn verify_base(f: &mut (impl Read + Seek), size: u64, expected: Hash) -> Result<()> {
    f.rewind()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; MAX];
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(MAX as u64) as usize;
        f.read_exact(&mut buffer[..n])?;
        hasher.update(&buffer[..n]);
        remaining -= n as u64;
    }
    ensure!(
        f.read(&mut [0])? == 0 && Hash::from(hasher.finalize()) == expected,
        "Base digest mismatch"
    );
    Ok(())
}

struct Base<R> {
    data: R,
    size: u64,
    digest: Option<Hash>,
}

fn unpack(file: File, out: &mut File, base: Option<File>) -> Result<()> {
    let base = match base {
        Some(data) => Some(Base {
            size: file_size(&data)?,
            data,
            digest: None,
        }),
        None => None,
    };
    unpack_with(file, out, base)
}

fn unpack_with(file: File, out: &mut File, mut base: Option<Base<impl Read + Seek>>) -> Result<()> {
    let mut input = Reader {
        stream: BufReader::new(file),
        checksum: crc32fast::Hasher::new(),
    };
    let magic = input.field::<8>()?;
    #[cfg(feature = "v7-lab")]
    if dense::recognizes(&magic) {
        ensure!(base.is_none(), "Standalone archive cannot use a base");
        return dense::restore(input, out, false, &magic);
    }
    ensure!(
        &magic == MAGIC || &magic == INITIAL || &magic == INCREMENTAL,
        "Unknown research format"
    );
    let size = u64::from_le_bytes(input.field()?);
    ensure!(
        input.field::<1>()? == [u8::from(base.is_some())],
        "Wrong base selection"
    );
    ensure!(
        &magic != INCREMENTAL || base.is_some(),
        "Missing incremental base"
    );
    let base_size = base.as_ref().map_or(0, |b| b.size);
    let key = base.as_ref().map(|_| input.field::<32>()).transpose()?;
    let len = input.number()?;
    input.check_records(size, base.is_some(), len)?;
    if let (Some(b), Some(key)) = (base.as_mut(), key) {
        match b.digest {
            Some(digest) => ensure!(digest == key, "Base digest mismatch"),
            None => verify_base(&mut b.data, b.size, key)?,
        }
    }
    let mut base = base.as_mut().map(|b| &mut b.data);
    let mut dict = vec![0; len];
    input.get(&mut dict)?;
    let mut decoder = Decoder::new(&dict)?;
    let mut hash = Sha256::new();
    let mut pos = 0;
    while pos < size {
        let [kind] = input.field()?;
        ensure!(
            &magic != INITIAL || kind <= HISTORY,
            "Unexpected v7 revision 1 tag"
        );
        let len = input.number()?;
        let packed = input.number()?;
        ensure!(
            (1..=MAX).contains(&len) && len as u64 <= size - pos,
            "Invalid output length"
        );
        ensure!(
            len >= MIN || len as u64 == size - pos,
            "Short interior record"
        );
        let decoded = match kind {
            BASE | HISTORY => {
                ensure!(packed == 8, "Invalid offset length");
                let offset = u64::from_le_bytes(input.field()?);
                if kind == BASE {
                    read_range(
                        base.as_deref_mut().context("Base required")?,
                        offset,
                        len,
                        base_size,
                    )?
                } else {
                    let bytes = read_range(out, offset, len, pos)?;
                    out.seek(SeekFrom::Start(pos))?;
                    bytes
                }
            }
            _ => {
                ensure!((1..=len).contains(&packed), "Invalid stored length");
                let mut payload = vec![0; packed];
                input.get(&mut payload)?;
                if kind == patch::TAG {
                    ensure!(&magic == INCREMENTAL, "Unexpected patch tag");
                    patch::restore(
                        base.as_deref_mut().context("Base required")?,
                        base_size,
                        &payload,
                        len,
                    )?
                } else {
                    decoder.decode(kind, payload, len)?
                }
            }
        };
        hash.update(&decoded);
        out.write_all(&decoded)?;
        pos += len as u64;
    }
    ensure!(
        input.finish()? == Hash::from(hash.finalize()),
        "Output digest mismatch"
    );
    Ok(())
}

fn run(op: &str, src: &Path, dst: &Path, base: Option<&Path>) -> Result<Stats> {
    ensure!(!dst.try_exists()?, "Choose a new destination");
    let dir = dst.parent().context("Invalid destination")?;
    let base = base.map(File::open).transpose()?;
    let (file, stats) = match op {
        #[cfg(feature = "v7-lab")]
        "small" | "compact" | "refine" | "plan" | "plan-sha" | "plan-deep" => {
            ensure!(base.is_none(), "Standalone archive cannot use a base");
            ensure!(
                dst.extension().is_some_and(|s| s == "q7lab"),
                "Use .q7lab for research files"
            );
            (dense::pack(src, dir, op)?, Stats::default())
        }
        "pack" | "train" | "control" | "baseline" => {
            ensure!(
                dst.extension().is_some_and(|s| s == "q7lab"),
                "Use .q7lab for research files"
            );
            pack(src, dir, base, op)?
        }
        #[cfg(feature = "v7-lab")]
        "unpack-parallel" => {
            ensure!(base.is_none(), "Standalone archive cannot use a base");
            let mut input = Reader {
                stream: BufReader::new(File::open(src)?),
                checksum: crc32fast::Hasher::new(),
            };
            let magic = input.field()?;
            ensure!(
                dense::recognizes(&magic),
                "Expected standalone Small or Compact"
            );
            let mut out = NamedTempFile::new_in(dir)?;
            dense::restore(input, out.as_file_mut(), true, &magic)?;
            (out, Stats::default())
        }
        "unpack" => {
            let mut out = NamedTempFile::new_in(dir)?;
            unpack(File::open(src)?, out.as_file_mut(), base)?;
            (out, Stats::default())
        }
        _ => bail!("Unknown operation"),
    };
    file.persist_noclobber(dst)?;
    Ok(stats)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    #[cfg(feature = "v7-lab")]
    if args.len() >= 4 && args[1] == "bundle-roots" {
        return bundle::roots(Path::new(&args[2]), &args[3..]);
    }
    #[cfg(feature = "v7-lab")]
    if let [_, op, src] = args.as_slice()
        && let Some(mode @ ("bundle-list" | "bundle-list-protected")) = op.to_str()
    {
        return bundle::list(mode, Path::new(src));
    }
    ensure!(
        (4..=5).contains(&args.len()),
        "Usage: v7_research <pack|train|control|baseline|unpack|small|compact|refine|plan|plan-deep|plan-sha|unpack-parallel (v7-lab)> INPUT OUTPUT [RAW_BASE]\n       v7_research retain INPUT OUTPUT_STEM [BASE.qfold]\n       v7_research recover INPUT OUTPUT [BASE.qfold]\n       v7_research bundle-roots OUTPUT.q7lab DIRECTORY...\n       v7_research bundle[-protected] DIRECTORY OUTPUT.q7lab\n       v7_research bundle-list[-protected] INPUT.q7lab\n       v7_research unbundle[-protected] INPUT.q7lab DIRECTORY [MEMBER]"
    );
    let op = args[1].to_str().context("Bad operation")?;
    let src = Path::new(&args[2]);
    let dst = Path::new(&args[3]);
    let base = args.get(4).map(Path::new);
    match op {
        #[cfg(feature = "v7-lab")]
        "bundle" | "bundle-protected" | "unbundle" | "unbundle-protected" => {
            return bundle::run(op, src, dst, base);
        }
        "retain" => return retain::retain(src, dst, base),
        "recover" => return retain::recover(src, dst, base),
        _ => (),
    }
    let stats = run(op, src, dst, base)?;
    if !matches!(op, "unpack" | "unpack-parallel") {
        println!(
            "history_bytes={} longest_distance={} base_bytes={} delta_bytes={} dictionary_bytes={} index_entries={}",
            stats.history_bytes,
            stats.longest_distance,
            stats.base_bytes,
            stats.delta_bytes,
            stats.dict_bytes,
            stats.entries
        );
    }
    Ok(())
}
