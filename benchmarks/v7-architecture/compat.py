"""Check revision 8 rejection and verify parallel output outside timed comparisons."""

import csv
import os
import subprocess
import tempfile
from pathlib import Path

from prepare import TRUST, digest, inputs, settings


def run(args):
    with args.csv.open(encoding="utf8", newline="") as f:
        plans = {(r["group"], r["input"]): r for r in csv.DictReader(f)}
    count = 0
    for group, name, src, n, sha, paths, info, out in inputs(args):
        if digest(out) != plans[group, name]["planned_sha256"]:
            raise ValueError("changed plan")
        env = os.environ.copy()
        env.pop(TRUST, None)
        if info["compact"][1]:
            env[TRUST] = info["compact"][1]
        with tempfile.TemporaryDirectory(dir=args.work) as d:
            dest = Path(d) / "out"
            old = subprocess.run(
                [args.previous_lab, "unpack", out, dest], env=env, capture_output=True, check=False
            )
            if (
                old.returncode != 1
                or b"Unknown research format" not in old.stderr
                or list(Path(d).iterdir())
            ):
                raise ValueError("unexpected old reader behavior")
            subprocess.run([args.lab, "unpack-parallel", out, dest], env=env, check=True)
            if list(Path(d).iterdir()) != [dest] or dest.read_bytes() != src.read_bytes():
                raise ValueError("parallel restore mismatch")
        count += 1
    if count != 43:
        raise ValueError("incomplete set")
    print(f"{count} clean old-reader rejections and {count} exact parallel restores")


if __name__ == "__main__":
    p = settings()
    p.add_argument("--previous-lab", type=Path, required=True)
    run(p.parse_args())
