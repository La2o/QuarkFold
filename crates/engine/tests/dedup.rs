use anyhow::Result;
use quarkfold_engine::{Job, create, extract, list, test};
use std::{fs, path::Path};

const MIN: usize = 64 << 10;
const V2: &[u8; 8] = b"QFAR\r\n\x1a\x02";
const V3: &[u8; 8] = b"QFAR\r\n\x1a\x03";

#[test]
fn duplicates_shrink_the_archive_and_restore_as_independent_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().join("bundle");
    fs::create_dir_all(base.join("nested/empty"))?;
    // Deliberately span several independent compression blocks.
    let mut seed = 157u32;
    let data: Vec<_> = (0..(1 << 20) + 17)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    let mut similar = data.clone();
    similar[MIN + 51] ^= 1;
    for name in ["first.bin", "nested/copy.bin", "nested/نسخة.bin"] {
        fs::write(base.join(name), &data)?;
    }
    fs::write(base.join("nested/different.bin"), &similar)?;
    let inputs = std::slice::from_ref(&base);
    let plain = tmp.path().join("normal.qfold");
    let compact = tmp.path().join("dedup.qfold");
    let reader = Job::default();
    let normal = create(&plain, inputs, &reader)?;
    assert_eq!(&fs::read(&plain)?[..8], V2);
    let mut writer = Job::default();
    writer.options.deduplicate = true;
    let saved = create(&compact, inputs, &writer)?;
    assert_eq!(&fs::read(&compact)?[..8], V3);
    assert!(saved.packed < normal.packed);
    assert_eq!(saved.bytes, 4 * data.len() as u64);
    assert_eq!(saved.count, 7);
    assert_eq!(list(&compact, &reader)?, list(&plain, &reader)?);
    assert_eq!(test(&compact, &reader)?, saved);
    let out = tmp.path().join("restored");
    assert_eq!(extract(&compact, &out, &reader)?, saved);
    let restored = out.join("bundle");
    assert!(restored.join("nested/empty").is_dir());
    assert_eq!(fs::read(restored.join("nested/different.bin"))?, similar);
    assert_eq!(fs::read(restored.join("nested/copy.bin"))?, data);
    fs::write(restored.join("nested/copy.bin"), b"edited")?;
    assert_eq!(fs::read(restored.join("first.bin"))?, data);
    assert_eq!(fs::read(restored.join("nested/نسخة.bin"))?, data);
    Ok(())
}

#[test]
fn opt_in_without_an_eligible_duplicate_stays_v2() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut writer = Job::default();
    writer.options.deduplicate = true;
    let mut data = vec![3; MIN];
    let inputs = ["a", "b", "c", "d"].map(|name| root.join(name));
    fs::write(&inputs[0], &data[..MIN - 1])?;
    fs::write(&inputs[1], &data[..MIN - 1])?;
    fs::write(&inputs[2], &data)?;
    data[MIN / 2] ^= 1;
    fs::write(&inputs[3], data)?;
    let archive = root.join("distinct.qfold");
    let expected = create(&archive, &inputs, &writer)?;
    assert_eq!(&fs::read(&archive)?[..8], V2);
    assert_eq!(test(&archive, &Job::default())?, expected);
    Ok(())
}

// Construct reference records without going through the writer. Keep both TAR
// checksums and the raw QFold block/stream CRCs valid, even in negative tests.
fn fixture(path: &Path, version: u8, entries: &[(&str, u8, &[u8])]) -> Result<()> {
    let mut tar = tar::Builder::new(Vec::new());
    for &(name, kind, body) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::new(kind));
        h.set_size(body.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(1_700_000_000);
        if matches!(kind, b'1' | b'2') {
            h.set_link_name("source")?;
        }
        tar.append_data(&mut h, name, body)?;
    }
    let tar = tar.into_inner()?;
    if version == 0 {
        fs::write(path, tar)?;
        return Ok(());
    }
    let mut framed = V3.to_vec();
    framed[7] = version;
    let size = (tar.len() as u32).to_le_bytes();
    let crc = crc32fast::hash(&tar).to_le_bytes();
    framed.push(0);
    framed.extend(size);
    framed.extend(size);
    framed.extend(crc);
    framed.extend(&tar);
    framed.push(0xff);
    framed.extend((tar.len() as u64).to_le_bytes());
    framed.extend(crc);
    fs::write(path, framed)?;
    Ok(())
}

