//! Updates of an archive from its folder without a rebuild.
use super::added::apply;
use super::*;

#[test]
fn an_update_compresses_only_blocks_with_changed_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join("data");
    for (i, name) in ["a.bin", "b.bin", "c.bin", "d.bin", "e.bin"]
        .iter()
        .enumerate()
    {
        write(&data, &[(name, noise(i as u64 + 1, 6 << 20))])?;
    }
    let sources = [data.clone()];
    let archive = dir.path().join("original.qfold");
    let output = dir.path().join("updated.qfold");
    let job = Job::default();
    create(&archive, &sources, &job)?;
    write(
        &data,
        &[("b.bin", noise(9, 2 << 20)), ("f.bin", noise(10, 1 << 20))],
    )?;
    fs::remove_file(data.join("d.bin"))?;
    let mut expected = tree(dir.path())?;
    expected.retain(|name, _| name.starts_with("data"));
    let edits = changes(&archive, &sources, &job)?.edits(true);
    apply(&archive, &output, &edits, &expected, &job)?;

    let added = edit::added(&edits, None, &job)?;
    let files = added.iter().filter(|s| !s.entry.dir);
    let names: Vec<_> = files.map(|s| s.entry.name.as_str()).collect();
    assert_eq!(names, ["data/b.bin", "data/f.bin"]);
    let (plan, _) = plan(&archive, &edits, &added, &job)?.unwrap();
    let (records, blocks) = blocks(&archive, &job)?;
    let old = ["data/b.bin", "data/d.bin"];
    let old: Vec<_> = records
        .iter()
        .filter(|r| old.contains(&r.entry.name.as_str()))
        .map(|r| r.offset..r.offset + r.entry.size)
        .collect();
    let mut copied = 0;
    for (i, block) in blocks.map.iter().enumerate() {
        let touched = old
            .iter()
            .any(|r| r.start < block.end() && block.start < r.end);
        assert_eq!(plan.steps.contains(&Step::Carry(i)), !touched, "{i}");
        copied += usize::from(!touched);
    }
    assert!(copied >= 3, "{copied}");
    Ok(())
}
