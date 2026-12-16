use super::*;
use std::fs;

fn random(len: usize) -> Vec<u8> {
    let mut seed = 0x9e37_79b9u32;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect()
}

fn roundtrip(data: &[u8], op: &str) -> Result<Stats> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("in");
    let arc = dir.path().join("test.q7lab");
    let dst = dir.path().join("copy");
    fs::write(&src, data)?;
    let stats = run(op, &src, &arc, None)?;
    run("unpack", &arc, &dst, None)?;
    assert!(fs::read(dst)? == data);
    Ok(stats)
}

#[test]
fn roundtrips_non_aligned_and_numeric_records() -> Result<()> {
    for n in [0, 1, 2, MIN - 1, MIN, MAX + 1] {
        roundtrip(&random(n), "pack")?;
    }
    let mut words: Vec<_> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
    words.push(3);
    assert!(roundtrip(&words, "pack")?.delta_bytes > 0);
    Ok(())
}

#[test]
fn distant_duplicates_survive_insertions() -> Result<()> {
    let mut data = random(3 * MAX);
    data.resize(34 << 20, 0);
    data.extend_from_slice(b"inserted");
    data.extend_from_within(0..3 * MAX);
    let stats = roundtrip(&data, "pack")?;
    assert!(stats.longest_distance > 32 << 20);
    Ok(())
}

#[test]
fn incremental_requires_the_exact_base() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let base = dir.path().join("old");
    let src = dir.path().join("new");
    let arc = dir.path().join("changes.q7lab");
    let dst = dir.path().join("copy");
    let mut data = random(6 * MAX);
    fs::write(&base, &data)?;
    data.splice(103..105, b"edits".iter().copied());
    fs::write(&src, &data)?;
    let stats = run("pack", &src, &arc, Some(&base))?;
    assert!(stats.base_bytes > 2 * MAX as u64);
    assert!(run("unpack", &arc, &dst, None).is_err());
    assert!(run("unpack", &arc, &dst, Some(&src)).is_err());
    assert!(!dst.exists());
    run("unpack", &arc, &dst, Some(&base))?;
    assert!(fs::read(dst)? == data);
    Ok(())
}

#[test]
fn invalid_streams_leave_no_partial_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("in");
    let arc = dir.path().join("plain.q7lab");
    let dst = dir.path().join("out");
    fs::write(&src, random(128))?;
    assert!(run("pack", &src, &dir.path().join("invalid.qfold"), None).is_err());
    run("pack", &src, &arc, None)?;
    let good = fs::read(&arc)?;
    assert!(run("pack", &src, &arc, None).is_err());
    assert_eq!(fs::read(&arc)?, good);
    assert!(run("unpack", &arc, &src, None).is_err());
    assert_eq!(fs::read(&src)?, random(128));
    for i in 0..good.len() {
        let mut bytes = good.clone();
        bytes[i] ^= 0x80;
        fs::write(&arc, bytes)?;
        assert!(run("unpack", &arc, &dst, None).is_err(), "byte {i}");
        assert!(!dst.exists());
    }
    for n in [0, 16, 20, 21, good.len() - 1] {
        fs::write(&arc, &good[..n])?;
        assert!(run("unpack", &arc, &dst, None).is_err());
        assert!(!dst.exists());
    }
    let mut extra = good;
    extra.push(0);
    fs::write(&arc, extra)?;
    assert!(run("unpack", &arc, &dst, None).is_err());
    assert!(!dst.exists());
    let mut file = File::open(src)?;
    assert!(read_range(&mut file, 0, 50, 49).is_err());
    assert!(read_range(&mut file, u64::MAX, 1, 128).is_err());
    Ok(())
}

// Hand-build a stored record without Candidate, the codecs or the frame writer.
// The caller computes a fresh outer CRC even for malformed records.
fn stored_fixture(revision: u8) -> Vec<u8> {
    let mut body = b"Q7LAB\r\n".to_vec();
    body.push(revision);
    body.extend_from_slice(&3u64.to_le_bytes());
    body.push(u8::from(revision == 3));
    if revision == 3 {
        body.extend_from_slice(&Sha256::digest(b"base"));
    }
    body.extend_from_slice(&0u32.to_le_bytes());
    body.push(0);
    body.extend_from_slice(&3u32.to_le_bytes());
    body.extend_from_slice(&3u32.to_le_bytes());
    if revision >= 4 {
        body.extend_from_slice(&0x3524_41c2u32.to_le_bytes()); // CRC32("abc")
    }
    body.extend_from_slice(b"abc");
    body.extend_from_slice(&Sha256::digest(b"abc"));
    body
}

