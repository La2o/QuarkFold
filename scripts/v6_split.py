"""Compare complete Small layouts with an unchanged reader and a no-growth guard."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from archive_trials import identity, timed, verify


def compile_lab():
    cmd = ["cargo", "test", "--release", "--locked", "-p", "quarkfold-engine",
           "--lib", "--no-run", "--message-format=json"]
    lines = subprocess.check_output(cmd, cwd=Path(__file__).resolve().parents[1])
    for row in map(json.loads, lines.splitlines()):
        if row.get("executable") and row["target"]["name"] == "quarkfold_engine":
            return Path(row["executable"])
    raise RuntimeError("No test executable found")


def compare(source, work, lab, cli, runs, writer):
    size, sha = identity(source)
    if size > (16 << 20):
        raise ValueError("This trial is limited to 16 MiB per corpus")
    log = subprocess.check_output(
        [lab, "--ignored", "--nocapture", "split_lab::try_layouts"], cwd=work,
        env=dict(os.environ, QF_SPLIT_INPUT=str(source), QF_SPLIT_WORK=str(work)),
        text=True)
    stats = dict(re.findall(r"(whole_ms|split_ms|selected)=([\w.]+)", log))
    sizes = {mode: (work / (mode + ".qfold")).stat().st_size
             for mode in ("whole", "split")}
    if sizes[stats["selected"]] != min(sizes.values()):
        raise RuntimeError("Guard failed")
    for run in range(runs + 1):
        modes = ["whole", "split"] if run % 2 else ["split", "whole"]
        for order, mode in enumerate(modes, 1):
            archive = work / (mode + ".qfold")
            with tempfile.TemporaryDirectory(dir=work) as tmp:
                dest = Path(tmp) / "restored"
                ms, kib = timed([cli, "extract", archive, dest, "--threads", "8"], tmp)
                verify(source, dest, False)
                if run:
                    writer.writerow([source.name, size, sha, mode, stats["selected"],
                                     sizes[mode], stats[mode + "_ms"], run, order, ms, kib, "yes"])
                    sys.stdout.flush()
    if identity(source) != (size, sha):
        raise RuntimeError("Input changed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reader", type=Path)
    parser.add_argument("inputs", type=Path, nargs="+")
    parser.add_argument("--lab", type=Path, help="optional prebuilt engine test executable")
    parser.add_argument("--work", type=Path)
    parser.add_argument("--runs", type=int, default=12)
    parser.add_argument("--mixed", action="store_true", help="also test a synthetic text/noise transition")
    args = parser.parse_args()
    if args.runs <= 0 or args.runs % 2:
        parser.error("Specify a positive even number of runs")
    reader = args.reader.resolve(strict=True)
    lab = args.lab.resolve(strict=True) if args.lab else compile_lab()
    with tempfile.TemporaryDirectory(dir=args.work) as d:
        root = Path(d).resolve()
        sources = [s.resolve(strict=True) for s in args.inputs]
        if any(not s.is_dir() or root.is_relative_to(s) for s in sources):
            parser.error("Choose small folders separate from the work directory")
        if args.mixed:
            source = root / "mixed"
            source.mkdir()
            text = (b"QuarkFold small split trial\n" * 50000)[:1 << 20]
            noise = hashlib.shake_256(b"QFold split trial").digest(1 << 20)
            path = source / "mixed.bin"
            path.write_bytes(text + noise)
            for item in [source, path]:
                os.utime(item, (1577836800, 1577836800))
            sources.append(source)
        if len({s.name for s in sources}) != len(sources):
            parser.error("Choose unique corpus names")
        writer = csv.writer(sys.stdout, lineterminator="\n")
        writer.writerow("corpus bytes sha256 layout selected archive_bytes create_ms run "
                        "order extract_ms peak_kib verified".split())
        for src in sources:
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                compare(src, Path(tmp), lab, reader, args.runs, writer)


if __name__ == "__main__":
    main()