fn must_reject(path: &Path, job: &Job) {
    let dest = path.with_extension("out");
    assert!(list(path, job).is_err(), "listed {}", path.display());
    assert!(test(path, job).is_err(), "tested {}", path.display());
    assert!(
        extract(path, &dest, job).is_err(),
        "extracted {}",
        path.display()
    );
    assert!(!dest.exists(), "partial output at {}", dest.display());
}

#[test]
fn references_count_directories_and_copies_and_charge_full_expansion() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("indexed.qfold");
    let first = vec![42; MIN];
    let second = vec![99; MIN + 1];
    fixture(
        &archive,
        3,
        &[
            ("folder", b'5', &[]),
            ("folder/a", b'0', &first),
            ("b", b'Q', &1u64.to_le_bytes()),
            ("c", b'0', &second),
            ("d", b'Q', &3u64.to_le_bytes()),
        ],
    )?;
    let mut job = Job::default();
    let expanded = (2 * (first.len() + second.len())) as u64;
    job.options.max_bytes = expanded - 1;
    must_reject(&archive, &job);
    job.options.max_bytes = expanded;
    job.options.max_entries = 4;
    must_reject(&archive, &job);
    job.options.max_entries = 5;
    let entries = list(&archive, &job)?;
    assert_eq!(entries[2].size, MIN as u64);
    assert_eq!(entries[4].size, (MIN + 1) as u64);
    let summary = test(&archive, &job)?;
    assert_eq!(summary.bytes, expanded);
    assert_eq!(summary.count, 5);
    let out = tmp.path().join("out");
    assert_eq!(extract(&archive, &out, &job)?, summary);
    assert_eq!(fs::read(out.join("b"))?, first);
    assert_eq!(fs::read(out.join("d"))?, second);
    Ok(())
}

#[test]
fn rejects_invalid_references_even_with_valid_checksums() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let data = vec![123; MIN];
    let job = Job::default();
    let source = ("source", b'0', data.as_slice());
    let copy = ("copy", b'Q', &[0u8; 8][..]);
    let reject = |case: &str, rows: &[(&str, u8, &[u8])]| -> Result<()> {
        let archive = tmp.path().join(format!("{case}.qfold"));
        fixture(&archive, 3, rows)?;
        must_reject(&archive, &job);
        Ok(())
    };
    reject("self", &[copy])?;
    reject("forward", &[("copy", b'Q', &1u64.to_le_bytes()), source])?;
    reject("overflow", &[source, ("copy", b'Q', &[255; 8])])?;
    reject(
        "chain",
        &[source, copy, ("third", b'Q', &1u64.to_le_bytes())],
    )?;
    reject("directory", &[("folder", b'5', &[]), copy])?;
    reject("undersized", &[("tiny", b'0', &data[..MIN - 1]), copy])?;
    reject("short", &[source, ("copy", b'Q', &[0; 7])])?;
    reject("long", &[source, ("copy", b'Q', &[0; 9])])?;
    reject("hardlink", &[source, ("alias", b'1', &[])])?;
    reject("symlink", &[source, ("alias", b'2', &[])])?;
    for (version, name) in [(0, "plain.tar"), (1, "v1.qfold"), (2, "v2.qfold")] {
        let archive = tmp.path().join(name);
        fixture(&archive, version, &[source, copy])?;
        must_reject(&archive, &job);
    }
    Ok(())
}
