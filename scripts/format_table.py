"""Render one complete format_benchmark.py CSV as a GitHub Markdown table."""
import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median


def summarize(path):
    methods = defaultdict(dict)
    inputs = set()
    with path.open(encoding="utf-8-sig", newline="") as file:
        for row in csv.DictReader(file):
            inputs.add((row["input"], int(row["bytes"])))
            group = methods[row["tool"], row["format"]]
            run = int(row["run"])
            if run in group:
                raise ValueError("Duplicate result")
            group[run] = row
    if len(inputs) != 1:
        raise ValueError("Use a separate CSV for each corpus")
    _, size = inputs.pop()
    if size == 0:
        raise ValueError("Expected nonempty input")
    runs = set(next(iter(methods.values())))
    results = []
    for (tool, ext), group in methods.items():
        if set(group) != runs:
            raise ValueError(f"Inconsistent run count for {tool} {ext}")
        metrics = [median(float(r[field]) for r in group.values())
                   for field in ("packed", "create_ms", "test_ms", "extract_ms")]
        results.append((tool, ext, *metrics))
    return size, sorted(results, key=lambda r: r[3])


FORMATS = {
    "qfold": "QuarkFold",
    "rar": "RAR",
    "tar.zst": "Zstandard",
    "tar.lz4": "LZ4",
    "tar.sz": "Snappy",
    "tar.br": "Brotli",
    "tar.bz2": "Bzip2",
    "tar.gz": "Gzip",
    "tar.xz": "XZ",
    "tar.lzma": "LZMA",
    "tar.lz": "Lzip",
    "zip": "ZIP",
    "7z": "7Z",
    "tar": "TAR (no compression)",
}


def render(path, detailed):
    size, rows = summarize(path)
    compressed = [r[2:] for r in rows if r[1] != "tar"]
    best = [min(values) for values in zip(*compressed)]
    if detailed:
        print("| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |")
        print("|---|---|---:|---:|---:|---:|---:|")
    else:
        print("| Format | App | Archive (MB) | Space saved | Create (ms) | Extract (ms) |")
        print("|---|---|---:|---:|---:|---:|")
    # Keep the uncompressed reference separate from the speed ranking.
    for tool, ext, packed, create, test, extract in sorted(rows, key=lambda r: r[1] == "tar"):
        values = [packed, create, test, extract]
        fields = [f"{packed:,.0f}" if detailed else f"{packed / 1e6:,.2f}"]
        fields.extend(f"{t:,.2f}" if detailed else f"{t:,.1f}" for t in values[1:])
        for i, value in enumerate(values):
            if ext != "tar" and value == best[i]:
                fields[i] = f"![Best](assets/best.svg) {fields[i]}"
        if not detailed:
            del fields[2]
        name = FORMATS.get(ext, ext)
        if detailed:
            name += f" (`.{ext}`)"
        saved = f"{100 * (1 - packed / size):.1f}%" if ext != "tar" else "None"
        print("| " + " | ".join([name, tool, fields[0], saved, *fields[1:]]) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--detailed", action="store_true", help="show bytes and finer timings")
    args = parser.parse_args()
    render(args.csv, args.detailed)
