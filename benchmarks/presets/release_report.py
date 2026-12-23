"""Render the release benchmark tables, Balanced SVGs and optional website JSON."""
import argparse
import csv
import json
import math
import os
import re
from collections import defaultdict
from itertools import groupby
from pathlib import Path
from statistics import median
from urllib.parse import quote
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
VERSION = "0.14.0"
SEVEN_VERSION = "26.06"
MIB = 1 << 20
LABELS = {"mix": "Mixed backup", "silesia": "Silesia corpus", "canterbury": "Canterbury corpus"}
FORMATS = ("qfold", "7z", "tar.zst", "zip")
NAMES = {
    "balanced": ("QFold Balanced", "7-Zip Normal", "TAR + Zstd 3", "ZIP Balanced"),
    "fast": ("QFold Fast", "7-Zip Fast", "TAR + Zstd 1", "ZIP Fast"),
    "small": ("QFold Small", "7-Zip Ultra", "TAR + Zstd 12", "ZIP Small"),
}
HIGHER = {"create_mib_s", "extract_mib_s", "saved_mib_s"}


def load(path):
    """Validate the shared input and keep each thread, preset and method separate."""
    groups = defaultdict(dict)
    datasets = {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for row in csv.DictReader(stream):
            if None in row or None in row.values() or row["verified"] != "yes":
                raise ValueError("Incomplete or unverified run")
            key, preset, fmt = row["dataset"], row["preset"], row["format"]
            if not re.fullmatch(r"[a-z0-9_-]+", key) or preset not in NAMES or fmt not in FORMATS:
                raise ValueError("Unknown dataset, preset or format")
            meta = {k: int(row[k]) for k in ("input_bytes", "files", "folders")}
            if meta["input_bytes"] <= 0 or meta["files"] <= 0 or meta["folders"] < 0:
                raise ValueError("Invalid input counts")
            label = LABELS.get(key, key.replace("_", " ").replace("-", " ").title())
            dataset = datasets.setdefault(key, dict(label=label, **meta, rows=[]))
            if any(dataset[k] != v for k, v in meta.items()):
                raise ValueError("Different inputs within one dataset")
            threads, trial = int(row["threads"]), int(row["round"])
            runs = groups[key, threads, preset, fmt]
            if threads <= 0 or trial < 0 or trial in runs:
                raise ValueError("Invalid thread count or duplicate round")
            for col in ("create_ms", "extract_ms", "create_kib", "extract_kib"):
                if not math.isfinite(float(row[col])) or float(row[col]) <= 0:
                    raise ValueError(f"Invalid {col}")
            runs[trial] = row
    if not groups:
        raise ValueError("No benchmark runs")
    for (key, threads, preset, fmt), runs in groups.items():
        packed = {int(r["archive_bytes"]) for r in runs.values()}
        if runs.pop(0, None) is None:
            raise ValueError(f"Missing warmup for {key}, {threads}, {preset}, {fmt}")
        if not runs or sorted(runs) != list(range(1, len(runs) + 1)):
            raise ValueError(f"Missing measured round for {key}, {threads}, {preset}, {fmt}")
        if len(packed) != 1 or min(packed) <= 0:
            raise ValueError("Archive size changed during measurement")
        size = packed.pop()
        original = datasets[key]["input_bytes"]

        def mid(col):
            return median(float(r[col]) for r in runs.values())

        create, extract = mid("create_ms"), mid("extract_ms")
        datasets[key]["rows"].append(dict(
            threads=threads, preset=preset, format=fmt, name=NAMES[preset][FORMATS.index(fmt)],
            rounds=len(runs), archive_bytes=size, create_ms=create, extract_ms=extract,
            create_mib_s=original / MIB * 1000 / create, extract_mib_s=original / MIB * 1000 / extract,
            saved_mib_s=(original - size) / MIB * 1000 / create,
            create_peak_mib=mid("create_kib") / 1024, extract_peak_mib=mid("extract_kib") / 1024,
        ))
    for dataset in datasets.values():
        dataset["rows"].sort(key=lambda r: (
            r["threads"], tuple(NAMES).index(r["preset"]), FORMATS.index(r["format"])
        ))
        for _, group in groupby(dataset["rows"], lambda r: (r["threads"], r["preset"])):
            if len({row["rounds"] for row in group}) != 1:
                raise ValueError("Methods in a comparison must have the same number of runs")
    return datasets


def thread_label(threads):
    return f"{threads} thread" + ("s" if threads != 1 else "")


def leaders(rows, key):
    if len(rows) < 2:
        return set()
    value = (max if key in HIGHER else min)(row[key] for row in rows)
    return {row["format"] for row in rows if row[key] == value}


def paired(dataset):
    """Only the matched QFold/7-Zip Balanced head-to-head appears in the SVG."""
    for threads, group in groupby(dataset["rows"], lambda r: r["threads"]):
        pair = [r for r in group if r["preset"] == "balanced" and r["format"] in ("qfold", "7z")]
        if len(pair) == 2:
            yield threads, pair


def chart(dataset):
    pairs = list(paired(dataset))
    title = f'{dataset["label"]} · QFold Balanced vs 7-Zip Normal'
    height = 194 + 224 * len(pairs)
    width = 1120
    white, muted, mint, blue, purple = "#f4f8ff", "#b9cae1", "#63f2bd", "#6db6ff", "#b5a1ff"
    details = " ".join(
        f'{thread_label(t)}, {r["name"]} created {r["archive_bytes"]:,} bytes '
        f'in {r["create_ms"] / 1000:.3f} s and extracted in {r["extract_ms"] / 1000:.3f} s.'
        for t, pair in pairs for r in pair
    )
    svg = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" '
        f'width="{width}" height="{height}" role="img" aria-labelledby="title desc">',
        f'<title id="title">{escape(title)}</title><desc id="desc">{escape(details)}</desc>',
        f'<rect width="{width}" height="{height}" rx="22" fill="#0b162a"/>',
        '<g font-family="Segoe UI,DejaVu Sans,Arial,sans-serif" style="font-variant-numeric:tabular-nums">',
    ]
    logo = (HERE.parents[1] / "assets/quarkfold.svg").read_text(encoding="utf8")
    svg.append('<g transform="translate(28 23) scale(.16)">' + logo.split(">", 1)[1].split("</svg>")[0] + "</g>")

    def text(x, y, content, size=18, color=white, bold=False, align="start"):
        svg.append(f'<text x="{x}" y="{y}" text-anchor="{align}" font-size="{size}" '
                   f'font-weight="{700 if bold else 400}" fill="{color}">{escape(content)}</text>')

    def rect(x, y, w, h, color, radius=4):
        svg.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" fill="{color}"/>')

    def check(x, y):
        svg.append(f'<path d="M{x} {y}l5 5 10-12" fill="none" stroke="{mint}" '
                   'stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>')

    text(105, 48, dataset["label"], 31, bold=True)
    text(106, 78, f'{dataset["input_bytes"] / MIB:,.1f} MiB   ·   {dataset["files"]:,} files   ·   RAM storage', 18, muted)
    text(1084, 46, f"QuarkFold {VERSION}   /   7-Zip {SEVEN_VERSION}", 20, white, True, "end")
    text(1084, 77, "QFold v6   ·   7-Zip type sorting on", 17, muted, align="end")
    columns = ((276, "create_mib_s", "Create  ↑"), (553, "extract_mib_s", "Extract  ↑"),
               (830, "archive_bytes", "Archive size  ↓"))
    for i, (threads, pair) in enumerate(pairs):
        top = 104 + i * 224
        rect(20, top, 1080, 210, "#142640", 16)
        text(42, top + 36, thread_label(threads), 22, blue, True)
        for x, key, header in columns:
            text(x, top + 35, header, 19, muted, True)
        rect(42, top + 50, 1036, 1, "#314764", 0)
        for row_index, (row, color) in enumerate(zip(pair, (blue, purple))):
            y = top + 89 + row_index * 73
            text(42, y, row["name"], 21, white, True)
            n = row["rounds"]
            text(42, y + 24, "1 timed run" if n == 1 else f"Median of {n} runs", 16, muted)
            for x, key, _ in columns:
                value = row[key]
                if key == "archive_bytes":
                    main = f"{value / MIB:,.2f} MiB"
                    secondary = f'{100 * (value / dataset["input_bytes"] - 1):+.1f}%'
                else:
                    main = f"{value:,.1f} MiB/s"
                    seconds = row[key.replace("_mib_s", "_ms")] / 1000
                    secondary = f"{seconds:,.3f} s" if seconds < 10 else f"{seconds:,.2f} s"
                wins = leaders(pair, key)
                win = row["format"] in wins
                if win:
                    check(x, y - 7)
                text(x + 23 if win else x, y, main, 19, mint if win else white, True)
                text(x + 245, y, secondary, 16, muted, align="end")
                rect(x, y + 14, 245, 8, "#304660")
                rect(x, y + 14, round(245 * value / max(r[key] for r in pair), 3), 8, color)
    check(38, height - 56)
    text(63, height - 49, "Best in this pair", 18, mint, True)
    text(255, height - 49, "Bars scale within each pair. Percentages show the size change from the input.", 17, muted)
    text(38, height - 19, "Full extraction   ·   Restored bytes checked   ·   Results apply to this dataset and machine", 17, muted)
    return "\n".join(svg + ["</g></svg>", ""])


