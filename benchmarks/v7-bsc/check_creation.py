"""Check direct Compact creation against refinement. No extraction benchmark should run concurrently."""
from concurrent.futures import ThreadPoolExecutor
import argparse
import csv
from pathlib import Path
import tempfile
from measure import cases, digest, timed


def direct(case):
    group, name, src, n, sha, _ = case
    cached = options.work / group / f"{name}-compact.q7lab"
    with tempfile.TemporaryDirectory(dir=options.work) as folder:
        output = Path(folder) / "created.q7lab"
        ms, peak = timed([options.lab, "compact", src, output], options.work)
        if digest(src) != sha or cached.read_bytes() != output.read_bytes():
            raise ValueError(f"Compact differs from refinement for {name}")
        print(group, name, flush=True)
        return group, name, n, sha, output.stat().st_size, digest(output), ms, peak, options.jobs, "yes"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("lab", "work", "csv"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=1)
    options = parser.parse_args()
    ordered = sorted(cases(), key=lambda c: -c[3])
    with options.csv.open("x", newline="", encoding="utf8") as out, ThreadPoolExecutor(options.jobs) as pool:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("group input bytes sha256 archive_bytes archive_sha256 ms peak_kib jobs identical".split())
        for row in pool.map(direct, ordered):
            writer.writerow(row)
            out.flush()
