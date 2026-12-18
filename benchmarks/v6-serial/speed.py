"""Compare full operations for speed-oriented formats or paired Small writers in RAM."""

import argparse
import csv
import hashlib
import os
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("source", "work", "before", "after", "csv"):
        p.add_argument("--" + arg, type=Path, required=True)
    p.add_argument("--threads", default=8, type=int)
    p.add_argument("--small", action="store_true", help="Only compare Small on both builds")
    args = p.parse_args()
    os.environ["QFOLD_GNU_TIME"] = "1"
    src = args.source.resolve(strict=True)
    work = args.work.resolve(strict=True)
    if work.is_relative_to(src) or args.csv.resolve().is_relative_to(src):
        raise ValueError("Keep scratch and results outside the input")
    before, after = (p.resolve(strict=True) for p in (args.before, args.after))
    if before.samefile(after):
        raise ValueError("Use distinct builds")
    entries = tree(src)
    size = sum(v[0] for v in entries.values() if v)
    if not 0 < size <= 1 << 30:
        raise ValueError("Choose a nonempty sample up to 1 GiB")
    if args.threads == 1 and len(os.sched_getaffinity(0)) != 1:
        raise ValueError("Pin serial trials to one CPU with taskset -c CPU")
    preset = "small" if args.small else "balanced"
    flags = ["--threads", str(args.threads), "--preset", preset]
    cases = [(before, "baseline", "qfold"), (after, "revised", "qfold"),
             (after, "revised", "tar.zst"), (after, "revised", "tar.lz4")]
    if args.small:
        cases = cases[:2]
    control = None
    with args.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("input_bytes preset threads round position build format archive_bytes "
                        "create_ms create_peak_kib test_ms test_peak_kib restore_ms "
                        "restore_peak_kib verified".split())
        for run in range(5):
            for pos, (cli, build, fmt) in enumerate(cases, 1):
                with tempfile.TemporaryDirectory(dir=work) as td:
                    archive = Path(td) / ("backup." + fmt)
                    dest = Path(td) / "output"
                    pack = timed([cli, "create", archive, src.name, *flags], src.parent)
                    test = timed([cli, "test", archive, *flags], work)
                    restore = timed([cli, "extract", archive, dest, *flags], work)
                    verify(src, dest, entries)
                    if fmt == "qfold":
                        with archive.open("rb") as stream:
                            sha = hashlib.file_digest(stream, "sha256").digest()
                        if control is not None and sha != control:
                            raise ValueError("Changed QFold archive")
                        control = sha
                    writer.writerow([size, preset, args.threads, run, pos, build, fmt,
                                     archive.stat().st_size, *pack, *test, *restore, "yes"])
                    out.flush()
            cases = cases[1:] + cases[:1]
    if tree(src) != entries:
        raise ValueError("Input changed during trial")


if __name__ == "__main__":
    main()
