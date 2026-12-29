//! The fast RAR 5 decoder against the ported one, with intact and with damaged data. Each accepted
//! stream must give the same bytes, and reading on several threads must agree with reading one
//! file after the other. `RAR_ROUNDS` sets how many times each stream is damaged, and
//! `RAR_ARCHIVES` names more archives, separated by `;`.
//!
//! ```bash
//! cargo test --release --features compare --test damage
//! ```

use std::io::{self, Cursor};
use std::path::Path;
use std::sync::Mutex;

use rar_reader::{fuzz_internals, Archive, Limits, Target};

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn hurt(d: &mut Vec<u8>, r: &mut Random, from: usize) {
    for _ in 0..1 + r.below(3) {
        let i = from + r.below(d.len() - from);
        match r.below(4) {
            0 => d[i] ^= 1 << r.below(8),
            1 => d[i] = r.below(256) as u8,
            2 => {
                let j = (i + r.below(40)).min(d.len());
                d[i..j].fill(0);
            }
            _ if r.below(8) == 0 => d.truncate(i.max(1)),
            _ => {
                let j = from + r.below(d.len() - from);
                d.swap(i, j);
            }
        }
        if d.len() <= from + 1 {
            return;
        }
    }
}

/// Makes the block headers valid again, so that damage reaches the decoder.
fn heal(d: &mut [u8]) {
    let mut at = 0;
    while at + 6 < d.len() {
        let n = (d[at] >> 3 & 3) as usize + 1;
        if n > 3 {
            d[at] &= !0x18;
            continue;
        }
        let bytes = &d[at + 2..at + 2 + n];
        let size = bytes.iter().rev().fold(0, |a, &b| a << 8 | b as usize);
        d[at + 1] = bytes.iter().fold(0x5a ^ d[at], |a, b| a ^ b);
        at += 2 + n + size;
    }
}

#[derive(Default)]
struct Out(Mutex<Vec<(usize, Vec<u8>)>>);

impl Target for Out {
    type File = Vec<u8>;
    fn open(&self, _: usize) -> io::Result<Vec<u8>> {
        Ok(Vec::new())
    }
    fn close(&self, i: usize, file: Vec<u8>) -> io::Result<()> {
        self.0.lock().unwrap().push((i, file));
        Ok(())
    }
}

fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_entry_size = 64 << 20;
    l
}

fn archives() -> Vec<(String, Vec<u8>)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut paths = Vec::new();
    for folder in ["libarchive", "quarkfold"] {
        let list = std::fs::read_dir(fixtures.join(folder)).unwrap();
        paths.extend(list.map(|e| e.unwrap().path()));
    }
    if let Ok(more) = std::env::var("RAR_ARCHIVES") {
        paths.extend(more.split(';').map(Into::into));
    }
    paths.sort();
    let named = |p: &std::path::PathBuf| p.to_string_lossy().into_owned();
    let read = paths.iter().map(|p| (named(p), std::fs::read(p).unwrap()));
    read.collect()
}

fn rounds() -> usize {
    let n = std::env::var("RAR_ROUNDS").ok();
    n.map_or(60, |n| n.parse().unwrap())
}

#[test]
fn streams_agree_with_the_ported_decoder() {
    let mut r = Random(0x9e37_79b9_7f4a_7c15);
    let (mut accepted, mut refused, mut only_new, mut only_old) = (0, 0, 0, 0);
    for (name, data) in archives() {
        let Ok(mut a) = Archive::with_limits(Cursor::new(&data[..]), limits()) else {
            continue;
        };
        for i in 0..a.entries().len().min(40) {
            let Some((packed, size, window)) = fuzz_internals::rar5_packed(&mut a, i) else {
                continue;
            };
            if size > 3 << 20 || packed.len() < 8 {
                continue;
            }
            for k in 0..rounds() {
                let mut d = packed.clone();
                if k > 0 {
                    hurt(&mut d, &mut r, 0);
                }
                if k % 4 != 1 {
                    heal(&mut d);
                }
                let [old, new, round] = fuzz_internals::rar5_compare(&d, size, window);
                assert_eq!(new.1.is_some(), round.1.is_some(), "{name} {i} {k}");
                assert!(
                    new.0 == round.0,
                    "{name} {i} {k}: the window's length matters"
                );
                match (&old.1, &new.1) {
                    (None, None) => {
                        assert!(old.0 == new.0, "{name} {i} {k}: different bytes");
                        accepted += 1;
                    }
                    (Some(_), Some(_)) => refused += 1,
                    // Nothing intact may be refused.
                    (None, Some(e)) => {
                        assert!(k > 0, "{name} {i}: {e}");
                        only_new += 1;
                    }
                    (Some(_), None) => only_old += 1,
                }
            }
        }
    }
    println!("accepted {accepted}, refused {refused}, only by the new one {only_new}, only by the old one {only_old}");
    assert!(accepted > 0 && (refused > 0 || rounds() < 2));
}

#[test]
fn threads_agree_with_one_file_after_the_other() {
    let mut r = Random(0x2545_f491_4f6c_dd1d);
    let pools = [1, 8].map(|n| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n);
        pool.build().unwrap()
    });
    let (mut good, mut bad) = (0, 0);
    for (name, data) in archives() {
        // A pattern of 20 MB in the largest fixture would take most of the time.
        if data.len() > 4 << 20 || name.contains("multi_lzss") {
            continue;
        }
        let small = |a: &Archive<Cursor<&[u8]>>| {
            let sizes = a.entries().iter().map(|e| e.size);
            sizes.fold(0u64, u64::saturating_add) < 16 << 20
        };
        for k in 0..rounds() {
            let mut d = data.clone();
            if k > 0 {
                hurt(&mut d, &mut r, 60.min(data.len() / 2));
            }
            let open = || {
                let source = Cursor::new(&d[..]);
                Archive::with_password(source, |_| Ok(None), limits(), Some("abc"))
            };
            let Ok(mut a) = open() else { continue };
            if k > 0 && !small(&a) {
                break;
            }
            let list: Vec<_> = (0..a.entries().len())
                .filter(|&i| a.entries()[i].is_file())
                .collect();
            let mut one = Vec::new();
            let mut failed = false;
            for &i in &list {
                match a.extract_to_vec(i) {
                    Ok(v) => one.push((i, v)),
                    Err(_) => {
                        failed = true;
                        break;
                    }
                }
            }
            for pool in &pools {
                let out = Out::default();
                let got = pool.install(|| open().unwrap().extract_all(&list, &out, true));
                let tested = pool.install(|| open().unwrap().extract_all(&list, &out, false));
                assert_eq!(got.is_err(), failed, "{name} {k} {got:?}");
                assert_eq!(tested.is_err(), failed, "{name} {k} {tested:?}");
                let mut got = out.0.into_inner().unwrap();
                got.sort();
                if failed {
                    // What was finished before the failure must be right.
                    let known = one.iter().filter_map(|(i, v)| {
                        let g = got.iter().find(|g| g.0 == *i)?;
                        Some(g.1 == *v)
                    });
                    assert!(known.into_iter().all(|same| same), "{name} {k}");
                } else {
                    assert!(got == one, "{name} {k}: different bytes");
                }
            }
            if failed {
                bad += 1;
            } else {
                good += 1;
            }
        }
    }
    println!("read {good}, refused {bad}");
    assert!(good > 0);
}
