"""Validate the paired trials before generating the v6 timing and size tables."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median
import sys


def read(path, names, runs):
    with path.open(encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f))
    if not rows:
        raise ValueError(f"No results in {path}")
    data = defaultdict(lambda: defaultdict(list))
    for row in rows:
        if row["verified"] != "yes" or row["method"] not in names:
            raise ValueError("Unverified output or unrecognized method")
        data[row["input"]][row["method"]].append(row)
    for label, methods in data.items():
        all_rows = [r for samples in methods.values() for r in samples]
        if len({(r["input_bytes"], r["input_sha256"]) for r in all_rows}) != 1:
            raise ValueError(f"Input mismatch for {label}")
        if set(methods) != set(names):
            raise ValueError(f"Incomplete methods for {label}")
        for samples in methods.values():
            if sorted(int(r["run"]) for r in samples) != list(range(1, runs + 1)):
                raise ValueError("Missing or duplicate run")
            positions = sorted(int(r["position"]) for r in samples)
            if positions != sorted(list(range(1, len(names)+1)) * (runs // len(names))):
                raise ValueError("Unbalanced order")
        for i in range(1, runs + 1):
            if sorted(int(r["position"]) for r in all_rows if int(r["run"]) == i) != list(range(1, len(names)+1)):
                raise ValueError("Invalid positions")
    return data


def mid(rows, key):
    return median(float(r[key]) for r in rows)


def cells(values, spec, threshold=0.99):
    best, second = sorted(values)[:2]
    return ["✅ " + format(x, spec) if x == best and best < second and best <= threshold * second
            else format(x, spec) for x in values]


def title(name):
    if name.startswith("rustc_driver-"):
        return "Rust compiler DLL"
    return {"large": "Large Corpus", "chrome.dll": "Chrome DLL", "enwik9": "enwik9",
            "versions": "Synthetic versions", "shifted": "Synthetic shifted files"}.get(name, name.capitalize())


def report(folder):
    pairs = read(folder / "balanced.csv", ["current", "previous"], 6)
    small = read(folder / "size.csv", ["small", "7z", "rar"], 3)
    for label in pairs.keys() & small.keys():
        if pairs[label]["previous"][0]["input_sha256"] != small[label]["small"][0]["input_sha256"]:
            raise ValueError("Input differs between experiments")
    yield "# QFold v6 measurements\n"
    yield "[Method and reproduction](README.md) · [Balanced CSV](balanced.csv) · [Size CSV](size.csv)\n"
    yield "✅ marks the smallest archive or the lowest median within each comparison. Timing and memory gaps below 1% of the runner-up receive no check. A check does not imply statistical significance.\n"
    yield "## Small preset against solid 7z and RAR\n"
    yield "Three measured runs per method. Times include file I/O and process startup. Peak working sets are in MiB.\n"
    yield "| Input | Method | Archive bytes | Create ms | Extract ms | Create MiB | Extract MiB |"
    yield "|---|---|---:|---:|---:|---:|---:|"
    for label, methods in small.items():
        names = ["small", "7z", "rar"]
        cols = []
        for key in ["archive_bytes", "create_ms", "extract_ms", "create_peak_kib", "extract_peak_kib"]:
            values = [mid(methods[m], key) for m in names]
            if key == "archive_bytes":
                cols.append(cells(values, ",.0f", 1))
            elif key.endswith("kib"):
                cols.append(cells([x/1024 for x in values], ".1f"))
            else:
                cols.append(cells(values, ",.2f"))
        for i, name in enumerate(["QFold v6 Small", "7-Zip 7z -mx9", "RAR -m5 -s"]):
            yield f"| {title(label) if not i else ''} | {name} | " + " | ".join(c[i] for c in cols) + " |"
    yield "\n## Balanced on identical archives\n"
    yield "Previous means commit 5870bc5. Each row compares medians from six passes. Negative percentages mean a decrease. The last column counts pairs where the new build took less time.\n"
    for op in ("extract", "create"):
        yield "### " + ("Extraction" if op == "extract" else "Creation") + "\n"
        yield "| Input | Previous ms | New ms | Time change | Previous MiB | New MiB | Memory change | Faster pairs |"
        yield "|---|---:|---:|---:|---:|---:|---:|---:|"
        for label, methods in pairs.items():
            a, b = (sorted(methods[m], key=lambda r: int(r["run"])) for m in ["previous", "current"])
            if len({r["archive_bytes"] for r in a+b}) != 1:
                raise ValueError("Balanced archive size changed")
            fields = [title(label)]
            for key, unit, spec in [(op+"_ms", 1, ".2f"), (op+"_peak_kib", 1024, ".1f")]:
                x, y = [mid(rows, key) / unit for rows in (a,b)]
                fields += cells([x, y], spec) + [f"{y/x - 1:+.1%}"]
            count = sum(float(y[op+"_ms"]) < float(x[op+"_ms"]) for x,y in zip(a,b))
            yield "| " + " | ".join(fields) + f" | {count}/6 |"
        yield ""


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("\n".join(report(Path(sys.argv[1]))).rstrip())
