use cabinet::{Cabinet, CabinetBuilder, WriteCompression};
use quarkfold_engine::{Format, Job, create, extract, list, read_member, test};
use std::{
    cell::Cell,
    fs,
    io::{self, Cursor, Read, Seek, SeekFrom},
    rc::Rc,
};

const METHODS: [WriteCompression; 4] = [
    WriteCompression::None,
    WriteCompression::MsZip,
    WriteCompression::Lzx { window_order: 16 },
    WriteCompression::Quantum {
        level: 3,
        window_order: 16,
    },
];

/// Counts the bytes read from the archive.
struct Counted(Cursor<Vec<u8>>, Rc<Cell<usize>>);

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.set(self.1.get() + n);
        Ok(n)
    }
}

impl Seek for Counted {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

/// A cabinet of one folder with `count` files of different sizes.
fn folder(method: WriteCompression, count: usize) -> anyhow::Result<(Vec<u8>, Vec<Vec<u8>>)> {
    let files: Vec<Vec<u8>> = (0..count)
        .map(|i| {
            let len = if i % 7 == 3 {
                0
            } else {
                700 + i * 911 % 45_000
            };
            (0..len)
                .map(|at| ((at * (i + 3)) ^ (at >> 6)) as u8)
                .collect()
        })
        .collect();
    let names: Vec<String> = (0..count).map(|i| format!("file-{i:03}")).collect();
    let mut builder = CabinetBuilder::new(method);
    for (name, data) in names.iter().zip(&files) {
        builder.add_file(name, data)?;
    }
    let mut bytes = Cursor::new(Vec::new());
    builder.write(&mut bytes)?;
    Ok((bytes.into_inner(), files))
}

fn fixture(method: WriteCompression, payload: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut builder = CabinetBuilder::new(method);
    builder.add_file(r"ab\one", payload)?;
    builder.add_file("سفر.txt", b"two")?;
    builder.add_file("empty", b"")?;
    let mut bytes = Cursor::new(Vec::new());
    builder.write(&mut bytes)?;
    Ok(bytes.into_inner())
}

#[test]
fn reads_solid_cabinets_with_windows_paths() -> anyhow::Result<()> {
    let data = b"solid CAB\n".repeat(4000);
    for method in METHODS {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("input.CAB");
        let out = dir.path().join("out");
        let job = Job::default();
        fs::write(&archive, fixture(method, &data)?)?;
        assert_eq!(Format::detect(&archive)?, Format::Cab);
        let entries = list(&archive, &job)?;
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "ab/one");
        let summary = test(&archive, &job)?;
        assert_eq!(summary.bytes, data.len() as u64 + 3);
        assert_eq!(extract(&archive, &out, &job)?, summary);
        assert_eq!(fs::read(out.join("ab/one"))?, data);
        assert_eq!(fs::read(out.join("سفر.txt"))?, b"two");
        assert!(fs::read(out.join("empty"))?.is_empty());
        let new = dir.path().join("new.cab");
        assert!(create(&new, &[out], &job).is_err());
        assert!(!new.exists());
    }
    Ok(())
}

#[test]
fn cabinet_folders_are_decoded_once() -> anyhow::Result<()> {
    for method in METHODS {
        let (bytes, files) = folder(method, 40)?;
        let size = bytes.len();
        let count = Rc::new(Cell::new(0));
        let mut cab = Cabinet::new(Counted(Cursor::new(bytes), count.clone()))?;
        // All files, every third one, and files that are left half read.
        for (step, half) in [(1, false), (3, false), (1, true)] {
            // The first member lies before the place, which starts the folder.
            count.set(0);
            for i in (0..files.len()).step_by(step) {
                let mut data = Vec::new();
                let member = cab.read_file(&format!("file-{i:03}"))?;
                if half && i % 2 == 0 {
                    member
                        .take(files[i].len() as u64 / 2)
                        .read_to_end(&mut data)?;
                    assert_eq!(data, files[i][..files[i].len() / 2]);
                } else {
                    member.take(u64::MAX).read_to_end(&mut data)?;
                    assert_eq!(data, files[i]);
                }
            }
            assert!(count.get() <= size, "{} of {size} bytes read", count.get());
        }
        // Any order still gives the right bytes.
        for i in (0..files.len()).rev().chain([5, 5, 30, 2, 39, 0]) {
            assert_eq!(
                cab.read_file_bytes(&format!("file-{i:03}"), 1 << 20)?,
                files[i]
            );
        }
    }
    Ok(())
}

