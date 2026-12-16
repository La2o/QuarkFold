"""Validate the recorded trials and rebuild RESULTS.md."""
import csv
import io
import sys
from contextlib import redirect_stdout
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "decode-010"))
import report


def rows(file):
    with (HERE / file).open(encoding="utf8", newline="") as f:
        return list(csv.DictReader(f))


def intel():
    names = {"legacy": "Legacy on v5", "cross": "Revised on v5",
             "before": "Previous on v6", "current": "Revised on v6"}
    data = rows("intel.csv")
    if len(data) != 68 or any(r["verified"] != "yes" for r in data):
        raise ValueError("Expected 68 verified restores")
    by_reader = {}
    for key in names:
        group = sorted((r for r in data if r["reader"] == key), key=lambda r: int(r["round"]))
        if [int(r["round"]) for r in group] != list(range(17)):
            raise ValueError("Missing round")
        if sorted(int(r["position"]) for r in group[1:]) != sorted([1, 2, 3, 4] * 4):
            raise ValueError("Unbalanced positions")
        by_reader[key] = group[1:]
    for pair in [("legacy", "cross"), ("before", "current")]:
        if len({(r["archive_bytes"], r["archive_sha256"]) for r in data if r["reader"] in pair}) != 1:
            raise ValueError("Archive changed")
    print("## Intel Mac · Silesia directory\n")
    print("[Raw trials](intel.csv) · CPU time sums work across threads. Ranges show wall time.\n")
    print("| Reader | Bytes packed | Test ms | Test CPU ms | Extract ms | Extract CPU ms | Extract range ms |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    for key, group in by_reader.items():
        times = [float(r["extract_ms"]) for r in group]
        values = [report.mid(group, k) for k in ("test_ms", "test_cpu_ms", "extract_ms", "extract_cpu_ms")]
        print(f"| {names[key]} | {int(group[0]['archive_bytes']):,} | "
              + " | ".join(f"{v:.2f}" for v in values) + f" | {min(times):.0f}–{max(times):.0f} |")
    print("\nNegative paired changes mean the second reader took less time in the same round.\n")
    print("| Comparison | Test wins | Paired test ms | Extract wins | Paired extract ms |")
    print("| --- | ---: | ---: | ---: | ---: |")
    for old, new in [("legacy", "current"), ("legacy", "cross"), ("cross", "current"), ("before", "current")]:
        cells = []
        for metric in ("test_ms", "extract_ms"):
            diffs = [float(b[metric]) - float(a[metric]) for a, b in zip(by_reader[old], by_reader[new])]
            cells.extend([f"{sum(v < 0 for v in diffs)}/16", f"{median(diffs):+.2f}"])
        print(f"| {names[old]} → {names[new]} | " + " | ".join(cells) + " |")


def check_wide():
    expected = {(r["group"], r["input"], r["sha256"], r["archive_sha256"])
                for r in rows("../v7-parallel/creation.csv")}
    expected.update((r["group"], r["input"], r["sha256"], r["archive_sha256"])
                    for r in rows("../decode-010/extra.csv") if r["method"] == "compact")
    data = rows("read.csv") + rows("extra.csv")
    if len(data) != 3506 or any(r["verified"] != "yes" for r in data):
        raise ValueError("Expected 3,506 verified restores")
    for method in ("previous", "compact", "previous-parallel", "compact-parallel"):
        actual = {(r["group"], r["input"], r["sha256"], r["archive_sha256"])
                  for r in data if r["method"] == method}
        if len(actual) != 43 or actual != expected:
            raise ValueError(f"Compact archive mismatch for {method}")


def generate():
    check_wide()
    report.HERE = HERE
    expected = {(r["input"], r["sha256"], r["archive_sha256"]) for r in rows("../v7-parallel/creation.csv")
                if r["group"] == "full"}
    print("# Fixed-archive reader results\n")
    print("[Method and interpretation](README.md) · Checks mark the best value in each table, including ties.\n")
    for host, title in (("windows", "Windows 11"), ("linux", "Hosted Ubuntu 24.04")):
        current = {(r["input"], r["sha256"], r["archive_sha256"]) for r in rows(host + "-compact.csv")
                   if r["method"] == "compact"}
        if len(current) != 12 or current != expected:
            raise ValueError("Compact bytes differ from recorded archives")
        print(f"## {title}\n")
        report.compact(host)
    print()
    intel()


if __name__ == "__main__":
    output = io.StringIO()
    with redirect_stdout(output):
        generate()
    (HERE / "RESULTS.md").write_text(output.getvalue(), encoding="utf8", newline="\n")
