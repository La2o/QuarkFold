"""Compare the old and revised v7 plans on a single logical CPU."""

import csv
import os
import sys
from pathlib import Path

from create import HERE, TRUST, digest, inputs, prior, settings

sys.path.insert(0, str(HERE.parent / "v7-osdb"))
from extract import restore
from pin import pin

METHODS = ("previous", "new", "7z")


def verify(archives, ids, src, sha, new, old, name):
    if (
        any(digest(p) != ids[m] for m, p in archives.items())
        or digest(src) != sha
        or new.stat().st_size > old.stat().st_size
    ):
        raise ValueError(f"changed input or increased size on {name}")


def run(a):
    pin(a.cpu)
    os.environ.pop(TRUST, None)
    refs = prior()
    for name in ("old", "new", "work", "baseline", "seven", "cache", "extra"):
        setattr(a, name, getattr(a, name).resolve(strict=True))
    a.previous_lab = a.old
    a.lab = a.new
    with a.plans.open(encoding="utf8") as f:
        sigs = {
            (r["group"], r["input"]): r["archive_sha256"]
            for r in csv.DictReader(f)
            if r["method"] == "new" and r["round"] == "3"
        }
    count = 0
    with a.csv.open("x", encoding="utf8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(
            [
                "group",
                "input",
                "method",
                "round",
                "position",
                "archive_bytes",
                "archive_sha256",
                "ms",
                "peak_kib",
                "verified",
            ]
        )
        for group, name, src, n, sha, paths, info, new in inputs(a):
            if (group != "full" and a.repeat) or (group == "full" and a.other):
                continue
            ref = refs[group, name]
            old = a.baseline / new.name
            archives = {"previous": old, "new": new, "7z": paths["7z"]}
            ids = {
                "previous": ref["planned_sha256"],
                "new": sigs[group, name],
                "7z": info["7z"][0][1],
            }

            verify(archives, ids, src, sha, new, old, name)
            order = METHODS[::-1] if a.repeat or a.other else METHODS
            for r in range(7):
                k = max(0, r - 1) % 3
                for pos, m in enumerate(order[k:] + order[:k], 1):
                    arc = archives[m]
                    trust = "" if m == "7z" else info["compact"][1]
                    ms, peak = restore(a, src, m, arc, trust)
                    w.writerow(
                        [group, name, m, r, pos, arc.stat().st_size, ids[m], ms, peak, "yes"]
                    )
                out.flush()
            verify(archives, ids, src, sha, new, old, name)
            count += 1
    if count != (12 if a.repeat else 31 if a.other else 43):
        raise ValueError("missing input")


if __name__ == "__main__":
    p = settings()
    p.description = __doc__
    for s in ("seven", "baseline", "plans"):
        p.add_argument("--" + s, type=Path, required=True)
    p.add_argument("--cpu", type=int, required=True)
    group = p.add_mutually_exclusive_group()
    group.add_argument("--repeat", action="store_true", help="repeat full Silesia")
    group.add_argument("--other", action="store_true", help="repeat the other two groups")
    args = p.parse_args()
    if not args.new:
        p.error("--new is required")
    run(args)
