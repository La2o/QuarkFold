"""Validate the paired v6 measurements and display times, throughput and peak working sets."""

import argparse
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

CATEGORIES = (
    "Applications",
    "Archives",
    "Documents",
    "Media",
    "Packages",
    "Sources",
    "Tables",
)
METRICS = ("create_ms", "create_peak_kib", "extract_ms", "extract_peak_kib")


def read(path, fixed=False):
    groups = defaultdict(list)
    with path.open(encoding="utf8", newline="") as f:
        for row in csv.DictReader(f):
            groups[row["case"]].append(row)
    if not groups:
        raise ValueError("Empty run")
    for i, (case, rows) in enumerate(groups.items()):
        if fixed:
            i = 0 if case == "mix" else int(case.removeprefix("group-")) - 1
        builds = ["before", "after"]
        if not fixed and any(r["build"] == "original" for r in rows):
            builds.insert(0, "original")
        n = len(builds)
        schedule = rows[0].get("schedule", "rotate")
        if schedule != "rotate" and not (n == 3 and schedule == "permutations"):
            raise ValueError("Invalid schedule")
        block = 6 if schedule == "permutations" else n
        if len(rows) < n * (block + 1) or (len(rows) - n) % (n * block):
            raise ValueError(f"{case}: missing comparison rounds")
        for j, r in enumerate(rows):
            same = ("bytes", "archive_bytes", "threads")
            if not fixed:
                same += ("files", "folders")
            trial, position = divmod(j, n)
            if block == 6 and trial and (trial - 1) // 3 % 2:
                position = n - 1 - position
            expected = builds[(i + trial + position + int(fixed)) % n]
            if "schedule" in r and (
                r["schedule"] != schedule
                or any(
                    not r[f"{key}_cli_ms"].isdigit()
                    or int(r[f"{key}_cli_ms"]) > float(r[f"{key}_ms"]) + 1
                    for key in ("create", "extract")
                )
            ):
                raise ValueError(f"{case}: invalid CLI or schedule data")
            if (
                r["verified"] != "yes"
                or (not fixed and r["same_archive"] != "yes")
                or not r["extract_ms"]
                or (not fixed and not r["create_ms"])
                or any(r[k] != rows[0][k] or int(r[k]) < 0 for k in same)
                or r["build"] != expected
                or int(r["round"]) != j // n
                or int(r["position"]) != j % n + 1
                or not all(
                    math.isfinite(float(r[k])) and float(r[k]) > 0
                    for k in METRICS
                    if r.get(k)
                )
            ):
                raise ValueError(f"{case}: invalid row {j + 1}")
        yield case, rows


def metrics(rows, build):
    samples = [r for r in rows if r["round"] != "0" and r["build"] == build]
    return [
        median(float(r[k]) for r in samples) if all(r[k] for r in samples) else None
        for k in METRICS
    ]


def label(case, path, labels):
    if (
        labels
        and case == "mix"
        and path.stem
        in ("versions", "silesia", "documents", "sources", "mixed", "tables")
    ):
        return path.stem
    if labels and case.startswith("group-"):
        return CATEGORIES[int(case[6:]) - 1]
    return case


def paired(paths, labels=False):
    print(
        "| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |"
    )
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    for path in paths:
        for case, rows in read(path):
            case = label(case, path, labels)
            by_build = defaultdict(list)
            for row in rows:
                if int(row["round"]):
                    by_build[row["build"]].append(row)
            current = by_build.pop("after")
            for build, previous in sorted(by_build.items(), reverse=True):
                left, right = (
                    [float(r["extract_ms"]) for r in items]
                    for items in (previous, current)
                )
                diffs = [b - a for a, b in zip(left, right, strict=True)]
                old, new = median(left), median(right)
                cli = "—"
                if "extract_cli_ms" in rows[0]:
                    cli = " → ".join(
                        f"{median(int(r['extract_cli_ms']) for r in items):,.1f}"
                        for items in (previous, current)
                    )
                wins = sum(d < 0 for d in diffs)
                print(
                    f"| {case} | {build} | {old:,.2f} | {new:,.2f} | {new / old - 1:+.2%} | {median(diffs):+.2f} | {wins}/{len(diffs)} | {cli} |"
                )


def show(paths, labels=False):
    print(
        "| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |"
    )
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for path in paths:
        for case, rows in read(path):
            case = label(case, path, labels)
            size = int(rows[0]["bytes"]) * 1000 / (1 << 20)
            builds = ["before", "after"]
            if any(r["build"] == "original" for r in rows):
                builds.insert(0, "original")
            data = [metrics(rows, build) for build in builds]
            for build, values in zip(builds, data, strict=True):
                line = [
                    case,
                    build,
                    f"{int(rows[0]['files']):,}",
                    f"{int(rows[0]['archive_bytes']):,}",
                ]
                for j in (0, 2):
                    ms, peak = values[j : j + 2]
                    if ms is None:
                        raise ValueError("Missing timer")
                    marker = "✅ " if ms == min(m[j] for m in data) else ""
                    line.extend(
                        [
                            f"{ms:,.2f}",
                            f"{marker}{size / ms:,.2f}",
                            f"{peak / 1024:.2f}" if peak else "—",
                        ]
                    )
                print("| " + " | ".join(line) + " |")


def fixed_report(path, labels):
    print(
        "| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins | Peak MiB (before → after) |"
    )
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for case, rows in read(path, fixed=True):
        case = label(case, path, labels)
        old, new = (
            median(float(r["extract_ms"]) for r in rows[2:] if r["build"] == name)
            for name in ("before", "after")
        )
        size = int(rows[0]["bytes"]) * 1000 / (1 << 20)
        changes = []
        for i in range(2, len(rows), 2):
            pair = {r["build"]: float(r["extract_ms"]) for r in rows[i : i + 2]}
            changes.append(pair["after"] - pair["before"])
        wins = sum(delta < 0 for delta in changes)
        peak = "—"
        if all(r.get("extract_peak_kib") for r in rows[2:]):
            peak = " → ".join(
                f"{median(float(r['extract_peak_kib']) for r in rows[2:] if r['build'] == name) / 1024:.2f}"
                for name in ("before", "after")
            )
        print(
            f"| {case} | {old:,.2f} | {new:,.2f} | {size / old:,.2f} | {size / new:,.2f} | {new / old - 1:+.2%} |"
            f" {median(changes):+.2f} | {wins}/{len(changes)} | {peak} |"
        )


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("paths", type=Path, nargs="*")
    p.add_argument(
        "--published-labels",
        action="store_true",
        help="use the seven categories from this study",
    )
    p.add_argument("--fixed", type=Path, help="paired results from restore.py")
    p.add_argument(
        "--paired", action="store_true", help="Append paired extraction and CLI medians"
    )
    args = p.parse_args()
    if not args.paths and not args.fixed:
        p.error("supply at least one CSV")
    if args.paths:
        show(args.paths, args.published_labels)
        if args.paired:
            print()
            paired(args.paths, args.published_labels)
    if args.fixed:
        print()
        fixed_report(args.fixed, args.published_labels)
