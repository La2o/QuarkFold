"""Benchmark archive creation, testing and extraction. Requires Python 3.10+.

python scripts/extended_benchmark.py run CLI --previous CLI_4DD8C20 --large large.tar.gz > extended.csv
python scripts/extended_benchmark.py render extended.csv

Download https://corpus.canterbury.ac.nz/resources/large.tar.gz separately.
Omit --large for the four deterministic synthetic inputs only. No network access
or redistribution of corpus files is required by this script.
"""
import argparse
import csv
import hashlib
import io
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile


LARGE_SHA256 = "7df00ff4cb8c9ce4187d9fa4100aa88208a72d9a227e3cd8bab23b71971eaf41"
LARGE_FILES = {"E.coli": 4638690, "bible.txt": 4047392, "world192.txt": 2473400}
METHODS = {"previous": "QFold (4dd8c20)", "qfold": "QFold",
           "dedup": "QFold + dedup", "deep": "QFold + Deep", "zstd": "Zstd"}
CREATE_FLAGS = {"dedup": ["--deduplicate"], "deep": ["--deep-deduplicate"]}
INPUTS = {"telemetry": "Telemetry CSV", "shifted": "Shifted snapshots",
          "duplicate_zips": "Duplicate ZIPs", "noise": "Random noise",
          "large": "Large Corpus"}
METRICS = ("packed", "create_ms", "test_ms", "extract_ms")


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fingerprint(root):
    return {p.relative_to(root).as_posix(): digest(p) if p.is_file() else "directory"
            for p in sorted(root.rglob("*"))}


def generate(root, large):
    # Only normalize files and ancestors belonging to this fixture set.
    # A shared scratch folder may already contain unrelated benchmark inputs.
    generated = set()

    def put(name, content):
        path = root / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(content)
        while path != root:
            generated.add(path)
            path = path.parent

    # Keep the counters correlated while producing nonconstant sensor readings.
    samples = hashlib.shake_256(b"qf-readings").digest(200_000)
    put("telemetry/sensors.csv", b"".join(
        f"{i:08},{i * 50:09},{20000 + s:05},{20600 + s + i % 3:05}\n".encode("ascii")
        for i, s in enumerate(samples)))

    # One shared region appears at different offsets. No files are identical.
    region = hashlib.shake_256(b"qf-region").digest(1 << 20)
    for i in range(8):
        header = hashlib.shake_256(bytes([i])).digest(4096)
        offset = 19 + 337 * i
        put(f"shifted/rev-{i}.bin", header[:offset] + region + header[offset:])

    # Distinct paths contain the exact same precompressed backup.
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as archive:
        entry = zipfile.ZipInfo("readings.bin", (2020, 1, 1, 0, 0, 0))
        entry.create_system = 3
        content = hashlib.shake_256(b"qf-zip").digest(3 << 20)
        archive.writestr(entry, content, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
    for i in range(4):
        put(f"duplicate_zips/day-{i}/snapshot.zip", buf.getvalue())
    put("noise/random.bin", hashlib.shake_256(b"qf-noise").digest(8 << 20))

    if large:
        if digest(large) != LARGE_SHA256:
            raise ValueError("Expected the original Large Corpus large.tar.gz")
        with tarfile.open(large, "r:gz") as archive:
            for name, size in LARGE_FILES.items():
                entry = archive.getmember(name)
                if not entry.isfile() or entry.size != size:
                    raise ValueError(f"Unexpected Large Corpus member {name}")
                with archive.extractfile(entry) as stream:
                    put("large/" + name, stream.read())
    for path in generated:
        os.utime(path, (1577836800, 1577836800))


def timed(*args):
    start = time.perf_counter_ns()
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)
    return (time.perf_counter_ns() - start) / 1e6


def trial(cli, method, source, threads, expected, work):
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        archive = Path(scratch) / ("data.tar.zst" if method == "zstd" else "data.qfold")
        restored = Path(scratch) / "restored"
        opts = ["--threads", str(threads), "--preset", "balanced"]
        extra = CREATE_FLAGS.get(method, [])
        create = timed(cli, "create", archive, source, *opts, *extra)
        test = timed(cli, "test", archive, *opts)
        extract = timed(cli, "extract", archive, restored, *opts)
        if fingerprint(restored) != expected:
            raise ValueError(f"Path or SHA-256 mismatch for {method} on {source.name}")
        return archive.stat().st_size, create, test, extract


