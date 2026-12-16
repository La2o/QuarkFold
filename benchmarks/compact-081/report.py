"""Compare paired compact reads and validate each run's permutations."""
import csv
import math
from pathlib import Path
from statistics import median

from run import DATASETS, METHODS, sequence

HERE = Path(__file__).resolve().parent


def read(path, seed):
    with (HERE.parent / "ppmd-reuse" / "final.csv").open(newline="") as f:
        controls = {
            (r["input"], r["method"] == "7z"):
                (r["input_bytes"], r["input_sha256"], r["archive_bytes"], r["archive_sha256"])
            for r in csv.DictReader(f)
        }
    rows = {}
    orders = {name: sequence(name, seed) for name in DATASETS}
    with path.open(newline="") as f:
        for row in csv.DictReader(f):
            name, method = row["input"], row["method"]
            run, pos = int(row["run"]), int(row["position"])
            fingerprint = (row["input_bytes"], row["input_sha256"],
                           row["archive_bytes"], row["archive_sha256"])
            ms, kib = float(row["extract_ms"]), int(row["peak_kib"])
            key = name, run, method
            if (name not in DATASETS or method not in METHODS or run not in range(25)
                    or pos not in range(1, 5) or method != orders[name][run][pos - 1]
                    or key in rows or fingerprint != controls[name, method == "7za"]
                    or not math.isfinite(ms) or ms <= 0 or kib <= 0 or row["verified"] != "yes"):
                raise ValueError(key)
            rows[key] = (ms, kib / 1024, int(row["archive_bytes"]))
    if len(rows) != len(DATASETS) * 25 * len(METHODS):
        raise ValueError("Incomplete trial")
    return rows


def results(*sweeps):
    lines = [
        "| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name in DATASETS:
        data = {
            method: (
                sweeps[0][name, 1, method][2],
                *(median(rows[name, i, method][col] for rows in sweeps for i in range(1, 25)) for col in (0, 1)),
            )
            for method in METHODS
        }
        best = [min(col) for col in zip(*data.values())]
        for method, (size, ms, peak) in data.items():
            cells = [("✅ " if x == low else "") + format(x, fmt)
                     for x, low, fmt in zip((size, ms, peak), best, (",d", ".2f", ".2f"))]
            if method == "reuse":
                cells += ["—", "—"]
            else:
                cells += [f"{100 * (ms / data['reuse'][1] - 1):+.2f}%",
                          f"{peak - data['reuse'][2]:+.2f} MiB"]
            lines.append(" | ".join([f"| {name}", method, *cells]) + " |")
    return "\n".join(lines)


if __name__ == "__main__":
    first, repeat, third = [read(HERE / file, seed)
                            for seed, file in enumerate(("first.csv", "repeat.csv", "third.csv"), 1)]
    report = [
        "# Compact extraction on existing v6 archives",
        "[Method](README.md) · [First pass](first.csv) · [Repeat](repeat.csv) · [Final repeat](third.csv)",
        "✅ marks the smallest archive, shortest median restore or lowest median peak. "
        "Changes compare medians to the reuse reader from 423ab49. Negative values indicate a reduction.",
        "## All three passes · 72 measured restores per reader and corpus", results(first, repeat, third),
        "## First pass", results(first),
        "## Repeat", results(repeat),
        "## Final repeat", results(third),
        "## Discarded scheduling trial",
        "Here compact refers to the [three-lane candidate](discarded.csv), which retained more memory on Calgary.",
        results(read(HERE / "discarded.csv", 1)),
    ]
    (HERE / "RESULTS.md").write_text("\n\n".join(report) + "\n", encoding="utf8", newline="\n")
