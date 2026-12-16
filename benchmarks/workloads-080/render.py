"""Render the public 0.8.0 workloads separately from the four-corpus chart."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "efficiency"))
import report
from workload_trials import SOURCES, WORKLOADS, order

TITLES = {
    "sqlite-c": "SQLite 3.49.1 · sqlite3.c",
    "sqlite-zip": "The same SQLite file inside a ZIP",
    "small-files": "1,021 small SQLite test scripts",
    "yellow-taxi": "NYC yellow taxi trips · January 2024 Parquet",
}


def load(path=HERE):
    manifest = json.loads((path / "manifest.json").read_text(encoding="utf8"))
    inputs = manifest["inputs"]
    if manifest["sources"] != SOURCES or set(inputs) != set(WORKLOADS):
        raise ValueError("Unexpected workload manifest")
    if inputs["yellow-taxi"]["file_sha256"] != SOURCES[inputs["yellow-taxi"]["name"]]:
        raise ValueError("Unexpected Parquet digest")
    if any(inputs[k]["files"] != (1021 if k == "small-files" else 1) for k in inputs):
        raise ValueError("Unexpected file count")
    return report.read_rows(path / "trials.csv", WORKLOADS, manifest, order)


def render(trials):
    results = [
        "# Additional workloads on QuarkFold 0.8.0",
        "[Method](README.md) · [Manifest](manifest.json) · [All 240 trials](trials.csv)",
        "✅ marks each column’s best median. The rate needs to be positive to win. "
        "Tables are sorted by savings rate, or by archive size when all methods expand the input. "
        "The range covers all three measured rates. Each peak is the Windows peak working set "
        "of a fresh process. The four workloads stay separate.",
    ]
    for label in WORKLOADS:
        rows = report.summarize(trials, [label], extraction_peak=True)
        if all(row["rate"] <= 0 for row in rows.values()):
            rows = dict(sorted(rows.items(), key=lambda pair: pair[1]["packed"]))
        size = trials[label, report.QF, 1][0]
        results.extend([f"## {TITLES[label]}", f"{size:,} original bytes", report.table(rows)])
    return "\n\n".join(results) + "\n"


if __name__ == "__main__":
    (HERE / "RESULTS.md").write_text(render(load()), encoding="utf8", newline="\n")
