"""Time Balanced and type-sorted 7-Zip Normal creation on one frozen Linux folder."""
import argparse
import csv
import hashlib
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify


def measure(a):
    source = a.source.resolve(strict=True)
    work = a.work.resolve(strict=True)
    if work.is_relative_to(source) or a.csv.resolve().is_relative_to(source):
        raise ValueError("Keep scratch files and results outside the input")
    if len(os.sched_getaffinity(0)) != a.threads:
        raise ValueError("Use taskset to match the requested number of logical CPUs")
    if a.rounds < 2:
        raise ValueError("Use at least two measured rounds")
    os.environ["QFOLD_GNU_TIME"] = "1"
    snapshot = tree(source)
    files = sum(m is not None for m in snapshot.values())
    size = sum(m[0] for m in snapshot.values() if m)
    if not size or not source.is_dir():
        raise ValueError("Select a folder containing data")
    cli, seven = a.cli.resolve(strict=True), a.seven.resolve(strict=True)
    mmt, threads = f"-mmt={a.threads}", ["--threads", str(a.threads)]
    digests = {}
    order = ["qfold", "7z"]
    with a.csv.open("x", newline="", encoding="utf8") as result:
        writer = csv.writer(result, lineterminator="\n")
        writer.writerow("input_bytes files folders threads round position format archive_bytes create_ms create_kib verified".split())
        for trial in range(a.rounds + 1):
            for pos, fmt in enumerate(order, 1):
                with tempfile.TemporaryDirectory(dir=work) as tmp:
                    arc = Path(tmp) / f"backup.{fmt}"
                    out = Path(tmp) / "out"
                    if fmt == "7z":
                        create = [seven, "a", "-t7z", "-mx=5", "-m0=lzma2", "-ms=on",
                                  "-mqs=on", mmt, arc, "--", source.name]
                        extract = [seven, "x", mmt, f"-o{out}", arc]
                    else:
                        create = [cli, "create", arc, source.name, "--preset", "balanced", *threads]
                        extract = [cli, "extract", arc, out, *threads]
                    print("Starting", a.threads, trial, fmt, flush=True)
                    elapsed, peak = timed(create, source.parent)
                    # Read back every result outside the creation timer.
                    with arc.open("rb") as stream:
                        digest = hashlib.file_digest(stream, "sha256").digest()
                    if digests.setdefault(fmt, digest) != digest:
                        raise ValueError(f"{fmt} output changed between runs")
                    timed(extract, work)
                    verify(source, out, snapshot)
                    if tree(source) != snapshot:
                        raise ValueError("Input changed")
                    row = [size, files, len(snapshot) - files, a.threads, trial, pos, fmt,
                           arc.stat().st_size, elapsed, peak, "yes"]
                    writer.writerow(row)
                    result.flush()
                    print(*row, flush=True)
            order.reverse()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "work", "cli", "seven", "csv"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--threads", type=int, choices=(1, 8), required=True)
    parser.add_argument("--rounds", type=int, default=3)
    measure(parser.parse_args())
