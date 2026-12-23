#!/usr/bin/env python3
"""Compare the current v7 byte-pair trial with its pre-optimization version on Linux."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
MODULE = "crates/engine/src/qf/v7_pairs.rs"
BASELINE = "6f9d8d5b81d7859293e3d5dd930483196c3176ed"
# SHA-256 of the first 4 MiB only. The wrapper never sees a user-provided archive.
PREFIXES = {
    "dickens": "6c7a2dec937a9b03d80bfc011b3a30b316a961e0633e5d6ccf581710df386215",
    "webster": "646d273c88ebf3f80955382823027f09387e5bfbe5b74eeb27c356ea279521e6",
    "samba": "4dc827f318c79c8ee2ed682a8f2675c3240439da18d220e63bd5a36fc5cfa506",
    "mozilla": "6babf4ed293fd5a9d44c766041bc32c81ff975e9fedb46cbfcca7f1bcb3cce35",
}
MANIFEST = """
[package]
name = "pairsbench"
version = "0.0.1"
edition = "2024"
publish = false

[dependencies]
memchr = "=2.8.4"
ppmd-turbo = "=0.2.3"

[workspace]
"""
WRAPPER = """
use std::{env, fs, io::{self, Read}, time::Instant};
const FRAME: usize = 4 << 20;
mod old;
mod new;

fn rss() -> io::Result<usize> {
    let status = fs::read_to_string("/proc/self/status")?;
    let peak = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).expect("VmHWM");
    Ok(peak.split_whitespace().next().unwrap().parse().unwrap())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().collect();
    let mut raw = vec![0; FRAME];
    fs::File::open(&args[1])?.read_exact(&mut raw)?;
    let baseline = args[2] == "old";
    let start = Instant::now();
    let trial = if baseline { old::encode(&raw, FRAME)? } else { new::encode(&raw, FRAME)? };
    let enc = start.elapsed().as_nanos();
    let enc_rss = rss()?;
    if let Some(payload) = trial {
        let start = Instant::now();
        let restored = if baseline { old::decode(&payload, FRAME)? } else { new::decode(&payload, FRAME)? };
        let dec = start.elapsed().as_nanos();
        let both_rss = rss()?;
        assert!(restored == raw, "round-trip failed");
        fs::write("payload", &payload)?;
        println!("{},{enc},{dec},{enc_rss},{both_rss}", payload.len());
    } else {
        println!("0,{enc},,{enc_rss},");
    }
    Ok(())
}
"""


def build(path, offline):
    src = path / "src"
    src.mkdir()
    old = subprocess.check_output(["git", "show", f"{BASELINE}:{MODULE}"], cwd=ROOT)
    new = (ROOT / MODULE).read_bytes()
    print("Candidate SHA-256", hashlib.sha256(new).hexdigest(), file=sys.stderr)
    (src / "old.rs").write_bytes(old)
    (src / "new.rs").write_bytes(new)
    (src / "main.rs").write_text(WRAPPER)
    (path / "Cargo.toml").write_text(MANIFEST)
    command = ["cargo", "build", "--release", "--target-dir", str(path / "target")]
    if offline:
        command.append("--offline")
    subprocess.run(command, cwd=path, check=True, stdout=sys.stderr)


def measure(path, samples, rounds):
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("sample", "round", "order", "variant", "payload_bytes", "encode_ns",
                     "decode_ns", "encode_peak_kib", "overall_peak_kib", "sha256"))
    expected = {}
    times = {}
    payload = path / "payload"
    for trial in range(rounds + 1):
        shift = trial % len(samples)
        variants = ("new", "old") if trial % 2 else ("old", "new")
        for sample in samples[shift:] + samples[:shift]:
            for order, variant in enumerate(variants, 1):
                result = subprocess.check_output(
                    ["target/release/pairsbench", sample, variant], cwd=path, text=True
                )
                fields = result.strip().split(",")
                data = payload.read_bytes() if payload.exists() else b""
                payload.unlink(missing_ok=True)
                if len(data) != int(fields[0]) or expected.setdefault(sample, data) != data:
                    raise ValueError(f"{sample} round {trial} {variant} payload mismatch")
                digest = hashlib.sha256(data).hexdigest() if data else ""
                writer.writerow((sample, trial, order, variant, *fields, digest))
                if trial:
                    times.setdefault((sample, variant), []).append(int(fields[1]))
        sys.stdout.flush()
    for sample in samples:
        old, new = (median(times[sample, v]) / 1e6 for v in ("old", "new"))
        note = f"{old / new:.2f}x" if expected[sample] else "skipped by both"
        print(f"{sample} encode {old:.3f} -> {new:.3f} ms ({note})", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path, help="Directory of original Silesia files")
    parser.add_argument("--samples", nargs="+", choices=PREFIXES, default=list(PREFIXES))
    parser.add_argument("--rounds", type=int, default=6, help="Measured rounds after warmup")
    parser.add_argument("--cpu", type=int, help="Logical CPU index (default 4 if available)")
    parser.add_argument("--offline", action="store_true", help="Use Cargo's local cache")
    args = parser.parse_args()
    if not sys.platform.startswith("linux"):
        parser.error("Linux or WSL is required for CPU affinity and /proc peak RSS")
    allowed = os.sched_getaffinity(0)
    cpu = args.cpu if args.cpu is not None else (4 if 4 in allowed else min(allowed))
    if cpu not in allowed or args.rounds < 1 or len(set(args.samples)) != len(args.samples):
        parser.error("Choose an available CPU, positive round count and distinct samples")
    os.sched_setaffinity(0, {cpu})
    print(f"Logical CPU {cpu}", file=sys.stderr)
    with tempfile.TemporaryDirectory(prefix="qf-pairs-") as temp:
        path = Path(temp).resolve()
        for sample in args.samples:
            with (args.corpus / sample).open("rb") as source:
                raw = source.read(4 << 20)
            if hashlib.sha256(raw).hexdigest() != PREFIXES[sample]:
                parser.error(f"{sample} does not match the pinned Silesia prefix")
            (path / sample).write_bytes(raw)
        build(path, args.offline)
        measure(path, args.samples, args.rounds)


if __name__ == "__main__":
    main()
