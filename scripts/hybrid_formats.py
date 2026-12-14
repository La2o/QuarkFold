"""Compare the current v6 build with released v5 and other archive settings."""
import argparse
import csv
from pathlib import Path
from statistics import median
import sys
import tempfile

from archive_trials import FIELDS, identity, trial

LABELS = {
    "qfold/balanced": "QFold v5",
    "q6lab/balanced": "QFold v6",
    "tar.zst/balanced": "TAR + Zstandard",
    "tar.lz4/balanced": "TAR + LZ4",
    "zip/balanced": "ZIP",
    "7za/5": "7-Zip 7z -mx5",
    "rar/3": "RAR -m3",
}


def measure(args):
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    tools = {"cli": args.baseline.resolve(strict=True), "7za": args.seven.resolve(strict=True),
             "rar": args.rar.resolve(strict=True)}
    hybrid = args.hybrid.resolve(strict=True)
    for source in args.inputs:
        source = source.resolve(strict=True)
        size, digest = identity(source)
        methods = list(LABELS)
        for run in range(4):
            for pos, method in enumerate(methods, 1):
                print(source.name, run, method, file=sys.stderr, flush=True)
                config = dict(tools, cli=hybrid) if method == "q6lab/balanced" else tools
                with tempfile.TemporaryDirectory(dir=source.parent) as work:
                    packed, times, peaks = trial(config, source, method, Path(work))
                if run:
                    writer.writerow([source.name, size, digest, method, run, pos, packed,
                                     *times, *peaks, "yes"])
                    sys.stdout.flush()
            methods = methods[2:] + methods[:2]
        if identity(source) != (size, digest):
            raise ValueError("Input changed during test")


def report(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        data = list(csv.DictReader(f))
    if not data or any(r["verified"] != "yes" for r in data):
        raise ValueError("Missing or unverified data")
    for name in dict.fromkeys(r["dataset"] for r in data):
        rows = [r for r in data if r["dataset"] == name]
        if len({(r["input_sha256"], r["input_bytes"]) for r in rows}) != 1:
            raise ValueError("Input mismatch")
        for run in ("1", "2", "3"):
            group = [r for r in rows if r["run"] == run]
            if (sorted(r["method"] for r in group) != sorted(LABELS) or
                    sorted(int(r["position"]) for r in group) != list(range(1, len(LABELS)+1))):
                raise ValueError("Incomplete run")
        if len(rows) != 3 * len(LABELS):
            raise ValueError("Unexpected runs")
        print(f"\n### {name.capitalize()}\n")
        print("| Method | Archive bytes | Create ms | Extract ms |")
        print("|---|---:|---:|---:|")
        values = {}
        for method in LABELS:
            values[method] = [median(float(r[field]) for r in rows if r["method"] == method)
                              for field in ("packed_bytes", "create_ms", "extract_ms")]
        ranked = [sorted(column) for column in zip(*values.values())]
        for method, row in values.items():
            cells = []
            for col, number in enumerate(row):
                best, second = ranked[col][:2]
                clear = best < second if col == 0 else best <= 0.99 * second
                mark = "✅ " if clear and number == best else ""
                cells.append(mark + (f"{number:,.0f}" if col == 0 else f"{number:,.2f}"))
            print(f"| {LABELS[method]} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    bench = sub.add_parser("measure")
    for arg in ("baseline", "hybrid", "seven", "rar"):
        bench.add_argument(arg, type=Path)
    bench.add_argument("inputs", nargs="+", type=Path)
    sub.add_parser("report").add_argument("path", type=Path)
    args = parser.parse_args()
    if args.command == "measure":
        measure(args)
    else:
        report(args.path)
