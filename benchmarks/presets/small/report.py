"""Render the Small follow-up from verified, fixed-archive trials."""
import csv
import math
from pathlib import Path
from statistics import median
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parent
MIB = 1 << 20
CASES = {"mix": "915-file backup", "silesia": "Silesia", "opt": "Backup · 8% restore budget"}
METHODS = {"small-old": "Previous Small", "small-new": "QFold Small",
           "balanced-new": "QFold Balanced", "7z-ultra": "7-Zip Ultra",
           "small-8pct": "Small · 8% budget"}


def read(name):
    with (ROOT / (name + ".csv")).open(encoding="utf8") as stream:
        return list(csv.DictReader(stream))


def results(case):
    rows = read(case)
    builds = ({"small-8pct", "7z-ultra"} if case == "opt" else
              {"small-old", "small-new", "balanced-old", "balanced-new", "7z-ultra"})
    groups = {(r["reader"], int(r["round"])) for r in rows}
    if len(groups) != len(rows) or groups != {(b, i) for b in builds for i in range(4)}:
        raise ValueError("Expected one warmup and three restores per reader")
    expected = (211938580, 12) if case == "silesia" else (1034421668, 915)
    for r in rows:
        if (r["verified"] != "yes" or r["threads"] != "1" or
                (int(r["input_bytes"]), int(r["files"])) != expected):
            raise ValueError("Unverified or inconsistent sample")
        for field in ("archive_bytes", "restore_ms", "peak_kib"):
            v = float(r[field])
            if not math.isfinite(v) or v <= 0:
                raise ValueError(field)
    metrics = {}
    for reader in METHODS.keys() & builds:
        subset = [r for r in rows if r["reader"] == reader]
        packed, = {int(r["archive_bytes"]) for r in subset}
        timed = [r for r in subset if r["round"] != "0"]
        ms = median(float(r["restore_ms"]) for r in timed)
        rss = median(int(r["peak_kib"]) for r in timed)
        metrics[reader] = (packed, expected[0] * 1000 / MIB / ms, ms, rss / 1024)
    return metrics


def chart():
    img = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1120 600" width="1120" height="600" role="img">',
           '<title>QFold Small and 7-Zip Ultra on one CPU</title>',
           '<desc>Checks mark smaller archives, faster restores and lower restore memory in each pair.</desc>',
           '<rect width="1120" height="600" rx="20" fill="#0c192e"/>',
           '<g font-family="DejaVu Sans,Arial,sans-serif" style="font-variant-numeric:tabular-nums">']

    def text(x, y, s, px=19, color="#f6f9ff", align="start", weight=400):
        img.append(f'<text x="{x}" y="{y}" font-size="{px}" fill="{color}" text-anchor="{align}" font-weight="{weight}">{escape(s)}</text>')

    text(38, 51, "QFold Small   /   7-Zip Ultra", 31, weight=700)
    text(1080, 49, "One CPU   ·   Full extraction to RAM", 20, "#b4c5dd", "end")
    for i, (case, title) in enumerate(CASES.items()):
        y = 79 + i * 157
        img.append(f'<rect x="24" y="{y}" width="1072" height="146" rx="12" fill="#132640"/>')
        text(44, y+34, title, 19, "#83bafa", weight=700)
        cols = (489, 698, 886, 1077)
        for x, label in zip(cols, ("Archive MB ↓", "Extract MiB/s ↑", "Extract ms ↓", "Peak MiB ↓")):
            text(x, y+34, label, 17, "#b4c5dd", "end")
        data = results(case)
        pair = ["small-8pct" if case == "opt" else "small-new", "7z-ultra"]
        for idx, reader in enumerate(pair):
            line = y + 79 + idx * 44
            text(44, line, METHODS[reader])
            for j, (x, v) in enumerate(zip(cols, data[reader])):
                other = data[pair[1-idx]][j]
                win = v >= other if j == 1 else v <= other
                label = f"{v / 1e6 if j == 0 else v:,.2f}"
                if win:
                    img.append(f'<rect x="{x-161}" y="{line-24}" width="169" height="33" rx="6" fill="#123f42"/>')
                    img.append(f'<path d="M{x-150} {line-8}l5 5 10-12" stroke="#60edbd" fill="none" stroke-width="3"/>')
                text(x, line, label, 19, "#60edbd" if win else "#f6f9ff", "end", 700 if win else 400)
    text(38, 576, "Development build   ·   7-Zip 26.06   ·   Median of three restores after warmup   ·   All bytes checked", 17, "#b4c5dd")
    return "\n".join(img + ["</g></svg>", ""])


if __name__ == "__main__":
    for dataset in CASES:
        for key, values in sorted(results(dataset).items()):
            print(dataset, METHODS[key], *(f"{n:,.2f}" for n in values))
    (ROOT / "small.svg").write_text(chart(), encoding="utf8", newline="\n")
