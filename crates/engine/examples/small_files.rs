//! Time complete archive creation without launching a new process per file.
use anyhow::{Context, Result, ensure};
use quarkfold_engine::{Job, create, extract, test};
use std::{fs, path::PathBuf, time::Instant};

fn main() -> Result<()> {
    let inputs: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    ensure!(!inputs.is_empty(), "Supply one or more files");
    let dir = tempfile::tempdir()?;
    let job = Job::default();
    let mut methods = ["qfold", "tar.zst"];
    println!("file,format,bytes,packed,median_us,p25_us,p75_us");
    for input in inputs {
        let name = input.file_name().context("missing name")?;
        let expected = fs::read(&input)?;
        let mut times = [vec![], vec![]];
        let mut sizes = [0; 2];
        for round in 0..32 {
            for method in methods {
                let i = usize::from(method == "tar.zst");
                let out = dir.path().join(format!("a.{method}"));
                let start = Instant::now();
                let stats = create(&out, std::slice::from_ref(&input), &job)?;
                let elapsed = start.elapsed();
                if round == 0 {
                    sizes[i] = stats.packed;
                    ensure!(test(&out, &job)? == stats, "test mismatch");
                    let temp = tempfile::tempdir_in(dir.path())?;
                    let dest = temp.path().join("restored");
                    extract(&out, &dest, &job)?;
                    ensure!(fs::read(dest.join(name))? == expected, "content mismatch");
                } else {
                    ensure!(sizes[i] == stats.packed, "archive size changed");
                    times[i].push(elapsed);
                }
                fs::remove_file(out)?;
            }
            methods.reverse();
        }
        for (i, method) in ["qfold", "tar.zst"].iter().enumerate() {
            times[i].sort_unstable();
            let us = |n: usize| times[i][n].as_secs_f64() * 1e6;
            println!(
                "\"{}\",{method},{},{},{:.2},{:.2},{:.2}",
                name.to_string_lossy().replace('"', "\"\""),
                expected.len(),
                sizes[i],
                us(15),
                us(7),
                us(23)
            );
        }
    }
    Ok(())
}
