"""Additional public workloads for the 0.8.0 savings benchmarks."""
import argparse
import csv
import json
import os
from pathlib import Path
import random
import re
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from archive_trials import FIELDS, identity, members, trial
from extended_benchmark import digest
from space_saved import METHODS

SOURCES = {
    "sqlite-amalgamation-3490100.zip": "6cebd1d8403fc58c30e93939b246f3e6e58d0765a5cd50546f16c00fd805d2c3",
    "sqlite-src-3490100.zip": "4404d93cbce818b1b98ca7259d0ba9b45db76f2fdd9373e56f2d29b519f4d43b",
    "yellow_tripdata_2024-01.parquet": "c4d59da7bbc8abaeeeb1727947ee93d9891a71acb42854bd80db1571b2030510",
}
WORKLOADS = ("sqlite-c", "sqlite-zip", "small-files", "yellow-taxi")


def prepare(data, tmp):
    for name, expected in SOURCES.items():
        if digest(data / name) != expected:
            raise ValueError(f"Wrong SHA-256 for {name}")
    amalgamation, source, parquet = SOURCES
    raw, zipped, tests = tmp / "sqlite3.c", tmp / "sqlite3.zip", tmp / "tests"
    with ZipFile(data / amalgamation) as archive:
        raw.write_bytes(archive.read("sqlite-amalgamation-3490100/sqlite3.c"))
    info = ZipInfo(raw.name, (2025, 2, 18, 0, 0, 0))
    info.create_system = 3
    info.external_attr = 0o100644 << 16
    with ZipFile(zipped, "x") as archive:
        archive.writestr(info, raw.read_bytes(), ZIP_DEFLATED, compresslevel=6)
    with ZipFile(zipped) as archive:
        if archive.read(raw.name) != raw.read_bytes():
            raise ValueError("Source and ZIP payload differ")
    tests.mkdir()
    with ZipFile(data / source) as archive:
        for item in archive.infolist():
            match = re.fullmatch(r"sqlite-src-3490100/test/([a-zA-Z0-9_.-]+\.test)", item.filename)
            if match and item.file_size <= 16384:
                with (tests / match[1]).open("xb") as f:
                    f.write(archive.read(item))
    if len(members(tests)) != 1021:
        raise ValueError("Unexpected test file count")
    for file in [raw, zipped, *members(tests), tests]:
        os.utime(file, (1739836800, 1739836800))
    return dict(zip(WORKLOADS, (raw, zipped, tests, data / parquet), strict=True))


def order(label, run):
    methods = METHODS.copy()
    random.Random("080-workloads-" + label).shuffle(methods)
    skip = (len(methods) // 3 * run) % len(methods)
    return methods[skip:] + methods[:skip]


def describe(source):
    size, sha = identity(source)
    info = dict(name=source.name, files=len(members(source)), input_bytes=size, input_sha256=sha)
    if source.is_file():
        info["file_sha256"] = digest(source)
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "7za", "rar", "data", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = vars(parser.parse_args())
    data = args.pop("data").resolve()
    output = args.pop("output")
    tools = {k: v.resolve(strict=True) for k, v in args.items()}
    with tempfile.TemporaryDirectory(dir=data) as td:
        tmp = Path(td)
        sources = prepare(data, tmp)
        inputs = {k: describe(v) for k, v in sources.items()}
        manifest = dict(sources=SOURCES, tools={k: digest(v) for k, v in tools.items()}, inputs=inputs)
        output.mkdir(parents=True, exist_ok=False)
        (output / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", newline="\n")
        with (output / "trials.csv").open("x", newline="", encoding="utf8") as f:
            writer = csv.writer(f, lineterminator="\n")
            writer.writerow(FIELDS)
            for label, source in sources.items():
                info = inputs[label]
                for run in range(4):
                    for pos, method in enumerate(order(label, run), 1):
                        print(label, run, pos, method, file=sys.stderr, flush=True)
                        with tempfile.TemporaryDirectory(dir=tmp) as work:
                            packed, times, peaks = trial(tools, source, method, Path(work))
                        writer.writerow([
                            label, info["input_bytes"], info["input_sha256"], method, run, pos,
                            packed, *times, *peaks, "yes"
                        ])
                        f.flush()
                if describe(source) != info:
                    raise ValueError("Changed input " + label)


if __name__ == "__main__":
    main()
