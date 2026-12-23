"""Compare creation and full extraction on a frozen Linux folder, pinned with taskset."""

import argparse
import csv
import hashlib
import os
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify

LEVELS = {"fast": 3, "balanced": 5, "small": 9}
METHODS = ("qfold", "7z", "tar.zst", "zip")
FIELDS = (
    "dataset input_bytes files folders threads round position preset format "
    "archive_bytes create_ms create_kib extract_ms extract_kib verified"
).split()


def commands(a, preset, fmt, archive, out):
    if fmt == "7z":
        workers = f"-mmt={a.threads}"
        create = [
            a.seven, "a", "-t7z", f"-mx={LEVELS[preset]}", "-m0=lzma2",
            "-ms=on", "-mqs=on", workers, archive, "--", a.source.name,
        ]
        extract = [a.seven, "x", workers, f"-o{out}", archive]
    else:
        workers = ["--threads", str(a.threads)]
        create = [a.cli, "create", archive, a.source.name, "--preset", preset, *workers]
        extract = [a.cli, "extract", archive, out, *workers]
    return create, extract


def rotate(items, step):
    first = step % len(items)
    return items[first:] + items[:first]


def measure(a):
    os.environ["QFOLD_GNU_TIME"] = "1"
    snapshot = tree(a.source)
    files = sum(meta is not None for meta in snapshot.values())
    size = sum(meta[0] for meta in snapshot.values() if meta)
    if not 0 < size <= 1 << 30:
        raise ValueError("Use a nonempty folder of at most 1 GiB")
    base = [a.dataset, size, files, len(snapshot) - files, a.threads]
    digests = {}
    with a.csv.open("x", encoding="utf8", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(FIELDS)
        for trial in range(a.rounds + 1):
            # Rotate methods within each preset, including in single-preset runs.
            order = [
                (preset, fmt)
                for preset in rotate(a.presets, trial)
                for fmt in rotate(a.methods, trial)
            ]
            for pos, (preset, fmt) in enumerate(order, 1):
                with tempfile.TemporaryDirectory(dir=a.work) as tmp:
                    archive = Path(tmp) / f"backup.{fmt}"
                    out = Path(tmp) / "out"
                    create, extract = commands(a, preset, fmt, archive, out)
                    print("Starting", a.dataset, a.threads, trial, preset, fmt, flush=True)
                    cm, cp = timed(create, a.source.parent)
                    em, ep = timed(extract, a.work)

                    # Verification and hashing are always outside both timers.
                    verify(a.source, out, snapshot)
                    if tree(a.source) != snapshot:
                        raise ValueError("Input changed during the run")
                    with archive.open("rb") as stream:
                        digest = hashlib.file_digest(stream, "sha256").digest()
                    if digests.setdefault((preset, fmt), digest) != digest:
                        raise ValueError(f"Inconsistent archive bytes for {preset} {fmt}")
                    row = [*base, trial, pos, preset, fmt, archive.stat().st_size,
                           cm, cp, em, ep, "yes"]
                    writer.writerow(row)
                    output.flush()
                    print(*row, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dataset", required=True, help="Public label only, e.g. mix")
    for name in ("source", "work", "csv"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--seven", type=Path)
    parser.add_argument("--threads", type=int, choices=(1, 8), required=True)
    parser.add_argument("--methods", nargs="+", choices=METHODS, default=METHODS)
    parser.add_argument("--presets", nargs="+", choices=LEVELS, default=list(LEVELS))
    parser.add_argument("--rounds", type=int, default=3, help="Measured rounds after warmup")
    a = parser.parse_args()
    if sys.platform != "linux" or len(os.sched_getaffinity(0)) != a.threads:
        parser.error("Use Linux taskset to pin exactly --threads logical CPUs")
    if a.rounds < 1:
        parser.error("Use at least one measured round")
    if len(set(a.methods)) != len(a.methods) or len(set(a.presets)) != len(a.presets):
        parser.error("Choose each method and preset at most once")
    if not a.source.is_dir() or a.source.is_symlink() or a.source.name.startswith(("-", "@")):
        parser.error("Select an ordinary input directory with a simple name")
    a.source = a.source.resolve(strict=True)
    a.work = a.work.resolve(strict=True)
    if not a.work.is_dir() or any(p.resolve().is_relative_to(a.source) for p in (a.work, a.csv)):
        parser.error("Keep scratch and results outside the input")
    for field, needed in (("cli", set(a.methods) - {"7z"}), ("seven", "7z" in a.methods)):
        if needed:
            exe = getattr(a, field)
            if not exe or not exe.is_file() or not os.access(exe, os.X_OK):
                parser.error(f"Provide an executable file for --{field}")
            setattr(a, field, exe.resolve(strict=True))
    measure(a)


if __name__ == "__main__":
    main()
