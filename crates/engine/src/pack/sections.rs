//! Legacy v4 and indexed v5. Match content-defined sections of earlier, ordinary files.
//! A referenced file is never itself an index source, bounding dependency depth.
use super::*;
use fastcdc::v2020::{FastCDC, StreamCDC};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

mod sampling;

const SOURCE_TARGET: usize = 4 << 10;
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

#[derive(Clone)]
struct Op {
    origin: Option<Origin>,
    len: u32,
}

#[derive(Clone, Default)]
pub(super) struct Recipe {
    operations: Vec<Op>,
    pub length: u64,
}

impl Recipe {
    pub(super) fn new() -> Self {
        Self {
            operations: Vec::new(),
            length: 8,
        }
    }

    /// Add bytes of an entry, from the given offset on.
    pub(super) fn copy(&mut self, entry: usize, offset: u64, len: u32) {
        let entry = entry as u64;
        self.push(Some(Origin { entry, offset }), len);
    }

    /// Add bytes that no other entry holds.
    pub(super) fn literal(&mut self, len: u32) {
        self.push(None, len);
    }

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

    // Small fingerprints find matching runs across local edits. The reader
    // still requires a 16 KiB copy, including when a run ends at EOF.
    fn keep_long_copies(&mut self) {
        let ops = std::mem::take(&mut self.operations);
        self.length = 8;
        for op in ops {
            self.push(op.origin.filter(|_| op.len >= MIN as u32), op.len);
        }
    }

    /// Count the entries before the planned files in every reference.
    pub(super) fn shift(&mut self, base: usize) {
        for origin in self
            .operations
            .iter_mut()
            .filter_map(|op| op.origin.as_mut())
        {
            origin.entry += base as u64;
        }
    }

