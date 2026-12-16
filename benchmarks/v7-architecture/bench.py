"""Rotate full restores on one logical CPU. Do not use untrusted archives."""

import csv
import os
import sys
from pathlib import Path

from prepare import HERE, TRUST, digest, inputs, settings

sys.path.insert(0, str(HERE.parent / "v7-osdb"))
from extract import restore
from pin import pin

METHODS = ("previous", "control", "planned", "7z")


def run(args):
    pin(args.cpu)
    os.environ.pop(TRUST, None)
    for key in ("lab", "previous_lab", "work", "seven", "cache", "extra"):
        setattr(args, key, getattr(args, key).resolve(strict=True))
    with args.plans.open(encoding="utf8", newline="") as f:
        plan = {(r["group"], r["input"]): r for r in csv.DictReader(f)}
    if len(plan) != 43:
        raise ValueError("incomplete plans")
    seen = set()
    with args.csv.open("x", newline="", encoding="utf8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            [
                "group",
                "input",
                "method",
                "archive_bytes",
                "archive_sha256",
                "round",
                "position",
                "ms",
                "peak_kib",
                "verified",
            ]
        )
        for group, name, src, n, sha, paths, info, out in inputs(args):
            if args.repeat and group != "full":
                continue
            r = plan[group, name]
            if (
                digest(out) != r["planned_sha256"]
                or n != int(r["bytes"])
                or sha != r["sha256"]
                or out.stat().st_size != int(r["planned"])
                or int(r["planned"]) > info["compact"][0][0]
            ):
                raise ValueError("plan differs from recorded output")
            seen.add((group, name))
            order = METHODS[::-1] if args.repeat else METHODS
            for i in range(9):
                offset = max(0, i - 1) % len(order)
                for pos, m in enumerate(order[offset:] + order[:offset], 1):
                    key = "7z" if m == "7z" else "compact"
                    (size, sig, *_), trust = info[key]
                    path = paths[key]
                    if m == "planned":
                        path, size, sig = out, int(r["planned"]), r["planned_sha256"]
                    # The native allowlist always comes from the original encoder.
                    ms, peak = restore(args, src, m, path, trust)
                    w.writerow([group, name, m, size, sig, i, pos, ms, peak, "yes"])
                f.flush()
            if (
                digest(src) != sha
                or digest(out) != r["planned_sha256"]
                or any(digest(paths[k]) != v[0][1] for k, v in info.items())
            ):
                raise ValueError("input or archive changed")
    if len(seen) != (12 if args.repeat else 43):
        raise ValueError("missing input")


if __name__ == "__main__":
    p = settings()
    p.add_argument("--repeat", action="store_true")
    p.add_argument("--cpu", required=True, type=int)
    for field in ("previous-lab", "plans", "seven"):
        p.add_argument("--" + field, required=True, type=Path)
    run(p.parse_args())