def result_line(rows, row):
    def cell(field):
        value = row[field]
        number = f"{value:,}" if field == "archive_bytes" else f"{value:,.2f}"
        return ("✅ " if row["format"] in leaders(rows, field) else "") + number

    cells = [
        row["name"], str(row["rounds"]), cell("archive_bytes"),
        f'{cell("create_mib_s")}<br>{row["create_ms"] / 1000:,.3f} s',
        f'{cell("extract_mib_s")}<br>{row["extract_ms"] / 1000:,.3f} s',
        cell("saved_mib_s"), cell("create_peak_mib") + " / " + cell("extract_peak_mib"),
    ]
    return "| " + " | ".join(cells) + " |"


def markdown(datasets, link):
    lines = [
        f"# QuarkFold {VERSION} benchmark results", "",
        f"[Method and limitations](README.md) · [Raw runs]({link}) · QFold v6 · 7-Zip {SEVEN_VERSION} solid LZMA2 with type sorting on", "",
        "✅ marks the best measured value within one preset, dataset and thread count. "
        "Exact ties share a check. Small timing differences and single runs are inconclusive.", "",
        "Speeds use input bytes divided by elapsed time. Saved MiB/s measures space saved per "
        "second of creation. Peak memory uses process RSS. Round zero is excluded. Times and "
        "peak memory are medians when more than one run is available. Each full extraction "
        "was checked byte for byte outside the timer.", "",
        "7-Zip used Fast 3, Normal 5 and Ultra 9 for the corresponding QFold presets. "
        "Thread counts are limits. Programs can use fewer threads. Graphics compare the two "
        "Balanced settings. Tables rank all tested formats under each preset.", "",
    ]
    for key, data in datasets.items():
        lines += [f'## {data["label"]}', "",
                  f'{data["input_bytes"]:,} bytes · {data["files"]:,} files · {data["folders"]:,} folders', ""]
        if list(paired(data)):
            lines += [f'![Balanced comparison on {data["label"]}]({key}.svg)', ""]
        for threads, group in groupby(data["rows"], lambda r: r["threads"]):
            lines += [f"### {thread_label(threads)}", "",
                      "| Setting | Runs | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ "
                      "| Peak MiB ↓<br>Create / extract |",
                      "|---|" + "---:|" * 6]
            for _, chunk in groupby(group, lambda r: r["preset"]):
                rows = list(chunk)
                lines.extend(result_line(rows, row) for row in rows)
            lines.append("")
    return "\n".join(lines)


