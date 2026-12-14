"""Benchmark each file and the whole input directory. See BENCHMARKS.md."""
import argparse
import csv
import hashlib
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("corpus", type=Path)
parser.add_argument("--previous", type=Path, help="optional earlier QuarkFold CLI to compare")
parser.add_argument("--runs", type=int, default=5)
parser.add_argument("--threads", type=int, default=8)
parser.add_argument("--preset", choices=["fast", "balanced", "small"], default="balanced")
parser.add_argument("--combined-only", action="store_true")
parser.add_argument("--check-identical", action="store_true",
                    help="require exact .qfold byte equality to --previous on warm-up")
args = parser.parse_args()
if args.check_identical and not args.previous:
    parser.error("--check-identical needs --previous")
if args.runs < 1:
    parser.error("--runs must be positive")


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            result.update(chunk)
    return result.digest()


def run(*cmd):
    start = time.perf_counter()
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
    return (time.perf_counter() - start) * 1000


def compare(source, files):
    methods = [("qfold", args.cli, "qfold"), ("zstd", args.cli, "tar.zst")]
    if args.previous:
        methods.append(("previous", args.previous, "qfold"))
    cases = {name: [] for name, _, _ in methods}
    sizes = {}
    fingerprints = {}
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        for i in range(args.runs + 1):
            for name, cli, ext in methods:
                dest = root / f"{name}.{ext}"
                elapsed = run(cli, "create", dest, source, "--threads", str(args.threads),
                              "--preset", args.preset)
                if i:
                    cases[name].append(elapsed)
                else:
                    # Use the new reader for every method, including older .qfold files.
                    if args.check_identical and ext == "qfold":
                        fingerprints[name] = digest(dest)
                    out = root / name
                    run(args.cli, "test", dest)
                    run(args.cli, "extract", dest, out)
                    for path in files:
                        if digest(path) != digest(out / path.relative_to(source.parent)):
                            raise ValueError(f"Content mismatch: {name} / {path}")
                sizes[name] = dest.stat().st_size
                dest.unlink()
            if args.check_identical and not i and fingerprints["qfold"] != fingerprints["previous"]:
                raise ValueError(f"Archive bytes changed for {source}")
            methods.append(methods.pop(0))
    for name, times in cases.items():
        writer.writerow([source.name, sum(p.stat().st_size for p in files), name, sizes[name],
                         round(statistics.median(times), 2), *(round(v, 2) for v in times)])
    sys.stdout.flush()


writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["input", "bytes", "method", "packed", "median_ms",
                 *(f"run_{i+1}_ms" for i in range(args.runs))])
files = sorted(p for p in args.corpus.rglob("*") if p.is_file())
if not files:
    parser.error("The corpus folder is empty")
if not args.combined_only:
    for path in files:
        compare(path, [path])
compare(args.corpus, files)
