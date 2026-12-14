"""Validate interleaved trials and rebuild the development tables."""
import csv
import math
from pathlib import Path
import re
import sys
from collections import defaultdict
from statistics import median

from archive_report import TITLES, PUBLIC

SYNTHETIC = ("versions", "shifted", "duplicate_zips", "noise", "telemetry")
PAIRS = ("reference", "adaptive", "thorough", "budget64", "tar.zst")
LAB = ("control", "adaptive")


def trials(path, datasets, lab=False):
    modes = LAB if lab else PAIRS
    n = 3 if lab else 5
    prefix = "tar" if lab else "input"
    key = "run" if lab else "pass"
    metrics = ("packed_bytes", "encode_ms", "decode_ms") if lab else ("archive_bytes", "create_ms", "extract_ms")
    ids = {}
    data = defaultdict(lambda: defaultdict(list))
    orders = defaultdict(list)
    with path.open(encoding="utf-8", newline="") as file:
        for row in csv.DictReader(file):
            dataset, mode = row["dataset"], row["mode"]
            ident = (int(row[prefix + "_bytes"]), row[prefix + "_sha256"])
            if (not re.fullmatch("[0-9a-f]{64}", ident[1]) or ident[0] <= 0
                    or ids.setdefault(dataset, ident) != ident or row["verified"] != "yes"):
                raise ValueError(f"{path}: input or verification failed for {dataset}")
            if any(not math.isfinite(float(row[k])) or float(row[k]) <= 0 for k in metrics):
                raise ValueError(f"{path}: invalid measurement")
            data[dataset][mode].append(row)
            orders[dataset, row[key]].append(int(row["position"]))
    if set(data) != set(datasets):
        raise ValueError(f"{path}: unexpected datasets")
    for name, rows in data.items():
        if set(rows) != set(modes):
            raise ValueError(f"{path}: missing mode for {name}")
        for mode, samples in rows.items():
            positions = [int(r["position"]) for r in sorted(samples, key=lambda r: int(r[key]))]
            if (sorted(int(r[key]) for r in samples) != list(range(1, n+1)) or
                    (not lab and sorted(positions) != list(range(1, 6))) or
                    (lab and positions not in ([1, 2, 1], [2, 1, 2]))):
                raise ValueError(f"{path}: incorrect rotation for {name}/{mode}")
    if any(sorted(order) != list(range(1, len(modes)+1)) for order in orders.values()):
        raise ValueError(f"{path}: incorrect order")
    return data


def mid(cases, mode, metric):
    return median(float(row[metric]) for row in cases[mode])


def paired_table(data, datasets):
    yield "| Input | 0.3.0 ms | Adaptive ms | Thorough ms | 64 MiB target ms | tar.zst ms | Adaptive bytes | Change vs 0.3.0 |"
    yield "|---|---:|---:|---:|---:|---:|---:|---:|"
    for name in datasets:
        cases = data[name]
        times = " | ".join(f"{mid(cases, m, 'create_ms'):,.2f}" for m in PAIRS)
        size = mid(cases, "adaptive", "archive_bytes")
        diff = size - mid(cases, "reference", "archive_bytes")
        yield f"| {TITLES.get(name, name)} | {times} | {size:,.0f} | {diff:+,.0f} B |"
    yield ""


def lab_table(data, datasets):
    yield "| Input | Control bytes | Adaptive bytes | Change | Control encode ms | Adaptive encode ms | Control decode ms | Adaptive decode ms |"
    yield "|---|---:|---:|---:|---:|---:|---:|---:|"
    for name in datasets:
        cases = data[name]
        a, b = [mid(cases, m, "packed_bytes") for m in LAB]
        times = " | ".join(f"{mid(cases, m, k):,.2f}" for k in ("encode_ms", "decode_ms") for m in LAB)
        yield f"| {TITLES.get(name, name)} | {a:,.0f} | {b:,.0f} | {(b/a-1)*100:+.2f}% | {times} |"
    yield ""


def tables(root):
    yield "# Paired v5 results and v6 experiments"
    yield ""
    yield "[Summary and methodology](RESULTS.md) · [All archive writers](README.md)"
    yield ""
    yield "## Windows v5"
    yield ""
    yield "Median creation times over five passes on the same machine with eight requested threads. The last column compares archive sizes. [All samples, including extraction and peak memory](paired.csv)."
    yield ""
    cases = trials(root / "paired.csv", (*PUBLIC, *SYNTHETIC))
    yield "### Public data"
    yield ""
    yield from paired_table(cases, PUBLIC)
    yield "### Synthetic data"
    yield ""
    yield from paired_table(cases, SYNTHETIC)
    yield "### Memory and extraction"
    yield ""
    yield "Peak working set during creation in MiB. The worker target affects concurrency and can change compressed size. Extraction times are in milliseconds."
    yield ""
    yield "| Input | Adaptive peak | 64 MiB target peak | Target size change | 0.3.0 extract | Adaptive extract | tar.zst extract |"
    yield "|---|---:|---:|---:|---:|---:|---:|"
    for name in (*PUBLIC, *SYNTHETIC):
        x = cases[name]
        ram = " | ".join(f"{mid(x,m,'create_peak_kib')/1024:.1f}" for m in ("adaptive", "budget64"))
        delta = mid(x, "budget64", "archive_bytes") - mid(x, "adaptive", "archive_bytes")
        dec = " | ".join(f"{mid(x,m,'extract_ms'):,.2f}" for m in ("reference", "adaptive", "tar.zst"))
        yield f"| {TITLES.get(name, name)} | {ram} | {delta:+,.0f} B | {dec} |"
    yield ""
    yield "## Windows v6 lab"
    yield ""
    yield "Median of three runs per mode on identical staged TAR bytes, with one warmup excluded per mode. Negative size changes mean smaller streams. The control uses independent Zstandard level 3 blocks. [All samples](v6.csv) · [Lab design](../../QFOLD-V6.md)"
    yield ""
    names = (*PUBLIC, "versions", "shifted", "noise")
    yield from lab_table(trials(root / "v6.csv", names, True), names)
    yield "## Hosted runners"
    yield ""
    yield "Three requested threads. Compare within one runner only. Silesia is the public corpus. The remaining cases are synthetic. Each platform has its own release build, filesystem and cache behavior. No working-set readings were collected here."
    yield ""
    for os, title in [("linux", "Linux x64"), ("macos", "macOS Intel")]:
        yield f"### {title}"
        yield ""
        yield f"[Paired v5 archive trials](hosted/{os}/paired.csv) · [v6 lab streams](hosted/{os}/lab.csv)"
        yield ""
        folder = root / "hosted" / os
        names = ("silesia", *SYNTHETIC)
        yield from paired_table(trials(folder / "paired.csv", names), names)
        names = ("silesia", "snapshots")
        yield from lab_table(trials(folder / "lab.csv", names, True), names)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    (root / "PAIRED.md").write_text("\n".join(tables(root)).rstrip() + "\n", encoding="utf-8", newline="\n")
