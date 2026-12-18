use anyhow::Result;
use quarkfold_engine::{Job, QfoldMode, create, extract, list, test};
use std::{fs, path::Path};

const MIN: usize = 64 << 10;
const V2: &[u8; 8] = b"QFAR\r\n\x1a\x02";
const V3: &[u8; 8] = b"QFAR\r\n\x1a\x03";
const V4: &[u8; 8] = b"QFAR\r\n\x1a\x04";

fn legacy() -> Job {
    let mut job = Job::default();
    job.options.qfold_mode = QfoldMode::Legacy;
    job
}

fn noise(len: usize) -> Vec<u8> {
    let mut seed = 157u32;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect()
}

#[test]
fn duplicates_shrink_the_archive_and_restore_as_independent_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().join("bundle");
    fs::create_dir_all(base.join("nested/empty"))?;
    // Deliberately span several independent compression blocks.
    let data = noise((1 << 20) + 17);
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
    let normal = create(&plain, inputs, &legacy())?;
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
    for block in tar.chunks(2 << 20) {
        let size = (block.len() as u32).to_le_bytes();
        framed.push(0);
        framed.extend(size);
        framed.extend(size);
        framed.extend(crc32fast::hash(block).to_le_bytes());
        framed.extend(block);
    }
    framed.push(0xff);
    framed.extend((tar.len() as u64).to_le_bytes());
    framed.extend(crc32fast::hash(&tar).to_le_bytes());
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

#[test]
fn small_preserves_bytes_at_both_edges_of_shifted_revisions() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let shared = noise(1 << 20);
    let mut inputs = Vec::new();
    let mut expected = Vec::new();
    for i in 0..4 {
        let mut bytes = vec![0x40 + i; 71 + usize::from(i) * 317];
        bytes.extend_from_slice(&shared);
        bytes.resize(shared.len() + 4096, 0x70 + i);
        let path = tmp.path().join(format!("snapshot-{i}.bin"));
        fs::write(&path, &bytes)?;
        inputs.push(path);
        expected.push(bytes);
    }
    let archive = tmp.path().join("revisions.qfold");
    let mut job = Job::default();
    job.options.preset = quarkfold_engine::Preset::Small;
    job.options.thorough = true;
    let saved = create(&archive, &inputs, &job)?;
    assert!(saved.packed < shared.len() as u64 + (32 << 10));
    let reader = Job::default();
    assert_eq!(test(&archive, &reader)?, saved);
    let out = tmp.path().join("out");
    assert_eq!(extract(&archive, &out, &reader)?, saved);
    for (path, bytes) in inputs.iter().zip(expected) {
        assert_eq!(fs::read(out.join(path.file_name().unwrap()))?, bytes);
    }
    Ok(())
}

#[test]
fn deep_mode_recovers_shifted_binary_data() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let original = noise(4 << 20);
    let mut shifted = b"a new, unaligned prefix\n".to_vec();
    shifted.extend_from_slice(&original);
    let inputs = [root.join("before.bin"), root.join("after.bin")];
    fs::write(&inputs[0], &original)?;
    fs::write(&inputs[1], &shifted)?;
    let plain = root.join("plain.qfold");
    let deep = root.join("deep.qfold");
    let reader = Job::default();
    let regular = create(&plain, &inputs, &legacy())?;
    let mut writer = Job::default();
    writer.options.deep_deduplicate = true;
    let saved = create(&deep, &inputs, &writer)?;
    assert_eq!(&fs::read(&deep)?[..8], V4);
    assert!(saved.packed < regular.packed);
    assert_eq!(saved.bytes, (original.len() + shifted.len()) as u64);
    assert_eq!(list(&deep, &reader)?, list(&plain, &reader)?);
    assert_eq!(test(&deep, &reader)?, saved);
    let out = root.join("extracted");
    assert_eq!(extract(&deep, &out, &reader)?, saved);
    assert_eq!(fs::read(out.join("before.bin"))?, original);
    assert_eq!(fs::read(out.join("after.bin"))?, shifted);
    Ok(())
}

fn span(ordinal: u64, offset: u64, len: u32) -> Vec<u8> {
    let mut op = vec![1];
    op.extend(len.to_le_bytes());
    op.extend(ordinal.to_le_bytes());
    op.extend(offset.to_le_bytes());
    op
}

