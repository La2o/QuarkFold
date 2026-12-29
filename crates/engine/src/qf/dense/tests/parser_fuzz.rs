//! Changes inside LZMA and PPMd blocks. The name puts this campaign in the
//! daily job. It needs a debug build, because only there the model in
//! vendor/ppmd-turbo checks each access to its memory.
use super::*;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The content of a block and its payload.
type Block = (Vec<u8>, Vec<u8>);

fn blocks(kind: u8) -> io::Result<Vec<Block>> {
    let mut calls = varied(5, 3000);
    for at in (0..calls.len() - 5).step_by(40) {
        calls[at] = 0xe8;
        calls[at + 1..at + 5].copy_from_slice(&(9000 - at as i32).to_le_bytes());
    }
    let samples = (0..1000u16).flat_map(|i| (i * 9 + i % 7 * i).to_le_bytes());
    [varied(4, 1024), calls, samples.collect(), varied(6, 4096)]
        .into_iter()
        .map(|raw| {
            let data = match kind {
                PPMD => ppm(&raw)?,
                ADDRESS => {
                    let mut data = raw.clone();
                    branch::transform(&mut data, false);
                    lz(&data)?
                }
                DELTA => lz(&delta::forward(&raw))?,
                SHUFFLED => [vec![4], lz(&shuffle::forward(&raw, 4))?].concat(),
                _ => lz(&raw)?,
            };
            Ok((raw, data))
        })
        .collect()
}

#[derive(Default)]
struct Reader {
    out: Vec<u8>,
    ppm: Option<SevenZDecoder>,
    lzma: Option<LzmaDecoder>,
}

impl Reader {
    fn read(&mut self, kind: u8, data: &[u8], n: usize) -> bool {
        // The buffer then starts with zeros. After an error it shows how far
        // the decoder came.
        self.out.clear();
        let (ppm, lzma) = (&mut self.ppm, &mut self.lzma);
        super::super::decode(kind, data, n, &mut self.out, ppm, lzma).is_ok()
    }

    fn restores(&mut self, kind: u8, (raw, data): &Block) {
        assert!(self.read(kind, data, raw.len()) && self.out == *raw);
    }
}

/// Decode without the checks at the end of a block, which nearly every changed
/// stream fails. Returns whether an independent reader gives as many bytes.
fn same_symbols(data: &[u8], n: usize, memory: u32) -> bool {
    let params = Params::new(ORDER, memory).unwrap();
    let mut reader = SevenZDecoder::new(params, Some(n as u64)).unwrap();
    let mut out = vec![0; n];
    let ours = reader.decode(data, true, &mut out);
    let mut expected = vec![0; n];
    let both = ours.is_ok_and(|step| step.produced == n)
        && ppmd_rust::Ppmd7Decoder::new(data, ORDER, memory)
            .is_ok_and(|mut reader| reader.read_exact(&mut expected).is_ok());
    assert!(!both || out == expected);
    both
}

fn change_blocks(kind: u8) -> io::Result<()> {
    let seeds = blocks(kind)?;
    // Both decoders below would accept these in the same way.
    for (raw, data) in &seeds {
        let mut reader = Reader::default();
        assert!(!reader.read(kind, &[data, &[0][..]].concat(), raw.len()));
        if kind == SHUFFLED {
            for stride in [0, 1, 65] {
                let changed = [&[stride], &data[1..]].concat();
                assert!(!reader.read(kind, &changed, raw.len()));
            }
        }
    }
    // Only plain LZMA blocks leave their decoder for the next block.
    let first = if kind == PPMD { PPMD } else { LZMA };
    let earlier = blocks(first)?;
    let (accepted, compared) = (AtomicU32::new(0), AtomicU32::new(0));
    let check = |rng: &mut crate::parser_fuzz::Mutator| {
        let (raw, data) = &seeds[rng.draw(seeds.len())];
        let mut data = rng.change(data);
        if rng.draw(4) == 0 {
            // Keep a decoder busy that needs more input than before.
            data.extend((0..rng.draw(4096)).map(|_| rng.draw(256) as u8));
        }
        let n = match rng.draw(8) {
            0 => 1 + rng.draw(64 << 10),
            1 => 1 + rng.draw(2 * raw.len()),
            _ => raw.len(),
        };
        let (mut fresh, mut reused) = (Reader::default(), Reader::default());
        reused.restores(first, &earlier[rng.draw(earlier.len())]);
        let valid = fresh.read(kind, &data, n);
        assert_eq!(reused.read(kind, &data, n), valid);
        assert!(reused.out == fresh.out);
        assert!(!valid || fresh.out.len() == n);
        accepted.fetch_add(u32::from(valid), Relaxed);
        if kind == PPMD {
            // Blocks this short never fill the 16 MiB that archives use. A
            // small model runs full and starts again.
            let memory = 2048 << rng.draw(9);
            compared.fetch_add(u32::from(same_symbols(&data, n, memory)), Relaxed);
        }
        let good = &seeds[rng.draw(seeds.len())];
        fresh.restores(kind, good);
        reused.restores(kind, good);
    };
    // The PPMd model takes most of the time.
    let default = if kind == PPMD { 64 } else { 256 };
    let cases = crate::parser_fuzz::counted("QFOLD_DENSE_CASES", default, check);
    let (accepted, compared) = (accepted.into_inner(), compared.into_inner());
    eprintln!("Kind {kind}: {accepted} accepted, {compared} compared with ppmd-rust");
    assert!(kind != PPMD || cases < 64 || compared > 0);
    Ok(())
}

#[test]
fn lzma_blocks() -> io::Result<()> {
    change_blocks(LZMA)
}

#[test]
fn ppmd_blocks() -> io::Result<()> {
    change_blocks(PPMD)
}

#[test]
fn address_blocks() -> io::Result<()> {
    change_blocks(ADDRESS)
}

#[test]
fn delta_blocks() -> io::Result<()> {
    change_blocks(DELTA)
}

#[test]
fn shuffled_blocks() -> io::Result<()> {
    change_blocks(SHUFFLED)
}
