//! Data that RAR does not write. All ways of reading must agree about it.

mod made;

use std::io::{self, Cursor};
use std::sync::Mutex;

use made::{archive, Block, Entry, MATCH};
use rar_reader::{Archive, Error, Target, Unsupported};

#[derive(Default)]
struct Out(Mutex<Files>);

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

type Files = Vec<(usize, Vec<u8>)>;

/// Reads the files `list` one after the other, and all at once with one and with four threads.
fn read(data: &[u8], list: &[usize]) -> [Result<Files, Error>; 3] {
    let open = || Archive::new(Cursor::new(data)).unwrap();
    let mut a = open();
    let one = list.iter().map(|&i| Ok((i, a.extract_to_vec(i)?)));
    let one = one.collect::<Result<_, _>>();
    let [first, second] = [1, 4].map(|threads| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
        pool.build().unwrap().install(|| {
            let out = Out::default();
            let done = open().extract_all(list, &out, true);
            let tested = open().extract_all(list, &Out::default(), false);
            assert_eq!(done.is_ok(), tested.is_ok(), "{done:?} {tested:?}");
            done.map_err(|e| e.1)?;
            let mut files = out.0.into_inner().unwrap();
            files.sort();
            Ok(files)
        })
    });
    [one, first, second]
}

/// How many matches make a file small, and large enough for several threads.
const MATCHES: [usize; 2] = [1, 2000];

#[test]
fn a_symbol_may_not_go_past_its_block() {
    for matches in MATCHES {
        for whole in [true, false] {
            let mut b = Block::first();
            b.literal();
            b.run();
            b.again(matches - 1);
            let mut data = b.end(false);
            let mut b = Block::default();
            (0..3).for_each(|_| b.literal());
            b.again(1);
            // The first bit of this one is the last of a byte.
            if whole {
                b.literal();
            } else {
                b.half_literal();
            }
            data.extend(b.end(true));
            let size = 1 + matches * MATCH + 3 + MATCH + 1;
            let archive = archive(false, &[Entry::new("a", size, data)]);
            for r in read(&archive, &[0]) {
                if whole {
                    assert!(r.unwrap()[0].1 == vec![b'A'; size]);
                } else {
                    assert!(matches!(r, Err(Error::Corrupt(_))), "{:?}", r.err());
                }
            }
        }
    }
}

/// More filters than can wait at once, before any data is written out.
#[test]
fn many_short_filters_are_no_error() {
    for matches in MATCHES {
        let mut b = Block::first();
        b.literal();
        b.run();
        b.again(matches - 1);
        for _ in 0..10_000 {
            b.filter(4);
            (0..4).for_each(|_| b.literal());
        }
        let size = 1 + matches * MATCH + 40_000;
        let archive = archive(false, &[Entry::new("a", size, b.end(true))]);
        for r in read(&archive, &[0]) {
            assert!(r.unwrap()[0].1 == vec![b'A'; size]);
        }
    }
}

#[test]
fn unknown_methods_are_refused_everywhere() {
    for matches in MATCHES {
        let mut first = Entry::long("a", matches);
        let mut second = Entry::long("b", 1);
        second.solid = true;
        first.method = 7;
        let mut empty = Entry::new("c", 0, Vec::new());
        empty.method = 6;
        for (data, wanted, method) in [
            (archive(false, &[first.clone()]), 0, 7),
            // The second file needs the first one, which nobody asked for.
            (archive(true, &[first, second]), 1, 7),
            (archive(false, &[empty]), 0, 6),
        ] {
            for r in read(&data, &[wanted]) {
                let error = r.unwrap_err();
                let Error::Unsupported(Unsupported::Method(m)) = error else {
                    panic!("{error:?}")
                };
                assert_eq!(m, method);
            }
        }
    }
}
