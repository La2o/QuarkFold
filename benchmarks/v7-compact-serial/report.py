"""Validate the paired rotation and regenerate RESULTS.md with no local paths."""
from collections import defaultdict
import csv
from math import isfinite
from statistics import median
from bench import HERE, METHODS, reference


def read(path, repeat=False):
    rows = defaultdict(dict)
    refs = reference()
    counts = defaultdict(list)
    with path.open(newline="", encoding="utf8") as f:
        for row in csv.DictReader(f):
            group, name, method = row["group"], row["input"], row["method"]
            r, pos = int(row["round"]), int(row["position"])
            kind = method.removesuffix("-parallel")
            parallel = method != kind
            order = METHODS[::-1] if repeat else METHODS
            ref = refs[group, name, "7z" if kind == "7z" else "compact"]
            fields = ("bytes", "sha256", "archive_bytes", "archive_sha256")
            if (any(row[k] != ref[k] for k in fields)
                    or (kind != "7z" and row["codecs"] != ref["codecs"])
                    or row["verified"] != "yes" or not isfinite(float(row["ms"]))
                    or float(row["ms"]) <= 0 or int(row["peak_kib"]) <= 0
                    or (parallel and group != "full") or not 0 <= r <= 8
                    or pos != (order.index(kind) - max(0, r - 1)) % len(order) + 1):
                raise ValueError(f"invalid measurement for {group} {name} {method}")
            key = group, name, parallel
            counts[key, kind].append(r)
            if r:
                data = rows[key].setdefault(kind, [int(row["bytes"]), int(row["archive_bytes"]),
                                                   row["codecs"], [], []])
                data[3].append(float(row["ms"]))
                data[4].append(int(row["peak_kib"]) / 1024)
    expected = {(g, n, False) for g, n, m in refs}
    expected |= {(g, n, True) for g, n, m in refs if g == "full"}
    methods = set(METHODS)
    if repeat:
        expected = {(g, n, False) for g, n, m in refs
                    if g == "full"}
    if (set(rows) != expected or any(set(x) != methods for x in rows.values())
            or any(sorted(v) != list(range(9)) for v in counts.values())):
        raise ValueError("missing or duplicate samples")
    return rows


def metrics(rows, keys, method):
    values = [rows[k][method] for k in keys]
    total = sum(x[0] for x in values)
    packed = sum(x[1] for x in values)
    ms = sum(median(x[3]) for x in values)
    peak = max(median(x[4]) for x in values)
    return packed, ms, total / (1 << 20) * 1000 / ms, peak


def delta(t, base):
    return f"{(t/base-1)*100:+.1f}%"


def pooled(rows, repeat, confirm):
    # Each reader contributes 8 measured rounds from each run for each file.
    # Pool the raw samples before taking a median. Never pool group totals.
    result = {}
    for key in repeat:
        result[key] = {}
        for method in METHODS:
            a, b, c = (run[key][method] for run in (rows, repeat, confirm))
            if not a[:3] == b[:3] == c[:3]:
                raise ValueError("inconsistent repeat")
            result[key][method] = a[:3] + [a[i] + b[i] + c[i] for i in (3, 4)]
    return result


def report(rows, repeat, confirm):
    lines = ["# Compact extraction on Windows", "",
             "[Method and limits](README.md) · [Main run](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)", "",
             "Each group adds the median times for its files. Memory is the largest per-file "
             "median peak working set. Checks mark the smallest archive and fastest extraction. "
             "Negative time changes mean faster extraction.", ""]
    for group, title, parallel, data in [
        ("full", "Silesia on one thread, 24 samples per file", False, pooled(rows, repeat, confirm)),
        ("full", "Silesia on one thread", False, rows),
        ("full", "Silesia on one thread, reversed order", False, repeat),
        ("full", "Silesia on one thread, confirmation", False, confirm),
        ("full", "Silesia in parallel", True, rows),
        ("single", "Single-frame inputs on one thread", False, rows),
        ("extra", "Additional TAR files on one thread", False, rows)
    ]:
        keys = [k for k in data if k[0] == group and k[2] == parallel]
        lines += [f"## {title}", "",
                  "| Reader | Bytes | Extract ms | MiB/s | Peak MiB |",
                  "| --- | ---: | ---: | ---: | ---: |"]
        results = {m: metrics(data, keys, m) for m in METHODS}
        best = [min(v[i] for v in results.values()) for i in range(2)]
        for m, (b, t, speed, mem) in results.items():
            small = "✅ " if b == best[0] else ""
            quick = "✅ " if t == best[1] else ""
            lines.append(f"| {m} | {small}{b:,} | {t:,.2f} | {quick}{speed:,.2f} | {mem:.2f} |")
        lines += ["", "| File | Previous ms | Compact ms | Tuned ms | 7-Zip ms | Compact vs previous | Tuned vs previous |",
                  "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
        for key in keys:
            times = [metrics(data, [key], m)[1] for m in METHODS]
            cells = " | ".join(("✅ " if t == min(times) else "") + f"{t:.2f}" for t in times)
            lines.append(f"| {key[1]} | {cells} | {delta(times[1], times[0])} | {delta(times[2], times[0])} |")
        lines.append("")
    return "\n".join(lines)


if __name__ == "__main__":
    tables = report(read(HERE / "windows.csv"), read(HERE / "repeat.csv", repeat=True),
                    read(HERE / "confirm.csv", repeat=True))
    (HERE / "RESULTS.md").write_text(tables, encoding="utf8", newline="\n")
