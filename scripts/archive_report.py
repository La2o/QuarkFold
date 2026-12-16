"""Validate raw archive trials, then generate the complete Markdown comparison."""
from collections import defaultdict
import csv
from math import isfinite
from pathlib import Path
import re
from statistics import median
import sys

from archive_trials import CORE, EXTERNAL, FIELDS, XZ, ZSTD

GROUPS = ("public", "apps", "levels", "enwik", "individual", "synthetic")
PUBLIC = ("calgary", "canterbury", "large", "silesia", "enwik9")
TITLES = dict(calgary="Calgary", canterbury="Canterbury", large="Large Corpus",
              silesia="Silesia", enwik9="enwik9", versions="Project versions",
              shifted="Shifted snapshots", duplicate_zips="Duplicate ZIPs",
              telemetry="Telemetry", noise="Random folder", revisions="Edited binaries")
QF = "qfold/balanced"
TAR = "tar.zst/balanced"


def display(method, version="v5"):
    tool, setting = method.split("/")
    if tool == "7za":
        return "7-Zip ZIP -mx5" if setting == "zip5" else f"7-Zip 7z -mx{setting}"
    if tool == "rar":
        return f"RAR -m{setting}"
    if tool in ("xz", "zstd"):
        return f"GNU tar + {tool} -{setting}"
    if tool in ("bsdtar", "hatchzip", "python"):
        return f"{tool} {setting}"
    if setting in ("dedup", "deep"):
        return f"QFold legacy {setting}"
    if tool == "qfold":
        return f"QFold {version} {setting}"
    return f"QF CLI {tool} {setting}"


def read_trials(root):
    datasets = defaultdict(lambda: defaultdict(list))
    hashes = {}
    for group in GROUPS:
        with (root / f"{group}.csv").open(encoding="utf-8", newline="") as f:
            reader = csv.DictReader(f)
            if reader.fieldnames != FIELDS:
                raise ValueError(f"Unexpected columns in {group}")
            positions = defaultdict(list)
            for row in reader:
                key = row["dataset"]
                method = row["method"]
                ident = int(row["input_bytes"]), row["input_sha256"]
                if hashes.setdefault(key, ident) != ident or not re.fullmatch("[0-9a-f]{64}", ident[1]):
                    raise ValueError(f"Inconsistent inputs for {key}")
                if row["verified"] != "yes" or int(row["packed_bytes"]) <= 0 or ident[0] <= 0:
                    raise ValueError(f"Invalid trial for {method} on {key}")
                for metric in FIELDS[7:-1]:
                    if metric.endswith("_kib") and not row[metric]:
                        continue
                    if not isfinite(float(row[metric])) or float(row[metric]) <= 0:
                        raise ValueError(f"Invalid {metric} for {method} on {key}")
                positions[key, row["run"]].append(int(row["position"]))
                datasets[key][method].append(row)
            if not positions or any(sorted(p) != list(range(1, len(p)+1)) for p in positions.values()):
                raise ValueError(f"Empty group or missing trial in {group}")
    for key, methods in datasets.items():
        for method, rows in methods.items():
            if sorted(int(row["run"]) for row in rows) != [1, 2, 3]:
                raise ValueError(f"Expected three passes of {key} / {method}")
        if not {QF, TAR} <= methods.keys():
            raise ValueError(f"Missing paired defaults for {key}")
    for key in PUBLIC:
        required = set(CORE + ZSTD + XZ)
        if key in ("calgary", "canterbury", "silesia"):
            required.update(EXTERNAL)
            required.update(f"{fmt}/balanced" for fmt in
                            "7z zip tar tar.xz tar.br tar.gz tar.lz4 tar.lz tar.lzma tar.sz tar.bz2".split())
        if missing := required - datasets[key].keys():
            raise ValueError(f"Missing public comparison for {key}: {sorted(missing)}")
    return datasets


def mid(rows, name):
    return median(float(r[name]) for r in rows)


