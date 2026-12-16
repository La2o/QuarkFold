"""Validate the unchanged archives and separate database extraction from text controls."""
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-rank-run"))
from counts import reference
sys.path.insert(0, str(HERE.parent / "v7-qlfc"))
from results import METHODS, entropy, metrics, pooled, report, row, summary, wins
from compare import load_run


def verify_decoder(path):
    expected = reference()
    with path.open(encoding="utf8", newline="") as f:
        for r in csv.DictReader(f):
            key = r["input"], int(r["frame"])
            if expected.get(key) != (int(r["bytes"]), r["decoded_sha256"]):
                raise ValueError("decoder bytes differ from the fixed reference")


def target(runs):
    data = pooled(*runs)
    db = [("full", "osdb", False)]
    text = [("full", name, False) for name in ("dickens", "reymont", "webster")]
    active = {k for k in data if "BSC3" in data[k]["previous"][2]}
    if active != set(db + text):
        raise ValueError("unexpected fast QLFC inputs")
    lines = ["## OSDB on one thread", "",
             "Time includes two fast QLFC frames and a third frame with a different entropy coder. "
             "All three Compact builds use the same archive.", "",
             "| Run | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for label, run in zip(("Main", "Repeat", "Confirmation", "Pooled"), (*runs, data), strict=True):
        lines.append(row(label, run, db, METHODS, ["previous", "7z"]))
    lines.extend(["", "## Changes from the previous reader", "",
                  "Changes compare sums of per-file medians. Negative values mean less time. "
                  "Round wins use the same samples and aggregation as the full comparison.", "",
                  "| Inputs | Front | Adaptive | Front wins vs previous | Adaptive wins vs previous | Adaptive wins vs Front | Front wins vs 7-Zip | Adaptive wins vs 7-Zip |",
                  "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"])
    for label, keys in [("OSDB", db), ("Three text files", text), ("All 12 files", list(data))]:
        previous = metrics(data, keys, "previous")[1]
        cells = [f"{metrics(data, keys, m)[1] / previous - 1:+.2%}" for m in ("compact", "tuned")]
        cells += [wins(data, keys, m, control) for m, control in (
            ("compact", "previous"), ("tuned", "previous"), ("tuned", "compact"),
            ("compact", "7z"), ("tuned", "7z"))]
        lines.append("| " + " | ".join([label, *cells]) + " |")
    return "\n".join(lines) + "\n\n"


def pinned():
    path = HERE / "pinned-entropy.csv"
    verify_decoder(path)
    runs = [load_run(str(HERE / f"pinned-{i}"), repeat=True) for i in range(1, 4)]
    data = pooled(*runs)
    labels = {"previous": "Previous", "compact": "Adaptive", "tuned": "Local", "7z": "7-Zip"}
    lines = ["# One logical CPU, separate follow-up", "",
             "[Method](README.md) · [Decoder](pinned-entropy.csv) · [First](pinned-1.csv) · "
             "[Second](pinned-2.csv) · [Third](pinned-3.csv)", "",
             "The Windows runner and its children used logical CPU 12. The three runs used "
             "the same initial order and rotated the readers within each run. Each group "
             "sums per-file medians. The pooled rows use 24 samples per file. Peak memory "
             "is the largest per-file median peak working set. Wins count strictly faster "
             "rounds, summing matching round numbers across files.", ""]
    db = [("full", "osdb", False)]
    text = [("full", name, False) for name in ("dickens", "reymont", "webster")]
    for name, keys in [("All 12 files", list(data)), ("OSDB", db), ("Three text files", text)]:
        lines.extend([f"## {name}", "",
                      "| Run | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs Adaptive | Local wins vs 7-Zip |",
                      "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"])
        for label, run in zip(("First", "Second", "Third", "Pooled"), (*runs, data), strict=True):
            lines.append(row(label, run, keys, METHODS, ["previous", "compact", "7z"]))
        lines.append("")
    lines += summary(data, list(data), "Pooled Silesia by file", labels, "Local")
    lines += summary(data, db, "OSDB archive size and memory", labels, "Local")
    lines += entropy(path, True, "Adaptive", "Local")
    return "\n".join(lines)


if __name__ == "__main__":
    verify_decoder(HERE / "entropy.csv")
    runs = [load_run(str(HERE / name), repeat=name != "windows")
            for name in ("windows", "repeat", "confirm")]
    tables = report(runs, HERE, True, baseline="Front", candidate="Adaptive",
                    title="# Compact symbol-list comparison on Windows")
    (HERE / "PINNED.md").write_text(pinned(), encoding="utf8", newline="\n")
    marker = "## Single-thread round wins"
    (HERE / "RESULTS.md").write_text(tables.replace(marker, target(runs) + marker),
                                    encoding="utf8", newline="\n")