#[test]
fn independent_records_reject_impossible_lengths_and_corruption() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let arc = dir.path().join("archive.q7lab");
    let dst = dir.path().join("out");
    let raw = dir.path().join("base");
    fs::write(&raw, b"base")?;
    let write = |bytes: &[u8]| {
        let crc = crc32fast::hash(bytes).to_le_bytes();
        fs::write(&arc, [bytes, &crc].concat())
    };
    let last = if cfg!(feature = "v7-lab") { 8 } else { 3 };
    for revision in 1..=last {
        let base = (revision == 3).then_some(raw.as_path());
        let record = if base.is_some() { 53 } else { 21 };
        let good = stored_fixture(revision);
        for op in ["unpack", "unpack-parallel"] {
            if revision < 4 && op == "unpack-parallel" {
                continue;
            }
            write(&good)?;
            run(op, &arc, &dst, base)?;
            assert_eq!(fs::read(&dst)?, b"abc");
            fs::remove_file(&dst)?;
            for change in 0..8 {
                let mut bad = good.clone();
                match change {
                    0 => bad[8..16].copy_from_slice(&LIMIT.to_le_bytes()),
                    1 => bad.extend_from_slice(&[0; 8]),
                    2 => bad[8..16].fill(0xff),
                    3 => bad[record - 4..record].fill(0xff),
                    4 => bad[record] = 0xff,
                    5 => bad[record + 5..record + 9].fill(0xff),
                    6 => bad[good.len() - 33] ^= 1, // stored payload
                    _ => bad[good.len() - 1] ^= 1,  // output SHA-256
                }
                write(&bad)?;
                let err = run(op, &arc, &dst, base).unwrap_err();
                if change < 2 {
                    assert!(
                        err.to_string().contains("Impossible archive length"),
                        "{err}"
                    );
                }
                assert!(!dst.exists(), "revision {revision}, {op}, change {change}");
            }
        }
    }
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn final_reference_can_be_shorter_than_its_offset() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let arc = dir.path().join("patch.q7lab");
    let base = dir.path().join("base");
    let dst = dir.path().join("out");
    fs::write(&base, b"base")?;
    let mut body = stored_fixture(3);
    body.truncate(53); // Keep only the revision 3 header.
    body[8..16].copy_from_slice(&1u64.to_le_bytes());
    body.push(4);
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&8u32.to_le_bytes());
    body.extend_from_slice(&3u64.to_le_bytes()); // Final byte in the base
    body.extend_from_slice(&Sha256::digest(b"e"));
    body.extend_from_slice(&crc32fast::hash(&body).to_le_bytes());
    fs::write(&arc, &body)?;
    run("unpack", &arc, &dst, Some(&base))?;
    assert_eq!(fs::read(&dst)?, b"e");

    // One extra byte already exceeds the maximum. Fail before hashing
    // the intentionally wrong base, even with an otherwise valid header.
    fs::write(&base, b"wrong")?;
    body.push(0);
    fs::write(&arc, body)?;
    let err = run("unpack", &arc, &dir.path().join("bad"), Some(&base)).unwrap_err();
    assert!(
        err.to_string().contains("Impossible archive length"),
        "{err}"
    );
    Ok(())
}

#[test]
fn training_includes_dictionary_cost() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("input");
    let trained = dir.path().join("trained.q7lab");
    let plain = dir.path().join("plain.q7lab");
    let dst = dir.path().join("output");
    let data = random(2 * MAX);
    fs::write(&src, &data)?;
    run("pack", &src, &plain, None)?;
    run("train", &src, &trained, None)?;
    assert!(fs::metadata(&trained)?.len() <= fs::metadata(&plain)?.len());
    run("unpack", &trained, &dst, None)?;
    assert!(fs::read(dst)? == data);
    Ok(())
}

#[test]
fn dictionary_records_require_a_dictionary() -> Result<()> {
    let dict = random(codec::DICT_LIMIT);
    let raw = &dict[500..6000];
    let mut codec = Codec::new(&dict)?;
    let record = codec
        .trained(raw, raw.len())?
        .context("Expected dictionary match")?;
    assert!(
        Decoder::new(&[])?
            .decode(record.kind, record.payload.clone(), raw.len())
            .is_err()
    );
    let decoded = Decoder::new(&dict)?.decode(record.kind, record.payload, raw.len())?;
    assert_eq!(decoded, raw);
    Ok(())
}
#[test]
fn revision_one_remains_readable() -> Result<()> {
    let root = tempfile::tempdir()?;
    let src = root.path().join("source");
    let old = root.path().join("before.q7lab");
    let restored = root.path().join("copy");
    let bytes = random(2 * MIN);
    fs::write(&src, &bytes)?;
    run("control", &src, &old, None)?;
    assert_eq!(&fs::read(&old)?[..8], INITIAL);
    run("unpack", &old, &restored, None)?;
    assert_eq!(fs::read(restored)?, bytes);
    Ok(())
}

