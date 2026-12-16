"""Validate the fixed inputs and report all QLFC replacement timings."""
import csv
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-compact-repeat"))
from compare import METHODS, metrics, pooled, read, row

LABELS = {"previous": "Previous", "compact": "Bounded Rust",
          "tuned": "New native", "7z": "7-Zip"}


def summary(data, keys, title):
    stats = {m: metrics(data, keys, m) for m in METHODS}
    smallest = min(x[0] for x in stats.values())
    fastest = min(x[1] for x in stats.values())
    lines = [f"## {title}", "",
             "| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |",
             "| --- | ---: | ---: | ---: | ---: |"]
    for method, (size, ms, speed, peak) in stats.items():
        small = "✅ " if size == smallest else ""
        quick = "✅ " if ms == fastest else ""
        lines.append(f"| {LABELS[method]} | {small}{size:,} | {ms:,.2f} | {quick}{speed:,.2f} | {peak:.2f} |")
    lines.extend(["", "| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |",
                  "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"])
    for key in keys:
        lines.append(row(key[1], data, [key], METHODS, ["previous", "7z"]))
    return lines + [""]


def entropy(path):
    values, identities = {}, {}
    with path.open(encoding="utf8", newline="") as f:
        for r in csv.DictReader(f):
            name, frame = r["input"], int(r["frame"])
            method, index = r["method"], int(r["round"])
            expected = (index + ["previous", "native"].index(method)) % 2 + 1
            key = name, frame
            fingerprint = int(r["bytes"]), r["decoded_sha256"]
            if (expected != int(r["position"]) or not 0 < float(r["ms"]) < float("inf")
                    or fingerprint != identities.setdefault(key, fingerprint)):
                raise ValueError("inconsistent entropy data")
            seq = values.setdefault((key, method), [])
            if len(seq) != index:
                raise ValueError("unexpected round order")
            seq.append(float(r["ms"]))
    if len(identities) != 17 or len(values) != 34 or any(len(v) != 13 for v in values.values()):
        raise ValueError("missing QLFC measurements")
    lines = ["## Native decoder only", "",
             "Each time sums the median of 12 calls per frame. This excludes inverse sorting, "
             "other codecs, process startup and disk I/O.", "",
             "| Input | Frames | Previous ms | New native ms | Time change |",
             "| --- | ---: | ---: | ---: | ---: |"]
    for name in [*sorted({k[0] for k in identities}), "Total"]:
        keys = [k for k in identities if name == "Total" or k[0] == name]
        before, after = (sum(median(values[k, m][1:]) for k in keys) for m in ("previous", "native"))
        lines.append(f"| {name} | {len(keys)} | {before:.2f} | {after:.2f} | {(after / before - 1):+.1%} |")
    return lines + [""]


def report(runs):
    combined = pooled(*runs)
    lines = ["# Compact extraction with two replacement decoders", "",
             "[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)", "",
             "## Full Silesia on one thread", "",
             "Each time is the sum of per-file medians. The pooled row takes each median across "
             "all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. "
             "Wins count strictly faster rounds. For groups we sum times by round number across "
             "files measured separately. These counts describe this run on one PC.", "",
             "| Run | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for label, data in zip(("Main", "Repeat", "Confirmation", "Pooled"), (*runs, combined), strict=True):
        keys = [k for k in data if k[0] == "full" and not k[2]]
        lines.append(row(label, data, keys, METHODS, ["previous", "7z"]))
    lines.extend(["", "Peak memory is the largest per-file median peak working set. The four files "
                  "with QLFC-3 include other work such as checksums, inverse sorting and disk writes. "
                  "The two subsets below split the same 12 files.", ""])
    active = [k for k in combined if any(c.endswith("BSC3") for c in combined[k]["previous"][2].split("+"))]
    lines += summary(combined, list(combined), "All 12 files, pooled")
    lines += summary(combined, active, "Files using fast QLFC, pooled")
    lines += summary(combined, [k for k in combined if k not in active], "Files without fast QLFC, pooled")
    lines += entropy(HERE / "entropy.csv")
    for group, parallel, title in [("full", True, "Parallel Silesia"),
                                   ("single", False, "Single-frame inputs"),
                                   ("extra", False, "Additional TAR files")]:
        keys = [k for k in runs[0] if k[0] == group and k[2] == parallel]
        lines += summary(runs[0], keys, title)
    return "\n".join(lines)


if __name__ == "__main__":
    runs = [read(HERE / f"{name}.csv", repeat=name != "windows")
            for name in ("windows", "repeat", "confirm")]
    (HERE / "RESULTS.md").write_text(report(runs), encoding="utf8", newline="\n")
