use super::*;

/// Lines of text that are different enough to need all kinds of symbols.
fn text(size: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(size + 100);
    let mut n = 1u32;
    while data.len() < size {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let line = format!("{} item {} of {:x}\n", n >> 24, n >> 20 & 63, n >> 12);
        data.extend(line.bytes());
    }
    data.truncate(size);
    data
}

fn noise(size: usize) -> Vec<u8> {
    let mut seed = 42u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as u8
    };
    (0..size).map(|_| next()).collect()
}

type Files = Vec<(&'static str, Vec<u8>)>;

/// A folder with files of all sizes that matter, and a job for ZIP.
fn sample() -> Result<(tempfile::TempDir, Files)> {
    let dir = tempfile::tempdir()?;
    let files = vec![
        ("empty", Vec::new()),
        ("one", vec![7]),
        ("small.txt", text(3_000)),
        ("noise", noise(5_000)),
        ("sub/ملف عربي.txt", text(90_000)),
        ("sub/exact", text(PIECE)),
        ("sub/large", text(2 * PIECE + 12_345)),
        ("sub/large noise", noise(PIECE + 1)),
        ("two pieces", text(2 * PIECE)),
        ("zeros", vec![0; PIECE + 5]),
    ];
    fs::create_dir(dir.path().join("sub"))?;
    fs::create_dir(dir.path().join("Ordner ä"))?;
    for (name, data) in &files {
        fs::write(dir.path().join(name), data)?;
    }
    Ok((dir, files))
}

fn pack(dir: &Path, job: &Job) -> Result<Vec<u8>> {
    let (sources, _) = collect(&[dir.to_path_buf()], None, job)?;
    let mut out = Cursor::new(Vec::new());
    write_zip(&mut out, &sources, b"a comment", job)?;
    Ok(out.into_inner())
}

fn job(threads: usize, preset: Preset) -> Job {
    let mut job = Job::default();
    (job.options.threads, job.options.preset) = (threads, preset);
    job
}

#[test]
fn the_archive_is_the_same_for_any_number_of_threads() -> Result<()> {
    let (dir, files) = sample()?;
    for preset in [Preset::Fast, Preset::Balanced] {
        let alone = job(1, preset);
        let archive = pack(dir.path(), &alone)?;
        let size: usize = files.iter().map(|f| f.1.len()).sum();
        assert_eq!(alone.done.load(Relaxed), size as u64);
        for threads in [2, 3, 8] {
            assert!(archive == pack(dir.path(), &job(threads, preset))?);
        }
        let mut zip = ZipArchive::new(Cursor::new(&archive[..]))?;
        assert_eq!(zip.comment(), b"a comment");
        // The root, two folders and the files.
        assert_eq!(zip.len(), files.len() + 3);
        let root = dir.path().file_name().unwrap().to_str().unwrap();
        for (name, data) in &files {
            let mut entry = zip.by_name(&format!("{root}/{name}"))?;
            // Whatever does not shrink is stored.
            let stored = entry.compression() == zip::CompressionMethod::Stored;
            assert_eq!(stored, data.len() < 2 || name.contains("noise"), "{name}");
            let mut restored = Vec::new();
            entry.read_to_end(&mut restored)?;
            assert!(restored == *data, "{name}");
        }
    }
    Ok(())
}

#[test]
fn protected_files_open_with_the_password_only() -> Result<()> {
    let (dir, files) = sample()?;
    let mut job = job(4, Preset::Fast);
    job.set_password("كلمة السر".into())?;
    let archive = pack(dir.path(), &job)?;
    let mut zip = ZipArchive::new(Cursor::new(&archive[..]))?;
    let root = dir.path().file_name().unwrap().to_str().unwrap();
    for (name, data) in &files {
        let i = zip.index_for_name(&format!("{root}/{name}")).unwrap();
        assert!(zip.by_index(i).is_err() && zip.by_index_decrypt(i, b"other").is_err());
        let mut entry = zip.by_index_decrypt(i, "كلمة السر".as_bytes())?;
        // The checksum would tell the content of a tiny file.
        assert_eq!(entry.crc32() == 0, data.len() < 20, "{name}");
        let mut restored = Vec::new();
        entry.read_to_end(&mut restored)?;
        assert!(restored == *data, "{name}");
    }
    Ok(())
}

/// The containers of the zip crate are known to work everywhere. Ours must not
/// differ from them where both store the data as it is.
#[test]
fn headers_are_those_of_the_zip_crate() -> Result<()> {
    use zip::write::SimpleFileOptions;
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("ملفات"))?;
    fs::write(dir.path().join("ملفات/noise"), noise(3_000))?;
    fs::write(dir.path().join("one"), [1])?;
    fs::write(dir.path().join("large noise"), noise(PIECE + 9))?;
    let job = Job::default();
    let (mut sources, _) = collect(&[dir.path().to_path_buf()], None, &job)?;
    for mode in [None, Some(0o640)] {
        sources.iter_mut().for_each(|s| s.mode = mode);
        let mut expected = zip::ZipWriter::new(Cursor::new(Vec::new()));
        expected.set_raw_comment(b"x".as_slice().into())?;
        for s in &sources {
            let time = time::OffsetDateTime::from(s.metadata.modified()?);
            let mut options = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .last_modified_time(
                    time::PrimitiveDateTime::new(time.date(), time.time()).try_into()?,
                );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                options = options.unix_permissions(s.metadata.permissions().mode() & 0o777);
            }
            if let Some(mode) = mode {
                options = options.unix_permissions(mode).system(zip::System::Unix);
            }
            if s.entry.dir {
                expected.add_directory(&s.entry.name, options)?;
            } else {
                expected.start_file(&s.entry.name, options)?;
                expected.write_all(&fs::read(&s.path)?)?;
            }
        }
        let mut out = Cursor::new(Vec::new());
        write_zip(&mut out, &sources, b"x", &job)?;
        let (out, expected) = (out.into_inner(), expected.finish()?.into_inner());
        let differs = out.iter().zip(&expected).position(|(a, b)| a != b);
        assert_eq!((differs, out.len()), (None, expected.len()));
    }
    Ok(())
}

