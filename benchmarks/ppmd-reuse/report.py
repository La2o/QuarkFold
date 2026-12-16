"""Validate and summarize the paired PPMd sweep."""
import csv
import sys
import re
from math import isfinite
from pathlib import Path
from statistics import median
from trials import METHODS, SINGLES, MULTI, FOLLOWUP


def render(path, *, followup=False, sources=None, archives=None):
    cases = [(name, 1) for name in SINGLES] + [(name, n) for name in MULTI for n in [1, 8]]
    if followup:
        cases = [(name, n) for name in FOLLOWUP for n in (1, 8)]
    trials = {}
    if sources is None:
        sources = {}
    if archives is None:
        archives = {}
    with path.open(newline="") as stream:
        for row in csv.DictReader(stream):
            name, m = row["input"], row["method"]
            n, r, pos = (int(row[k]) for k in ("threads", "round", "position"))
            key = name, n, m, r
            fingerprint = int(row["input_bytes"]), row["input_sha256"], row["frames"]
            archive = int(row["archive_bytes"]), row["archive_sha256"]
            packed_key = name, m == "7z"
            time, peak = float(row["extract_ms"]), int(row["peak_kib"])
            if (
                key in trials or (name, n) not in cases or r not in range(7)
                or pos not in range(1, 4) or METHODS[(pos + r - 1) % 3] != m
                or sources.setdefault(name, fingerprint) != fingerprint
                or archives.setdefault(packed_key, archive) != archive
                or fingerprint[0] <= 0 or archive[0] <= 0
                or not all(re.fullmatch("[0-9a-f]{64}", h) for h in (archive[1], fingerprint[1]))
                or "10" not in row["frames"].split("-")
                or row["verified"] != "yes" or time <= 0 or not isfinite(time) or peak <= 0
                or (name in SINGLES and row["frames"] != "10")
            ):
                raise ValueError(key)
            trials[key] = time, peak / 1024
    if len(trials) != len(cases) * 21:
        raise ValueError("Missing trials")
    lines = [
        "| Source | Threads | QFold bytes | 7z bytes | Prior ms | Reuse ms | 7-Zip ms | Prior MiB | Reuse MiB | 7-Zip MiB |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for name, n in cases:
        sizes = [archives[name, is7][0] for is7 in (False, True)]
        values = [("✅ " if size == min(sizes) else "") + f"{size:,}" for size in sizes]
        for k in (0, 1):
            cols = [median(trials[name, n, m, r][k] for r in range(1, 7)) for m in METHODS]
            values.extend(("✅ " if x == min(cols) else "") + f"{x:,.2f}" for x in cols)
        lines.append(" | ".join([f"| {name}", str(n), *values]) + " |")
    return "\n".join(lines)


def results():
    sources, archives = {}, {}
    first = render(Path(__file__).with_name("trials.csv"), sources=sources, archives=archives)
    followup = render(Path(__file__).with_name("followup.csv"), followup=True,
                      sources=sources, archives=archives)
    final = render(Path(__file__).with_name("final.csv"), followup=True,
                   sources=sources, archives=archives)
    return "\n\n".join([
        "# PPMd full extraction", "[Method](README.md) · [First sweep](trials.csv) · [Repeat](followup.csv) · [Final](final.csv)",
        "✅ marks the smallest archive, fastest median extraction and lowest median peak working set.",
        "## Final reader with short streams excluded from serial reuse", final,
        "## Prototype with one-frame controls and mixed archives", first,
        "## Repeated prototype multi-frame checks and segmented XML", followup,
    ]) + "\n"


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    print(results(), end="")
