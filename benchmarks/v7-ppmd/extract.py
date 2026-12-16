"""Repeat verified extraction from the locally created revision 4 and 8 caches."""
import argparse
import csv
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import CACHE, FIELDS, TRUST, cases, digest, frames, restore

METHODS = {"old-small": "v7-small", "new-small": "v7-small", "pgo-small": "v7-small",
           "old-compact": "compact", "new-compact": "compact", "pgo-compact": "compact",
           "v6-fast": "v6-fast", "7z": "7z"}


def reference():
    rows = {}
    for name in ("read", "extra"):
        with (HERE.parent / "readers-010" / (name + ".csv")).open(newline="") as stream:
            for row in csv.DictReader(stream):
                if row["round"] == "1" and row["method"] in METHODS.values():
                    rows[row["group"], row["input"], row["method"]] = row
    if len(rows) != 43 * 4:
        raise ValueError("incomplete reference")
    return rows


def sources(args, rows):
    for group, name, src, size, sha, paths in cases():
        folder = args.cache / group
        paths["compact"] = folder / (name + "-compact.q7lab")
        paths["v6-fast"] = folder / (name + "-fast.qfold")
        yield group, name, src, size, sha, paths
    for group, name, method in rows:
        if group == "extra" and method == "v7-small":
            src = args.extra / (name + ".tar")
            paths = {m: args.extra / f"{name}-{m}.q7lab" for m in ("v7-small", "compact")}
            paths.update({"7z": src.with_suffix(".7z"), "v6-fast": src.with_suffix(".qfold")})
            yield group, name, src, src.stat().st_size, digest(src), paths


def archive_info(group, name, size, sha, paths, rows):
    info = {}
    for key in dict.fromkeys(METHODS.values()):
        row = rows[group, name, key]
        arc = paths[key]
        sig = digest(arc)
        if (row["verified"] != "yes" or sha != row["sha256"] or size != int(row["bytes"])
                or sig != row["archive_sha256"] or arc.stat().st_size != int(row["archive_bytes"])):
            raise ValueError(f"input or archive changed for {group} {name} {key}")
        ids = []
        if key == "compact":
            # Never derive the allowlist from a stream or use downloaded trust files.
            expected, *ids = arc.with_suffix(".txt").read_text().splitlines()
            if expected != sig:
                raise ValueError("local encoder record mismatch")
        blocks = []
        if key in ("compact", "v7-small"):
            blocks = frames(arc, size, sha, 8 if key == "compact" else 4, ids)
        fields = [arc.stat().st_size, sig, sum(b[1] for b in blocks) if blocks else "",
                  "+".join(b[3] for b in blocks) or key]
        info[key] = fields, ",".join(ids)
    return info


def run(args):
    rows = reference()
    os.environ.pop(TRUST, None)
    for field in ("lab", "pgo", "previous_lab", "seven", "cli", "cache", "extra", "work"):
        setattr(args, field, getattr(args, field).resolve(strict=True))
    seen = set()
    with args.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(FIELDS)
        for group, name, src, size, sha, paths in sources(args, rows):
            info = archive_info(group, name, size, sha, paths, rows)
            seen.add((group, name))
            print(group, name, flush=True)
            if args.check:
                continue
            if args.repeat and (group != "full" or "PPMd" not in info["v7-small"][0][3].split("+")):
                continue
            for suffix in (["", "-parallel"] if group == "full" and not args.repeat else [""]):
                methods = ["old-small", "new-small"] if args.repeat else list(METHODS)
                for r in range(9):
                    offset = max(0, r - 1) % len(methods)
                    for pos, method in enumerate(methods[offset:] + methods[:offset], 1):
                        key = METHODS[method]
                        fields, trust = info[key]
                        label = "previous" if method.startswith("old-") else key
                        runner = argparse.Namespace(**vars(args))
                        if method.startswith("pgo-"):
                            runner.lab = args.pgo
                        stats = restore(runner, src, label + suffix, paths[key], trust)
                        writer.writerow([group, name, size, sha, method + suffix,
                                         *fields, r, pos, *stats, "yes"])
                    out.flush()
            if digest(src) != sha or any(digest(paths[k]) != f[0][1] for k, f in info.items()):
                raise ValueError("source or archive changed during measurement")
    if len(seen) != 43:
        raise ValueError("incomplete comparison")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("lab", "pgo", "previous-lab", "seven", "cli", "work", "csv"):
        p.add_argument("--" + arg, required=True, type=Path)
    p.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    p.add_argument("--extra", type=Path, default=CACHE / "dec011/additional")
    p.add_argument("--check", action="store_true")
    p.add_argument("--repeat", action="store_true",
                   help="repeat only the seven PPMd-bearing full inputs with the two regular readers")
    run(p.parse_args())
