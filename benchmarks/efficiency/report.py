"""Generate the GitHub chart and the tables from the exact same verified trials."""

from collections import defaultdict
import csv
import math
from pathlib import Path
from statistics import median
import sys
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from space_saved import METHODS, DATASETS

PUBLIC = DATASETS[:4]
QF = METHODS[0]
LABELS = dict(
    zip(
        METHODS,
        (
            "QFold v6",
            "TAR + Zstd",
            "TAR + LZ4",
            "TAR + Snappy",
            "TAR + gzip",
            "TAR + Brotli",
            "TAR + bzip2",
            "TAR + XZ",
            "TAR + LZMA",
            "TAR + lzip",
            "TAR",
            "ZIP",
            "7z (built-in)",
            "7-Zip · 5",
            "RAR · 3",
        ),
        strict=True,
    )
)
TITLES = dict(
    zip(
        DATASETS,
        ("Canterbury", "Calgary", "Large Corpus", "Silesia", "ZIP snapshots", "Random noise"),
        strict=True,
    )
)


def read_rows(path, datasets=DATASETS, manifest=None, order=None):
    trials, inputs, positions = {}, {}, set()
    with path.open(encoding="utf-8-sig", newline="") as data:
        for row in csv.DictReader(data):
            d, m, run, pos = row["dataset"], row["method"], int(row["run"]), int(row["position"])
            key = d, m, run
            fingerprint = int(row["input_bytes"]), row["input_sha256"]
            if (
                d not in datasets
                or m not in METHODS
                or run not in range(4)
                or pos not in range(1, len(METHODS) + 1)
                or key in trials
                or (d, run, pos) in positions
                or row["verified"] != "yes"
                or inputs.setdefault(d, fingerprint) != fingerprint
                or fingerprint[0] <= 0
            ):
                raise ValueError(f"Unexpected, duplicate or unverified trial {key}")
            if manifest is not None:
                expected = manifest["inputs"][d]
                if fingerprint != (expected["input_bytes"], expected["input_sha256"]):
                    raise ValueError(f"Input differs from manifest {d}")
            if order is not None and m != order(d, run)[pos - 1]:
                raise ValueError(f"Unexpected method order {key}")
            positions.add((d, run, pos))
            values = [
                int(row["packed_bytes"]),
                float(row["create_ms"]),
                float(row["test_ms"]),
                float(row["extract_ms"]),
                int(row["create_peak_kib"]),
                int(row["extract_peak_kib"]),
                int(row["test_peak_kib"]),
            ]
            if not all(math.isfinite(v) and v > 0 for v in values):
                raise ValueError(f"Invalid measurement {key}")
            trials[key] = (fingerprint[0], *values)
    if len(trials) != len(datasets) * len(METHODS) * 4:
        raise ValueError("Incomplete sweep")
    return trials


def summarize(trials, datasets, *, extraction_peak=False):
    by_method = {}
    for m in METHODS:
        series = defaultdict(list)
        for run in (1, 2, 3):
            rows = [trials[d, m, run] for d in datasets]
            raw, packed, elapsed, test, extract = [sum(col) for col in list(zip(*rows))[:5]]
            rate = (raw - packed) * 1000 / (2**20 * elapsed)
            if extraction_peak:
                series["extract_peak"].append(max(row[6] for row in rows) / 1024)
            for k, v in dict(
                rate=rate,
                packed=packed,
                saved=100 * (1 - packed / raw),
                create=elapsed,
                test=test,
                extract=extract,
                peak=max(row[5] for row in rows) / 1024,
            ).items():
                series[k].append(v)
        by_method[m] = {k: median(v) for k, v in series.items()}
        by_method[m].update(low=min(series["rate"]), high=max(series["rate"]))
    return dict(sorted(by_method.items(), key=lambda kv: -kv[1]["rate"]))