    pub(super) fn reader<'a>(&'a self, s: &Source, job: &'a Job) -> Result<impl Read + 'a> {
        Ok(RecipeReader {
            source: if self.operations.iter().any(|op| op.origin.is_none()) {
                Some(open_source(&s.path)?)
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
// Ordinary files retain at most 4096 parts per input. The finer source
// scan has a separate cumulative byte cap across the entire job.
const PARALLEL_LIMIT: u64 = 64 << 20;
type Digest32 = [u8; 32];

struct Part {
    hash: Option<Digest32>,
    offset: u64,
    len: usize,
}

impl Part {
    fn new(offset: u64, data: &[u8], target: usize) -> Self {
        Self {
            hash: (data.len() >= target / 4).then(|| Sha256::digest(data).into()),
            offset,
            len: data.len(),
        }
    }
}

struct Fingerprint {
    file: Option<Digest32>,
    parts: Vec<Part>,
}

fn scan_small(
    s: &Source,
    hash: bool,
    job: &Job,
    target: usize,
    known_ordinary: impl FnOnce(Digest32) -> bool,
) -> Result<Fingerprint> {
    let mut data = vec![0; s.entry.size as usize];
    let mut input = Tracked(open_source(&s.path)?, job);
    input.read_exact(&mut data)?;
    ensure!(
        input.read(&mut [0])? == 0,
        "Source length changed: {}",
        s.entry.name
    );
    let file = hash.then(|| Sha256::digest(&data).into());
    // An exact match from an earlier batch needs no further fingerprints
    // when its origin is already ordinary. Promotions still need all parts.
    if file.is_some_and(known_ordinary) {
        return Ok(Fingerprint {
            file,
            parts: Vec::new(),
        });
    }
    let mut parts = Vec::new();
    for part in FastCDC::new(&data, target / 4, target, target * 4) {
        job.check()?;
        parts.push(Part::new(
            part.offset as u64,
            &data[part.offset..part.offset + part.length],
            target,
        ));
    }
    Ok(Fingerprint { file, parts })
}

// Large files keep the streaming path, with no unbounded fingerprint list.
fn scan_large(
    s: &Source,
    hash: bool,
    job: &Job,
    target: usize,
    mut accept: impl FnMut(Part),
) -> Result<Option<Digest32>> {
    let mut digest = hash.then(Sha256::new);
    let mut seen = 0;
    let file = Tracked(open_source(&s.path)?, job).take(s.entry.size + 1);
    for part in StreamCDC::new(file, target / 4, target, target * 4) {
        job.check()?;
        let part = part?;
        seen += part.length as u64;
        if let Some(hash) = digest.as_mut() {
            hash.update(&part.data);
        }
        accept(Part::new(part.offset, &part.data, target));
    }
    ensure!(
        seen == s.entry.size,
        "Source length changed: {}",
        s.entry.name
    );
    Ok(digest.map(|hash| hash.finalize().into()))
}

pub(super) type Plan = (HashMap<usize, usize>, HashMap<usize, Recipe>);

pub(super) fn plan(sources: &[Source], job: &Job) -> Result<Plan> {
    let options = job.options;
    plan_sections(sources, &HashSet::new(), options, job, (false, false), None)
}

/// Plan new files. Leave out the known ones, which will not be stored.
pub(super) fn indexed_plan(
    sources: &[Source],
    known: &HashSet<usize>,
    options: Options,
    job: &Job,
    v6: bool,
    pair: Option<zip_neighbors::Scans>,
) -> Result<Plan> {
    let dense = v6 && options.preset == Preset::Small;
    let modes = (!options.thorough, v6 && !dense);
    let (copies, mut recipes) = plan_sections(sources, known, options, job, modes, pair)?;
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

    let mut old = open_source(&base.path)?;
    let mut new = open_source(&current.path)?;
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

fn plan_sections(
    sources: &[Source],
    known: &HashSet<usize>,
    options: Options,
    job: &Job,
    (sample, v6): (bool, bool),
    pair: Option<zip_neighbors::Scans>,
) -> Result<Plan> {
    let mut result = HashMap::<usize, Recipe>::new();
    let mut duplicates = HashMap::new();
    let mut first = HashMap::<(u64, [u8; 32]), usize>::new();
    let mut index = HashMap::<([u8; 32], usize), Origin>::new();
    // Limit each reader to 8 MiB, together at most a quarter of an
    // explicit budget. Also scale down the section index and recipe caps.
    // Running out of either only loses opportunities to save bytes.
    let memory = options.memory_mib;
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
        .filter(|(i, s)| s.entry.size >= TARGET as u64 && !known.contains(i))
        .collect();
    if candidates.len() < 2 {
        return Ok((duplicates, result));
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.threads.min(max_readers).min(candidates.len()))
        .build()?;
    let mut fine = HashSet::new();
    if sample {
        // At most 32,768 fine fingerprints, and no more than one eighth
        // of a user-specified index budget. Reuse the existing file samples.
        // Large jobs have room for the rolling frame search. Avoid
        // changing their frame boundaries by splitting individual files.
        let fine_bytes = if v6
            && options.preset == Preset::Balanced
            && sources
                .iter()
                .try_fold(0u64, |sum, s| sum.checked_add(s.entry.size))
                .is_some_and(|total| total < 256 << 20)
        {
            (32 << 20).min(index_limit / 8 * (SOURCE_TARGET / 4))
        } else {
            0
        };
        fine = sampling::shortlist(
            &mut candidates,
            job,
            &pool,
            index_limit,
            fine_bytes as u64,
            pair,
        )?;
        // Adjacent, differently sized high-entropy revisions can share the
        // rolling dictionary without reading every byte twice. Keep exact
        // file references and the exhaustive matcher for the other cases.
        if v6
            && pair.is_none()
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
                .map(|(k, (id, s))| -> Result<_> {
                    job.check()?;
                    if s.entry.size > PARALLEL_LIMIT {
                        return Ok(None);
                    }
                    let j = batch_id * 32 + k;
                    job.parallel_item(j, &s.entry.name);
                    let hash = repeated.contains(&s.entry.size);
                    let target = if fine.contains(id) {
                        SOURCE_TARGET
                    } else {
                        TARGET
                    };
                    let scan = if s.entry.size <= BUFFER_LIMIT {
                        scan_small(s, hash, job, target, |digest| {
                            first
                                .get(&(s.entry.size, digest))
                                .is_some_and(|id| !result.contains_key(id))
                        })?
                    } else {
                        let mut parts = Vec::new();
                        let file = scan_large(s, hash, job, target, |part| parts.push(part))?;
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
                scan_large(s, repeated.contains(&s.entry.size), job, TARGET, accept)?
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
            if eligible && fine.contains(&i) {
                recipe.keep_long_copies();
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

#[test]
fn ordinary_duplicate_requires_an_exact_digest_and_eof() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("duplicate");
    let bytes = vec![0x42; 2 * TARGET];
    let digest: Digest32 = Sha256::digest(&bytes).into();
    fs::write(&path, &bytes)?;
    let job = Job::default();
    let (sources, _) = collect(std::slice::from_ref(&path), None, &job)?;
    let scan = |known| {
        scan_small(&sources[0], true, &job, TARGET, |key| {
            known && key == digest
        })
    };
    let duplicate = scan(true)?;
    assert_eq!(duplicate.file, Some(digest));
    assert!(duplicate.parts.is_empty());
    // A provisional recipe may have to become an index source.
    assert!(!scan(false)?.parts.is_empty());
    fs::write(&path, vec![0x43; bytes.len()])?;
    assert!(!scan(true)?.parts.is_empty());
    fs::write(&path, vec![0x42; bytes.len() + 1])?;
    assert!(scan(true).is_err());
    fs::write(&path, &bytes[..bytes.len() - 1])?;
    assert!(scan(true).is_err());
    Ok(())
}

#[test]
fn fine_sections_keep_only_coalesced_compatible_copies() {
    let mut recipe = Recipe {
        length: 8,
        ..Default::default()
    };
    let copy = |offset| Some(Origin { entry: 3, offset });
    recipe.push(None, 1);
    recipe.push(copy(0), 4096);
    recipe.push(None, 3);
    for i in 0..4 {
        recipe.push(copy(32768 + i * 4096), 4096);
    }
    // A shifted run and an adjacent run in another file cannot combine.
    recipe.push(copy(65536), 8192);
    recipe.push(
        Some(Origin {
            entry: 4,
            offset: 73728,
        }),
        8192,
    );
    recipe.keep_long_copies();
    assert_eq!(recipe.operations.len(), 3);
    let ops = &recipe.operations;
    assert!(ops[0].origin.is_none());
    assert_eq!(ops[0].len, 4100);
    assert_eq!(ops[1].origin.unwrap().offset, 32768);
    assert_eq!(ops[1].len, MIN as u32);
    assert!(ops[2].origin.is_none());
    assert_eq!(ops[2].len, 16384);
    assert_eq!(recipe.length, 8 + 5 + 4100 + 21 + 5 + 16384);
}

#[test]
fn edited_source_recipe_restores_full_and_selective() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let files = [tmp.path().join("first.c"), tmp.path().join("edited.c")];
    let original = (0..24_000)
        .map(|i| format!("  process_record({i}, key_{:x});\n", i * 97))
        .collect::<String>()
        .into_bytes();
    let mut edited = original.clone();
    for i in (24_000..edited.len()).step_by(48 << 10) {
        edited[i] ^= 1;
    }
    fs::write(&files[0], &original)?;
    fs::write(&files[1], &edited)?;
    let mut job = Job::default();
    job.options.preset = Preset::Balanced;
    let (sources, _) = collect(&files, None, &job)?;
    let (_, recipes) = indexed_plan(&sources, &HashSet::new(), job.options, &job, true, None)?;
    let recipe = &recipes[&1];
    assert!(recipe.length < edited.len() as u64 / 2);
    assert!(
        recipe
            .operations
            .iter()
            .all(|op| op.origin.is_none() || op.len >= MIN as u32)
    );

    let path = tmp.path().join("edits.qfold");
    let full = tmp.path().join("full");
    let selected = tmp.path().join("selected");
    create(&path, &files, &job)?;
    crate::extract(&path, &full, &job)?;
    assert!(fs::read(full.join("first.c"))? == original);
    assert!(fs::read(full.join("edited.c"))? == edited);
    crate::extract_selected(&path, &selected, &["edited.c".into()], &job)?;
    assert!(fs::read(selected.join("edited.c"))? == edited);
    assert!(!selected.join("first.c").exists());
    Ok(())
}
