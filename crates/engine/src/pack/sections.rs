//! Legacy v4 and indexed v5. Match content-defined sections of earlier, ordinary files.
//! A referenced file is never itself an index source, bounding dependency depth.
use super::*;
use fastcdc::v2020::{FastCDC, StreamCDC};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

mod sampling;

const MIN: usize = 16 << 10;
const TARGET: usize = 64 << 10;
const MAX: usize = 256 << 10;
const INDEX_LIMIT: usize = 1 << 20;
const OPS_LIMIT: usize = 1_000_000;

#[derive(Clone, Copy)]
struct Origin {
    entry: u64,
    offset: u64,
}

struct Op {
    origin: Option<Origin>,
    len: u32,
}

#[derive(Default)]
pub(super) struct Recipe {
    operations: Vec<Op>,
    pub length: u64,
}

impl Recipe {
    fn push(&mut self, origin: Option<Origin>, len: u32) {
        if let Some(last) = self.operations.last_mut()
            && let Some(total) = last.len.checked_add(len)
            && match (last.origin, origin) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    a.entry == b.entry && a.offset + u64::from(last.len) == b.offset
                }
                _ => false,
            }
        {
            last.len = total;
            if origin.is_none() {
                self.length += u64::from(len);
            }
            return;
        }
        self.length += if origin.is_some() {
            21
        } else {
            5 + u64::from(len)
        };
        self.operations.push(Op { origin, len });
    }

    pub(super) fn reader<'a>(&'a self, s: &Source, job: &'a Job) -> io::Result<impl Read + 'a> {
        Ok(RecipeReader {
            source: if self.operations.iter().any(|op| op.origin.is_none()) {
                Some(File::open(&s.path)?)
            } else {
                None
            },
            ops: self.operations.iter(),
            job,
            header: Cursor::new(s.entry.size.to_le_bytes().to_vec()),
            literal: 0,
        })
    }
}

// At most four readers retain one small input each. Only the section
// fingerprints survive the worker, in batches of at most 32 files.
const BUFFER_LIMIT: u64 = 8 << 20;
// Stream mid-sized inputs in parallel, retaining only their fingerprints.
// At a 16 KiB minimum this retains at most 4096 parts per input. Larger
// files publish one section at a time in the ordered pass.
const PARALLEL_LIMIT: u64 = 64 << 20;
type Digest32 = [u8; 32];

struct Part {
    hash: Option<Digest32>,
    offset: u64,
    len: usize,
}

impl Part {
    fn new(offset: u64, data: &[u8]) -> Self {
        Self {
            hash: (data.len() >= MIN).then(|| Sha256::digest(data).into()),
            offset,
            len: data.len(),
        }
    }
}

struct Fingerprint {
    file: Option<Digest32>,
    parts: Vec<Part>,
}

fn scan_small(s: &Source, hash: bool, job: &Job) -> Result<Fingerprint> {
    let mut data = vec![0; s.entry.size as usize];
    let mut input = Tracked(File::open(&s.path)?, job);
    input.read_exact(&mut data)?;
    ensure!(
        input.read(&mut [0])? == 0,
        "Source length changed: {}",
        s.entry.name
    );
    let file = hash.then(|| Sha256::digest(&data).into());
    let mut parts = Vec::new();
    for part in FastCDC::new(&data, MIN, TARGET, MAX) {
        job.check()?;
        parts.push(Part::new(
            part.offset as u64,
            &data[part.offset..part.offset + part.length],
        ));
    }
    Ok(Fingerprint { file, parts })
}

// Large files keep the streaming path, with no unbounded fingerprint list.
fn scan_large(
    s: &Source,
    hash: bool,
    job: &Job,
    mut accept: impl FnMut(Part),
) -> Result<Option<Digest32>> {
    let mut digest = hash.then(Sha256::new);
    let mut seen = 0;
    let file = Tracked(File::open(&s.path)?, job).take(s.entry.size + 1);
    for part in StreamCDC::new(file, MIN, TARGET, MAX) {
        job.check()?;
        let part = part?;
        seen += part.length as u64;
        if let Some(hash) = digest.as_mut() {
            hash.update(&part.data);
        }
        accept(Part::new(part.offset, &part.data));
    }
    ensure!(
        seen == s.entry.size,
        "Source length changed: {}",
        s.entry.name
    );
    Ok(digest.map(|hash| hash.finalize().into()))
}

type Plan = (HashMap<usize, usize>, HashMap<usize, Recipe>);

pub(super) fn plan(sources: &[Source], job: &Job) -> Result<Plan> {
    plan_sections(sources, job, false, false)
}

pub(super) fn indexed_plan(sources: &[Source], job: &Job, v6: bool) -> Result<Plan> {
    let dense = v6 && job.options.preset == Preset::Small;
    let (copies, mut recipes) = plan_sections(sources, job, !job.options.thorough, v6 && !dense)?;
    if dense {
        for (&i, recipe) in &mut recipes {
            job.check()?;
            refine_edges(recipe, &sources[i], sources)?;
        }
    }
    Ok((copies, recipes))
}

