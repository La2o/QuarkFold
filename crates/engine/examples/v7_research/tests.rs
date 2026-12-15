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
