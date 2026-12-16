"""Check the rotation trials with the previous recovery benchmark validator."""
import csv
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
prefix = run_path(str(HERE.parent / "v7-prefix/report.py"))


def inputs(filename):
    with (HERE / filename).open(encoding="utf-8-sig", newline="") as f:
        return {prefix["meta"](row) for row in csv.DictReader(f)}


def main():
    reference = inputs("../v7-prefix/repeat.csv")
    baseline = inputs("../v7-recovery/deferred-repeat.csv")
    report = [
        "# Recovery with ordered writes and short rotations",
        "[Method](../../QFOLD-V7.md#reading-a-short-moved-tail-ahead) · "
        "[Final](final.csv) · [Larger buffers](pipeline.csv)",
        "✅ marks the lowest median time and peak working set per row. "
        "Rereads count logical bytes read from the staging file. "
        "Both candidates also read 4,210,688 extra base payload bytes and 255 header bytes "
        "for the 36 MiB move (large-update.bin). A dash means no patch was used.",
    ]
    for filename, title in (
        ("final.csv", "Final with two 512 KiB ordered write buffers"),
        ("pipeline.csv", "First run with two 1 MiB ordered write buffers"),
    ):
        if inputs(filename) != reference:
            raise ValueError(f"Unexpected source hashes or archive sizes in {filename}")
        report.extend([f"## {title}", prefix["table"](HERE / filename, baseline, True)])
    (HERE / "RESULTS.md").write_text("\n\n".join(report) + "\n", encoding="utf8", newline="\n")


if __name__ == "__main__":
    main()
