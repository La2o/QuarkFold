//! Random access through the hybrid frame graph. All edges point back by
//! 1..=WINDOW frames, but a chain can span the archive. Never recurse.
use super::{Block, Frame, invalid, take};
use crate::qf::hybrid::{self, PATCH, RETAIN, WINDOW};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Seek, SeekFrom},
    rc::Rc,
};

#[derive(Default)]
pub(crate) struct Selection {
    verified: BTreeMap<usize, Rc<Vec<u8>>>,
}

fn load(input: &mut (impl Read + Seek), (offset, frame): (u64, Frame)) -> io::Result<Block> {
    input.seek(SeekFrom::Start(offset))?;
    let [tag] = take(input)?;
    let mut block = Block::new()?;
    block.load(input, tag, false, true)?;
    if !block.matches(&frame) {
        return Err(invalid());
    }
    block.decode()
}

// Only inspect a dependency's tag and copy table here. The forward pass
// checks its complete header, directory entry, output length and CRC.
fn inspect(input: &mut (impl Read + Seek), (offset, frame): (u64, Frame)) -> io::Result<u8> {
    input.seek(SeekFrom::Start(offset))?;
    let [tag] = take(input)?;
    if tag & RETAIN == 0 {
        return Err(invalid());
    }
    if tag & !RETAIN != PATCH {
        return Ok(0);
    }
    input.seek(SeekFrom::Start(offset + 13))?;
    hybrid::dependencies(input.take(u64::from(frame.packed)))
}

fn enqueue(pending: &mut BTreeSet<usize>, i: usize, mask: u8) -> io::Result<()> {
    for n in 0..WINDOW {
        if mask & (1 << n) != 0 {
            pending.insert(i.checked_sub(1 + n).ok_or_else(invalid)?);
        }
    }
    Ok(())
}

impl Selection {
    fn store(&mut self, i: usize, bytes: Rc<Vec<u8>>) {
        self.verified.insert(i, bytes);
        while self.verified.len() > WINDOW {
            self.verified.pop_first();
        }
    }

    fn resolve(&self, i: usize, block: &mut Block) -> io::Result<()> {
        if block.kind == PATCH {
            hybrid::restore_with(&block.payload, block.len, &mut block.bytes, |back| {
                if !(1..=WINDOW as u8).contains(&back) {
                    return Err(invalid());
                }
                let source = i.checked_sub(back as usize).ok_or_else(invalid)?;
                self.verified
                    .get(&source)
                    .map(|bytes| bytes.as_slice())
                    .ok_or_else(invalid)
            })?;
            if crc32fast::hash(&block.bytes) != block.crc {
                return Err(invalid());
            }
        }
        Ok(())
    }

    pub(crate) fn read(
        &mut self,
        input: &mut (impl Read + Seek),
        index: usize,
        mut locate: impl FnMut(usize) -> io::Result<(u64, Frame)>,
    ) -> io::Result<Rc<Vec<u8>>> {
        if let Some(data) = self.verified.get(&index) {
            return Ok(data.clone());
        }
        let mut target = load(input, locate(index)?)?;
        if target.kind == PATCH {
            let mut pending = BTreeSet::new();
            enqueue(
                &mut pending,
                index,
                hybrid::dependencies(target.payload.as_slice())?,
            )?;
            let mut needed = Vec::new();
            while let Some(i) = pending.pop_last() {
                if !self.verified.contains_key(&i) {
                    enqueue(&mut pending, i, inspect(input, locate(i)?)?)?;
                }
                needed.push(i);
            }
            // Preserve verified sources needed later in the traversal. A new
            // branch may start far behind the current eight-frame window.
            let mut saved = std::mem::take(&mut self.verified);
            for i in needed.into_iter().rev() {
                let data = if let Some(bytes) = saved.remove(&i) {
                    bytes
                } else {
                    let mut source = load(input, locate(i)?)?;
                    if !source.retain {
                        return Err(invalid());
                    }
                    self.resolve(i, &mut source)?;
                    Rc::new(source.bytes)
                };
                self.store(i, data);
            }
            self.resolve(index, &mut target)?;
            for (i, bytes) in saved {
                if i < index && index - i < WINDOW {
                    self.store(i, bytes);
                }
            }
        }
        // Share verified data with the output cursor. A second full frame
        // copy is unnecessary even if the cursor outlives cache eviction.
        let bytes = Rc::new(target.bytes);
        if target.retain {
            self.store(index, Rc::clone(&bytes));
        }
        Ok(bytes)
    }
}

#[test]
fn selection_walks_long_chains_and_reuses_checked_sources() -> io::Result<()> {
    let mut stream = Vec::new();
    let mut index = Vec::new();
    let bytes = vec![42u8; 4096];
    let crc = crc32fast::hash(&bytes);
    for i in 0..1024 {
        let mut payload = Vec::new();
        if i == 0 {
            payload.extend_from_slice(&bytes);
        } else {
            payload.extend_from_slice(&1u16.to_le_bytes());
            payload.push(1);
            payload.extend_from_slice(&[0; 8]);
            payload.extend_from_slice(&4096u32.to_le_bytes());
            payload.push(0);
        }
        let packed = payload.len() as u32;
        index.push((
            stream.len() as u64,
            Frame {
                raw: 4096,
                packed,
                crc,
            },
        ));
        stream.push(RETAIN | if i == 0 { super::RAW } else { PATCH });
        stream.extend_from_slice(&4096u32.to_le_bytes());
        stream.extend_from_slice(&packed.to_le_bytes());
        stream.extend_from_slice(&crc.to_le_bytes());
        stream.extend(payload);
    }
    let mut reader = io::Cursor::new(stream);
    let mut selection = Selection::default();
    for (target, limit) in [(1022, 1023), (1023, 1), (1022, 0), (90, 91)] {
        let mut loaded = BTreeSet::new();
        let out = selection.read(&mut reader, target, |i| {
            loaded.insert(i);
            Ok(index[i])
        })?;
        assert_eq!(*out, bytes);
        assert!(Rc::ptr_eq(&out, &selection.verified[&target]));
        assert_eq!(loaded.len(), limit);
        assert!(selection.verified.len() <= WINDOW);
    }
    Ok(())
}
