"""Validate both sweeps and render medians."""
import csv
import math
import re
from statistics import median

from trial import FIELDS, HERE, METHODS, inputs, orders

NAMES = ("v6 Small", "v6 +25%", "v7 pack", "v7 Small", "7-Zip")


def load():
    table = inputs()
    archive, stats, sources = {}, {}, {}
    for phase in ("pack", "read", "repeat"):
        plan = list(orders(phase))
        rows = {}
        with (HERE / f"{phase}.csv").open(newline="") as f:
            reader = csv.DictReader(f)
            if reader.fieldnames != FIELDS:
                raise ValueError("Unexpected header")
            for r in reader:
                n, m = r["input"], r["method"]
                i, pos = int(r["round"]), int(r["position"])
                key = n, m, i
                ms, kib = float(r["ms"]), int(r["peak_kib"])
                meta = r["codec"], int(r["payload"] or 0), int(r["archive_bytes"]), r["archive_sha256"]
                if (key in rows or not 0 <= i < len(plan) or not 1 <= pos <= len(METHODS)
                        or plan[i][pos - 1] != m or r["verified"] != "yes"
                        or not 0 < ms < math.inf or kib <= 0 or meta[2] <= 0
                        or (int(r["bytes"]), r["sha256"]) != table[n][1:]
                        or not all(re.fullmatch("[0-9a-f]{64}", r[k]) for k in ("member_sha256", "archive_sha256"))
                        or sources.setdefault(n, r["member_sha256"]) != r["member_sha256"]
                        or archive.setdefault((n, m), meta) != meta):
                    raise ValueError((phase, key))
                rows[key] = ms, kib / 1024
        if len(rows) != len(table) * len(plan) * len(METHODS):
            raise ValueError("Incomplete comparison")
        measured = range(1, len(plan)) if phase != "pack" else [0]
        for n in table:
            for m in METHODS:
                stats[phase, n, m] = tuple(median(rows[n, m, i][j] for i in measured)
                                            for j in (0, 1))
    for n in table:
        if not 0 < archive[n, "v7-small"][1] <= archive[n, "small"][1] <= table[n][1]:
            raise ValueError(n)
    return table, archive, stats


def cells(values, fmt=".2f"):
    return " | ".join(("✅ " if x == min(values) else "") + format(x, fmt) for x in values)


def report():
    table, archives, stats = load()
    yield "# Single-file restores on Windows"
    yield "\n[Method and limitations](README.md) · ✅ marks the minimum in a row before rounding. " \
          "V7 stores only bytes. V6 and 7z also preserve file metadata."
    yield "\n| Method | Total bytes | Create once, s | Highest create MiB | Faster than 7-Zip, first | Repeat |"
    yield "| --- | ---: | ---: | ---: | ---: | ---: |"
    for m, label in zip(METHODS, NAMES):
        size = sum(archives[n, m][2] for n in table)
        time, peak = zip(*(stats["pack", n, m] for n in table))
        wins = [sum(stats[p, n, m][0] < stats[p, n, "7z"][0] for n in table)
                for p in ("read", "repeat")]
        counts = " | ".join(f"{v}/23" for v in wins) if m != "7z" else "— | —"
        yield f"| {label} | {size:,} | {sum(time)/1000:.2f} | {max(peak):.2f} | {counts} |"
    yield "\n## Compressed payload without container metadata\n"
    yield "| Input | v6 method | v7 method | v6 Small bytes | v7 Small bytes |"
    yield "| --- | --- | --- | ---: | ---: |"
    totals = [0, 0]
    for n in table:
        a, b = archives[n, "small"], archives[n, "v7-small"]
        totals[0] += a[1]
        totals[1] += b[1]
        yield f"| {n} | {a[0]} | {b[0]} | {cells([a[1], b[1]], ',d')} |"
    yield f"| Total | | | {cells(totals, ',d')} |"
    for phase, metric, title in (("repeat", 0, "Repeat median ms"), ("read", 0, "First median ms"),
                                 ("repeat", 1, "Repeat median peak MiB")):
        yield f"\n## {title}\n"
        yield "| Input | " + " | ".join(NAMES) + " |"
        yield "| --- | ---: | ---: | ---: | ---: | ---: |"
        for n in table:
            yield f"| {n} | {cells([stats[phase, n, m][metric] for m in METHODS])} |"


if __name__ == "__main__":
    (HERE / "RESULTS.md").write_text("\n".join(report()) + "\n", encoding="utf8", newline="\n")