def highlight(data, pair):
    """Render the README's eight-thread mixed-backup comparison from the same medians."""
    q, seven = pair
    create = seven["create_ms"] / q["create_ms"]
    extract = seven["extract_ms"] / q["extract_ms"]
    memory = q["create_peak_mib"] / seven["create_peak_mib"] - 1
    size = q["archive_bytes"] / seven["archive_bytes"] - 1
    title = f'{q["name"]} vs {seven["name"]}'
    n = q["rounds"]
    sample = "1 timed run" if n == 1 else f"Median of {n} runs"
    subtitle = (f'{data["files"]:,} files   ·   {data["input_bytes"] / MIB:,.1f} MiB   ·   '
                f'{thread_label(q["threads"])}   ·   RAM storage   ·   {sample}')
    width = 1068
    svg = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 332" '
        f'width="{width}" height="332" role="img" aria-labelledby="title desc">',
        f'<title id="title">{escape(title)}</title><desc id="desc">{escape(subtitle)}. '
        'QFold appears first in every comparison.</desc>',
        '<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">'
        '<stop stop-color="#102741"/><stop offset="1" stop-color="#091326"/></linearGradient></defs>',
        '<rect width="1068" height="332" rx="22" fill="url(#bg)"/>',
        '<g font-family="Segoe UI,DejaVu Sans,Arial,sans-serif" style="font-variant-numeric:tabular-nums">',
    ]

    def label(x, y, value, size, color="#eaf2ff", weight=400, anchor="middle"):
        svg.append(f'<text x="{x}" y="{y}" text-anchor="{anchor}" font-size="{size}" '
                   f'font-weight="{weight}" fill="{color}">{escape(value)}</text>')

    label(32, 44, title, 28, weight=700, anchor="start")
    label(1036, 43, f"QuarkFold {VERSION}   /   7-Zip {SEVEN_VERSION}", 18, "#97caff", 600, "end")
    label(32, 77, subtitle, 19, "#c2d5ee", anchor="start")
    svg.append('<path d="M32 100H1036 M356 124V239 M712 124V239 M32 264H1036" stroke="#37516f"/>')
    metrics = [
        ("Creation speed", f"{create:.1f}×", "create_ms", create > 1),
        ("Extraction speed", f"{extract:.1f}×", "extract_ms", extract > 1),
        ("Peak creation memory", f"{memory:+.1%}".replace("-", "−"), "create_peak_mib", memory < 0),
    ]
    for x, (name, value, field, wins) in zip((178, 534, 890), metrics):
        label(x, 143, name, 22, weight=600)
        label(x, 205, value, 56, "#63f2bd" if wins else "#eaf2ff", 700)
        if field.endswith("_ms"):
            values = [f"{row[field] / 1000:.2f} s" for row in pair]
        else:
            values = [f"{row[field]:,.1f} MiB" for row in pair]
        label(x, 239, "  vs  ".join(values), 19, "#c2d5ee")
    label(32, 305, "Archive size", 21, weight=700, anchor="start")
    label(534, 305, f'QFold {q["archive_bytes"] / MIB:,.2f} MiB   ·   '
                    f'7-Zip {seven["archive_bytes"] / MIB:,.2f} MiB', 20)
    label(1036, 305, f"QFold {size:+.2%}", 21, "#ffce82" if size > 0 else "#63f2bd", 700, "end")
    return "\n".join(svg + ["</g></svg>", ""])


def render(csv_path, out, website=None):
    datasets = load(csv_path)
    out.mkdir(parents=True, exist_ok=True)
    for key, data in datasets.items():
        if list(paired(data)):
            (out / f"{key}.svg").write_text(chart(data), encoding="utf8", newline="\n")
        if key == "mix":
            for threads, pair in paired(data):
                if threads == 8:
                    (out / "highlight.svg").write_text(highlight(data, pair), encoding="utf8", newline="\n")
    link = quote(Path(os.path.relpath(csv_path, out)).as_posix())
    (out / "RESULTS.md").write_text(markdown(datasets, link), encoding="utf8", newline="\n")
    if website:
        public = dict(version=VERSION, seven_version=SEVEN_VERSION, type_sort=True, datasets=datasets)
        website.write_text(json.dumps(public, ensure_ascii=False, indent=2) + "\n", encoding="utf8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--out", type=Path, help="Destination for RESULTS.md and Balanced SVGs")
    parser.add_argument("--website", type=Path, help="Optional JSON for the download page")
    args = parser.parse_args()
    render(args.csv, args.out or args.csv.parent, args.website)
