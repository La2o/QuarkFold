"""Render the common Silesia settings, with linear size bars and log time scales."""
import csv
from pathlib import Path
from statistics import median
import sys
from math import ceil, floor, log10

from archive_trials import CORE, XZ, ZSTD


def chart(root, version="0.3.0"):
    with (root / "public.csv").open(encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f) if r["dataset"] == "silesia"]
    colors = ["#80baff", "#48d1b0", "#f7bd63", "#caabff"]
    methods = CORE + ZSTD + XZ
    titles = ["QFold v5", "Built-in tar.zst", "GNU tar + zstd", "GNU tar + xz"]
    fields = ["packed_bytes", "create_ms", "extract_ms"]
    points = []
    for name in methods:
        trials = [r for r in rows if r["method"] == name]
        if len(trials) != 3 or any(r["verified"] != "yes" for r in trials):
            raise ValueError(name)
        points.append([median(float(r[f]) for r in trials) for f in fields])
    out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1050 564" width="1050" height="564">',
           '<title>Silesia archive sizes, creation and extraction times across 12 settings</title>',
           '<rect width="1050" height="564" fill="#101927" rx="14"/>',
           '<g font-family="Segoe UI,Helvetica,Arial,sans-serif" font-size="16" fill="#f0f6ff">']

    def label(x, y, text, style=""):
        out.append(f'<text x="{x}" y="{y}" {style}>{text}</text>')

    muted = 'fill="#adbfd5" font-size="14"'
    label(24, 39, "Silesia", 'font-size="26" font-weight="bold"')
    label(126, 38, f'{int(rows[0]["input_bytes"])/1e6:,.2f} MB input   ·   Historical QuarkFold {version}   ·   Median of three runs', muted)
    label(24, 81, "Archive workflow")
    label(267, 81, "Size (MB)")
    label(534, 81, "Create (ms)")
    label(801, 81, "Extract (ms)")
    for group, title in enumerate(titles):
        y = 121 + group*103
        out.append(f'<path d="M24 {y-23}H1026" stroke="#34435a"/>')
        label(24, y+6, title, f'fill="{colors[group]}" font-weight="bold"')
    for axis, x in enumerate([267, 534, 801]):
        values = [p[axis] for p in points]
        start = floor(log10(min(values))) if axis else 0
        stop = ceil(log10(max(values))) if axis else max(values)
        for i, (method, value) in enumerate(zip(methods, values)):
            y = 121 + i//3*103 + i%3*31
            color = colors[i//3]
            if not axis:
                setting = method.split("/")[1]
                label(237, y+5, setting.capitalize() if i < 6 else "-" + setting,
                      'text-anchor="end" fill="#dfeaff"')
            length = 142 * ((log10(value) if axis else value)-start)/(stop-start)
            out.append(f'<path d="M{x} {y}h142" stroke="#34445a" stroke-width="3"/>')
            if axis:
                out.append(f'<circle cx="{x+length:.2f}" cy="{y}" r="5" fill="{color}"/>')
            else:
                out.append(f'<rect x="{x}" y="{y-5}" width="{length:.2f}" height="10" rx="2" fill="{color}"/>')
            text = f"{value:,.1f}" if axis else f"{value/1e6:.2f}"
            label(x+224, y+5, text, 'text-anchor="end" style="font-variant-numeric:tabular-nums"')
    label(24, 541, "Compare the same row in each group. Size bars start at zero. Time dots use separate logarithmic scales.", muted)
    out.append("</g></svg>")
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    version = sys.argv[2] if len(sys.argv) > 2 else "0.3.0"
    (folder / "silesia.svg").write_text(chart(folder, version), encoding="utf-8", newline="\n")
