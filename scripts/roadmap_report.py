"""Generate the two v6 roadmap tables from verified, order-balanced restore trials."""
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


if __name__ == "__main__":
    print("\n".join(report(Path(sys.argv[1]))))
