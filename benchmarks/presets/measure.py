"""Compare three user-facing presets on a frozen folder. Run under taskset on Linux."""
import argparse
import csv
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify

LEVELS = {"fast": 3, "balanced": 5, "small": 9}
FORMATS = ("qfold", "7z", "tar.zst", "zip")


def trial(a, dataset, source, snapshot, preset, fmt, output):
    flags = ["--threads", "1"]
    with tempfile.TemporaryDirectory(dir=a.work) as folder:
        packed = Path(folder) / ("data." + fmt)
        if fmt == "7z":
            create = [a.seven, "a", "-t7z", "-m0=lzma2", f"-mx={LEVELS[preset]}",
                      "-ms=on", "-mmt=1", packed, "--", source.name]
        else:
            create = [a.cli, "create", packed, source.name, "--preset", preset, *flags]
        ms, peak = timed(create, source.parent)
        for i in range(4):
            with tempfile.TemporaryDirectory(dir=folder) as scratch:
                dest = Path(scratch) / "out"
                if fmt == "7z":
                    extract = [a.seven, "x", "-mmt=1", f"-o{dest}", packed]
                else:
                    extract = [a.cli, "extract", packed, dest, *flags]
                elapsed, rss = timed(extract, a.work)
                verify(source, dest, snapshot)
                if tree(source) != snapshot:
                    raise ValueError("Input changed")
                csv.writer(output, lineterminator="\n").writerow([
                    dataset, sum(m[0] for m in snapshot.values() if m), preset,
                    fmt, packed.stat().st_size, ms, peak, i, elapsed, rss, "yes"])
                output.flush()
                print(dataset, preset, fmt, packed.stat().st_size, ms, i, elapsed, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("mix", "silesia", "work", "cli", "seven", "csv"):
        p.add_argument("--" + arg, type=Path, required=True)
    p.add_argument("--formats", nargs="+", choices=FORMATS, default=FORMATS)
    p.add_argument("--presets", nargs="+", choices=list(LEVELS), default=list(LEVELS))
    a = p.parse_args()
    for field in ("cli", "seven", "mix", "silesia", "work"):
        setattr(a, field, getattr(a, field).resolve(strict=True))
    if len(os.sched_getaffinity(0)) != 1:
        p.error("Pin to one logical CPU with taskset")
    for source in (a.mix, a.silesia):
        if a.work.is_relative_to(source) or a.csv.resolve().is_relative_to(source):
            p.error("Keep work and results outside the input")
    os.environ["QFOLD_GNU_TIME"] = "1"
    with a.csv.open("x", newline="", encoding="utf8") as out:
        out.write("dataset,bytes,preset,format,archive_bytes,create_ms,create_kib,round,restore_ms,restore_kib,verified\n")
        for dataset, source in (("mix", a.mix), ("silesia", a.silesia)):
            snapshot = tree(source)
            for i, preset in enumerate(a.presets):
                for fmt in a.formats[i:] + a.formats[:i]:
                    trial(a, dataset, source, snapshot, preset, fmt, out)


if __name__ == "__main__":
    main()
