"""Generate v6 roadmap tables from verified trials."""
import csv
import math
from pathlib import Path
import sys

from v6_report import cells, mid, read, title


def table(path, methods, headings, runs, fixed):
    data = read(path, list(methods), runs)
    keys = ["archive_bytes", "extract_ms", "extract_peak_kib"]
    if not fixed:
        keys.insert(1, "create_ms")
    yield "| Input | Method | Bytes | " + ("" if fixed else "Create ms | ") + "Restore ms | Peak restore MiB |"
    yield "|---|---|" + "---:|" * len(keys)
    for label, rows in data.items():
        if fixed and len({r["archive_bytes"] for name in methods[:-1] for r in rows[name]}) != 1:
            raise ValueError("Different Small archive sizes")
        columns = []
        for key in keys:
            values = []
            for name in methods:
                if any(not math.isfinite(float(row[key])) or float(row[key]) <= 0 for row in rows[name]):
                    raise ValueError(f"Invalid {key}")
                values.append(mid(rows[name], key) / (1024 if key.endswith("kib") else 1))
            if key == "archive_bytes":
                if fixed:
                    marks = cells([values[0], values[-1]], ",.0f", 1)
                    columns.append([marks[0]] * (len(methods) - 1) + [marks[1]])
                else:
                    columns.append(cells(values, ",.0f", 1))
            else:
                columns.append(cells(values, ",.2f"))
        for i, heading in enumerate(headings):
            name = (title(label) if fixed else label) if i == 0 else ""
            yield f"| {name} | {heading} | " + " | ".join(col[i] for col in columns) + " |"


def scale_table(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f))
    if not rows:
        raise ValueError("No scale results")
    yield "| GiB | Method | Bytes | Create s | GiB/s | Peak create MiB | Test s | Peak test MiB |"
    yield "|---:|---|---:|---:|---:|---:|---:|---:|"
    for gib in sorted({int(r["gib"]) for r in rows}):
        group = [r for r in rows if int(r["gib"]) == gib]
        methods = ["previous", "current"]
        expected = [(str(i), name) for i in (1, 2) for name in methods[::1 if i == 1 else -1]]
        if [(r["run"], r["method"]) for r in group] != expected:
            raise ValueError("Scale run order or count changed")
        if len({r["bytes"] for r in group}) != 1:
            raise ValueError("Archive sizes differ")
        for r in group:
            full = bool(r["extract_ms"])
            if r["verified"] != ("byte comparison" if full else "integrity"):
                raise ValueError("Missing scale integrity check")
            for key in ("bytes", "create_ms", "peak_kib", "test_ms", "test_peak_kib"):
                if not math.isfinite(float(r[key])) or float(r[key]) <= 0:
                    raise ValueError(f"Invalid {key}")
        sets = [[r for r in group if r["method"] == m] for m in methods]
        times = [mid(t, "create_ms") / 1000 for t in sets]
        # With only two runs, avoid a winner if the order reversed, either
        # gap was below 1%, or the displayed numbers would be identical.
        columns = []
        for key, divisor in [("create_ms", 1000), ("peak_kib", 1024),
                             ("test_ms", 1000), ("test_peak_kib", 1024)]:
            fmt = ".3f" if divisor == 1000 else ".1f"
            text = [format(mid(t, key) / divisor, fmt) for t in sets]
            if text[0] != text[1]:
                for i in range(2):
                    if all(float(x[key]) <= 0.99 * float(y[key])
                           for x, y in zip(sets[i], sets[1-i])):
                        text[i] = "✅ " + text[i]
            columns.append(text)
        columns.insert(1, [f"{gib/t:.2f}" for t in times])
        for i, name in enumerate(("Previous", "Updated")):
            yield f"| {gib} | {name} | {int(group[0]['bytes']):,} | " + " | ".join(c[i] for c in columns) + " |"


def report(folder):
    yield "# QFold v6 roadmap measurements"
    yield ""
    yield "[Method and limitations](README.md). ✅ marks the smallest archive or a median at least 1% below the runner-up."
    yield ""
    yield "## Existing Small archives"
    yield ""
    yield "All three QFold rows restore the same file. Four measured passes per reader."
    yield ""
    yield from table(folder / "restore.csv", ["previous", "current", "limited", "7z"],
                     ["Old 256 MiB", "New 256 MiB", "New 64 MiB", "7-Zip level 9"], 4, True)
    yield ""
    yield "## Held-out files"
    yield ""
    yield "Three measured passes per method. The QFold worker target is 256 MiB."
    yield ""
    yield from table(folder / "holdout.csv", ["small", "7z", "rar"],
                     ["Small", "7-Zip level 9", "RAR level 5"], 3, False)

    yield ""
    yield "## Small encoder regression checks"
    yield ""
    yield "Four measured passes per method. Each reader restores its own writer’s output."
    yield ""
    yield from table(folder / "adaptive.csv", ["previous", "current"],
                     ["Old Small", "Adaptive Small"], 4, False)

    yield ""
    yield "## Balanced on synthetic sparse files"
    yield ""
    yield "Two passes per writer in reversed order. Checks require a lead of at least 1% in both passes. Every archive passed integrity testing. The updated writer’s first 1 and 50 GiB outputs were also restored and compared byte for byte. No full 200 GiB restore was timed."
    yield ""
    yield from scale_table(folder / "scale.csv")


if __name__ == "__main__":
    print("\n".join(report(Path(sys.argv[1]))))
