use anyhow::Result;
use quarkfold_engine::{Format, Job, create, extract, preview};
use std::{fs, slice};

#[test]
fn explicit_levels_apply_to_creation_and_estimates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("report.txt");
    let bytes = b"a short sentence with repeated words. ".repeat(2300);
    fs::write(&input, &bytes)?;
    for format in Format::ALL {
        let Some(range) = format.custom_levels() else {
            continue;
        };
        let mut job = Job::default();
        let output = dir.path().join(format!("archive.{}", format.ext()));
        let restored = dir.path().join(format!("out-{}", format.ext()));
        job.options.custom_level = Some((format, *range.start()));
        preview(slice::from_ref(&input), format, &job)?;
        create(&output, slice::from_ref(&input), &job)?;
        extract(&output, &restored, &Job::default())?;
        assert_eq!(fs::read(restored.join("report.txt"))?, bytes);
    }
    Ok(())
}

#[test]
fn xz_nine_uses_the_real_preset_and_round_trips() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("sample");
    let bytes = b"custom level".repeat(512);
    fs::write(&input, &bytes)?;
    let mut job = Job::default();
    job.options.custom_level = Some((Format::Xz, 9));
    let archive = dir.path().join("sample.tar.xz");
    let out = dir.path().join("out");
    create(&archive, &[input], &job)?;
    // The first XZ block declares LZMA2 (0x21), one property byte,
    // and dictionary code 28 for the 64 MiB dictionary of preset 9.
    assert_eq!(&fs::read(&archive)?[14..17], &[0x21, 1, 28]);
    extract(&archive, &out, &Job::default())?;
    assert_eq!(fs::read(out.join("sample"))?, bytes);
    Ok(())
}

#[test]
fn invalid_or_wrong_format_levels_fail_before_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("empty");
    fs::write(&input, [])?;
    for (format, target, level) in [
        (Format::Xz, Format::Xz, 10),
        (Format::Zip, Format::Zip, 0),
        (Format::Zip, Format::Seven, 6),
        (Format::Qf, Format::Qf, 3),
        (Format::Tar, Format::Tar, 1),
    ] {
        let output = dir.path().join(format!("archive.{}", format.ext()));
        let mut job = Job::default();
        job.options.custom_level = Some((target, level));
        let inputs = slice::from_ref(&input);
        for error in [
            create(&output, inputs, &job).unwrap_err(),
            preview(inputs, format, &job).unwrap_err(),
        ] {
            assert!(error.to_string().contains("Invalid compression level"));
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    }
    Ok(())
}