#[test]
fn corrupt_filter_payloads_fail_even_with_a_valid_archive_crc() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let raw = b"\xe8\x01\x00\x00\x00\x17".repeat(8192);
    let hash: Hash = Sha256::digest(&raw).into();
    for (kind, param) in [
        (filters::X86, 0),
        (filters::SQLITE, 12),
        (filters::RASTER, 1),
    ] {
        for corrupt in [false, true] {
            let mut data = raw.clone();
            filters::apply(kind, param, &mut data, false)?;
            if corrupt {
                data[100] ^= 1;
            }
            let mut payload = zstd::bulk::compress(&data, 3)?;
            if kind != filters::X86 {
                payload.insert(0, param);
            }
            assert!(payload.len() < raw.len());
            let mut archive = Candidate::new(dir.path(), raw.len() as u64, None, &[], MAGIC)?;
            archive.record(raw.len(), &Record { kind, payload })?;
            let file = archive.finish(&hash)?;
            let dest = dir.path().join(format!("out-{kind}-{corrupt}"));
            let result = run("unpack", file.path(), &dest, None);
            if corrupt {
                assert!(result.is_err());
                assert!(!dest.exists());
            } else {
                result?;
                assert!(fs::read(dest)? == raw);
            }
        }
    }
    Ok(())
}

#[test]
fn dictionary_patch_rejects_invalid_ranges_and_old_headers() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let data = random(128 * KIB);
    let mut updated = data.clone();
    updated.splice(500..507, b"extra text".iter().copied());
    let hash: Hash = Sha256::digest(&data).into();
    let path = dir.path().join("base");
    fs::write(&path, &data)?;
    let mut base = File::open(&path)?;
    let mut map = patch::Map::default();
    map.add(&data, 0);
    let record = map
        .attempt(&mut base, &updated, updated.len())?
        .context("Expected a dictionary match")?;
    assert!(
        map.attempt(&mut base, &updated, record.payload.len())?
            .is_none()
    );
    assert_eq!(
        patch::restore(&mut base, data.len() as u64, &record.payload, updated.len())?,
        updated
    );
    for (offset, len) in [
        (u64::MAX, 128u32),
        (0, 0),
        (0, MAX as u32 + 1),
        (1, data.len() as u32),
    ] {
        let mut payload = record.payload.clone();
        payload[..8].copy_from_slice(&offset.to_le_bytes());
        payload[8..12].copy_from_slice(&len.to_le_bytes());
        assert!(patch::restore(&mut base, data.len() as u64, &payload, updated.len()).is_err());
    }
    for (magic, damage) in [
        (MAGIC, false),
        (INITIAL, false),
        (INCREMENTAL, true),
        (INCREMENTAL, false),
    ] {
        let mut candidate =
            Candidate::new(dir.path(), updated.len() as u64, Some(hash), &[], magic)?;
        candidate.record(updated.len(), &record)?;
        let mut expected: Hash = Sha256::digest(&updated).into();
        if damage {
            expected[0] ^= 1;
        }
        let stream = candidate.finish(&expected)?;
        let output = dir.path().join("out");
        let result = run("unpack", stream.path(), &output, Some(&path));
        if magic != INCREMENTAL || damage {
            assert!(result.is_err());
            assert!(!output.exists());
        } else {
            result?;
            assert_eq!(fs::read(output)?, updated);
        }
    }
    fs::write(&path, &updated[..data.len()])?;
    assert!(verify_base(&mut base, data.len() as u64, hash).is_err());
    Ok(())
}

#[test]
fn grouped_literals_preserve_history_and_legacy_incremental_streams() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("original");
    let src = dir.path().join("data");
    let mut data = random(MAX * 3);
    fs::write(&old, &data)?;
    data.extend_from_within(0..MAX * 2);
    data.splice(4..6, b"changed".iter().copied());
    fs::write(&src, &data)?;
    for (op, base) in [
        ("baseline", Some(old.as_path())),
        ("pack", None),
        ("train", Some(old.as_path())),
    ] {
        let arc = dir.path().join(format!("{op}.q7lab"));
        let target = dir.path().join(op);
        let stats = run(op, &src, &arc, base)?;
        if op == "pack" {
            assert!(stats.history_bytes > 0);
        }
        if op == "baseline" {
            assert_eq!(&fs::read(&arc)?[..8], MAGIC);
        }
        run("unpack", &arc, &target, base)?;
        assert!(fs::read(target)? == data);
    }
    Ok(())
}