// A shifted revision can share more bytes than its first and last whole
// CDC chunks suggest. Extend a single large reference into its two literal
// neighbors. Keep the same ordinary source and never introduce a new edge.
fn refine_edges(recipe: &mut Recipe, current: &Source, sources: &[Source]) -> Result<()> {
    let [head, body, tail] = recipe.operations.as_slice() else {
        return Ok(());
    };
    let Some(mut origin) = body.origin else {
        return Ok(());
    };
    if head.origin.is_some()
        || tail.origin.is_some()
        || u64::from(body.len) < current.entry.size / 2
        || current.entry.size > u64::from(u32::MAX)
    {
        return Ok(());
    }
    let base = &sources[origin.entry as usize];
    let left = origin.offset.min(u64::from(head.len)).min(MAX as u64);
    let end = origin.offset + u64::from(body.len);
    let right = (base.entry.size - end)
        .min(u64::from(tail.len))
        .min(MAX as u64);
    if left.max(right) < MIN as u64 {
        return Ok(());
    }

    let mut old = File::open(&base.path)?;
    let mut new = File::open(&current.path)?;
    let mut buffers = vec![0; 2 * left.max(right) as usize];
    let mut compare = |x, y, len: u64, reverse: bool| -> io::Result<u32> {
        if len < MIN as u64 {
            return Ok(0);
        }
        let (a, b) = buffers[..2 * len as usize].split_at_mut(len as usize);
        old.seek(SeekFrom::Start(x))?;
        new.seek(SeekFrom::Start(y))?;
        old.read_exact(a)?;
        new.read_exact(b)?;
        let pairs = a.iter().zip(b.iter());
        let n = if reverse {
            pairs.rev().take_while(|(x, y)| x == y).count()
        } else {
            pairs.take_while(|(x, y)| x == y).count()
        };
        Ok(if n >= MIN { n as u32 } else { 0 })
    };
    let prefix = compare(origin.offset - left, u64::from(head.len) - left, left, true)?;
    let suffix = compare(end, u64::from(head.len) + u64::from(body.len), right, false)?;
    if prefix + suffix == 0 {
        return Ok(());
    }
    let mut shorter = Recipe {
        length: 8,
        ..Default::default()
    };
    if head.len > prefix {
        shorter.push(None, head.len - prefix);
    }
    origin.offset -= u64::from(prefix);
    shorter.push(Some(origin), body.len + prefix + suffix);
    if tail.len > suffix {
        shorter.push(None, tail.len - suffix);
    }
    *recipe = shorter;
    Ok(())
}

