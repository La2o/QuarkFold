//! Encrypted and split RAR 5 archives, read one file after the other and all at once.

use std::fs::File;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rar_reader::{volume_path, Archive, Error, LimitKind, Limits, Target};

const FILES: [(&str, usize, u32); 5] = [
    ("folder/inner/empty.txt", 0, 0),
    ("folder/inner/last.txt", 3000, 0x42b2_cfff),
    ("folder/note.txt", 777, 0x7391_d171),
    ("noise.bin", 5001, 0x2e52_0e69),
    ("words.txt", 20000, 0xbcaf_387d),
];

fn path(folder: &str, name: &str) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fixtures.join(folder).join(name)
}

fn open(path: &Path, limits: Limits, password: Option<&str>) -> Result<Archive<File>, Error> {
    let next = |i| match File::open(volume_path(path, i).unwrap()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        f => f.map(Some),
    };
    Archive::with_password(File::open(path)?, next, limits, password)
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

fn check(files: &[(usize, Vec<u8>)], a: &Archive<File>, context: &str) {
    let mut have: Vec<_> = files
        .iter()
        .map(|(i, d)| (&a.entries()[*i].name[..], d.len(), crc32fast::hash(d)))
        .collect();
    have.sort();
    assert_eq!(have, FILES, "{context}");
}

#[test]
fn every_way_of_reading_gives_the_same_bytes() {
    for name in [
        "split.part1.rar",
        "solid.rar",
        "locked.rar",
        "locked-names.rar",
        "locked-split.part1.rar",
        "locked-stored.part1.rar",
    ] {
        let path = path("quarkfold", name);
        let open = || open(&path, Limits::default(), Some("abc")).unwrap();
        let mut a = open();
        let list: Vec<_> = (0..a.entries().len())
            .filter(|&i| a.entries()[i].is_file())
            .collect();
        let one = list.iter().map(|&i| (i, a.extract_to_vec(i).unwrap()));
        let one: Vec<_> = one.collect();
        check(&one, &a, name);
        // The last file first: a solid stream has to begin again.
        for &i in list.iter().rev() {
            a.test(i).unwrap();
        }
        for threads in [1, 4] {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
            pool.build().unwrap().install(|| {
                let (mut a, out) = (open(), Out::default());
                a.extract_all(&list, &out, true).unwrap();
                check(&out.0.into_inner().unwrap(), &a, name);
                open().extract_all(&list, &Out::default(), false).unwrap();
                // Only the last one, which may need those before it.
                let (mut a, out) = (open(), Out::default());
                a.extract_all(&list[4..], &out, true).unwrap();
                assert_eq!(out.0.into_inner().unwrap(), one[4..]);
            });
        }
    }
}

#[test]
fn passwords_are_asked_for_and_checked() {
    for name in ["locked-names.rar", "locked-stored.part1.rar"] {
        let path = path("quarkfold", name);
        let with = |password| open(&path, Limits::default(), password).unwrap_err();
        assert!(matches!(with(None), Error::PasswordRequired), "{name}");
        assert!(matches!(with(Some("abd")), Error::WrongPassword), "{name}");
    }
    for name in ["locked.rar", "locked-split.part1.rar"] {
        let path = path("quarkfold", name);
        let with = |password| {
            let mut a = open(&path, Limits::default(), password).unwrap();
            let all = a.extract_all(&[0, 1], &Out::default(), true).unwrap_err();
            (a.test(1).unwrap_err(), all)
        };
        let none = with(None);
        assert!(
            matches!(
                none,
                (Error::PasswordRequired, (0, Error::PasswordRequired))
            ),
            "{name} {none:?}"
        );
        let wrong = with(Some("abd"));
        assert!(
            matches!(wrong, (Error::WrongPassword, (0, Error::WrongPassword))),
            "{name} {wrong:?}"
        );
    }
}

/// RAR uses 127 UTF-16 units of a password, even if that splits a character.
#[test]
fn long_passwords_are_cut_as_rar_does() {
    let long = "a".repeat(128);
    let half = "a".repeat(126) + "\u{1f600}b";
    for (name, good, bad) in [
        ("locked-long.rar", [&long, &long[..127]], &long[..126]),
        ("locked-half.rar", [&half, &half[..130]], &half[..126]),
    ] {
        let test = |password: &str| {
            let password = Some(password);
            open(&path("quarkfold", name), Limits::default(), password)?.test(0)
        };
        for password in good {
            test(password).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        assert!(matches!(test(bad), Err(Error::WrongPassword)), "{name}");
    }
}

/// Archives that other people made. One file has a password of its own.
#[test]
fn libarchives_encrypted_archives() {
    for (name, own) in [
        ("rar5_encrypted", true),
        ("rar5_encrypted_filenames", false),
        ("rar5_solid_encrypted", false),
        ("rar5_solid_encrypted_filenames", false),
    ] {
        let path = path("libarchive", &format!("test_read_format_{name}.rar"));
        let mut a = open(&path, Limits::default(), Some("password")).unwrap();
        for i in 0..4 {
            match a.test(i) {
                Err(Error::WrongPassword) if own && i == 3 => {}
                r => r.unwrap_or_else(|e| panic!("{name} {i}: {e}")),
            }
        }
        if own {
            let mut a = open(&path, Limits::default(), Some("password2")).unwrap();
            a.test(3).unwrap();
        }
    }
}

/// Position of the first file's encryption record, and of the header around it.
fn record(d: &[u8]) -> (usize, usize, usize) {
    // The signature, then the main header.
    let start = 8 + 5 + usize::from(d[12]);
    let (size, n) = match d[start + 4] {
        b if b < 128 => (usize::from(b), 1),
        b => (usize::from(b & 127) | usize::from(d[start + 5]) << 7, 2),
    };
    let at = d[start..].windows(4).position(|w| w == [1, 0, 3, 15]);
    (start + at.unwrap(), start, n + size)
}

fn sealed(d: &mut [u8], start: usize, size: usize) {
    let crc = crc32fast::hash(&d[start + 4..start + 4 + size]);
    d[start..start + 4].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn damaged_checks_and_hostile_counts() {
    let good = std::fs::read(path("quarkfold", "locked.rar")).unwrap();
    let (at, start, size) = record(&good);
    let read = |d: &[u8], password, limits| {
        let mut a = Archive::with_password(Cursor::new(d), |_| Ok(None), limits, Some(password))?;
        a.extract_to_vec(0)?;
        a.extract_to_vec(1)
    };
    // Without a valid check the checksum tells a wrong password.
    let mut d = good.clone();
    d[at + 4 + 32] ^= 1;
    sealed(&mut d, start, size);
    assert_eq!(read(&d, "abc", Limits::default()).unwrap().len(), 3000);
    let mut a = Archive::with_password(
        Cursor::new(&d[..]),
        |_| Ok(None),
        Limits::default(),
        Some("abd"),
    )
    .unwrap();
    assert!(matches!(a.test(0), Err(Error::WrongPassword)));
    // More rounds than the format allows, and more than the limit.
    d[at + 3] = 25;
    sealed(&mut d, start, size);
    let e = read(&d, "abc", Limits::default());
    assert!(matches!(e, Err(Error::Corrupt(_))), "{e:?}");
    let mut limits = Limits::default();
    limits.max_key_rounds = 1 << 14;
    let e = read(&good, "abc", limits);
    assert!(
        matches!(e, Err(Error::Limit(LimitKind::KeyRounds))),
        "{e:?}"
    );
    // The right password, but damaged data.
    let mut d = good.clone();
    let n = d.len();
    d[n - 2000] ^= 1;
    let mut a = Archive::with_password(
        Cursor::new(&d[..]),
        |_| Ok(None),
        Limits::default(),
        Some("abc"),
    )
    .unwrap();
    let e = (0..5).find_map(|i| a.test(i).err());
    assert!(
        matches!(e, Some(Error::Corrupt(_) | Error::ChecksumMismatch)),
        "{e:?}"
    );
}

/// The source can end the search for a key.
#[test]
fn making_a_key_can_be_stopped() {
    struct Stopping(Cursor<Vec<u8>>);
    impl io::Read for Stopping {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if out.is_empty() {
                return Err(io::Error::other("stopped"));
            }
            self.0.read(out)
        }
    }
    impl io::Seek for Stopping {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.0.seek(to)
        }
    }
    let data = std::fs::read(path("quarkfold", "locked-names.rar")).unwrap();
    let source = Stopping(Cursor::new(data));
    let r = Archive::with_password(source, |_| Ok(None), Limits::default(), Some("abc"));
    assert!(matches!(r, Err(Error::Io(e)) if e.to_string() == "stopped"));
}