/// Lengths of the literal and offset codes in the first block, which must have
/// codes of its own. Reads the header bit by bit (RFC 1951, 3.2.7).
fn code_lengths(deflate: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut at = 0;
    let mut bits = |n: usize| {
        let value = (0..n)
            .map(|k| (deflate[(at + k) / 8] as usize >> ((at + k) % 8) & 1) << k)
            .sum::<usize>();
        at += n;
        value
    };
    bits(1);
    assert_eq!(bits(2), 2, "not a block with its own codes");
    let (literals, offsets, first) = (bits(5) + 257, bits(5) + 1, bits(4) + 4);
    let mut lengths = [0; 19];
    for i in [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ]
    .into_iter()
    .take(first)
    {
        lengths[i] = bits(3);
    }
    let mut all: Vec<u8> = Vec::new();
    while all.len() < literals + offsets {
        // The first code word of each length follows from the shorter ones.
        let (mut word, mut start, mut symbol) = (0, 0, None);
        for length in 1..8 {
            word = word << 1 | bits(1);
            let same: Vec<_> = (0..19).filter(|&s| lengths[s] == length).collect();
            start <<= 1;
            if word >= start && word - start < same.len() {
                symbol = Some(same[word - start]);
                break;
            }
            start += same.len();
        }
        let (value, count) = match symbol.unwrap() {
            16 => (*all.last().unwrap(), 3 + bits(2)),
            17 => (0, 3 + bits(3)),
            18 => (0, 11 + bits(7)),
            s => (s as u8, 1),
        };
        all.extend(std::iter::repeat_n(value, count));
    }
    let offsets = all.split_off(literals);
    (all, offsets)
}

/// Windows Explorer leaves out a file without any message if one of its blocks
/// describes fewer codes for offsets, even if it has no match at all.
#[test]
fn a_file_without_matches_still_describes_two_offset_codes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    // Base 60 digits of noise: they shrink, but nothing repeats for long.
    let mut data: Vec<u8> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for byte in noise(6_000) {
        let next = b'0' + byte % 60;
        let n = data.len();
        if n < 2 || seen.insert([data[n - 2], data[n - 1], next]) {
            data.push(next);
        }
    }
    fs::write(dir.path().join("a"), &data)?;
    for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
        let archive = pack(&dir.path().join("a"), &job(1, preset))?;
        let mut zip = ZipArchive::new(Cursor::new(&archive[..]))?;
        let mut packed = Vec::new();
        zip.by_index_raw(0)?.read_to_end(&mut packed)?;
        let (literals, offsets) = code_lengths(&packed);
        // Neither lengths nor offsets are used.
        assert!(literals[257..].iter().all(|&l| l == 0));
        assert_eq!(offsets.iter().filter(|&&l| l > 0).count(), 2, "{offsets:?}");
    }
    Ok(())
}