def table(rows):
    best = {
        k: min(m[k] for m in rows.values()) for k in ("packed", "create", "test", "extract", "peak")
    }
    show_extract_peak = "extract_peak" in next(iter(rows.values()))
    if show_extract_peak:
        best["extract_peak"] = min(m["extract_peak"] for m in rows.values())
    best["rate"] = max(m["rate"] for m in rows.values())
    rate_spec = ",.2f" if best["rate"] > 0 else ",.5f"
    pct_spec = ".2f" if best["rate"] > 0 else ".4f"
    lines = [
        "| Setting | Saved MiB/s ↑ | Range | Archive bytes | Saved | Create ms | Test ms | Extract ms | Peak MiB |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    if show_extract_peak:
        if any(0 < abs(row["saved"]) < 0.005 for row in rows.values()):
            pct_spec = ".4f"
        lines[0] = lines[0].removesuffix("Peak MiB |") + "Create peak MiB | Extract peak MiB |"
        lines[1] += "---:|"
    for m, row in rows.items():

        def cell(k, spec=",.2f"):
            tick = "✅ " if row[k] == best[k] and (k != "rate" or row[k] > 0) else ""
            return tick + format(row[k], spec)

        lines.append(
            f"| {LABELS[m]} | {cell('rate',rate_spec)} | {row['low']:{rate_spec}} to {row['high']:{rate_spec}} | "
            f"{cell('packed', ',d')} | {row['saved']:{pct_spec}}% | {cell('create')} | "
            f"{cell('test')} | {cell('extract')} | {cell('peak')} |"
            + (f" {cell('extract_peak')} |" if show_extract_peak else "")
        )
    return "\n".join(lines)


def chart(total, per):
    mark = (ROOT / "assets/quarkfold.svg").read_text().split(">", 1)[1].split("</svg>")[0]
    white, muted, cyan, green = "#f3f7ff", "#b1c4e2", "#7adfff", "#60efc1"
    items = [
        """<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="510" viewBox="0 0 1200 510" role="img" aria-labelledby="title desc">
<title id="title">QuarkFold · Space saved per second</title>
<defs>
  <linearGradient id="bg" x1="0" x2="1" y1="0" y2=".5"><stop stop-color="#0b1b38"/><stop offset="1" stop-color="#0b1326"/></linearGradient>
  <linearGradient id="bar"><stop stop-color="#007b89"/><stop offset="1" stop-color="#54e9bf"/></linearGradient>
</defs>
<rect width="1200" height="510" fill="url(#bg)" rx="22"/>
<path d="M0 109H1200 M0 434H1200 M631 143V404" stroke="#2b4366"/>
<g font-family="DejaVu Sans,Arial,sans-serif">""",
        f'<g transform="translate(36,18) scale(.184)">{mark}</g>',
    ]

    def text(x, y, s, size=20, color=white, bold=False, end=False):
        anchor = "end" if end else "start"
        weight = "700" if bold else "400"
        items.append(
            f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}" fill="{color}">{escape(s)}</text>'
        )

    text(124, 68, "QuarkFold", 42, white, True)
    text(1156, 48, "Space saved per second", 29, white, True, True)
    text(1156, 80, "MiB saved / creation time     ·     Higher is better", 19, muted, False, True)
    text(43, 158, "Combined rate", 24, white, True)
    text(594, 158, "Top 5 of 15   ·   MiB/s", 18, muted, False, True)
    fastest = next(iter(total.values()))["rate"]
    alt = []
    for i, (m, row) in enumerate(list(total.items())[:5]):
        y = 208 + i * 46
        v = row["rate"]
        color = green if v == fastest else cyan if m == QF else white
        text(43, y, LABELS[m], 19, color, v == fastest)
        items.append(f'<rect x="198" y="{y-16}" width="285" height="16" fill="#203960" rx="5"/>')
        fill = "url(#bar)" if v == fastest else "#4c92ff"
        items.append(
            f'<rect x="198" y="{y-16}" width="{285*max(0,v)/fastest:.2f}" height="16" fill="{fill}" rx="5"/>'
        )
        text(594, y, f"{v:,.1f}", 21, color, True, True)
        alt.append(f"{LABELS[m]} {v:,.2f}")
    text(670, 158, "By corpus", 24, white, True)
    text(945, 158, "QFold v6", 18, cyan, True, True)
    text(1155, 158, "Best alternative", 18, muted, True, True)
    for i, d in enumerate(PUBLIC):
        r = per[d]
        rival = next(m for m in r if m != QF)
        a, b = r[QF]["rate"], r[rival]["rate"]
        y = 210 + i * 58
        text(670, y, TITLES[d], 20)
        text(945, y, f"{a:,.1f}", 21, green if a >= b else white, True, True)
        text(1155, y, f"{b:,.1f}", 21, green if b >= a else white, True, True)
        text(1155, y + 21, LABELS[rival], 16, muted, False, True)
    text(
        43,
        465,
        "Historical 0.7.0  ·  Balanced vs defaults  ·  Windows x64  ·  8 threads requested  ·  Median of 3 runs",
        18,
        muted,
    )
    text(
        43,
        492,
        "Four public corpora combined by total bytes saved and total creation time. Synthetic tests excluded.",
        17,
        muted,
    )
    items.insert(
        2,
        '<desc id="desc">' + escape("Combined MiB saved per second. " + ", ".join(alt)) + "</desc>",
    )
    items.append("</g></svg>")
    return "\n".join(items) + "\n"


def main():
    trials = read_rows(HERE / "trials.csv")
    total = summarize(trials, PUBLIC)
    per = {d: summarize(trials, [d]) for d in DATASETS}
    results = [
        "# Space saved per second",
        "[Method and reproduction](README.md) · [Raw trials](trials.csv)",
        "✅ marks the highest positive savings rate, smallest archive, shortest times and lowest peak creation memory in each table. Ranges show all three measured rates. A negative rate means the archive grew.",
        "## Four public corpora combined",
        table(total),
    ]
    for d, rows in per.items():
        section = "Public" if d in PUBLIC else "Synthetic"
        results.extend(
            [f"## {section} · {TITLES[d]}", f"{trials[d,QF,1][0]:,} original bytes", table(rows)]
        )
    (HERE / "RESULTS.md").write_text("\n\n".join(results) + "\n", encoding="utf8", newline="\n")
    (HERE / "efficiency.svg").write_text(chart(total, per), encoding="utf8", newline="\n")


if __name__ == "__main__":
    main()