def run(args):
    if args.runs < 5 or not 1 <= args.threads <= 64:
        raise ValueError("Use at least 5 measured rounds and 1–64 threads")
    selected = list(METHODS)
    if b"--deduplicate" not in subprocess.check_output([args.cli.resolve(), "create", "--help"]):
        selected = [m for m in selected if m not in CREATE_FLAGS]
    executables = {m: (args.previous if m == "previous" else args.cli).resolve()
                   for m in selected}
    hashes = {exe: digest(exe) for exe in set(executables.values())}
    if len(set(hashes.values())) < 2:
        print("Warning: both binaries are identical. Use this run for validation only.",
              file=sys.stderr)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["input", "bytes", "method", "run", *METRICS,
                     "threads", "input_sha256", "cli_sha256"])
    with tempfile.TemporaryDirectory(dir=args.work) as scratch:
        base = Path(scratch)
        generate(base, args.large)
        for name in INPUTS:
            source = base / name
            if not source.exists():
                continue
            expected = {name: "directory"}
            expected.update({f"{name}/{p}": h for p, h in fingerprint(source).items()})
            identity = hashlib.sha256(repr(sorted(expected.items())).encode()).hexdigest()
            size = sum(p.stat().st_size for p in source.rglob("*") if p.is_file())
            methods = selected.copy()
            for i in range(args.runs + 1):
                for method in methods:
                    cli = executables[method]
                    packed, *times = trial(cli, method, source, args.threads, expected, base)
                    if i:
                        writer.writerow([name, size, method, i, packed,
                                         *(f"{t:.3f}" for t in times), args.threads,
                                         identity, hashes[cli]])
                methods.append(methods.pop(0))
            sys.stdout.flush()
    if any(digest(path) != h for path, h in hashes.items()):
        raise ValueError("A CLI binary changed during the run. Discard this CSV.")


def render(path):
    groups, versions = {}, {}
    with path.open(encoding="utf-8-sig", newline="") as fp:
        for row in csv.DictReader(fp):
            name, method, n = row["input"], row["method"], int(row["run"])
            version = method == "previous"
            if versions.setdefault(version, row["cli_sha256"]) != row["cli_sha256"]:
                raise ValueError("Mixed CLI builds")
            runs = groups.setdefault(name, {}).setdefault(method, {})
            if n in runs:
                raise ValueError("Duplicate run")
            runs[n] = row
    if not groups:
        raise ValueError("No benchmark rows found")
    print("| Input | Method | Archive (bytes) | Saved | Create (ms) | Test (ms) | Extract (ms) |")
    print("|---|---|---:|---:|---:|---:|---:|")
    selected = list(METHODS)
    if not any(m in next(iter(groups.values())) for m in CREATE_FLAGS):
        selected = [m for m in selected if m not in CREATE_FLAGS]
    for name, methods in groups.items():
        rows = [row for runs in methods.values() for row in runs.values()]
        inputs = {(int(r["bytes"]), r["input_sha256"], r["threads"]) for r in rows}
        rounds = set(range(1, 1 + max(int(r["run"]) for r in rows)))
        if (len(inputs) != 1 or methods.keys() != set(selected) or len(rounds) < 5
                or any(runs.keys() != rounds for runs in methods.values())):
            raise ValueError(f"Inconsistent measurements for {name}")
        size = inputs.pop()[0]
        stats = {m: [median(float(row[k]) for row in methods[m].values()) for k in METRICS]
                 for m in selected}
        best = [min(values) for values in zip(*stats.values())]
        close = [sum(v[i] - b < 1 for v in stats.values()) > 1 for i, b in enumerate(best)]
        for method, values in stats.items():
            cells = []
            for i, value in enumerate(values):
                s = f"{value:,.2f}" if i else f"{value:,.0f}"
                if i and close[i] and value - best[i] < 1:
                    s += " (close)"
                elif value == best[i]:
                    s = "![Best](assets/best.svg) " + s
                cells.append(s)
            savings = 100 * (1 - values[0] / size)
            saved = f"{savings:.1f}%" if abs(savings) >= 0.1 else f"{savings:.3f}%"
            print("| " + " | ".join([INPUTS[name], METHODS[method], cells[0], saved,
                                    *cells[1:]]) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    runner = actions.add_parser("run")
    runner.add_argument("cli", type=Path)
    runner.add_argument("--previous", required=True, type=Path, help="CLI from 4dd8c20")
    runner.add_argument("--large", type=Path, help="original Large Corpus large.tar.gz")
    runner.add_argument("--runs", type=int, default=10)
    runner.add_argument("--threads", type=int, default=8)
    runner.add_argument("--work", type=Path, help="existing parent for temporary files")
    actions.add_parser("render").add_argument("csv", type=Path)
    args = parser.parse_args()
    if args.action == "render":
        render(args.csv)
    else:
        run(args)
