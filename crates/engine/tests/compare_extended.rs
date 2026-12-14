use quarkfold_engine::{Format, Job, Preset, benchmark, compare_and_keep, extract, test};
use std::fs;

#[test]
fn only_extended_trials_include_slower_formats() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("sample.txt");
    fs::write(&input, "archive test\n".repeat(512))?;
    let mut job = Job::default();
    for extended in [false, true] {
        job.options.extended_benchmark = extended;
        let mut formats = Vec::new();
        benchmark(std::slice::from_ref(&input), &job, |m| {
            formats.push(m.format);
            assert_eq!(m.summary.count, 1);
            assert_eq!(m.summary.bytes, 13 * 512);
            assert!(m.summary.packed > 0);
        })?;
        let mut expected = Format::BENCH.to_vec();
        if extended {
            expected.extend([Format::Seven, Format::Xz, Format::Bzip2]);
        }
        assert_eq!(formats, expected);
    }
    Ok(())
}

#[test]
fn extended_comparison_keeps_the_verified_minimum_and_zip() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("sample");
    fs::create_dir_all(input.join("empty"))?;
    let content = "Numbered sample data\n".repeat(1024);
    fs::write(input.join("one.txt"), &content)?;
    fs::write(input.join("two.txt"), &content)?;
    let mut job = Job::default();
    job.options.extended_benchmark = true;
    job.options.preset = Preset::Small;
    let (rows, kept) = compare_and_keep(std::slice::from_ref(&input), &job)?;
    assert_eq!(rows.len(), 10);
    for format in Format::BENCH.into_iter().chain(Format::BENCH_EXTRA) {
        assert_eq!(rows.iter().filter(|m| m.format == format).count(), 1);
    }
    let min = rows.iter().map(|m| m.summary.packed).min().unwrap();
    let zip = rows.iter().find(|m| m.format == Format::Zip).unwrap();
    assert_eq!(kept.zip_extra_bytes(), zip.summary.packed - min);
    // Removing an input proves neither save path recompresses the source.
    fs::remove_file(input.join("one.txt"))?;
    for (name, format) in [("best", kept.smallest()), ("shared", Format::Zip)] {
        let archive = dir.path().join(format!("{name}.{}", format.ext()));
        let saved = kept.save(&archive, &job)?;
        if name == "best" {
            assert_eq!(saved.packed, min);
        }
        assert_eq!(saved, test(&archive, &job)?);
        let restored = dir.path().join(name);
        assert_eq!(extract(&archive, &restored, &job)?, saved);
        assert_eq!(
            fs::read_to_string(restored.join("sample/one.txt"))?,
            content
        );
        assert_eq!(
            fs::read_to_string(restored.join("sample/two.txt"))?,
            content
        );
        assert!(restored.join("sample/empty").is_dir());
    }
    Ok(())
}

#[test]
fn changing_the_input_size_stops_the_comparison() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("changing.txt");
    fs::write(&input, "before")?;
    let mut job = Job::default();
    job.options.extended_benchmark = true;
    let mut reported = 0;
    let err = benchmark(std::slice::from_ref(&input), &job, |_| {
        reported += 1;
        fs::write(&input, "after").unwrap();
    })
    .unwrap_err();
    assert_eq!(reported, 1);
    assert!(err.to_string().contains("input size changed"));
    Ok(())
}
