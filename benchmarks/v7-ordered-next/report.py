"""Check the writer pipeline trials with the previous recovery benchmark validator."""
import csv
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
prefix = run_path(str(HERE.parent / "v7-prefix/report.py"))


def inputs(filename):
    with (HERE / filename).open(encoding="utf-8-sig", newline="") as f:
        return {prefix["meta"](row) for row in csv.DictReader(f)}


def main():
    reference = inputs("../v7-rotation/final.csv")
    baseline = inputs("../v7-recovery/deferred-repeat.csv")
    report = [
        "# Recovery with overlapping writes and SHA-256",
        "[Method](../../QFOLD-V7.md#overlapping-output-writes-and-sha-256) · "
        "[Final](bounded.csv) · [Initial pipeline](pipeline.csv)",
        "✅ marks the lowest median time and peak working set per row. "
        "Rereads count logical bytes read from the staging file. "
        "Both candidates and the baseline also read 4,210,688 extra base payload bytes and 255 header bytes "
        "for the 36 MiB move (large-update.bin). A dash means no patch was used.",
    ]
    for filename, title in (
        ("bounded.csv", "Pipeline with a shorter dictionary window"),
        ("pipeline.csv", "First run with an independent output checksum worker"),
    ):
        if inputs(filename) != reference:
            raise ValueError(f"Unexpected source hashes or archive sizes in {filename}")
        report.extend([f"## {title}", prefix["table"](HERE / filename, baseline, True)])
    (HERE / "RESULTS.md").write_text("\n\n".join(report) + "\n", encoding="utf8", newline="\n")


if __name__ == "__main__":
    main()
