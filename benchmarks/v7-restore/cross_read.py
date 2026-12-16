"""Check cross-revision compatibility using local trusted work directories."""
import argparse
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import cases, digest, frames, restore


def verify(reader, directory, manifest):
    with manifest.open(newline="", encoding="utf8") as f:
        archive_sha = {(r["group"], r["input"]): r["archive_sha256"] for r in csv.DictReader(f)}
    for group, name, src, size, sha, _ in cases():
        path = directory / group / f"{name}-compact.q7lab"
        expected, *keys = path.with_suffix(".txt").read_text(encoding="ascii").splitlines()
        if digest(path) != expected or expected != archive_sha[group, name]:
            raise ValueError(path)
        frames(path, size, sha, 5, keys)
        restore(args, src, reader, path, ",".join(keys))
        print(reader, group, name, "verified", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("lab", "work", "previous-lab", "previous-work"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=True)
    args = parser.parse_args()
    verify("compact", args.previous_work, HERE.parent / "v7-bsc" / "creation.csv")
    verify("previous", args.work, HERE / "creation.csv")
