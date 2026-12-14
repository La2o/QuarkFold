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


def render(path, detailed):
    size, rows = summarize(path)
    best = [min(values) for values in zip(*(r[2:] for r in rows if r[1] != "tar"))]
    unit = "bytes" if detailed else "MB"
    print(f"| Writer | Format | Archive ({unit}) | % of input | Create (ms) | Test (ms) | Extract (ms) |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for tool, ext, packed, create, test, extract in rows:
        values = [packed, create, test, extract]
        timings = [f"{t:,.2f}" if detailed else f"{t:,.1f}" for t in values[1:]]
        fields = [f"{packed:,.0f}" if detailed else f"{packed / 1e6:,.2f}", *timings]
        for i, v in enumerate(values):
            if ext != "tar" and v == best[i]:
                fields[i] = f"**{fields[i]}**"
        name = f"`.{ext}`"
        if ext == "qfold":
            name = "**.qfold v2**"
        elif ext == "tar":
            name = "`.tar` (store)"
        cells = [tool, name, fields[0], f"{100 * packed / size:.2f}%", *fields[1:]]
        print("| " + " | ".join(cells) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--detailed", action="store_true", help="show bytes and finer timings")
    args = parser.parse_args()
    render(args.csv, args.detailed)
