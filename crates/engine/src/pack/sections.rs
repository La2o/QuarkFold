//! Optional v4. Match content-defined sections of earlier, ordinary files.
//! A referenced file is never itself an index source, bounding dependency depth.
use super::*;
use fastcdc::v2020::StreamCDC;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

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
            source: File::open(&s.path)?,
            ops: self.operations.iter(),
            job,
            header: Cursor::new(s.entry.size.to_le_bytes().to_vec()),
            literal: 0,
        })
    }
}

pub(super) fn plan(
    sources: &[Source],
    duplicates: &HashMap<usize, usize>,
    job: &Job,
) -> Result<HashMap<usize, Recipe>> {
    let mut result = HashMap::new();
    let targets: HashSet<_> = duplicates.values().copied().collect();
    let mut index = HashMap::<([u8; 32], usize), Origin>::new();
    let mut budget = OPS_LIMIT;
    let candidates: Vec<_> = sources
        .iter()
        .enumerate()
        .filter(|(i, s)| s.entry.size >= TARGET as u64 && !duplicates.contains_key(i))
        .collect();
    if candidates.len() < 2 {
        return Ok(result);
    }
    job.phase("Finding matching sections", candidates.len());
    job.done.store(0, Relaxed);
    job.total
        .store(candidates.iter().map(|(_, s)| s.entry.size).sum(), Relaxed);
    for (j, (i, s)) in candidates.into_iter().enumerate() {
        job.check()?;
        job.item(j, &s.entry.name);
        let mut pending = Vec::new();
        let mut recipe = Recipe {
            length: 8,
            ..Default::default()
        };
        let mut eligible = !targets.contains(&i) && budget > 0;
        let mut seen = 0;
        let file = Tracked(File::open(&s.path)?, job).take(s.entry.size + 1);
        for part in StreamCDC::new(file, MIN, TARGET, MAX) {
            job.check()?;
            let part = part?;
            seen += part.length as u64;
            let mut origin = None;
            if part.length >= MIN {
                let key = (Sha256::digest(&part.data).into(), part.length);
                origin = index.get(&key).copied();
                if origin.is_none() && index.len() + pending.len() < INDEX_LIMIT {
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
                recipe.push(origin, part.length as u32);
                eligible = recipe.operations.len() <= budget;
            }
        }
        ensure!(
            seen == s.entry.size,
            "Source length changed: {}",
            s.entry.name
        );
        if eligible && recipe.length + 8192 < s.entry.size {
            budget -= recipe.operations.len();
            result.insert(i, recipe);
        } else {
            for (key, at) in pending {
                index.entry(key).or_insert(at);
            }
        }
    }
    Ok(result)
}

// Stream literals directly from disk. Only the current operation header is buffered.
struct RecipeReader<'a> {
    source: File,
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
            let n = self.source.read(&mut out[..limit])?;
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
            self.source.seek(SeekFrom::Current(i64::from(op.len)))?;
            self.job.done.fetch_add(u64::from(op.len), Relaxed);
        } else {
            self.literal = u64::from(op.len);
        }
        self.header.read(out)
    }
}