fn plan_sections(sources: &[Source], job: &Job, sample: bool, v6: bool) -> Result<Plan> {
    let mut result = HashMap::<usize, Recipe>::new();
    let mut duplicates = HashMap::new();
    let mut first = HashMap::<(u64, [u8; 32]), usize>::new();
    let mut index = HashMap::<([u8; 32], usize), Origin>::new();
    // Limit each reader to 8 MiB, together at most a quarter of an
    // explicit budget. Also scale down the section index and recipe caps.
    // Running out of either only loses opportunities to save bytes.
    let memory = job.options.memory_mib;
    let (max_readers, index_limit, mut budget) = if memory == 0 {
        (4, INDEX_LIMIT, OPS_LIMIT)
    } else {
        let limit = memory.saturating_mul(1024);
        (
            (memory / 32).clamp(1, 4),
            INDEX_LIMIT.min(limit),
            OPS_LIMIT.min(limit),
        )
    };
    let mut candidates: Vec<_> = sources
        .iter()
        .enumerate()
        .filter(|(_, s)| s.entry.size >= TARGET as u64)
        .collect();
    if candidates.len() < 2 {
        return Ok((duplicates, result));
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(job.options.threads.min(max_readers).min(candidates.len()))
        .build()?;
    if sample {
        sampling::shortlist(&mut candidates, job, &pool, index_limit)?;
        // Adjacent, differently sized high-entropy revisions can share the
        // rolling dictionary without reading every byte twice. Keep exact
        // file references and the exhaustive matcher for the other cases.
        if v6
            && candidates.len() >= 2
            && crate::qf::use_window(
                sources
                    .iter()
                    .filter(|s| !s.entry.dir)
                    .map(|s| s.entry.size),
            )
            && candidates.len() == sources.iter().filter(|s| !s.entry.dir).count()
            && candidates.iter().all(|(_, s)| {
                let mut probe = [0; 1024];
                File::open(&s.path)
                    .and_then(|mut file| {
                        file.seek(SeekFrom::Start(s.entry.size / 2))?;
                        file.read_exact(&mut probe)
                    })
                    .is_ok()
                    && crate::qf::diverse(&probe)
            })
        {
            return Ok((duplicates, result));
        }
        if candidates.len() < 2 {
            return Ok((duplicates, result));
        }
    }
    // Hash equal-size files while we are already reading their sections.
    // Unique lengths need only the per-section digests.
    let mut lengths = HashSet::new();
    let mut repeated = HashSet::new();
    for (_, s) in &candidates {
        if !lengths.insert(s.entry.size) {
            repeated.insert(s.entry.size);
        }
    }
    drop(lengths);
    job.phase("Matching files and sections", candidates.len());
    job.done.store(0, Relaxed);
    job.total
        .store(candidates.iter().map(|(_, s)| s.entry.size).sum(), Relaxed);
    for (batch_id, batch) in candidates.chunks(32).enumerate() {
        let scans = pool.install(|| {
            batch
                .par_iter()
                .enumerate()
                .map(|(k, (_, s))| -> Result<_> {
                    job.check()?;
                    if s.entry.size > PARALLEL_LIMIT {
                        return Ok(None);
                    }
                    let j = batch_id * 32 + k;
                    job.parallel_item(j, &s.entry.name);
                    let hash = repeated.contains(&s.entry.size);
                    let scan = if s.entry.size <= BUFFER_LIMIT {
                        scan_small(s, hash, job)?
                    } else {
                        let mut parts = Vec::new();
                        let file = scan_large(s, hash, job, |part| parts.push(part))?;
                        Fingerprint { file, parts }
                    };
                    job.finished_item(j);
                    Ok(Some(scan))
                })
                .collect::<Result<Vec<_>>>()
        })?;
        // Only this ordered pass can publish origins or choose references.
        for (k, (&(i, s), scan)) in batch.iter().zip(scans).enumerate() {
            job.check()?;
            let mut pending = Vec::new();
            let mut recipe = Recipe {
                length: 8,
                ..Default::default()
            };
            let mut eligible = budget > 0;
            let accept = |part: Part| {
                let mut origin = None;
                if let Some(hash) = part.hash {
                    let key = (hash, part.len);
                    origin = index.get(&key).copied();
                    if origin.is_none() && index.len() + pending.len() < index_limit {
                        pending.push((
                            key,
                            Origin {
                                entry: i as u64,
                                offset: part.offset,
                            },
                        ));
                    }
                }
                if eligible {
                    recipe.push(origin, part.len as u32);
                    eligible = recipe.operations.len() <= budget;
                }
            };
            let digest = if let Some(scan) = scan {
                scan.parts.into_iter().for_each(accept);
                scan.file
            } else {
                job.file_item(batch_id * 32 + k, &s.entry.name, s.entry.size);
                scan_large(s, repeated.contains(&s.entry.size), job, accept)?
            };
            if let Some(hash) = digest {
                let original = *first.entry((s.entry.size, hash)).or_insert(i);
                if original != i {
                    // A whole-file reference must point to an ordinary entry. If
                    // its first copy was provisionally a recipe, promote it before
                    // emission. Recipes never populated the index, so no existing
                    // operation can depend on the removed recipe.
                    if let Some(previous) = result.remove(&original) {
                        budget += previous.operations.len();
                        for (key, mut at) in pending {
                            at.entry = original as u64;
                            index.entry(key).or_insert(at);
                        }
                    }
                    duplicates.insert(i, original);
                    continue;
                }
            }
            if eligible && recipe.length + 8192 < s.entry.size {
                budget -= recipe.operations.len();
                result.insert(i, recipe);
            } else {
                for (key, at) in pending {
                    index.entry(key).or_insert(at);
                }
            }
        }
    }
    Ok((duplicates, result))
}

// Stream literals directly from disk. Only the current operation header is buffered.
struct RecipeReader<'a> {
    source: Option<File>,
    ops: std::slice::Iter<'a, Op>,
    job: &'a Job,
    header: Cursor<Vec<u8>>,
    literal: u64,
}
impl Read for RecipeReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        self.job.check()?;
        let n = self.header.read(out)?;
        if n != 0 {
            return Ok(n);
        }
        if self.literal > 0 {
            let limit = out.len().min(self.literal as usize);
            let source = self
                .source
                .as_mut()
                .ok_or_else(|| io::Error::other("Missing literal source"))?;
            let n = source.read(&mut out[..limit])?;
            if n == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Source shortened",
                ));
            }
            self.job.done.fetch_add(n as u64, Relaxed);
            self.literal -= n as u64;
            return Ok(n);
        }
        let Some(op) = self.ops.next() else {
            return Ok(0);
        };
        self.header.set_position(0);
        let bytes = self.header.get_mut();
        bytes.clear();
        bytes.push(u8::from(op.origin.is_some()));
        bytes.extend(op.len.to_le_bytes());
        if let Some(at) = op.origin {
            bytes.extend(at.entry.to_le_bytes());
            bytes.extend(at.offset.to_le_bytes());
            if let Some(source) = &mut self.source {
                source.seek(SeekFrom::Current(i64::from(op.len)))?;
            }
            self.job.done.fetch_add(u64::from(op.len), Relaxed);
        } else {
            self.literal = u64::from(op.len);
        }
        self.header.read(out)
    }
}
