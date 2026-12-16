//! One-frame decoder timings. See benchmarks/ppmd-080/README.md.
use anyhow::{Context, Result, ensure};
use ppmd_rust::{Ppmd7Decoder, Ppmd7Encoder};
use ppmd_turbo::{Params, SevenZDecoder, SevenZStatus};
use sha2::{Digest, Sha256};
use std::{
    env,
    fmt::Write as _,
    fs::File,
    io::{Read, Write},
    path::Path,
    time::Instant,
};

const ORDER: u32 = 8;
const MODEL: u32 = 16 << 20;
const FRAME: usize = 4 << 20;
// All single-frame PPMd source packages from benchmarks/full-070.
const PACKAGES: [&str; 7] = [
    "objc2-0.6.5",
    "objc2-core-foundation-0.3.2",
    "objc2-foundation-0.2.2",
    "rustls-0.23.49",
    "syn-3.0.10",
    "wgpu-core-27.0.3",
    "zip-9.9.0",
];

fn profile(name: &str, source: &[u8]) -> Result<()> {
    ensure!((1..=FRAME).contains(&source.len()), "Expected one frame");
    let mut encoder = Ppmd7Encoder::new(Vec::new(), ORDER, MODEL)?;
    encoder.write_all(source)?;
    let packed = encoder.finish(false)?;
    let mut hash = String::with_capacity(64);
    for byte in Sha256::digest(source) {
        write!(hash, "{byte:02x}")?;
    }
    let size = Some(source.len() as u64);
    let mut cached = SevenZDecoder::new(Params::new(ORDER, MODEL)?, size)?;
    let mut out = vec![0; source.len()];
    let mut methods = ["prior", "current", "reset"];
    for run in 0..=6 {
        for (i, method) in methods.iter().enumerate() {
            // Poison the output so a short write cannot inherit a previous success.
            out.fill(0xa5);
            let start = Instant::now();
            let ready;
            let decoded = if *method == "prior" {
                let mut reader = Ppmd7Decoder::new(packed.as_slice(), ORDER, MODEL)?;
                ready = Instant::now();
                reader.read_exact(&mut out)?;
                ensure!(reader.is_finished_ok() && reader.get_ref().is_empty());
                Instant::now()
            } else {
                let params = Params::new(ORDER, MODEL)?;
                let mut fresh;
                let reader = if *method == "reset" {
                    cached.reset(params, size)?;
                    &mut cached
                } else {
                    fresh = SevenZDecoder::new(params, size)?;
                    &mut fresh
                };
                reader.set_finish_stream(true);
                ready = Instant::now();
                let step = reader.decode(&packed, true, &mut out)?;
                ensure!(
                    step.status == SevenZStatus::ReachedSize
                        && step.consumed == packed.len()
                        && step.produced == source.len()
                );
                Instant::now()
            };
            let end = Instant::now();
            ensure!(source == out, "{name} {method} round {run} byte mismatch");
            println!(
                "{name},{},{hash},{},{method},{run},{},{},{},{},{},yes",
                source.len(),
                packed.len(),
                i + 1,
                (ready - start).as_nanos(),
                (decoded - ready).as_nanos(),
                (end - decoded).as_nanos(),
                (end - start).as_nanos(),
            );
        }
        methods.rotate_left(1);
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    ensure!(args.len() == 2, "Usage: ppmd_profile <xml> <bundle>");
    let mut xml = vec![0; FRAME];
    File::open(&args[0])?.read_exact(&mut xml)?;
    println!(
        "input,input_bytes,sha256,payload_bytes,method,run,position,setup_ns,decode_ns,release_ns,total_ns,verified"
    );
    profile("xml", &xml)?;
    for name in PACKAGES {
        let path = Path::new(&args[1]).join(format!("{name}.tar"));
        let mut data = Vec::new();
        File::open(path)
            .with_context(|| format!("Missing package {name}"))?
            .take(FRAME as u64 + 1)
            .read_to_end(&mut data)?;
        profile(name, &data)?;
    }
    Ok(())
}
