"""Four-CPU Linux repeat on freshly generated, locally trusted Webster data."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import TRUST, digest, frames, restore


def run(a, out):
    if len(os.sched_getaffinity(0)) != 4:
        raise ValueError("Use taskset to select four logical CPUs")
    if digest(a.lab) == digest(a.previous_lab):
        raise ValueError("Expected two builds")
    with (HERE.parent / "v7-parallel" / "creation.csv").open() as f:
        expected = next(r for r in csv.DictReader(f) if r["input"] == "webster" and r["group"] == "full")
    if digest(a.src) != expected["sha256"]:
        raise ValueError("Expected Silesia webster")
    os.environ.pop(TRUST, None)
    os.environ["QFOLD_GNU_TIME"] = "1"
    archive = a.work / "webster.q7lab"
    proc = subprocess.run([a.lab, "compact", a.src, archive], check=True,
                          stdout=subprocess.PIPE, text=True)
    keys = [s[6:] for s in proc.stdout.splitlines() if s.startswith("trust=")]
    if not keys or digest(archive) != expected["archive_sha256"]:
        raise ValueError("Unexpected local encoding")
    frames(archive, a.src.stat().st_size, digest(a.src), 8, keys)
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow("round position reader allocator archive_sha256 ms peak_kib verified".split())
    cases = [("previous", "default"), ("compact", "default"),
             ("previous", "fixed"), ("compact", "fixed")]
    for trial in range(17):
        start = max(trial - 1, 0) % 4
        order = cases[start:] + cases[:start]
        if trial and (trial - 1) // 4 % 2:
            order.reverse()
        for pos, (name, mode) in enumerate(order, 1):
            os.environ.pop("MALLOC_MMAP_THRESHOLD_", None)
            if mode == "fixed":
                os.environ["MALLOC_MMAP_THRESHOLD_"] = "131072"
            stats = restore(a, a.src, name + "-parallel", archive, ",".join(keys))
            writer.writerow([trial, pos, name, mode, expected["archive_sha256"], *stats, "yes"])
            out.flush()
    if digest(a.src) != expected["sha256"] or digest(archive) != expected["archive_sha256"]:
        raise ValueError("Inputs changed during the comparison")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("lab", "previous-lab", "src", "csv"):
        parser.add_argument("--" + key, type=lambda p: Path(p).resolve(), required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.csv.parent) as tmp, args.csv.open("x", newline="") as f:
        args.work = Path(tmp)
        run(args, f)
