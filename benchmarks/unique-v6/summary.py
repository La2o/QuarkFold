"""Validate raw trials and summarize each dataset, CPU limit and method.

Uses only standard Python 3.8+. The runner checks content identity. This script validates the
file counts, sizes and verification flags. Ordering and
method counts can differ. Position numbers are local to each CSV's rotation.
Warmup rows are checked but excluded from every statistic.
"""
import argparse
from collections import defaultdict
import csv
import math
from pathlib import Path
from statistics import median
import sys

COLUMNS = ("dataset files input_bytes cpus round position method archive_bytes "
           "create_ms extract_ms create_kib extract_kib verified").split()
MIB = 1048576


def parse(stream, source):
    reader = csv.DictReader(stream, strict=True)
    if not reader.fieldnames or sorted(reader.fieldnames) != sorted(COLUMNS):
        raise ValueError(f"{source}: expected columns {','.join(COLUMNS)}")
    positions = set()
    for row in reader:
        try:
            if None in row or None in row.values():
                raise ValueError("extra or missing field")
            if row["verified"] != "yes":
                raise ValueError("verification is not yes")
            for key in ("dataset", "method"):
                if not row[key] or row[key].strip() != row[key]:
                    raise ValueError(f"empty or padded {key}")
            for key in ("files", "input_bytes", "cpus", "round", "position",
                        "archive_bytes", "create_kib", "extract_kib"):
                if not row[key].isascii() or not row[key].isdigit():
                    raise ValueError(f"invalid {key}")
                row[key] = int(row[key])
                if not row[key] and key not in ("round", "position"):
                    raise ValueError(f"zero {key}")
            for key in ("create_ms", "extract_ms"):
                row[key] = float(row[key])
                if not math.isfinite(row[key]) or row[key] <= 0:
                    raise ValueError(f"invalid {key}")
            slot = (row["dataset"], row["cpus"], row["round"], row["position"])
            if slot in positions:
                raise ValueError(f"duplicate trial position {slot}")
            positions.add(slot)
        except ValueError as err:
            raise ValueError(f"{source}:{reader.line_num}: {err}") from err
        yield row
    if not positions:
        raise ValueError(f"{source}: empty CSV")


def summarize(rows):
    inputs, groups = {}, defaultdict(dict)
    for r in rows:
        dataset = r["dataset"]
        meta = (r["files"], r["input_bytes"])
        if inputs.setdefault(dataset, meta) != meta:
            raise ValueError(f"{dataset}: file count or input bytes changed")
        key = (dataset, r["cpus"], r["method"])
        if r["round"] in groups[key]:
            raise ValueError(f"{key}: duplicate round {r['round']}")
        groups[key][r["round"]] = r
    for key, rounds in sorted(groups.items()):
        if len(rounds) < 3 or sorted(rounds) != list(range(len(rounds))):
            raise ValueError(f"{key}: require round 0 and contiguous rounds 1..N, N >= 2")
        dataset, cpus, method = key
        files, size = inputs[dataset]
        samples = [rounds[i] for i in range(1, len(rounds))]
        packed = [r["archive_bytes"] for r in samples]
        # Median bytes can be halfway between two observations. Keep that
        # precision and the observed range, even when one method varies.
        result = dict(dataset=dataset, files=files, input_bytes=size, cpus=cpus,
                      method=method, runs=len(samples), verified="yes",
                      archive_bytes=median(packed), min_bytes=min(packed), max_bytes=max(packed),
                      packed_pct=100 * median(packed) / size)
        for phase in ("create", "extract"):
            clock, rss = phase + "_ms", phase + "_kib"
            wall = median(r[clock] for r in samples)
            result[clock] = wall
            result[phase + "_mib_s"] = size / MIB * 1000 / wall
            result[rss] = median(r[rss] for r in samples)
            result["max_" + rss] = max(r[rss] for r in samples)
        # Pair each size with its own clock. Negative savings mean expansion.
        result["median_saved_mib_s"] = median(
            (size - r["archive_bytes"]) / MIB * 1000 / r["create_ms"] for r in samples)
        yield result


def read(paths):
    for path in paths:
        with path.open(encoding="utf-8-sig", newline="") as stream:
            yield from parse(stream, path.name)


def write(stream, rows):
    writer = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    for row in rows:
        writer.writerow({k: (format(v, ".6f").rstrip("0").rstrip(".") if isinstance(v, float) else v)
                         for k, v in row.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__, epilog=(
        "Times and peak KiB are medians, max_*_kib reports the largest observed process peak. "
        "Throughput divides input MiB by median wall seconds. median_saved_mib_s is the median "
        "of (input MiB minus archive MiB) / create seconds for each measured trial."))
    parser.add_argument("csv", nargs="+", type=Path, help="one or more raw trial CSV files")
    parser.add_argument("-o", "--out", type=Path, help="new summary CSV (default stdout)")
    args = parser.parse_args()
    try:
        rows = list(summarize(read(args.csv)))  # Validate completely before writing a header.
        if args.out:
            with args.out.open("x", encoding="utf8", newline="") as stream:
                write(stream, rows)
        else:
            sys.stdout.reconfigure(encoding="utf8", newline="")
            write(sys.stdout, rows)
        for row in rows:
            if row["min_bytes"] != row["max_bytes"]:
                print(f'{row["dataset"]} {row["cpus"]} CPU(s) {row["method"]}: '
                      f'archive bytes varied from {row["min_bytes"]} to {row["max_bytes"]}',
                      file=sys.stderr)
    except (ValueError, csv.Error, OSError, OverflowError) as err:
        parser.error(str(err))


if __name__ == "__main__":
    main()