#[test]
fn a_changed_file_is_named() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("changing");
    for size in [1_000, PIECE + 1_000] {
        for other in [size - 1, size + 1] {
            fs::write(&path, text(size))?;
            for threads in [1, 4] {
                let job = job(threads, Preset::Fast);
                let (sources, _) = collect(std::slice::from_ref(&path), None, &job)?;
                fs::write(&path, text(other))?;
                let error = write_zip(Cursor::new(Vec::new()), &sources, b"", &job).unwrap_err();
                assert_eq!(error.to_string(), "Source length changed: changing");
                fs::write(&path, text(size))?;
            }
        }
    }
    Ok(())
}

/// Looks at the progress before each write.
struct Watched<'a, F>(Cursor<Vec<u8>>, &'a mut F);

impl<F: FnMut()> Write for Watched<'_, F> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        (self.1)();
        self.0.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<F> Seek for Watched<'_, F> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

#[test]
fn progress_of_a_large_file_belongs_to_the_one_that_is_named() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let sizes = [3 * PIECE + 1, 4 * PIECE, 5 * PIECE].map(|s| s as u64);
    let paths = ["a", "b", "c"].map(|name| dir.path().join(name));
    for (path, &size) in paths.iter().zip(&sizes) {
        fs::write(path, text(size as usize))?;
    }
    for threads in [1, 4] {
        let mut job = job(threads, Preset::Fast);
        job.track_items();
        let (sources, _) = collect(&paths, None, &job)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut look = || {
            let p = job.progress().unwrap();
            let read = job.done.load(Relaxed);
            if let Some((item, name)) = p.active.first()
                && let Some((done, size)) = p.file_progress(read)
            {
                let i = item - 1;
                assert_eq!((name, size), (&sources[i].entry.name, sizes[i]));
                // The files before were read completely.
                let before: u64 = sizes[..i].iter().sum();
                assert!(before + done <= read, "{name}: {done} of {read}");
                seen.insert(i);
            }
        };
        let out = Watched(Cursor::new(Vec::new()), &mut look);
        write_zip(out, &sources, b"", &job)?;
        // Each file shows its progress, not only its name. With more threads
        // a later file can be the first in the list for a moment.
        assert!(threads > 1 || seen.len() == 3, "{seen:?}");
        assert!(job.progress().unwrap().active.is_empty());
    }
    Ok(())
}

#[test]
fn a_cancel_does_not_wait_for_the_end_of_a_piece() -> Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("a"), text(PIECE))?;
    let job = job(1, Preset::Small);
    let (sources, _) = collect(&[dir.path().join("a")], None, &job)?;
    let s = &sources[0];
    let checks = |n, part| {
        let mut worker = Worker {
            encoder: Encoder::new(9),
            data: Vec::new(),
            file: None,
        };
        job.checks.store(n, Relaxed);
        let result = worker.pack(0, s, part, &job);
        (result, n - job.checks.load(Relaxed))
    };
    let deflate = false;
    let (_, read) = checks(1_000, Part::Piece { at: 0, deflate });
    let (result, all) = checks(1_000, Part::Whole);
    assert!(result.is_ok() && all > read + 3, "{read} {all}");
    // After everything was read, but not at the first check of the encoder.
    let (result, _) = checks(read + 3, Part::Whole);
    let error = result.err().context("Not cancelled")?;
    assert_eq!(error.root_cause().to_string(), "Cancelled");
    Ok(())
}

#[test]
fn large_files_are_sampled_and_read_from_the_start() -> Result<()> {
    let size = 8 << 20;
    let mut data = Cursor::new(vec![0; size]);
    let mut level = |preset, fill: Option<&[u8]>| {
        if let Some(fill) = fill {
            data.get_mut().copy_from_slice(fill);
        }
        let result = zip_level(&mut data, size as u64, &job(1, preset));
        assert_eq!(data.position(), 0);
        result
    };
    assert_eq!(level(Preset::Fast, None)?, Some(1));
    assert_eq!(level(Preset::Balanced, None)?, Some(6));
    assert_eq!(level(Preset::Small, None)?, Some(9));
    assert_eq!(level(Preset::Small, Some(&noise(size)))?, None);
    let mut job = job(1, Preset::Small);
    job.options.custom_level = Some((Zip, 3));
    assert_eq!(zip_level(&mut data, size as u64, &job)?, Some(3));
    job.options.custom_level = None;
    job.cancel();
    assert!(zip_level(&mut data, size as u64, &job).is_err());
    Ok(())
}
