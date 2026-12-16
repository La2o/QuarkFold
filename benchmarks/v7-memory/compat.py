"""Check both reader versions against the locally generated benchmark archives."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import TRUST, cases, digest, frames, restore


def hashes(folder):
    with (folder / "creation.csv").open(newline="", encoding="utf8") as f:
        return {(r["group"], r["input"]): r["archive_sha256"] for r in csv.DictReader(f)}


def check(args):
    old_hashes = hashes(HERE.parent / "v7-restore")
    new_hashes = hashes(HERE)
    os.environ.pop(TRUST, None)
    for group, name, src, size, sha, _ in cases():
        rel = Path(group) / f"{name}-compact.q7lab"
        old = args.previous_work / rel
        new = args.work / rel
        if digest(old) != old_hashes[group, name] or digest(new) != new_hashes[group, name]:
            raise ValueError(f"Archive mismatch for {rel}")
        keys = old.with_suffix(".txt").read_text(encoding="ascii").splitlines()[1:]
        frames(old, size, sha, 5, keys)
        restore(args, src, "compact", old, ",".join(keys))
        # The previous reader has no revision 6 support. Check clean rejection
        # even on records that happen to use a shared codec.
        with tempfile.TemporaryDirectory(dir=args.work) as d:
            dest = Path(d) / "output"
            trial = subprocess.run([args.previous_lab, "unpack", new, dest],
                                   capture_output=True, check=False)
            if (trial.returncode != 1 or b"Unknown research format" not in trial.stderr
                    or list(Path(d).iterdir())):
                raise ValueError(f"Expected clean refusal for {rel}")
        print(group, name, "verified", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("lab", "work", "previous-lab", "previous-work"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=True)
    check(parser.parse_args())
