"""Render the complete six-pass comparison in benchmarks/hybrid."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median
import sys


def load(path):
    data = defaultdict(lambda: defaultdict(list))
    with path.open(encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            if row["verified"] != "yes":
                raise ValueError(f"Unverified row in {path}")
            data[row["input"], row["layout"]][row["method"]].append(row)
    if not data:
        raise ValueError("No samples")
    for (name, layout), methods in data.items():
        if layout not in ("tar", "native"):
            raise ValueError("Unknown layout")
        expected = {"qfold", "q6lab"}
        if layout == "tar":
            expected.add("stream")
        if set(methods) != expected:
            raise ValueError(f"Missing methods for {name} {layout}")
        settings = {(r["input_sha256"], r["input_bytes"], r["threads"], r["memory_mib"])
                    for rows in methods.values() for r in rows}
        if len(settings) != 1:
            raise ValueError(f"Unmatched inputs or settings for {name}")
        for run in range(1, 7):
            positions = [int(r["position"]) for rows in methods.values() for r in rows
                         if int(r["pass"]) == run]
            if sorted(positions) != list(range(1, len(methods)+1)):
                raise ValueError(f"Invalid order for {name}, pass {run}")
        for rows in methods.values():
            if {int(r["pass"]) for r in rows} != set(range(1, 7)) or len(rows) != 6:
                raise ValueError(f"Expected six passes for {name}")
            if sorted(int(r["position"]) for r in rows) != sorted(
                    list(range(1, len(methods)+1)) * (6 // len(methods))):
                raise ValueError(f"Unbalanced order for {name}")
    return data


def value(rows, field):
    return median(float(r[field]) for r in rows)


def marked(pair, field):
    a, b = (value(rows, field) for rows in pair)
    if field == "archive_bytes":
        rendered = [f"{a:,.0f}", f"{b:,.0f}"]
    else:
        rendered = [f"{a:.2f}", f"{b:.2f}"]
        if min(a, b) > 0.99 * max(a, b):
            return rendered
    if a != b:
        idx = int(b < a)
        rendered[idx] = "✅ " + rendered[idx]
    return rendered


def table(data, layout, other, label, title):
    print(f"\n## {title}\n")
    print(f"| Input | {label} bytes | Hybrid bytes | Size change | {label} create ms | Hybrid create ms | Time change |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    samples = []
    for (name, kind), methods in data.items():
        if kind != layout:
            continue
        pair = methods[other], methods["q6lab"]
        a, b = (value(rows, "archive_bytes") for rows in pair)
        c, d = (value(rows, "create_ms") for rows in pair)
        change = "Same" if a == b else f"{(b / a - 1)*100:+.3f}%"
        delta = (d / c - 1)*100
        speed = f"{delta:+.1f}%" if abs(delta) >= 0.05 else "~0%"
        small, hybrid = marked(pair, "archive_bytes")
        before, after = marked(pair, "create_ms")
        print(f"| {name} | {small} | {hybrid} | {change} | {before} | {after} | {speed} |")
        samples.append((name, pair))
    print(f"\n### Creation time ranges for {title.lower()}\n")
    print(f"| Input | {label} min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |")
    print("|---|---:|---:|---:|")
    for name, pair in samples:
        a, b = [{r["pass"]: float(r["create_ms"]) for r in rows} for rows in pair]
        wins = sum(b[i] < a[i] for i in a)
        print(f"| {name} | {min(a.values()):.2f} to {max(a.values()):.2f} | "
              f"{min(b.values()):.2f} to {max(b.values()):.2f} | {wins}/6 |")
    print(f"\n### Restore and memory for {title.lower()}\n")
    print(f"| Input | {label} restore ms | Hybrid restore ms | {label} create MiB | Hybrid create MiB | {label} restore MiB | Hybrid restore MiB |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for name, pair in samples:
        entries = marked(pair, "extract_ms")
        for field in ["create_peak_kib", "extract_peak_kib"]:
            for rows in pair:
                if all(r[field] for r in rows):
                    entries.append(f"{value(rows,field)/1024:.1f}")
                else:
                    entries.append("—")
        print(f"| {name} | " + " | ".join(entries) + " |")


def render(folder):
    main = load(folder / "paired.csv")
    files = load(folder / "individual.csv")
    binaries = load(folder / "binaries.csv")
    large = load(folder / "large-check.csv")
    for key, methods in large.items():
        for method, rows in methods.items():
            original = (main if key in main else binaries)[key][method]
            for field in ("input_sha256", "archive_bytes", "threads", "memory_mib"):
                if len({r[field] for r in original + rows}) != 1:
                    raise ValueError(f"Large-file checks disagree on {field} for {key}")
    print("# Indexed hybrid measurements\n")
    print("[Method and conclusions](README.md) · [Paired CSV](paired.csv) · [Individual CSV](individual.csv) · [Binary CSV](binaries.csv) · [Earlier large-file check](large-check.csv)\n")
    print("✅ marks the smaller archive and the faster median for creation and extraction. Equal sizes and timing gaps under 1% of the slower median receive no check. Checks describe the sample and do not establish statistical significance. Hybrid means QFold v6.\n")
    print("Each table uses six measured passes. Negative changes indicate fewer bytes or less creation time. Small timing differences may reflect noise. Memory columns show peak process working set.")
    table(main, "native", "qfold", "v5", "Original paths against v5")
    table(main, "tar", "qfold", "v5", "Staged TAR against v5")
    table(main, "tar", "stream", "Stream", "Staged TAR against the original v6 stream")
    table(files, "native", "qfold", "v5", "Silesia files against v5")
    table(binaries, "native", "qfold", "v5", "Large Windows libraries against v5")
    table(large, "native", "qfold", "v5", "Earlier large-file check against v5")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    render(Path(sys.argv[1]))
