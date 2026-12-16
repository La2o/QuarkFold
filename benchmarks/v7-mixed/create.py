"""Isolated creation cost on the mixed-content frame. Run after extra.py."""
import argparse
import csv
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-memory"))
from extra import CASES, PACKAGES, digest
from measure import timed


def run(args):
    src = args.work / f"{args.input}.tar"
    sha = (CASES | PACKAGES)[args.input]
    if digest(src) != sha:
        raise ValueError(f"Unexpected {args.input} input")
    methods = [("previous", args.previous_lab), ("compact", args.lab)]
    with args.csv.open("x", newline="", encoding="utf8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow("method round position archive_bytes archive_sha256 ms peak_kib identical".split())
        for r in range(5):
            order = methods if r in (0, 1, 3) else methods[::-1]
            for position, (key, lab) in enumerate(order, 1):
                reference = args.work / f"{args.input}-{key}.q7lab"
                with tempfile.TemporaryDirectory(dir=args.work) as folder:
                    path = Path(folder) / "created.q7lab"
                    ms, peak = timed([lab, "compact", src, path], args.work)
                    if path.read_bytes() != reference.read_bytes() or digest(src) != sha:
                        raise ValueError(f"Direct creation mismatch for {key}")
                    writer.writerow([key, r, position, path.stat().st_size, digest(path), ms, peak, "yes"])
                    f.flush()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("lab", "previous-lab", "work", "csv"):
        parser.add_argument("--" + arg, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--input", choices=sorted(CASES | PACKAGES), default="calgary")
    run(parser.parse_args())