def render_table(name, cases, version="v5"):
    size = int(cases[QF][0]["input_bytes"])
    yield f"### {TITLES.get(name, name)}"
    yield ""
    yield f"{size:,} input bytes. {len(cases)} configurations, sorted by median archive size."
    yield ""
    yield "| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |"
    yield "|---|---:|---:|---:|---:|---:|---:|---:|"
    for method, rows in sorted(cases.items(), key=lambda item: mid(item[1], "packed_bytes")):
        packed = mid(rows, "packed_bytes")
        ms = [mid(rows, op + "_ms") for op in ("create", "test", "extract")]
        ram = []
        for op in ("create", "extract"):
            field = op + "_peak_kib"
            ram.append(f"{mid(rows, field)/1024:.1f}" if all(r[field] for r in rows) else "—")
        yield (f"| {display(method, version)} | {packed:,.0f} | {packed*100/size:.2f}% | "
               f"{ms[0]:,.2f} | {ms[1]:,.2f} | {ms[2]:,.2f} | {ram[0]} | {ram[1]} |")
    yield ""


def report(data, label="0.3.0"):
    version = "v5" if any("qfold/dedup" in c for c in data.values()) else "v6"
    count = sum(len(cases) for cases in data.values())
    yield f"# Archive trials · QuarkFold {label}"
    yield ""
    yield "[Method and reproduction](../../BENCHMARKS.md) · [Individual files](#individual-files) · [Synthetic inputs](#synthetic-inputs)"
    yield ""
    yield " · ".join(f"[{TITLES.get(k, k)}](#{TITLES.get(k, k).lower().replace(' ', '-')})" for k in PUBLIC)
    yield ""
    yield (f"All {count*3:,} measured extractions matched the source files byte for byte. "
           f"The tables show medians for {count} input and setting pairs. Each trial starts new processes. "
           "The CSVs include run order, input hashes, test memory and individual sample values.")
    yield ""
    yield " · ".join(f"[{g}.csv]({g}.csv)" for g in GROUPS)
    yield ""
    yield ("Lower values mean fewer bytes, less time or less memory. Values above 100% mean expansion. "
           "Pack and unpack memory show peak working sets. GNU tar pipelines sum the two processes’ separate peaks, "
           "an upper bound. Test commands differ in coverage. Compare extraction times for a complete restore. "
           "QF CLI means a standard format made with QuarkFold. Bare tar is an uncompressed reference.")
    yield ""
    yield "## Public corpora"
    yield ""
    for name in PUBLIC:
        yield from render_table(name, data[name], version)
    yield "## Supplementary folders"
    yield ""
    for name in ("rust-source", "extra-checks"):
        if name in data:
            yield from render_table(name, data[name], version)
    yield "## Individual files"
    yield ""
    yield "Both columns use the same QuarkFold CLI on Balanced. Each file was archived separately. See [individual.csv](individual.csv) for memory and integrity-test measurements."
    yield ""
    yield f"| File | QFold {version} bytes | tar.zst bytes | QFold create ms | tar.zst create ms | QFold extract ms | tar.zst extract ms |"
    yield "|---|---:|---:|---:|---:|---:|---:|"
    for name, cases in data.items():
        if "/" in name:
            cells = [f"{mid(cases[m], field):,{fmt}}" for field, fmt in
                     (("packed_bytes", ".0f"), ("create_ms", ".2f"), ("extract_ms", ".2f"))
                     for m in (QF, TAR)]
            yield f"| {name} | " + " | ".join(cells) + " |"
    yield ""
    yield "## Synthetic inputs"
    yield ""
    yield "These are controlled stress tests. Shared content, structured numbers and noise each exercise different behavior. Keep these results separate from natural data."
    yield ""
    for name in data:
        if "/" not in name and name not in (*PUBLIC, "rust-source", "extra-checks"):
            yield from render_table(name, data[name], version)


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    label = sys.argv[2] if len(sys.argv) > 2 else "0.3.0"
    results = read_trials(directory)
    (directory / "README.md").write_text("\n".join(report(results, label)).rstrip() + "\n",
                                          encoding="utf-8", newline="\n")
