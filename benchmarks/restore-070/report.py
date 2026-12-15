"""Regenerate the comparison tables from measured rows, without rerunning the tools."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent
lines = []
counts = {}


def read(name):
    with (ROOT / (name + ".csv")).open(encoding="utf-8-sig", newline="") as src:
        rows = list(csv.DictReader(src))
    if not rows or any(r["verified"] != "yes" for r in rows):
        raise ValueError(f"Missing or unverified data in {name}")
    counts[name] = len(rows)
    return rows


def group(rows, *keys):
    result = defaultdict(list)
    for row in rows:
        result[tuple(row[key] for key in keys)].append(row)
    return result


def compare(rows, key, methods, fields, repeats, run="run"):
    groups = group(rows, key)
    if set(groups) != {(method,) for method in methods}:
        raise ValueError(f"Unexpected set of {key} values")
    for method in methods:
        samples = groups[method,]
        if sorted(int(row[run]) for row in samples) != list(range(1, repeats + 1)):
            raise ValueError(f"Missing or duplicate runs for {method}")
        if "position" in samples[0] and repeats % len(methods) == 0:
            positions = Counter(int(row["position"]) for row in samples)
            if positions != Counter({i: repeats // len(methods) for i in range(1, len(methods)+1)}):
                raise ValueError(f"Unbalanced run order for {method}")
    if "memory_mib" in rows[0] and len({
            row["archive_bytes"] for row in rows if row[key] != "7z"}) != 1:
        raise ValueError("Readers did not use the same archive size")
    for col in ("sha256", "input_sha256", "input_bytes"):
        if col in rows[0] and len({row[col] for row in rows}) != 1:
            raise ValueError(f"Inconsistent {col}")
    return [[median(float(row[field]) for row in groups[m,]) /
             (1024 if field.endswith("_kib") else 1) for field in fields] for m in methods]


def number(v, field):
    return f"{v:,.0f}" if field.endswith("_bytes") else f"{v:,.2f}"


def cells(matrix, fields):
    for row in matrix:
        yield [("✅ " if number(value, field) == number(min(col), field) else "") + number(value, field)
               for value, col, field in zip(row, zip(*matrix), fields)]


def add(*entries):
    lines.append("| " + " | ".join(str(x) for x in entries) + " |")


def header(*titles):
    add(*titles)
    add(*["---" for _ in titles])


def section(title, name, note):
    lines.extend(["", f"## {title}", "", f"{note} [Raw data]({name}.csv)", ""])


def fixed(name, title, runs):
    section(title, name, f"{runs} rotated runs per reader after warmup. The memory target applies to QFold. "
            "7-Zip uses the same solid level 9 settings in each row. The two QFold readers use the exact same archive.")
    header("Input", "Target MiB", "0.6 ms", "0.7 ms", "7z ms", "0.6 MiB", "0.7 MiB", "7z MiB")
    for (src, budget), rows in group(read(name), "input", "memory_mib").items():
        metrics = ["extract_ms", "extract_peak_kib"]
        matrix = compare(rows, "method", ["reference", "candidate", "7z"], metrics, runs)
        values = [x for column in zip(*cells(matrix, metrics)) for x in column]
        if name == "hosted":
            values[-1] = "—"
        add(src, budget, *values)
    if name == "hosted":
        lines.extend(["", "Hosted 7z reported about 15 MiB for both inputs. Only the launched process was "
                      "measured. The CSV retains the raw values, but the memory comparison is omitted."])


def repeat():
    section("Repeat on the smaller corpora", "repeat",
            "Thirty alternating rounds on the same archives after one warmup per reader. "
            "The win count uses paired, unrounded times. It is descriptive and measures neither "
            "statistical significance nor the magnitude of the difference.")
    header("Input", "Target MiB", "0.6 ms", "0.7 ms", "0.6 MiB", "0.7 MiB", "0.7 faster / 30")
    methods = ["reference", "candidate"]
    for (src, budget), rows in group(read("repeat"), "input", "memory_mib").items():
        metrics = ["extract_ms", "extract_peak_kib"]
        matrix = compare(rows, "method", methods, metrics, 30)
        wins = 0
        for run in group(rows, "run").values():
            times = {r["method"]: float(r["extract_ms"]) for r in run}
            wins += times["candidate"] < times["reference"]
        add(src, budget, *[x for col in zip(*cells(matrix, metrics)) for x in col], wins)


def pairs():
    section("Balanced restores", "balanced", "Automatic memory setting. Selected restores request only the largest file.")
    header("Input", "Selection", "0.6 ms", "0.7 ms", "0.6 MiB", "0.7 MiB")
    for (src, selection), rows in group(read("balanced"), "input", "selection").items():
        metrics = ["extract_ms", "extract_peak_kib"]
        matrix = compare(rows, "method", ["reference", "candidate"], metrics, 4)
        add(src, "largest" if selection else "all", *[x for col in zip(*cells(matrix, metrics)) for x in col])

    section("New archives", "paired", "Each build creates and restores its own archive. Four alternating rounds after warmup.")
    header("Input", "Preset", "Build", "Bytes", "Create ms", "Restore ms", "Create MiB", "Restore MiB")
    metrics = ["archive_bytes", "create_ms", "extract_ms", "create_peak_kib", "extract_peak_kib"]
    for (src, preset), rows in group(read("paired"), "dataset", "preset").items():
        matrix = compare(rows, "build", ["release", "current"], metrics, 4, "iteration")
        for build, values in zip(["0.6", "0.7"], cells(matrix, metrics)):
            add(src, preset, build, *values)

    section("Split trial with the candidate reader", "split", "Twelve alternating rounds after warmup. "
            "Only the smaller complete archive passes the guard. The standard writer keeps the original layout.")
    header("Input", "Layout", "Bytes", "Restore ms", "Peak MiB", "Kept")
    metrics = ["archive_bytes", "extract_ms", "peak_kib"]
    for (src,), rows in group(read("split"), "corpus").items():
        methods = ["whole", "split"]
        matrix = compare(rows, "layout", methods, metrics, 12)
        kept = methods[min(range(len(methods)), key=lambda i: matrix[i][0])]
        if any(r["selected"] != kept for r in rows):
            raise ValueError("Size guard mismatch")
        for layout, values in zip(methods, cells(matrix, metrics)):
            add(src, layout, *values, "yes" if layout == kept else "")


def external():
    section("Other archivers", "formats", "Three rotated rounds after warmup. "
            "QFold uses the candidate. See the method notes for thread counts and pipeline memory.")
    header("Input", "Format", "Bytes", "Create ms", "Test ms", "Restore ms", "Create MiB", "Restore MiB")
    fields = ["packed_bytes", "create_ms", "test_ms", "extract_ms", "create_peak_kib", "extract_peak_kib"]
    methods = ["qfold/small", "qfold/balanced", "qfold/fast", "7za/9", "7za/5",
               "rar/5", "rar/3", "zstd/3", "xz/9e"]
    for (src,), rows in group(read("formats"), "dataset").items():
        matrix = compare(rows, "method", methods, fields, 3)
        for method, values in zip(methods, cells(matrix, fields)):
            add(src, method, *values)


def extended():
    for name, title in [("public", "Public corpora"), ("levels", "Preset sweep"),
                        ("individual", "Individual files and source collections"), ("synthetic", "Synthetic cases")]:
        section(title, name, "These groups use different method lists. Each cell shows the lowest of the three-run medians.")
        header("Input", "Methods", "Smallest (bytes)", "Fastest creation (ms)", "Fastest restore (ms)")
        for (src,), rows in group(read(name), "dataset").items():
            methods = sorted({r["method"] for r in rows})
            fields = ["packed_bytes", "create_ms", "extract_ms"]
            matrix = compare(rows, "method", methods, fields, 3)
            winners = []
            for col, field in zip(zip(*matrix), fields):
                best = min(col)
                labels = ", ".join(m for m, n in zip(methods, col) if n == best)
                winners.append(f"✅ {labels} ({number(best, field)})")
            add(src, len(methods), *winners)


def main():
    lines.extend(["# Measured results", "", "[Method and limitations](README.md) · [Report generator](report.py)",
                  "", "✅ marks the lowest median in each comparison. Side-by-side tables mark ties at the displayed precision. Checks do not establish statistical significance. "
                  "Times include process startup and file I/O. MiB columns report peak working set unless marked as targets."])
    fixed("small", "Small restores on the development PC", 6)
    fixed("hosted", "Small restores on hosted Windows", 3)
    repeat()
    pairs()
    external()
    extended()
    expected = {"small": 270, "hosted": 54, "repeat": 360, "balanced": 80, "paired": 88, "formats": 81,
                "split": 96, "public": 126, "levels": 156, "individual": 306, "synthetic": 366}
    if counts != expected:
        raise ValueError(f"Different suite coverage from the published comparison: {counts}")
    lines.extend(["", f"Verified {sum(counts.values()):,} timed trials across these tables.", ""])
    (ROOT / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
