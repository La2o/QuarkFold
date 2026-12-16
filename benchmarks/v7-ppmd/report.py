"""Validate the paired rotation and regenerate RESULTS.md with no local paths."""
from collections import defaultdict
import csv
from math import isfinite
from statistics import median
from extract import HERE, METHODS, reference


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
            order = ["old-small", "new-small"] if repeat else list(METHODS)
            ref = refs[group, name, METHODS[kind]]
            fields = ("bytes", "sha256", "archive_bytes", "archive_sha256")
            if (any(row[k] != ref[k] for k in fields)
                    or (kind not in ("7z", "v6-fast") and row["codecs"] != ref["codecs"])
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
        methods = {"old-small", "new-small"}
        expected = {(g, n, False) for (g, n, m), row in refs.items()
                    if g == "full" and m == "v7-small" and "PPMd" in row["codecs"].split("+")}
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


def report(rows, repeat):
    lines = ["# V7 extraction on Windows", "",
             "Times are sums of per-file medians. Memory is the largest per-file median peak working set. "
             "Negative time changes mean faster extraction. Green checks mark the smallest archive and "
             "shortest time within each table. See [method and limitations](README.md).", ""]
    lines += ["## Inputs that use PPMd", "",
              "Each row counts whole files with at least one PPMd frame (Small) or one "
              "PPMd-coded byte-pair frame (Compact). Times include all other frames in the same files. "
              "The three values in each triplet are old, new and profile-guided (PGO).", "",
              "| Group | Reader | Files | Extract ms | New vs old | PGO vs old | Peak MiB |",
              "| --- | --- | ---: | ---: | ---: | ---: | ---: |"]
    for variant, tag in [("small", "PPMd"), ("compact", "Pairs")]:
        methods = [f"{m}-{variant}" for m in ("old", "new", "pgo")]
        for group, parallel in [("single", False), ("extra", False), ("full", False), ("full", True)]:
            keys = [k for k in rows if k[0] == group and k[2] == parallel
                    and tag in rows[k][methods[0]][2].split("+")]
            if not keys:
                continue
            values = [metrics(rows, keys, m) for m in methods]
            times = " / ".join(f"{v[1]:.2f}" for v in values)
            memory = " / ".join(f"{v[3]:.2f}" for v in values)
            t0, t1, t2 = (v[1] for v in values)
            title = group + (" parallel" if parallel else "")
            lines.append(f"| {title} | {variant} | {len(keys)} | {times} | "
                         f"{delta(t1, t0)} | {delta(t2, t0)} | {memory} |")
    lines.append("")
    lines += ["## Repeat on the seven full Silesia files with PPMd", "",
              "Serial Small, eight alternating pairs per file after warmup. [Raw repeat](repeat.csv)", "",
              "| Input | Old ms | New ms | Change | Peak MiB, old to new |",
              "| --- | ---: | ---: | ---: | ---: |"]
    for keys in [[k] for k in repeat] + [list(repeat)]:
        _, t0, _, m0 = metrics(repeat, keys, "old-small")
        _, t1, _, m1 = metrics(repeat, keys, "new-small")
        label = keys[0][1] if len(keys) == 1 else "All seven"
        lines.append(f"| {label} | {t0:.2f} | {t1:.2f} | {delta(t1,t0)} | {m0:.2f} → {m1:.2f} |")
    lines.append("")
    for group, title, parallel in [
        ("full", "Silesia on one thread", False), ("full", "Silesia with up to eight threads", True),
        ("single", "Single-frame inputs on one thread", False),
        ("extra", "Eight TARs on one thread", False)
    ]:
        keys = [k for k in rows if k[0] == group and k[2] == parallel]
        lines += [f"## {title}", "",
                  "| Reader | Bytes | Extract ms | MiB/s | Peak MiB |",
                  "| --- | ---: | ---: | ---: | ---: |"]
        results = {m: metrics(rows, keys, m) for m in METHODS}
        best = [min(v[i] for v in results.values()) for i in range(2)]
        for m, (b, t, speed, mem) in results.items():
            small = "✅ " if b == best[0] else ""
            quick = "✅ " if t == best[1] else ""
            lines.append(f"| {m} | {small}{b:,} | {quick}{t:,.2f} | {speed:.2f} | {mem:.2f} |")
        lines.append("")
    for variant in ("small", "compact"):
        methods = [f"{m}-{variant}" for m in ("old", "new", "pgo")]
        lines += [f"## {variant.title()} by input", "",
                  "Each time and memory triplet follows the order old, new, then profile-guided (PGO).",
                  "", "| Group | Input | PPMd frames | Archive bytes | Extract ms | New vs old | PGO vs old | Peak MiB |",
                  "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
        for key, records in rows.items():
            group, name, parallel = key
            if parallel:
                group += " parallel"
            count = sum(c in ("PPMd", "Pairs") for c in records[methods[0]][2].split("+"))
            data = [metrics(rows, [key], m) for m in methods]
            t0, t1, t2 = [v[1] for v in data]
            times = " / ".join(f"{v[1]:.2f}" for v in data)
            mem = " / ".join(f"{v[3]:.2f}" for v in data)
            lines.append(f"| {group} | {name} | {count} | {data[0][0]:,} | {times} | "
                         f"{delta(t1, t0)} | {delta(t2, t0)} | {mem} |")
        lines.append("")
    return "\n".join(lines)


if __name__ == "__main__":
    tables = report(read(HERE / "windows.csv"), read(HERE / "repeat.csv", repeat=True))
    (HERE / "RESULTS.md").write_text(tables, encoding="utf8", newline="\n")