#[test]
fn retention_keeps_only_a_smaller_patch_and_requires_matching_v6() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let src = root.join("input");
    let bytes = random(MAX * 2);
    fs::write(&src, &bytes)?;
    retain::retain(&src, &root.join("first"), None)?;
    let first = root.join("first.qfold");
    let mut updated = bytes.clone();
    updated[900] ^= 31;
    fs::write(&src, &updated)?;
    let stem = root.join("second.v2");
    retain::retain(&src, &stem, Some(&first))?;
    let patch = root.join("second.v2.q7lab");
    assert!(patch.is_file() && !root.join("second.v2.qfold").exists());
    let saved = fs::read(&patch)?;
    assert!(saved.len() < bytes.len() / 2);
    assert!(retain::retain(&src, &stem, None).is_err());
    assert_eq!(fs::read(&patch)?, saved);
    retain::retain(&src, &root.join("other"), None)?;
    let output = root.join("out");
    let count = fs::read_dir(root)?.count();
    assert!(retain::recover(&patch, &output, None).is_err());
    for other in ["other.qfold", "missing.qfold"] {
        assert!(retain::recover(&patch, &output, Some(&root.join(other))).is_err());
    }
    fs::write(&patch, &saved[..saved.len() - 1])?;
    assert!(retain::recover(&patch, &output, Some(&first)).is_err());
    assert!(!output.exists());
    assert_eq!(count, fs::read_dir(root)?.count());
    fs::write(&patch, saved)?;
    retain::recover(&patch, &output, Some(&first))?;
    assert!(fs::read(&output)? == updated);
    assert!(retain::recover(&first, &output, None).is_err());
    assert!(fs::read(output)? == updated);
    Ok(())
}

#[test]
fn retention_prefers_a_standalone_copy_for_an_unrelated_base() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let src = root.join("input");
    fs::write(&src, random(MAX))?;
    retain::retain(&src, &root.join("first"), None)?;
    let bytes = (0..20000)
        .map(|i| format!("time={:010},sensor={:08}\n", i + 1_000_000, i * 37))
        .collect::<String>()
        .into_bytes();
    fs::write(&src, &bytes)?;
    let first = root.join("first.qfold");
    retain::retain(&src, &root.join("second"), Some(&first))?;
    let full = root.join("second.qfold");
    assert!(full.is_file() && !root.join("second.q7lab").exists());
    let dst = root.join("out");
    assert!(retain::recover(&full, &dst, Some(&first)).is_err());
    fs::remove_file(first)?;
    retain::recover(&full, &dst, None)?;
    assert_eq!(fs::read(dst)?, bytes);
    Ok(())
}

#[test]
fn retention_rejects_multi_file_and_corrupt_bases() -> Result<()> {
    use quarkfold_engine::{Job, create};
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let src = root.join("input");
    let extra = root.join("extra");
    let base = root.join("base.qfold");
    fs::write(&src, b"input")?;
    fs::write(&extra, b"extra")?;
    create(&base, &[src.clone(), extra], &Job::default())?;
    let before = fs::read_dir(root)?.count();
    for corrupt in [false, true] {
        if corrupt {
            fs::write(&base, b"QFAR\r\n\x1a\x06")?;
        }
        assert!(retain::retain(&src, &root.join("second"), Some(&base)).is_err());
        assert_eq!(before, fs::read_dir(root)?.count());
    }
    Ok(())
}

#[cfg(feature = "v7-lab")]
#[test]
fn small_checks_multiple_frames_corruption_and_atomic_publication() -> Result<()> {
    roundtrip(&[], "small")?;
    roundtrip(&random(quarkfold_engine::v7_lab::FRAME + 47), "small")?;
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("in");
    let arc = dir.path().join("small.q7lab");
    let dst = dir.path().join("out");
    fs::write(&src, b"words words words".repeat(2048))?;
    assert!(run("small", &src, &arc, Some(&src)).is_err());
    run("small", &src, &arc, None)?;
    let bytes = fs::read(&arc)?;
    assert_eq!(&bytes[..8], dense::MAGIC);
    assert!(run("unpack", &arc, &dst, Some(&src)).is_err());
    for at in [7, 8, 16, 17, 21, 22, 26, 30, 34, bytes.len() - 36] {
        let mut bad = bytes.clone();
        // Both 4 and 5 are valid for unmodified Small records.
        bad[at] ^= if at == 7 { 0x80 } else { 1 };
        let end = bad.len() - 4;
        let check = crc32fast::hash(&bad[..end]);
        bad[end..].copy_from_slice(&check.to_le_bytes());
        fs::write(&arc, bad)?;
        assert!(run("unpack", &arc, &dst, None).is_err());
        assert!(!dst.exists());
    }
    for bad in [
        bytes[..bytes.len() - 1].to_vec(),
        [bytes.as_slice(), &[0]].concat(),
    ] {
        fs::write(&arc, bad)?;
        assert!(run("unpack", &arc, &dst, None).is_err());
        assert!(!dst.exists());
    }
    Ok(())
}
