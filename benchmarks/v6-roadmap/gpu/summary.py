"""Summarize verified synthetic D3D11 probe results, with fallbacks visible."""
from collections import defaultdict
from pathlib import Path
from statistics import median
import csv
import sys


def summarize(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    if not rows or any(row.get("verified") != "yes" for row in rows):
        raise ValueError("Unverified samples or missing rows")
    if any(row["requested"] == "gpu" and row["route"] != "gpu" for row in rows):
        raise ValueError("GPU failed during a timed run. Review probe.txt")
    grouped = defaultdict(list)
    for row in rows:
        if row["phase"] == "first":
            print(f"First {row['route']} encode {float(row['elapsed_ms']):.3f} ms")
        elif row["phase"] == "warm":
            grouped[row["workload"], row["requested"]].append(row)
    has_gpu = any(r["route"] == "gpu" for r in rows)
    methods = ("cpu", "gpu", "auto") if has_gpu else ("cpu", "auto")
    if not has_gpu:
        print("CPU-only run. No GPU timing was collected.")
    print("Workload     Path   Used      Stored %    Warm median ms   Input GiB/s")
    expected = len(grouped["sparse", "cpu"])
    if expected < 3 or expected % 2 == 0:
        raise ValueError("Expected at least three warm passes and an odd sample count")
    for name in ("sparse", "mixed", "dense", "all_zero"):
        for method in methods:
            samples = grouped[name, method]
            if sorted(int(r["round"]) for r in samples) != list(range(1, expected+1)):
                raise ValueError(f"Missing or duplicate samples for {name} {method}")
            (raw, packed, used), = {(int(r["raw_bytes"]), int(r["packed_bytes"]), r["route"])
                                    for r in samples}
            ms = median(float(r["elapsed_ms"]) for r in samples)
            print(f"{name:12} {method:6} {used:6} {100*packed/raw:10.4f} {ms:17.3f} "
                  f"{1000 * raw / (1 << 30) / ms:13.2f}")


if __name__ == "__main__":
    summarize(Path(sys.argv[1]) if len(sys.argv) > 1 else Path("results.csv"))
