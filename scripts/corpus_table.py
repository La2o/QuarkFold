"""Render paired .qfold and .tar.zst measurements from corpus_benchmark.py."""
import argparse
import csv
from pathlib import Path


def pairs(path):
    inputs = {}
    with path.open(encoding="utf-8-sig", newline="") as file:
        for row in csv.DictReader(file):
            methods = inputs.setdefault(row["input"], {})
            if row["method"] in methods:
                raise ValueError(f"Duplicate result for {row['input']}")
            methods[row["method"]] = row
    for name, methods in inputs.items():
        a, b = methods["qfold"], methods["zstd"]
        if a["bytes"] != b["bytes"]:
            raise ValueError(f"Mismatched inputs for {name}")
        yield name, int(a["packed"]), int(b["packed"]), float(a["median_ms"]), float(b["median_ms"])


def winner(a, b, *, timing=False):
    if a == b:
        return "Equal"
    if timing and abs(a - b) < 1:
        return "Close"
    label = "QFold" if a < b else "Zstd"
    percent = 100 * abs(a - b) / max(a, b)
    gap = f"{percent:.1f}%" if percent >= 0.1 else "<0.1%"
    return f"![Best](assets/best.svg) {label} by {gap}"


def render(paths, combined):
    print("| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |")
    print("|---|---:|---:|---|---:|---:|---|")
    for path in paths:
        results = list(pairs(path))
        # The script appends the whole directory after all individual files.
        for name, a, b, x, y in results[-1:] if combined else results[:-1]:
            label = name.capitalize() if combined else name.replace("|", r"\|")
            cells = [label, f"{a:,}", f"{b:,}", winner(a, b),
                     f"{x:.2f}", f"{y:.2f}", winner(x, y, timing=True)]
            print("| " + " | ".join(cells) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", nargs="+", type=Path)
    parser.add_argument("--combined", action="store_true", help="only show whole-directory results")
    args = parser.parse_args()
    render(args.csv, args.combined)