#[test]
fn a_damaged_block_fails_every_member_behind_it() -> anyhow::Result<()> {
    for method in METHODS {
        let (mut bytes, files) = folder(method, 30)?;
        let at = bytes.len() * 2 / 3;
        bytes[at] ^= 0x10;
        let mut cab = Cabinet::new(Cursor::new(bytes.clone()))?;
        let read: Vec<_> = (0..files.len())
            .map(|i| cab.read_file_bytes(&format!("file-{i:03}"), 1 << 20))
            .collect();
        // The same as with a new decoder for every member.
        for (i, result) in read.iter().enumerate() {
            let fresh = Cabinet::new(Cursor::new(bytes.clone()))?
                .read_file_bytes(&format!("file-{i:03}"), 1 << 20);
            assert_eq!(result.as_ref().ok(), fresh.as_ref().ok());
            if let Ok(data) = result {
                assert_eq!(data, &files[i]);
            }
        }
        assert!(read.iter().any(Result::is_err));
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("input.cab");
        fs::write(&archive, &bytes)?;
        assert!(test(&archive, &Job::default()).is_err());
        assert!(extract(&archive, &dir.path().join("out"), &Job::default()).is_err());
        assert!(!dir.path().join("out").exists());
    }
    Ok(())
}

#[test]
fn a_directory_in_another_order_than_the_folder() -> anyhow::Result<()> {
    let (mut bytes, mut files) = folder(WriteCompression::MsZip, 12)?;
    // Exchange the sizes and places of pairs of members in the directory.
    let record = |bytes: &[u8], i: usize| {
        let name = format!("file-{i:03}\0");
        let at = bytes.windows(name.len()).position(|w| w == name.as_bytes());
        at.unwrap() - 16
    };
    for (a, b) in [(0, 11), (1, 6), (4, 5)] {
        let (x, y) = (record(&bytes, a), record(&bytes, b));
        for k in 0..8 {
            bytes.swap(x + k, y + k);
        }
        files.swap(a, b);
    }
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("input.cab");
    let out = dir.path().join("out");
    fs::write(&archive, &bytes)?;
    let job = Job::default();
    let listed: Vec<String> = list(&archive, &job)?.into_iter().map(|e| e.name).collect();
    assert_eq!(listed[0], "file-000");
    assert_eq!(test(&archive, &job)?, extract(&archive, &out, &job)?);
    for (i, data) in files.iter().enumerate() {
        let name = format!("file-{i:03}");
        assert_eq!(&fs::read(out.join(&name))?, data);
        assert_eq!(
            &read_member(&archive, &name, data.len() as u64, 1 << 20, &job)?,
            data
        );
    }
    Ok(())
}

#[test]
fn rejects_invalid_paths_truncation_and_corruption_without_output() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("input.cab");
    let out = dir.path().join("out");
    let job = Job::default();
    let mut bytes = fixture(WriteCompression::None, &[7; 32768])?;
    let pos = bytes.windows(6).position(|s| s == br"ab\one").unwrap();
    for replacement in [br"..\one", br"C:\one", br"ab\NUL", br"\\host"] {
        let mut invalid = bytes.clone();
        invalid[pos..pos + 6].copy_from_slice(replacement);
        fs::write(&archive, invalid)?;
        assert!(list(&archive, &job).is_err());
        assert!(extract(&archive, &out, &job).is_err());
        assert!(!out.exists());
        assert!(!dir.path().join("one").exists());
    }
    fs::write(&archive, &bytes[..bytes.len() - 1])?;
    assert!(list(&archive, &job).is_err());
    assert!(test(&archive, &job).is_err());
    // A late checksum failure must discard previously extracted files too.
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&archive, bytes)?;
    assert!(test(&archive, &job).is_err());
    assert!(extract(&archive, &out, &job).is_err());
    assert!(!out.exists());
    Ok(())
}

#[test]
fn applies_job_limits_to_the_entire_cabinet() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("input.cab");
    fs::write(&archive, fixture(WriteCompression::MsZip, b"one")?)?;
    let mut job = Job::default();
    job.options.max_bytes = 5;
    assert!(list(&archive, &job).is_err());
    job.options.max_bytes = 6;
    job.options.max_entries = 2;
    assert!(test(&archive, &job).is_err());
    Ok(())
}

#[cfg(windows)]
#[test]
fn reads_windows_makecab_output() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let data = b"Windows interoperability\n".repeat(4096);
    fs::write(dir.path().join("source.txt"), &data)?;
    let makecab =
        std::path::PathBuf::from(std::env::var("SystemRoot")?).join("System32/makecab.exe");
    for method in ["MSZIP", "LZX"] {
        let name = format!("{method}.cab");
        let result = std::process::Command::new(&makecab)
            .current_dir(dir.path())
            .args([
                "/D",
                &format!("CompressionType={method}"),
                "source.txt",
                &name,
            ])
            .output()?;
        assert!(result.status.success(), "{result:?}");
        let archive = dir.path().join(name);
        let out = dir.path().join(method);
        let job = Job::default();
        assert_eq!(list(&archive, &job)?[0].name, "source.txt");
        assert_eq!(test(&archive, &job)?, extract(&archive, &out, &job)?);
        assert_eq!(fs::read(out.join("source.txt"))?, data);
    }
    Ok(())
}