fn literal(bytes: &[u8]) -> Vec<u8> {
    let mut op = vec![0];
    op.extend((bytes.len() as u32).to_le_bytes());
    op.extend(bytes);
    op
}

fn recipe(len: u64, operations: &[&[u8]]) -> Vec<u8> {
    let mut body = len.to_le_bytes().to_vec();
    for op in operations {
        body.extend_from_slice(op);
    }
    body
}

#[test]
fn v4_mixes_whole_copies_literals_and_ranges_with_logical_size_limits() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("mixed.qfold");
    let data = noise(MIN);
    let len = MIN as u64;
    let expected = [&data[49152..], b"+", &data[..49152]].concat();
    let body = recipe(
        len + 1,
        &[&span(1, 49152, 16384), &literal(b"+"), &span(1, 0, 49152)],
    );
    fixture(
        &archive,
        4,
        &[
            ("dir", b'5', &[]),
            ("dir/source", b'0', &data),
            ("whole", b'Q', &1u64.to_le_bytes()),
            ("rotated", b'R', &body),
        ],
    )?;
    let mut job = Job::default();
    job.options.max_bytes = 3 * len;
    must_reject(&archive, &job);
    job.options.max_bytes += 1;
    let entries = list(&archive, &job)?;
    assert_eq!(entries[3].size, len + 1);
    let summary = test(&archive, &job)?;
    assert_eq!(summary.bytes, 3 * len + 1);
    let out = tmp.path().join("out");
    assert_eq!(extract(&archive, &out, &job)?, summary);
    assert_eq!(fs::read(out.join("whole"))?, data);
    assert_eq!(fs::read(out.join("rotated"))?, expected);
    Ok(())
}

#[test]
fn rejects_invalid_ranges_chains_and_earlier_containers() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let data = noise(MIN);
    let job = Job::default();
    let source = ("source", b'0', data.as_slice());
    let len = MIN as u64;
    let full = span(0, 0, MIN as u32);
    let valid = recipe(len, &[&full]);
    let first = ("first", b'R', valid.as_slice());
    let indirect = recipe(len, &[&span(1, 0, MIN as u32)]);
    let second = ("second", b'R', indirect.as_slice());
    let reject = |name: &str, entries: &[(&str, u8, &[u8])]| -> Result<()> {
        let archive = tmp.path().join(format!("{name}.qfold"));
        fixture(&archive, 4, entries)?;
        must_reject(&archive, &job);
        Ok(())
    };
    for (version, name) in [
        (0, "plain.tar"),
        (1, "v1.qfold"),
        (2, "v2.qfold"),
        (3, "v3.qfold"),
    ] {
        let path = tmp.path().join(name);
        fixture(&path, version, &[source, first])?;
        must_reject(&path, &job);
    }
    reject("self", &[first])?;
    reject("forward", &[second, source])?;
    reject("range-of-range", &[source, first, second])?;
    reject("range-of-whole", &[source, ("copy", b'Q', &[0; 8]), second])?;
    reject(
        "whole-of-range",
        &[source, first, ("copy", b'Q', &1u64.to_le_bytes())],
    )?;
    reject("directory", &[("folder", b'5', &[]), first])?;
    let malformed = |name: &str, body: &[u8]| reject(name, &[source, ("bad", b'R', body)]);
    malformed("short-header", &valid[..7])?;
    malformed("missing-ops", &valid[..8])?;
    malformed("truncated-span", &valid[..valid.len() - 1])?;
    malformed(
        "truncated-literal",
        &recipe(len + 2, &[&full, &literal(b"ab")[..6]]),
    )?;
    malformed("zero-literal", &recipe(len, &[&literal(b""), &full]))?;
    let mut unknown = valid.clone();
    unknown[8] = 2;
    malformed("unknown-tag", &unknown)?;
    malformed("trailing-byte", &recipe(len, &[&full, &[0]]))?;
    malformed("trailing-operation", &recipe(len, &[&full, &literal(b"x")]))?;
    malformed("underfilled", &recipe(len + 1, &[&full]))?;
    malformed("literal-only", &recipe(len, &[&literal(&data)]))?;
    // 4,000 literal headers, one span and the initial length cost 20,029 bytes.
    let equal_size = recipe(
        len,
        &[
            &span(0, 0, 20029),
            &literal(b"x").repeat(3999),
            &literal(&data[20029 + 3999..]),
        ],
    );
    assert_eq!(equal_size.len(), MIN);
    malformed("no-savings", &equal_size)?;
    malformed(
        "small-output",
        &recipe(len - 1, &[&span(0, 0, MIN as u32 - 1)]),
    )?;
    malformed(
        "small-span",
        &recipe(len, &[&span(0, 0, 16383), &span(0, 0, 49153)]),
    )?;
    malformed("past-end", &recipe(len, &[&span(0, 1, MIN as u32)]))?;
    malformed(
        "offset-overflow",
        &recipe(len, &[&span(0, u64::MAX, MIN as u32)]),
    )?;
    malformed(
        "ordinal-overflow",
        &recipe(len, &[&span(u64::MAX, 0, MIN as u32)]),
    )?;
    let two = recipe(len, &[&span(0, 0, 32768), &span(0, 0, 32768)]);
    reject(
        "small-source",
        &[("tiny", b'0', &data[..MIN - 1]), ("bad", b'R', &two)],
    )?;
    Ok(())
}

