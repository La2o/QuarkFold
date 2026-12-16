"""Measure complete restores from the trusted local Windows archive caches."""
import argparse
import csv
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-ppmd"))
from extract import CACHE, FIELDS, TRUST, archive_info, digest, reference, restore, sources

METHODS = ("previous", "compact", "tuned", "7z")


def run(args):
    os.environ.pop(TRUST, None)
    refs = reference()
    for attr in ("previous_lab", "lab", "tuned", "seven", "cache", "extra", "work"):
        setattr(args, attr, getattr(args, attr).resolve(strict=True))
    seen = set()
    with args.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(FIELDS)
        for group, name, src, size, sha, paths in sources(args, refs):
            if args.repeat and group != "full":
                continue
            info = archive_info(group, name, size, sha, paths, refs)
            if digest(src) != sha:
                raise ValueError("source hash changed")
            seen.add((group, name))
            print(group, name, flush=True)
            for suffix in (("", "-parallel") if group == "full" and not args.repeat else ("",)):
                # Reverse the starting order in the independent repeat.
                order = METHODS[::-1] if args.repeat else METHODS
                for r in range(9):
                    offset = max(0, r - 1) % len(order)
                    for pos, m in enumerate(order[offset:] + order[:offset], 1):
                        key = "7z" if m == "7z" else "compact"
                        fields, trust = info[key]
                        runner = argparse.Namespace(**vars(args))
                        if m == "tuned":
                            runner.lab = args.tuned
                        stats = restore(runner, src, m + suffix, paths[key], trust)
                        writer.writerow([group, name, size, sha, m + suffix,
                                         *fields, r, pos, *stats, "yes"])
                    out.flush()
            if digest(src) != sha or any(digest(paths[k]) != f[0][1] for k, f in info.items()):
                raise ValueError("source or archive changed during measurement")
    if len(seen) != (12 if args.repeat else 43):
        raise ValueError("incomplete comparison")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("lab", "tuned", "previous-lab", "seven", "work", "csv"):
        p.add_argument("--" + arg, required=True, type=Path)
    p.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    p.add_argument("--extra", type=Path, default=CACHE / "dec011/additional")
    p.add_argument("--repeat", action="store_true")
    run(p.parse_args())
