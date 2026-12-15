"""Validate the fixed-input comparisons and reproduce the per-method medians."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[1]) if __name__ == "__main__" and len(sys.argv) == 2 else HERE
sys.path.insert(0, str(HERE.parent / "compact-070"))
from packages import PACKAGES
from samples import NAMES

METHODS = ["reference", "candidate", "7z"]
COLLECTIONS = ["silesia", "canterbury", "calgary", "large", "bundle"]
LABELS = ["Prior", "New", "7z"]
SERIES = [
    ("full", "Full extraction", COLLECTIONS, ["auto"], 6),
    ("one", "Full extraction with one requested thread", COLLECTIONS, ["auto"], 6),
    ("package-one", "Separate packages with one requested thread", sorted(PACKAGES), ["auto"], 6),
    ("samples", "Single frames from Silesia", NAMES, ["auto"], 6),
    ("samples-repeat", "Single frames repeat", NAMES, ["auto"], 6),
    ("package-one-repeat", "Separate packages repeat with one requested thread", sorted(PACKAGES), ["auto"], 6),
    ("memory", "Silesia memory targets", ["silesia"], ["64", "256"], 6),
    ("individual", "Separate package archives", sorted(PACKAGES), ["auto"], 12),
    ("selected", "Bundle and selected Naga file", ["bundle"], ["auto", "64"], 6),
    ("balanced", "Balanced full extraction", COLLECTIONS, ["auto"], 6),
    ("create", "Single-thread creation", sorted(PACKAGES), ["auto"], 3),
    ("create", "Immediate single-thread extraction", sorted(PACKAGES), ["auto"], 3),
    ("hosted-small", "Hosted Windows full extraction", ["office", "silesia"], ["64", "auto", "256"], 3),
    ("hosted-small-repeat", "Hosted Windows repeat", ["office", "silesia"], ["64", "auto", "256"], 3),
]


def best(values, fmt):
    return [("✅ " if x == min(values) else "") + format(x, fmt) for x in values]


def render(identities, filename, title, names, budgets, rounds):
    hosted = filename.startswith("hosted-small")
    separate = filename == "create"
    field = "create" if title.endswith("creation") else "extract"
    targets = ["", "bundle/naga-27.0.3.tar"] if filename == "selected" else [""]
    keys = [(n, b, t) for n in names for t in targets for b in budgets]
    groups = defaultdict(list)
    preset = "balanced" if filename == "balanced" else "small"
    frames_run = filename.removesuffix("-repeat") in ("samples", "package-one")
    threads = "1" if filename == "one" or frames_run else "8"
    with (ROOT / f"{filename}.csv").open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            name = r["input"]
            if r["verified"] != "yes" or r["method"] not in METHODS:
                raise ValueError(f"Bad trial in {filename}")
            if not separate and (r["read_threads"] != threads or r["preset"] != preset):
                raise ValueError(f"Unexpected settings for {name}")
            meta = r["input_bytes"], r["input_sha256"]
            if identities.setdefault(name, meta) != meta:
                raise ValueError(f"Different source for {name}")
            groups[name, r.get("memory_mib", "auto"), r.get("selection", "")].append(r)
    if set(keys) != set(groups):
        raise ValueError(f"Missing or extra targets in {filename}")
    labels = ["0.6.0", "New", "7z"] if hosted else LABELS
    headers = ["Input", "QFold bytes", "7z bytes"] + [s + " ms" for s in labels]
    if not hosted:
        headers.extend(s + " MiB" for s in labels)
    lines = [f"## {title}", "", f"[Raw data]({filename}.csv) · {rounds} rounds after warmup", "",
             "| " + " | ".join(headers) + " |", "| --- |" + " ---: |" * (len(headers) - 1)]
    for name, budget, target in keys:
        rows = groups[name, budget, target]
        for group in ("position", "method"):
            columns = METHODS if group == "method" else ["1", "2", "3"]
            expected = Counter((n, v) for n in range(1, rounds + 1) for v in columns)
            if Counter((int(r["run"]), r[group]) for r in rows) != expected:
                raise ValueError(f"Unbalanced trials for {name}")
        if separate and len({r["archive_sha256"] for r in rows if r["method"] != "7z"}) != 1:
            raise ValueError(f"Archive hash mismatch for {name}")
        sizes, times, peaks = [], [], []
        for method in METHODS:
            subset = [r for r in rows if r["method"] == method]
            if Counter(r["position"] for r in subset) != Counter({str(i): rounds // 3 for i in range(1, 4)}):
                raise ValueError(f"Unbalanced run positions for {name}")
            size, = {int(r["archive_bytes"]) for r in subset}
            sizes.append(size)
            times.append(median(float(r[f"{field}_ms"]) for r in subset))
            peaks.append(median(float(r[f"{field}_peak_kib"]) for r in subset) / 1024)
        if sizes[0] != sizes[1]:
            raise ValueError(f"Archive sizes changed for {name}")
        if not hosted and not separate:
            k = name, preset
            if identities.setdefault(k, sizes[0]) != sizes[0]:
                raise ValueError(f"Changed archive length for {k}")
        desc = "Naga only" if target else name
        if separate or frames_run:
            frames, = {r["frames"] for r in rows if r["method"] != "7z"}
            if frames_run:
                if identities.setdefault((name, "frames"), frames) != frames:
                    raise ValueError(f"Changed frames for {name}")
                if filename.startswith("samples") and int(rows[0]["input_bytes"]) != 4 << 20:
                    raise ValueError(f"Incorrect sample size for {name}")
            desc += " · " + frames
        if len(budgets) > 1:
            desc += " · " + (budget + " MiB" if budget != "auto" else budget)
        cells = [desc, *best(sizes[1:], ",d"), *best(times, ",.2f")]
        if not hosted:
            cells.extend(best(peaks, ".2f"))
        lines.append("| " + " | ".join(cells) + " |")
    return lines + [""]


if __name__ == "__main__":
    identities = {}
    output = ["# Full extraction and single-stream timings", "",
              "[Method and interpretation](README.md) · ✅ marks the lowest unrounded median or smallest archive. "
              "Tiny timing gaps can be noise. Memory is peak process working set. "
              "All comparisons use QFold Small and solid 7z level 9 except the labeled Balanced series.", ""]
    for series in SERIES:
        output.extend(render(identities, *series))
    (ROOT / "RESULTS.md").write_text("\n".join(output), encoding="utf-8", newline="\n")
