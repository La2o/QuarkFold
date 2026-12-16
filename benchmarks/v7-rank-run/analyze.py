"""Recheck the rank and run histogram against the saved frame outputs and generate results."""
from collections import defaultdict
import csv
from pathlib import Path
import sys

from counts import reference

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-qlfc"))
from results import pooled, read, report, wins


def profile(path):
    groups = defaultdict(lambda: [0] * 5)
    expected = reference()
    with path.open(encoding="utf8", newline="") as f:
        for row in csv.DictReader(f):
            name = row["input"]
            size = int(row["bytes"])
            if expected.pop((name, int(row["frame"])), None) != (size, row["decoded_sha256"]):
                raise ValueError("unexpected frame")
            ranks = [int(row[f"rank_{i}"]) for i in range(8)]
            runs = [int(row[f"run_{i}"]) for i in range(23)]
            count = sum(runs)
            if min(*ranks, *runs) < 0 or not 0 < count == sum(ranks) <= size:
                raise ValueError("inconsistent histograms")
            low = sum(n << i for i, n in enumerate(runs))
            if not low <= size <= 2 * low - count:
                raise ValueError("run lengths inconsistent with frame size")
            # Exponent k uses k one bits plus a terminating zero, except at
            # the rank cap of 7. Exactly k mantissa decisions follow.
            rank_bits = sum(n * min(2 * k + 1, 14) for k, n in enumerate(ranks))
            run_bits = sum(n * (2 * k + 1) for k, n in enumerate(runs))
            for group in (name, "Total"):
                for i, value in enumerate((count, rank_bits, run_bits, sum(ranks[:4]), runs[0])):
                    groups[group][i] += value
    if expected:
        raise ValueError("missing frames")
    lines = ["## Binary decisions in the 17 fast QLFC frames", "",
             "Counts exclude stream headers and alphabet decoding. They measure how often each "
             "step runs. Elapsed time is measured separately without instrumentation.", "",
             "| Input | Runs | Rank decisions | Run decisions | Rank share | Rank below 16 | Ranks ≥ 16 | One-byte runs |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for key in sorted(groups, key=lambda k: (k == "Total", k)):
        count, rank, run, short, ones = groups[key]
        lines.append(f"| {key} | {count:,} | {rank:,} | {run:,} | {rank / (rank + run):.1%} | "
                     f"{short / count:.1%} | {count - short:,} | {ones / count:.1%} |")
    return "\n".join(lines) + "\n\n"


def control(data, timings):
    expected = reference()
    with timings.open(encoding="utf8", newline="") as f:
        for row in csv.DictReader(f):
            identity = expected.get((row["input"], int(row["frame"])))
            if identity != (int(row["bytes"]), row["decoded_sha256"]):
                raise ValueError("unexpected timed decoder output")
    combined = pooled(*data)
    active = [k for k in combined if "BSC3" in combined[k]["previous"][2]]
    lines = ["## Compiler-only comparison", "",
             "| Inputs | AVX2 wins vs previous | AVX2 wins vs 7-Zip |",
             "| --- | ---: | ---: |"]
    for label, keys in [("All files", list(combined)), ("Fast QLFC", active),
                        ("Other", [k for k in combined if k not in active])]:
        previous = wins(combined, keys, "compact", "previous")
        seven = wins(combined, keys, "compact", "7z")
        lines.append(f"| {label} | {previous} | {seven} |")
    return "\n".join(lines) + "\n\n"


if __name__ == "__main__":
    data = [read(HERE / f"{name}.csv", repeat=name != "windows")
            for name in ("windows", "repeat", "confirm")]
    text = report(data, HERE, True, baseline="AVX2", candidate="Early update",
                  title="# QLFC rank and run decoding on Windows")
    details = control(data, HERE / "entropy.csv") + profile(HERE / "counts.csv")
    text = text.replace("## Native decoder only", details + "## Native decoder only")
    (HERE / "RESULTS.md").write_text(text, encoding="utf8", newline="\n")
