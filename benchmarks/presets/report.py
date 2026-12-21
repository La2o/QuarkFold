"""Render chart, tables and optional website data from byte-checked preset runs."""
import csv
import json
import math
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
CASES = {"mix": "915-file backup", "silesia": "Silesia corpus"}
NAMES = {
    "balanced": ["QFold Balanced", "7-Zip Normal · 5", "TAR + Zstd · 3", "ZIP Balanced"],
    "fast": ["QFold Fast", "7-Zip Fast · 3", "TAR + Zstd · 1", "ZIP Fast"],
    "small": ["QFold Small", "7-Zip Ultra · 9", "TAR + Zstd · 12", "ZIP Small"],
}
FORMATS = ("qfold", "7z", "tar.zst", "zip")
METRICS = ("Archive MB ↓", "Create MiB/s ↑", "Extract MiB/s ↑", "Saved MiB/s ↑", "Restore MiB ↓")
MIB = 1 << 20


def load(path):
    with path.open(encoding="utf8") as f:
        groups = defaultdict(list)
        for r in csv.DictReader(f):
            if r["verified"] != "yes" or None in r or None in r.values():
                raise ValueError("Incomplete or unverified run")
            groups[r["dataset"], r["preset"], r["format"]].append(r)
    expected = {(d, p, m) for d in CASES for p in NAMES for m in FORMATS}
    if groups.keys() != expected:
        raise ValueError("Missing or extra methods")
    results = {}
    inputs = {}
    for (dataset, preset, method), trials in groups.items():
        if sorted(int(x["round"]) for x in trials) != [0, 1, 2, 3]:
            raise ValueError("Expected one warmup and three extractions")
        for field in ("bytes", "archive_bytes", "create_ms", "create_kib", "restore_ms", "restore_kib"):
            values = [float(x[field]) for x in trials]
            if not all(math.isfinite(x) and x > 0 for x in values):
                raise ValueError(field)
            if not field.startswith("restore") and len(set(values)) != 1:
                raise ValueError("Creation details differ across restores")
        x = trials[0]
        size, packed = int(x["bytes"]), int(x["archive_bytes"])
        if inputs.setdefault(dataset, size) != size:
            raise ValueError("Input size mismatch")
        create = float(x["create_ms"])
        timed = [r for r in trials if int(r["round"])]
        restore = median(float(r["restore_ms"]) for r in timed)
        peak = median(int(r["restore_kib"]) for r in timed) / 1024
        results[dataset, preset, method] = (
            packed / 1e6, size * 1000 / MIB / create, size * 1000 / MIB / restore,
            (size - packed) * 1000 / MIB / create, peak,
            create, restore, int(x["create_kib"]) / 1024, packed,
        )
    return results, inputs


def best(rows, i):
    return (max if i in (1, 2, 3) else min)(row[i] for row in rows)


def chart(data, dataset, size):
    title = CASES[dataset]
    white, muted, green, blue = "#f6f9ff", "#b4c5dd", "#60edbd", "#83bafa"
    parts = [f'''<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="title desc" viewBox="0 0 1240 950" width="1240" height="950">
<title id="title">{title} · QuarkFold v6 by preset</title>
<desc id="desc">Checks mark the best value in each column within one preset. Full numerical results are in the accompanying table.</desc>
<rect width="1240" height="950" rx="22" fill="#0c192e"/>
<g font-family="DejaVu Sans,Arial,sans-serif" style="font-variant-numeric:tabular-nums">''']
    mark = (HERE.parents[1] / "assets/quarkfold.svg").read_text().split(">", 1)[1].split("</svg>")[0]
    parts.append(f'<g transform="translate(34,23) scale(.155)">{mark}</g>')

    def text(x, y, value, px=18, color=white, bold=False, anchor="start"):
        parts.append(f'<text x="{x}" y="{y}" fill="{color}" font-size="{px}" font-weight="{700 if bold else 400}" text-anchor="{anchor}">{escape(value)}</text>')

    text(103, 51, title, 30, bold=True)
    text(104, 80, f"{size / MIB:,.1f} MiB input   /   One CPU   /   Full extraction to RAM", 17, muted)
    text(1202, 50, "QuarkFold v6   ×   7-Zip 26.06", 21, blue, True, "end")
    text(1202, 79, "✓  Best measured value in each preset", 18, green, False, "end")
    for k, (preset, names) in enumerate(NAMES.items()):
        top = 106 + k * 252
        rows = [data[dataset, preset, m] for m in FORMATS]
        parts.append(f'<rect x="24" y="{top}" width="1192" height="235" rx="14" fill="#132640"/>')
        text(46, top+37, preset.capitalize(), 23, blue, True)
        for j, metric in enumerate(METRICS):
            text(426+j*190, top+36, metric, 17, muted, True, "end")
        for i, (name, row) in enumerate(zip(names, rows)):
            y = top+83+43*i
            parts.append(f'<path d="M46 {y-29}H1194" stroke="#263c58"/>')
            text(46, y, name, 18, white, i == 0)
            for j, value in enumerate(row[:5]):
                x = 426+j*190
                win = value == best(rows, j)
                if win:
                    parts.append(f'<rect x="{x-146}" y="{y-23}" width="154" height="32" rx="7" fill="#123f42"/>')
                    parts.append(f'<path d="M{x-134} {y-7}l5 5 10-12" fill="none" stroke="{green}" stroke-width="3" stroke-linecap="round"/>')
                text(x, y, f"{value:,.2f}", 19, green if win else white, win, "end")
    text(38, 892, "↑ Higher is better     ↓ Lower is better     /     Saved MiB/s = space saved per second of creation", 18, white)
    text(38, 924, "Development build   ·   WSL 2   ·   One creation, median of three restores after warmup   ·   All restored bytes checked", 17, muted)
    return "\n".join(parts + ["</g></svg>", ""])


def render(path=HERE / "runs.csv", website=None):
    data, sizes = load(path)
    out = ["# Matched preset results", "", "[Method and limitations](README.md) · [Raw runs](runs.csv)", "",
           "✅ marks the best measured value within each preset. One creation per setting. Restore time and peak memory are medians of three runs after warmup. Close timing differences are inconclusive.", ""]
    public = {}
    for d, label in CASES.items():
        (HERE / (d + ".svg")).write_text(chart(data, d, sizes[d]), encoding="utf8", newline="\n")
        out.extend([f"## {label}", "", f"{sizes[d]:,} bytes · [Chart]({d}.svg)", ""])
        public[d] = {}
        for p, names in NAMES.items():
            rows = [data[d, p, m] for m in FORMATS]
            public[d][p] = [{"name": name, "values": [round(v, 4) for v in row[:5]]}
                            for name, row in zip(names, rows)]
            out += [f"### {p.capitalize()}", "",
                    "| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |",
                    "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
            for name, row in zip(names, rows):
                cells = [name]
                for i in (8, 1, 2, 3, 4, 5, 6, 7):
                    number = f"{row[i]:,}" if i == 8 else f"{row[i]:,.2f}"
                    cells.append(("✅ " if row[i] == best(rows, i) else "") + number)
                out.append("| " + " | ".join(cells) + " |")
            out.append("")
    (HERE / "RESULTS.md").write_text("\n".join(out), encoding="utf8", newline="\n")
    if website:
        website.write_text(json.dumps(public, indent=2, ensure_ascii=False) + "\n", encoding="utf8", newline="\n")


if __name__ == "__main__":
    render(website=Path(sys.argv[1]) if len(sys.argv) == 2 else None)
