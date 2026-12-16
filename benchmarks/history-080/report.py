"""Check the paired extraction measurements and reproduce the summary."""
import csv
from pathlib import Path
from statistics import median
import math
import sys

HERE = Path(__file__).resolve().parent
WORK = ("taxi", "sqlite", "noise", "silesia")
CONFIGS = [(8, 0), (8, 64), (1, 0)]


def report(path, baseline="0.8.0"):
    rows = {}
    identities = {}
    with path.open(encoding="utf-8-sig", newline="") as f:
        for r in csv.DictReader(f):
            label = r["dataset"]
            config = (int(r["threads"]), int(r["memory_mib"]))
            run = int(r["run"])
            reader = r["reader"]
            key = (label, config, run, reader)
            fingerprint = tuple(r[field] for field in
                                ("input_bytes", "input_sha256", "packed_bytes", "archive_sha256"))
            ms, kib = float(r["extract_ms"]), int(r["peak_kib"])
            order = ["release", "candidate"] if run % 2 else ["candidate", "release"]
            if (label not in WORK or config not in CONFIGS or not 0 <= run <= 6
                    or key in rows or r["verified"] != "yes" or reader not in order
                    or int(r["position"]) != order.index(reader) + 1
                    or identities.setdefault(label, fingerprint) != fingerprint
                    or not math.isfinite(ms) or ms <= 0 or kib <= 0):
                raise ValueError(f"Unverified or inconsistent row {key}")
            rows[key] = (ms, kib / 1024)
    if len(rows) != len(WORK) * len(CONFIGS) * 7 * 2:
        raise ValueError("Incomplete sweep")

    lines = [
        f"| Input | Threads | Target MiB | {baseline} ms | New ms | {baseline} peak MiB | New peak MiB |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for label in WORK:
        for config in CONFIGS:
            values = []
            for column in (0, 1):
                pair = [median(rows[label, config, run, reader][column] for run in range(1, 7))
                        for reader in ("release", "candidate")]
                for value in pair:
                    mark = "✅ " if round(value, 2) < round(max(pair), 2) else ""
                    values.append(f"{mark}{value:.2f}")
            lines.append(f"| {label} | {config[0]} | {config[1] or 'Auto'} | "
                         + " | ".join(values) + " |")
    return "\n".join(lines)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    print(report(HERE / "trials.csv"))
    print()
    print(report(HERE / "matched.csv", "Local baseline"))
