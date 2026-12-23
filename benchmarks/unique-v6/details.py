"""Print the complete per-case comparison from a validated summary."""
import csv
from collections import defaultdict
from pathlib import Path

LABEL = {
    "backup": "Backup", "mixed": "Mixed files", "silesia": "Silesia",
    "source": "Source and markup", "tables": "CSV tables", "documents": "PDFs",
    "photos": "Photos", "binaries": "Executables and libraries",
    "canterbury": "Canterbury", "calgary": "Calgary subset",
}
NAME = {
    "qfold": "QFold Balanced", "7z-type": "7-Zip Normal sorted", "7z": "7-Zip Normal",
    "rar": "RAR Normal", "zip": "ZIP Deflate 5", "zstd": "TAR.Zstd 3",
    "lz4": "TAR.LZ4 1", "snappy": "TAR.Snappy", "gzip": "TAR.Gzip 6",
    "bzip2": "TAR.Bzip2 6", "brotli": "TAR.Brotli 5", "xz": "TAR.XZ 6",
    "ppmd": "7-Zip PPMd", "7z-ultra": "7-Zip Ultra", "rar-best": "RAR Best",
    "xz-extreme": "TAR.XZ 9e", "qfold-old": "Prior QFold",
}
B = Path(__file__).resolve().parent


def groups(source):
    cases = defaultdict(dict)
    with source.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            key = row["dataset"], int(row["cpus"])
            assert row["verified"] == "yes" and row["method"] not in cases[key]
            cases[key][row["method"]] = {
                k: float(v) for k, v in row.items() if k not in ("dataset", "method", "verified")
            }
    return sorted(cases.items(), key=lambda pair: (list(LABEL).index(pair[0][0]), -pair[0][1]))


def table(rows):
    active = [v for k, v in rows.items() if k != "qfold-old"]
    keys = ["archive_bytes", "create_mib_s", "extract_mib_s", "median_saved_mib_s"]
    top = {k: (min if k == "archive_bytes" else max)(r[k] for r in active) for k in keys}
    lines = [
        "| Method | Archive bytes | Create MiB/s | Create ms | Extract MiB/s | Extract ms | Saved MiB/s | Peak MiB create / extract |",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for method, label in NAME.items():
        if method not in rows:
            continue
        r = rows[method]

        def cell(k, digits=2):
            mark = "✅ " if method != "qfold-old" and r[k] == top.get(k) else ""
            return mark + format(r[k], f",.{digits}f")

        peaks = f"{r['create_kib']/1024:.1f} / {r['extract_kib']/1024:.1f}"
        values = [label, cell("archive_bytes", 0), cell("create_mib_s"), cell("create_ms"),
                  cell("extract_mib_s"), cell("extract_ms"), cell("median_saved_mib_s"), peaks]
        lines.append("| " + " | ".join(values) + " |")
    return "\n".join(lines)


def render(cases):
    parts = [
        "# All timed results",
        "[Findings and methods](README.md) · [Machine-readable medians](summary.csv) · [Raw trials](local)",
        "✅ marks the smallest archive and the highest rates among the current methods in each table. "
        "The prior QFold build is shown for context. Ultra, Best and XZ 9e are extra size-focused "
        "references. Rates use the original file bytes. Saved MiB/s uses bytes removed per second of creation.",
        "Medians of two timed runs after a warmup. Peak memory shows median peak RSS for each operation. "
        "For external TAR filters the peak of one process can understate combined usage. "
        "The short single-CPU tests ran alongside other datasets. See the [isolated repeats](README.md#isolated-repeats) for close results.",
    ]
    for (dataset, cpu), rows in cases:
        r = rows["qfold"]
        parts += [f"## {LABEL[dataset]} · {cpu} {'CPU' if cpu == 1 else 'CPUs'}",
                  f"{int(r['files'])} files · {int(r['input_bytes']):,} input bytes · "
                  f"[Raw trials](local/{dataset}-{cpu}.csv)", table(rows)]
    return "\n\n".join(parts) + "\n"


if __name__ == "__main__":
    (B / "RESULTS.md").write_text(render(groups(B / "summary.csv")), encoding="utf-8", newline="\n")
