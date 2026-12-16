"""Validate the paired recovery runs and regenerate the median tables."""
from collections import defaultdict
import csv
from itertools import permutations
import math
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
ORDERS = list(permutations(("old", "new", "full")))


def meta(row):
    return tuple(row[k] for k in (
        "platform", "name", "base_sha256", "new_sha256", "base_bytes", "new_bytes",
        "compressed_base", "full_bytes", "selected", "selected_bytes",
    ))


def table(filename, baseline, grouped):
    data = defaultdict(dict)
    with (HERE / filename).open(encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            key = meta(row)
            entry = data[key]
            run, mode, pos = int(row["run"]), row["mode"], int(row["position"])
            patch = mode != "full" and row["selected"] == ".q7lab"
            replay = row["target_reread_bytes"]
            ms, kib = float(row["restore_ms"]), int(row["peak_kib"])
            if not (
                1 <= run <= 6 and 1 <= pos <= 3 and ORDERS[run - 1][pos - 1] == mode
                and (run, mode) not in entry and row["verified"] == "yes"
                and math.isfinite(ms) and ms > 0 and kib > 0
                and row["base_scratch_bytes"] == "0"
                and ((patch and replay and 0 <= int(replay) <= int(row["new_bytes"]))
                     or (not patch and not replay))
            ):
                raise ValueError(f"Invalid trial in {filename}: {row}")
            entry[run, mode] = (ms, kib / 1024, replay)
    extra = set(data) - baseline
    if (not baseline <= set(data) or len(baseline) != 13 or len(extra) != int(grouped)
            or any(k[:2] != ("synthetic", "group-update.bin") or k[-2] != ".q7lab" for k in extra)):
        raise ValueError(f"Unexpected inputs or retained sizes in {filename}")
    lines = [
        "| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for key, entry in data.items():
        times, peaks, reads = [], [], []
        for mode in ("old", "new", "full"):
            trials = [entry[r, mode] for r in range(1, 7)]
            times.append(median(t[0] for t in trials))
            peaks.append(median(t[1] for t in trials))
            replay, = {t[2] for t in trials}
            reads.append(f"{int(replay):,}" if replay else "—")
        cells = [" ".join(key[:2])]
        for group in (times, peaks):
            cells.extend(("✅ " if v == min(group) else "") + f"{v:.2f}" for v in group)
        lines.append("| " + " | ".join(cells + reads[:2]) + " |")
    return "\n".join(lines)


def main():
    with (HERE.parent / "v7-recovery/deferred-repeat.csv").open(newline="") as f:
        baseline = {meta(row) for row in csv.DictReader(f)}
    report = [
        "# Recovery after scattered output writes",
        "[Method](../../QFOLD-V7.md#hashing-completed-output-ranges) · [First run](first.csv) · [Repeat](repeat.csv)",
        "✅ marks the shortest median time and lowest median peak working set per row. "
        "A dash means no patch was used. Rereads count logical output bytes checked from the staging file.",
        "## Repeat with an additional grouped reorder",
        table("repeat.csv", baseline, True),
        "## First run during concurrent builds",
        table("first.csv", baseline, False),
    ]
    (HERE / "RESULTS.md").write_text("\n\n".join(report) + "\n", encoding="utf8", newline="\n")


if __name__ == "__main__":
    main()
