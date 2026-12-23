"""Summarise the pairwise timings from measure_rar.py."""
import argparse
import csv
from collections import defaultdict
from math import isfinite
from pathlib import Path
from statistics import median

PRESETS = {"fast": "Fast", "balanced": "Normal", "small": "Best"}


def table(path):
    pairs = defaultdict(dict)
    with path.open(newline="", encoding="utf8") as f:
        rows = list(csv.DictReader(f))
    if not rows or len({(r["dataset"], r["input_sha256"], r["input_bytes"]) for r in rows}) != 1:
        raise ValueError("Expected measurements on a single frozen dataset")
    for r in rows:
        pair = pairs[int(r["threads"]), r["preset"]]
        key = int(r["round"]), r["format"]
        if r["verified"] != "yes" or key in pair:
            raise ValueError("Unverified or repeated run")
        for field in ("input_bytes", "archive_bytes", "create_ms", "extract_ms", "create_kib", "extract_kib"):
            value = float(r[field])
            if not isfinite(value) or value <= 0:
                raise ValueError(f"Invalid {field}")
        pair[key] = r
    tools = {fmt: {r["exe_sha256"] for r in rows if r["format"] == fmt} for fmt in ("qfold", "rar")}
    if any(len(builds) != 1 for builds in tools.values()):
        raise ValueError("Expected one executable per format")
    result = [
        "| Threads | Setting | Bytes | Create ms | Extract ms | Create MiB/s | Extract MiB/s | Saved MiB/s | Peak MiB create / extract |",
        "|---:|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for (threads, preset), pair in pairs.items():
        n = max(r for r, _ in pair)
        if n < 2 or n % 2 or set(pair) != {(i, fmt) for i in range(n + 1) for fmt in tools}:
            raise ValueError("Incomplete warmup or measured pair")
        for i in range(n + 1):
            first = int(pair[i, "qfold"]["position"]) < int(pair[i, "rar"]["position"])
            if first != (i % 2 == 0):
                raise ValueError("The order of the pair must alternate")
        for fmt in tools:
            group = [pair[i, fmt] for i in range(1, n + 1)]
            sizes = {int(pair[i, fmt]["archive_bytes"]) for i in range(n + 1)}
            if len(sizes) != 1:
                raise ValueError("Inconsistent archive size")
            size = sizes.pop()
            original = int(group[0]["input_bytes"]) / (1 << 20)

            def mid(column):
                return median(float(r[column]) for r in group)

            create = mid("create_ms")
            extract = mid("extract_ms")
            saved = (original - size / (1 << 20)) * 1000 / create
            name = "QFold " + preset.title() if fmt == "qfold" else "RAR " + PRESETS[preset]
            result.append(f"| {threads} | {name} | {size:,} | {create:.2f} | {extract:.2f} | "
                          f"{original * 1000 / create:.2f} | {original * 1000 / extract:.2f} | "
                          f"{saved:.2f} | {mid('create_kib')/1024:.2f} / {mid('extract_kib')/1024:.2f} |")
    return "\n".join(result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    print(table(parser.parse_args().csv))
