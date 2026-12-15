"""Rebuild the selected extraction tables and check coverage and rotations."""
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[1]) if __name__ == "__main__" and len(sys.argv) == 2 else HERE
sys.path.insert(0, str(HERE.parent / "compact-070"))
from packages import PACKAGES

SILESIA = "dickens mozilla mr nci ooffice osdb reymont samba sao webster x-ray xml".split()


def table(title, filename, source, rounds, budget, identities):
    methods = ["reference", "candidate"]
    labels = ["Prior", "New"]
    if budget == "auto":
        methods.append("7z-independent" if "independent" in filename else "7z")
        labels.append("7z")
    groups = defaultdict(list)
    with (ROOT / filename).open(encoding="utf-8-sig", newline="") as f:
        for row in csv.DictReader(f):
            name, path = row["input"], row["selection"]
            if (row["verified"] != "yes" or row["preset"] != "small" or
                    row["memory_mib"] != budget or row["method"] not in methods):
                raise ValueError(f"Unexpected or unverified trial in {filename}")
            if (source and (name != source or not path.startswith(source + "/"))) or (not source and path):
                raise ValueError(f"Wrong target {name}, {path}")
            meta = (row["input_sha256"], row["input_bytes"])
            if identities.setdefault(name, meta) != meta:
                raise ValueError(f"Input changed for {name}")
            groups[path[len(source)+1:] if source else name].append(row)
    expected = SILESIA if source == "silesia" else sorted(PACKAGES)
    if source == "bundle":
        expected = [n + ".tar" for n in expected]
    if set(groups) != set(expected):
        raise ValueError(f"Missing targets in {filename}")
    header = ["Input"] + [f"{label} {unit}" for unit in ("ms", "MiB") for label in labels]
    lines = [f"## {title}", "", f"[Raw rows]({filename}) · {rounds} rounds after warmup", "",
             "| " + " | ".join(header) + " |", "| --- |" + " ---: |" * (len(header) - 1)]
    if source:
        sizes = {method: {int(r["archive_bytes"]) for rows in groups.values() for r in rows
                          if r["method"] == method} for method in methods}
        if any(len(s) != 1 for s in sizes.values()):
            raise ValueError("Archive changed across selections")
        size = sizes["reference"].pop()
        if identities.setdefault((source, "archive"), size) != size:
            raise ValueError(f"Different QFold archive lengths for {source}")
        note = f"QFold archive {size:,} bytes."
        if len(methods) == 3:
            mode = "Non-solid" if "independent" in filename else "Solid"
            note += f" {mode} 7z archive {sizes[methods[2]].pop():,} bytes."
        lines[4:4] = [note, ""]
    for key in expected:
        rows = groups[key]
        qfold = {r["archive_bytes"] for r in rows if r["method"] in ("reference", "candidate")}
        if len(qfold) != 1:
            raise ValueError(f"Archive sizes differ on {key}")
        arms = [[row for row in rows if row["method"] == method] for method in methods]
        for arm in arms:
            pos = sorted(int(r["position"]) for r in arm)
            if (sorted(int(r["run"]) for r in arm) != list(range(1, rounds + 1)) or
                    pos != sorted(list(range(1, len(methods) + 1)) * (rounds // len(methods)))):
                raise ValueError(f"Unbalanced runs for {key}")
        values = [key]
        for field, scale in [("extract_ms", 1), ("extract_peak_kib", 1024)]:
            measures = [round(median(float(r[field]) for r in arm) / scale, 2) for arm in arms]
            values.extend(("✅ " if m == min(measures) else "") + f"{m:,.2f}" for m in measures)
        lines.append("| " + " | ".join(values) + " |")
    return lines + [""]


def main():
    identities = {}
    lines = ["# Small extraction on Windows", "", "[Method and findings](README.md) · [Generator](report.py)", "",
             "✅ marks the lowest median at the displayed precision. Prior is the preceding v6 reader. "
             "Both versions use the same QFold archive. 7z uses level 9. Solid and non-solid 7z were measured in separate series. Times include process startup and I/O. "
             "MiB shows process peak working set. Small differences can be noise.", ""]
    lines += table("Each Silesia member", "silesia.csv", "silesia", 6, "auto", identities)
    lines += table("Each Silesia member with non-solid 7z", "silesia-independent.csv", "silesia", 6, "auto", identities)
    lines += table("Each Silesia member at 64 MiB", "budget.csv", "silesia", 4, "64", identities)
    lines += table("Each package from the bundle", "bundle.csv", "bundle", 6, "auto", identities)
    lines += table("Each package with non-solid 7z", "bundle-independent.csv", "bundle", 6, "auto", identities)
    lines += table("Full extraction of separate packages", "single.csv", "", 12, "auto", identities)
    (ROOT / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
