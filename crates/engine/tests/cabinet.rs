use cabinet::{CabinetBuilder, WriteCompression};
use quarkfold_engine::{Format, Job, create, extract, list, test};
use std::{fs, io::Cursor};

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
    for method in [
        WriteCompression::None,
        WriteCompression::MsZip,
        WriteCompression::Lzx { window_order: 16 },
        WriteCompression::Quantum {
            level: 3,
            window_order: 16,
        },
    ] {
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