#[test]
fn rejects_more_than_one_million_recipe_operations() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("too-many.qfold");
    // Use small literals and enough spans to keep the encoded recipe smaller
    // than the logical file. Avoid generating a huge expanded output in CI.
    let copies = 100;
    let literals = 1_000_001 - copies;
    let body = recipe(
        (literals + copies * MIN) as u64,
        &[
            &literal(b"x").repeat(literals),
            &span(0, 0, MIN as u32).repeat(copies),
        ],
    );
    fixture(
        &archive,
        4,
        &[("source", b'0', &noise(MIN)), ("copy", b'R', &body)],
    )?;
    assert!(list(&archive, &Job::default()).is_err());
    Ok(())
}

#[test]
fn deep_scan_promotes_first_recipe_when_exact_copies_appear() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("revisions");
    fs::create_dir(&dir)?;
    let base = noise(2 << 20);
    let shifted = [b"edit".as_slice(), &base].concat();
    let mut changed = shifted.clone();
    changed[MIN] ^= 1;
    for (name, bytes) in [
        ("a", &base),
        ("b", &shifted),
        ("c", &shifted),
        ("d", &shifted),
        ("e", &changed),
    ] {
        fs::write(dir.join(name), bytes)?;
    }
    let mut job = Job::default();
    job.options.deep_deduplicate = true;
    let archive = tmp.path().join("bundle.qfold");
    let saved = create(&archive, std::slice::from_ref(&dir), &job)?;
    assert_eq!(&fs::read(&archive)?[..8], V4);
    assert!(saved.packed < 5 << 20);
    assert_eq!(test(&archive, &job)?, saved);
    let out = tmp.path().join("restored");
    extract(&archive, &out, &job)?;
    for file in ["a", "b", "c", "d", "e"] {
        assert_eq!(
            fs::read(dir.join(file))?,
            fs::read(out.join("revisions").join(file))?
        );
    }
    Ok(())
}

#[test]
fn streaming_and_buffered_sections_cross_batch_boundaries() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("revisions");
    fs::create_dir(&dir)?;
    let original = noise(8 << 20);
    let larger = [original.as_slice(), b"added tail"].concat();
    fs::write(dir.join("00-base"), &original)?;
    // Force the duplicate and the partial match into the next batch.
    for i in 1..32 {
        fs::write(dir.join(format!("{i:02}")), vec![i as u8; MIN])?;
    }
    fs::write(dir.join("32-copy"), &original)?;
    fs::write(dir.join("33-larger"), &larger)?;
    fs::write(dir.join("34-larger-copy"), &larger)?;
    fs::write(
        dir.join("35-shifted"),
        [b"prefix".as_slice(), &larger].concat(),
    )?;
    let mut job = Job::default();
    job.options.deep_deduplicate = true;
    let archive = tmp.path().join("out.qfold");
    let summary = create(&archive, &[dir], &job)?;
    assert!(summary.packed < 18 << 20);
    assert_eq!(&fs::read(&archive)?[..8], V4);
    assert_eq!(test(&archive, &job)?, summary);
    let out = tmp.path().join("out");
    extract(&archive, &out, &job)?;
    assert_eq!(fs::read(out.join("revisions/32-copy"))?, original);
    assert_eq!(fs::read(out.join("revisions/34-larger-copy"))?, larger);
    assert_eq!(
        fs::read(out.join("revisions/35-shifted"))?,
        [b"prefix".as_slice(), &larger].concat()
    );
    Ok(())
}
