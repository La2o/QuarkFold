"""Rebuild the time, size and memory comparisons from checked raw rows."""
import csv
from itertools import permutations
import math
from statistics import median

from run import HERE, METHODS, inputs


def load(compact):
    table = inputs(compact)
    data = {}
    metadata = {}
    for phase in ("pack", "read", "repeat"):
        path = HERE / (("compact-" if compact else "") + phase + ".csv")
        orders = [METHODS] if phase == "pack" else [METHODS, *permutations(METHODS)]
        rows = {}
        with path.open(newline="") as f:
            for row in csv.DictReader(f):
                name, m = row["input"], row["method"]
                i, pos = int(row["run"]), int(row["position"])
                key = name, m, i
                if (key in rows or not 0 <= i < len(orders) or not 1 <= pos <= len(METHODS)
                        or m != orders[i][pos - 1] or row["verified"] != "yes"
                        or (int(row["bytes"]), row["sha256"]) != table[name][1:]):
                    raise ValueError((phase, key))
                ident = tuple(row[k] for k in ("archive_bytes", "archive_sha256", "codec", "payload"))
                if metadata.setdefault((name, m), ident) != ident:
                    raise ValueError("Archive changed")
                ms, peak = float(row["ms"]), int(row["peak_kib"])
                if not 0 < ms < math.inf or peak <= 0 or int(row["archive_bytes"]) <= 0:
                    raise ValueError("Invalid measurement")
                rows[key] = ms, peak / 1024
        if len(rows) != len(table) * len(METHODS) * len(orders):
            raise ValueError(path)
        measured = [0] if phase == "pack" else range(1, len(orders))
        for name in table:
            for m in METHODS:
                data[phase, name, m] = tuple(median(rows[name, m, i][j] for i in measured)
                                             for j in (0, 1))
    for name in table:
        if int(metadata[name, "restore25"][3]) * 100 > int(metadata[name, "small"][3]) * 125:
            raise ValueError("Exceeded budget")
    return table, metadata, data


def cells(values, fmt=".2f"):
    return " | ".join(("✅ " if x == min(values) else "") + format(x, fmt) for x in values)


def report(compact):
    table, meta, data = load(compact)
    title = "Calgary and Canterbury · eight requested threads" if compact else "One frame · one requested thread"
    out = [f"## {title}", ""]
    sizes = {n: [int(meta[n, m][0]) for m in METHODS] for n in table}
    for phase, label in (("repeat", "Repeat"), ("read", "First run")):
        times = {n: [data[phase, n, m][0] for m in METHODS] for n in table}
        out += [f"### {label}", ""]
        for k, name in enumerate(("Small", "Small +25%")):
            won = {n for n in table if times[n][k] < times[n][2]}
            smaller = {n for n in table if sizes[n][k] < sizes[n][2]}
            out.append(f"- {name} beat 7-Zip on time for {len(won)}/{len(table)}, "
                       f"on size for {len(smaller)}/{len(table)} and on both for {len(won & smaller)}/{len(table)}.")
        out += ["", "| Input | Small ms | +25% ms | 7-Zip ms | Small MiB | +25% MiB | 7-Zip MiB |",
                "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
        for n in table:
            peaks = [data[phase, n, m][1] for m in METHODS]
            out.append(f"| {n} | {cells(times[n])} | {cells(peaks)} |")
        out += [""]
    out += ["### Archive sizes and creation cost", "",
            "| Input | Small bytes | +25% bytes | 7z bytes | Small → +25% |",
            "| --- | ---: | ---: | ---: | --- |"]
    for n in table:
        tags = [meta[n, m][2] for m in METHODS[:2]]
        if compact:
            tags = [f"{s.split('+').count('PPMd')} PPMd" for s in tags]
        out.append(f"| {n} | {cells(sizes[n], ',d')} | {' → '.join(tags)} |")
    totals = list(map(sum, zip(*sizes.values())))
    out += [f"| **Total** | {cells(totals, ',d')} | |", "",
            "Creation was measured once in fixed order to prepare the archives. These figures are indicative.", "",
            "| Method | Total creation s | Highest creation peak MiB |",
            "| --- | ---: | ---: |"]
    for m, label in zip(METHODS, ("Small", "Small +25%", "7-Zip")):
        ms, peaks = zip(*(data["pack", n, m] for n in table))
        out.append(f"| {label} | {sum(ms) / 1000:.2f} | {max(peaks):.2f} |")
    return out + [""]


if __name__ == "__main__":
    lines = ["# Full extraction and the Small restore budget", "",
             "[Method, limitations and raw data](README.md) · ✅ marks the lowest value including ties before rounding.",
             "Each extraction cell shows the median of six measured runs. MiB shows peak process working set.",
             "The +25% option caps additional frame payload. Actual archive size varies.", ""]
    for compact in (False, True):
        lines.extend(report(compact))
    (HERE / "RESULTS.md").write_text("\n".join(lines), encoding="utf8", newline="\n")
