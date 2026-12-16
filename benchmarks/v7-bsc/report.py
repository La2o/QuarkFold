"""Rebuild RESULTS.md from verified fresh-process samples."""
import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
NAMES = {"previous": "Previous Compact", "previous-parallel": "Previous parallel", "v6-fast": "v6 Fast", "v7-pack": "v7 pack (speed control)", "v7-small": "v7 Small", "compact": "v7 Compact",
         "7z": "7-Zip", "small-parallel": "Small parallel", "compact-parallel": "Compact parallel"}


def cell(x, best, precision):
    return ("✅ " if x == best else "") + f"{x:,.{precision}f}"


def report(group, inputs, out, include_memory=False):
    paired = any(r["method"] == "previous" for rows in inputs.values() for r in rows)
    serial = ["v6-fast", "v7-pack", "v7-small", *(["previous"] if paired else []), "compact", "7z"]
    parallel = ["small-parallel", *(["previous-parallel"] if paired else []), "compact-parallel"]
    split = len(serial)
    methods = serial if group == "single" else serial + parallel
    n = len(methods)
    if len(inputs) != (23 if group == "single" else 12):
        raise ValueError(group)
    results = {}
    for name, rows in inputs.items():
        if len(rows) != n * (n + 1) or len({r["sha256"] for r in rows}) != 1:
            raise ValueError(name)
        for m in methods:
            samples = [r for r in rows if r["method"] == m]
            runs = [r for r in samples if int(r["round"])]
            if (sorted(int(r["round"]) for r in samples) != list(range(n + 1))
                    or sorted(int(r["position"]) for r in runs) != list(range(1, n + 1))
                    or len({r["archive_sha256"] for r in samples}) != 1):
                raise ValueError((name, m))
            results[name, m] = (int(runs[0]["archive_bytes"]),
                                median(float(r["ms"]) for r in runs),
                                median(int(r["peak_kib"]) for r in runs) / 1024)
    title = "23 one-frame inputs" if group == "single" else "12 complete Silesia files"
    out.extend([f"## {title}", ""])
    mib = sum(int(rows[0]["bytes"]) for rows in inputs.values()) / (1 << 20)
    for subset in (methods[:split], methods[split:]):
        if not subset:
            continue
        out.extend(["### " + ("Serial" if len(subset) == split else "Parallel") + " extraction", "",
                    "| Method | Archive bytes | Sum of medians, ms | Restore MiB/s | Highest median peak, MiB | Faster than 7-Zip |",
                    "| --- | ---: | ---: | ---: | ---: | ---: |"])
        totals = {m: [op(results[k, m][i] for k in inputs) for i, op in enumerate((sum, sum, max))]
                  for m in subset}
        rates = {m: mib * 1000 / totals[m][1] for m in subset}
        for m in subset:
            cells = [cell(x, min(row[i] for row in totals.values()), 0 if i == 0 else 2)
                     for i, x in enumerate(totals[m])]
            cells.insert(2, cell(rates[m], max(rates.values()), 2))
            wins = sum(results[k, m][1] < results[k, "7z"][1] for k in inputs)
            count = "—" if m == "7z" or m.endswith("parallel") else f"{wins}/{len(inputs)}"
            out.append(" | ".join(["| " + NAMES[m], *cells, count + " |"]))
        out.append("")
    for i, title in enumerate(("Archive bytes", "Median restore time in milliseconds", "Median peak working set in MiB")[:3 if include_memory else 2]):
        selection = methods if i else methods[:split]
        out.extend(["### " + title, "", "| Input | " + " | ".join(NAMES[m] for m in selection) + " |",
                    "| --- |" + " ---: |" * len(selection)])
        for name in inputs:
            values = [results[name, m][i] for m in selection]
            cells = [cell(x, min(values[:split] if j < split else values[split:]), 2 if i else 0)
                     for j, x in enumerate(values)]
            out.append("| " + " | ".join([name, *cells]) + " |")
        out.append("")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", type=Path, default=HERE / "read.csv")
    parser.add_argument("--output", type=Path, default=HERE / "RESULTS.md")
    parser.add_argument("--memory", action="store_true", help="Include median peak working set per input")
    args = parser.parse_args()
    data = defaultdict(lambda: defaultdict(list))
    with args.csv.open(newline="", encoding="utf8") as f:
        for row in csv.DictReader(f):
            if row["verified"] != "yes" or row["group"] not in ("single", "full"):
                raise ValueError(row)
            data[row["group"]][row["input"]].append(row)
    lines = ["# v7 Compact extraction results", "", "[Method and limits](README.md) · [Raw trials](read.csv)", "",
             "✅ marks the highest throughput and the lowest size, time and memory values, including exact ties. Serial and parallel results are ranked separately. "
             "Parallel reads use the same archives as their serial counterparts. Timings include startup and output writes. Restore MiB/s divides total original MiB by summed median seconds.", ""]
    for key in ("single", "full"):
        report(key, data[key], lines, args.memory)
    args.output.write_text("\n".join(lines), encoding="utf8", newline="\n")
