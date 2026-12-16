"""Rebuild RESULTS.md from verified fresh-process samples."""
import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
NAMES = {
    "v6-fast": "v6 Fast", "v6-fast-parallel": "v6 Fast (8 threads requested)",
    "v7-pack": "v7 pack (speed control)", "v7-small": "v7 Small",
    "small-parallel": "Small parallel", "previous": "Previous Compact",
    "previous-parallel": "Previous parallel", "compact": "v7 Compact",
    "compact-parallel": "Compact parallel", "7z": "7-Zip",
    "7z-parallel": "7-Zip (8 threads requested)",
}


def cell(x, best, precision):
    return ("✅ " if x == best else "") + f"{x:,.{precision}f}"


def report(group, inputs, out, include_memory=False):
    paired = any(r["method"] == "previous" for rows in inputs.values() for r in rows)
    serial = ["v6-fast", "v7-pack", "v7-small", *(["previous"] if paired else []), "compact", "7z"]
    parallel = ["small-parallel", *(["previous-parallel"] if paired else []), "compact-parallel"]
    controls = any(r["method"] == "v6-fast-parallel" for rows in inputs.values() for r in rows)
    if controls:
        parallel = ["v6-fast-parallel", *parallel, "7z-parallel"]
    split = len(serial)
    if group != "full":
        parallel = [m for m in parallel if m != "small-parallel"] if controls else []
    methods = serial + parallel
    rounds = {m: (len(methods) if group == "full"
                  else len(parallel) if m in parallel else len(serial)) for m in methods}
    if len(inputs) != {"single": 23, "full": 12, "extra": 8}[group]:
        raise ValueError(group)
    results = {}
    for name, rows in inputs.items():
        if len(rows) != sum(n + 1 for n in rounds.values()) or len({r["sha256"] for r in rows}) != 1:
            raise ValueError(name)
        archives = {}
        for m in methods:
            n = rounds[m]
            samples = [r for r in rows if r["method"] == m]
            runs = [r for r in samples if int(r["round"])]
            if (sorted(int(r["round"]) for r in samples) != list(range(n + 1))
                    or sorted(int(r["position"]) for r in runs) != list(range(1, n + 1))
                    or len({r["archive_sha256"] for r in samples}) != 1):
                raise ValueError((name, m))
            key = {"small-parallel": "v7-small"}.get(m, m.removesuffix("-parallel"))
            identity = (runs[0]["archive_sha256"], runs[0]["archive_bytes"])
            if archives.setdefault(key, identity) != identity:
                raise ValueError(f"Parallel archive changed for {name}, {m}")
            results[name, m] = (int(runs[0]["archive_bytes"]),
                                median(float(r["ms"]) for r in runs),
                                median(int(r["peak_kib"]) for r in runs) / 1024)
    title = {"single": "23 one-frame inputs", "full": "12 complete Silesia files",
             "extra": "8 whole TAR files"}[group]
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
            control = "7z-parallel" if m.endswith("-parallel") else "7z"
            count = "—"
            if control in subset and m != control:
                wins = sum(results[k, m][1] < results[k, control][1] for k in inputs)
                count = f"{wins}/{len(inputs)}"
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
    parser.add_argument("--extra", type=Path, help="Include Calgary, Canterbury and six whole packages")
    parser.add_argument("--output", type=Path, default=HERE / "RESULTS.md")
    parser.add_argument("--memory", action="store_true", help="Include median peak working set per input")
    args = parser.parse_args()
    data = defaultdict(lambda: defaultdict(list))
    with args.csv.open(newline="", encoding="utf8") as f:
        for row in csv.DictReader(f):
            if row["verified"] != "yes" or row["group"] not in ("single", "full"):
                raise ValueError(row)
            data[row["group"]][row["input"]].append(row)
    if args.extra:
        with args.extra.open(newline="", encoding="utf8") as f:
            for row in csv.DictReader(f):
                if row["verified"] != "yes" or row["group"] != "extra":
                    raise ValueError(row)
                data["extra"][row["input"]].append(row)
    lines = ["# v7 Compact extraction results", "", "[Method and limits](README.md) · [Raw trials](read.csv)", "",
             "✅ marks the highest throughput and the lowest size, time and memory values, including exact ties. Serial and parallel results are ranked separately. "
             "Parallel reads use the same archives as their serial counterparts. Timings include startup and output writes. Restore MiB/s divides total original MiB by summed median seconds.", ""]
    if args.extra:
        lines[2] += " · [Whole TAR trials](extra.csv)"
    for key in ("single", "full"):
        report(key, data[key], lines, args.memory)
    if args.extra:
        report("extra", data["extra"], lines, args.memory)
    args.output.write_text("\n".join(lines), encoding="utf8", newline="\n")
