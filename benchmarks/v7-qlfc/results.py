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


def columns(first, labels, focus):
    names = " | ".join(f"{labels[m]} ms" for m in METHODS)
    return f"| {first} | {names} | {focus} wins vs previous | {focus} wins vs 7-Zip |"


def summary(data, keys, title, labels, focus):
    stats = {m: metrics(data, keys, m) for m in METHODS}
    smallest = min(x[0] for x in stats.values())
    fastest = min(x[1] for x in stats.values())
    lines = [f"## {title}", "",
             "| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |",
             "| --- | ---: | ---: | ---: | ---: |"]
    for method, (size, ms, speed, peak) in stats.items():
        small = "✅ " if size == smallest else ""
        quick = "✅ " if ms == fastest else ""
        lines.append(f"| {labels[method]} | {small}{size:,} | {ms:,.2f} | {quick}{speed:,.2f} | {peak:.2f} |")
    lines.extend(["", columns("Input", labels, focus),
                  "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"])
    for key in keys:
        lines.append(row(key[1], data, [key], METHODS, ["previous", "7z"]))
    return lines + [""]


def entropy(path, control=False, baseline="Control", candidate="Paired"):
    order = ["previous", "control", "native"] if control else ["previous", "native"]
    values, identities = {}, {}
    with path.open(encoding="utf8", newline="") as f:
        for r in csv.DictReader(f):
            name, frame = r["input"], int(r["frame"])
            method, index = r["method"], int(r["round"])
            expected = (order.index(method) - index) % len(order) + 1
            key = name, frame
            fingerprint = int(r["bytes"]), r["decoded_sha256"]
            if (expected != int(r["position"]) or not 0 < float(r["ms"]) < float("inf")
                    or fingerprint != identities.setdefault(key, fingerprint)):
                raise ValueError("inconsistent entropy data")
            seq = values.setdefault((key, method), [])
            if len(seq) != index:
                raise ValueError("unexpected round order")
            seq.append(float(r["ms"]))
    if len(identities) != 17 or len(values) != 17 * len(order) or any(len(v) != 13 for v in values.values()):
        raise ValueError("missing QLFC measurements")
    comparison = "control" if baseline == "Control" else baseline
    header = ([f"| Input | Frames | Previous ms | {baseline} ms | {candidate} ms | {candidate} vs previous | {candidate} vs {comparison} |",
               "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"] if control else
              ["| Input | Frames | Previous ms | New native ms | Time change |",
               "| --- | ---: | ---: | ---: | ---: |"])
    lines = ["## Native decoder only", "",
             "Each time sums the median of 12 calls per frame. This excludes inverse sorting, "
             "other codecs, process startup and disk I/O.", "",
             *header]
    for name in [*sorted({k[0] for k in identities}), "Total"]:
        keys = [k for k in identities if name == "Total" or k[0] == name]
        times = [sum(median(values[k, m][1:]) for k in keys) for m in order]
        cells = [f"{ms:.2f}" for ms in times] + [f"{times[-1] / ms - 1:+.1%}" for ms in times[:-1]]
        lines.append(f"| {name} | {len(keys)} | " + " | ".join(cells) + " |")
    return lines + [""]


def wins(data, keys, candidate, baseline):
    def totals(method):
        samples = [data[k][method][3] for k in keys]
        return [sum(times) for times in zip(*samples, strict=True)]

    left = totals(candidate)
    count = sum(a < b for a, b in zip(left, totals(baseline), strict=True))
    return f"{count}/{len(left)}"


def report(runs, folder=HERE, control=False, *, baseline="Control", candidate="Paired", title=None):
    labels = dict(LABELS, compact=baseline, tuned=candidate) if control else LABELS
    focus = candidate if control else "Native"
    if title is None:
        title = ("# Compact extraction with interleaved streams" if control else
                 "# Compact extraction with two replacement decoders")
    combined = pooled(*runs)
    lines = [title, "",
             "[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)", "",
             "## Full Silesia on one thread", "",
             "Each time is the sum of per-file medians. The pooled row takes each median across "
             "all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. "
             "Wins count strictly faster rounds. For groups we sum times by round number across "
             "files measured separately. These counts describe this run on one PC.", "",
             columns("Run", labels, focus),
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for label, data in zip(("Main", "Repeat", "Confirmation", "Pooled"), (*runs, combined), strict=True):
        keys = [k for k in data if k[0] == "full" and not k[2]]
        lines.append(row(label, data, keys, METHODS, ["previous", "7z"]))
    lines.extend(["", "Peak memory is the largest per-file median peak working set. The four files "
                  "with QLFC-3 include other work such as checksums, inverse sorting and disk writes. "
                  "The two subsets below split the same 12 files.", ""])
    active = [k for k in combined if any(c.endswith("BSC3") for c in combined[k]["previous"][2].split("+"))]
    if control:
        comparison = "control" if baseline == "Control" else baseline
        lines.extend(["## Single-thread round wins", "",
                      f"| Inputs | Previous vs 7-Zip | {focus} vs {comparison} | {focus} vs previous | {focus} vs 7-Zip |",
                      "| --- | ---: | ---: | ---: | ---: |"])
        for group, keys in [("All files", list(combined)), ("Fast QLFC", active),
                            ("Other", [k for k in combined if k not in active])]:
            counts = [wins(combined, keys, a, b) for a, b in
                      [("previous", "7z"), ("tuned", "compact"), ("tuned", "previous"), ("tuned", "7z")]]
            lines.append("| " + " | ".join([group, *counts]) + " |")
        lines.append("")
    lines += summary(combined, list(combined), "All 12 files, pooled", labels, focus)
    lines += summary(combined, active, "Files using fast QLFC, pooled", labels, focus)
    lines += summary(combined, [k for k in combined if k not in active], "Files without fast QLFC, pooled", labels, focus)
    lines += entropy(folder / "entropy.csv", control, baseline, candidate)
    for group, parallel, title in [("full", True, "Parallel Silesia"),
                                   ("single", False, "Single-frame inputs"),
                                   ("extra", False, "Additional TAR files")]:
        keys = [k for k in runs[0] if k[0] == group and k[2] == parallel]
        lines += summary(runs[0], keys, title, labels, focus)
    return "\n".join(lines)


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--interleave", action="store_true", help="report the two-model control and paired builds")
    options = parser.parse_args()
    folder = HERE.parent / "v7-interleave" if options.interleave else HERE
    runs = [read(folder / f"{name}.csv", repeat=name != "windows")
            for name in ("windows", "repeat", "confirm")]
    (folder / "RESULTS.md").write_text(report(runs, folder, options.interleave), encoding="utf8", newline="\n")
