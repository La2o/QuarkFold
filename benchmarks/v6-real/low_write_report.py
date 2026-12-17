"""Validate and summarize the low-write v6 trials. Warmups are not timed samples."""

import argparse
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median


def read(path):
    cases = defaultdict(list)
    with path.open(encoding="utf8", newline="") as stream:
        for row in csv.DictReader(stream):
            cases[row["case"]].append(row)
    if not cases or next(iter(cases)) != "mixed":
        raise ValueError("Expected mixed input first")
    if len(cases) > 1:
        for key in ("bytes", "files", "folders"):
            combined = sum(
                int(rows[0][key]) for name, rows in cases.items() if name != "mixed"
            )
            if combined + int(key == "folders") != int(cases["mixed"][0][key]):
                raise ValueError(f"Groups do not cover the mixed input ({key})")
    reference = None
    for i, (case, rows) in enumerate(cases.items()):
        if i and case != f"group-{i}":
            raise ValueError("Incomplete group list")
        series = defaultdict(list)
        for r in rows:
            if any(
                r[k] != rows[0][k] or int(r[k]) <= 0
                for k in ("files", "folders", "bytes", "archive_bytes")
            ):
                raise ValueError(f"{case}: changed inputs")
            elapsed = float(r["ms"])
            if (
                not math.isfinite(elapsed)
                or elapsed <= 0
                or r["phase"] not in {"memory", "test", "extract"}
            ):
                raise ValueError("Unexpected phase or time")
            series[r["phase"]].append(r)
        shape = {phase: len(values) for phase, values in series.items()}
        if "test" not in shape or (reference is not None and shape != reference):
            raise ValueError(f"{case}: missing measurements")
        reference = shape
        for phase, values in series.items():
            if phase == "memory":
                if (
                    len(values) != 9
                    or len({r["frame_bytes"] for r in values}) != 1
                    or int(values[0]["frame_bytes"]) <= 0
                ):
                    raise ValueError("Expected one memory warmup and eight runs")
            elif len(values) < 6 or (len(values) - 2) % 4:
                raise ValueError(f"{case}: expected complete pairs in both orders")
            for j, r in enumerate(values):
                if phase == "memory":
                    trial, pos, build = j, 1, "after"
                else:
                    trial, pos = divmod(j, 2)
                    build = ("before", "after")[(i + trial + pos) % 2]
                    pos += 1
                if (int(r["round"]), int(r["position"]), r["build"]) != (
                    trial,
                    pos,
                    build,
                ):
                    raise ValueError(f"{case}: invalid build order")
        yield case, rows[0], series


def report(path, labels=()):
    cases = list(read(path))
    if labels and len(labels) != len(cases) - 1:
        raise ValueError("Pass one label per group in source order")
    print(
        "| Input | Files | MiB | Archive bytes | RAM verify ms | Frame MiB/s | CLI test ms | Restore ms | Restore MiB/s | Time change | Wins | Peak MiB |"
    )
    print(
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    )
    for i, (case, meta, series) in enumerate(cases):
        name = labels[i - 1] if i and labels else case

        def samples(phase, build, key="ms", series=series):
            return [
                float(r[key])
                for r in series.get(phase, [])
                if r["round"] != "0" and r["build"] == build and r[key]
            ]

        def pair(phase, key="ms", series=series):
            values = [samples(phase, k, key) for k in ("before", "after")]
            if any(len(v) != len(series.get(phase, [])) // 2 - 1 for v in values):
                return "—"
            return " → ".join(
                f"{median(v) / (1024 if key == 'peak_kib' else 1):,.2f}" for v in values
            )

        left, right = [samples("extract", k) for k in ("before", "after")]
        mem = samples("memory", "after")
        ticks = f"{median(mem):,.2f}" if mem else "—"
        frame_rate = (
            f"{int(series['memory'][0]['frame_bytes']) * 1000 / 2**20 / median(mem):,.2f}"
            if mem
            else "—"
        )
        change = wins = restore_rate = "—"
        if left:
            restore_rate = f"{int(meta['bytes']) * 1000 / 2**20 / median(right):,.2f}"
            change = f"{median(right) / median(left) - 1:+.2%}"
            wins = f"{sum(a > b for a, b in zip(left, right, strict=True))}/{len(left)}"
        print(
            f"| {name} | {int(meta['files']):,} | {int(meta['bytes']) / 2**20:,.2f} | {int(meta['archive_bytes']):,} | {ticks} | {frame_rate} | {pair('test')} | {pair('extract')} | {restore_rate} | {change} | {wins} | {pair('extract', 'peak_kib')} |"
        )


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("csv", type=Path)
    p.add_argument(
        "--labels", nargs="+", help="Optional public labels for group numbers"
    )
    a = p.parse_args()
    report(a.csv, a.labels)
