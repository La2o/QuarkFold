"""Validate the complete split experiment, then print a Markdown summary."""
import argparse
import csv
from pathlib import Path
from statistics import median

from run import CORPORA, HEADER, HERE

MIB = 1024 * 1024
MODES = ("level3", "split", "deep")


def load(path):
    results = {}
    with Path(path).open(encoding="utf8") as stream:
        rows = csv.DictReader(stream)
        if rows.fieldnames != HEADER:
            raise ValueError("Bad header")
        for row in rows:
            if row.pop("verified") != "yes":
                raise ValueError("Unverified trial")
            corpus, mode = row.pop("corpus"), row.pop("mode")
            rec = {key: int(value) for key, value in row.items()}
            frame, trial = rec.pop("frame"), rec.pop("round")
            key = corpus, frame, mode, trial
            pos = rec.pop("position")
            if key in results or pos not in (1, 2, 3):
                raise ValueError("Duplicate trial or invalid position")
            if mode != MODES[(frame + trial + pos - 1) % 3] or min(rec.values()) <= 0:
                raise ValueError("Bad method rotation or nonpositive measurement")
            results[key] = rec
    expected = set()
    for name, (size, _) in CORPORA.items():
        for frame, offset in enumerate(range(0, size, 4 * MIB)):
            for mode in MODES:
                packed = set()
                for trial in range(4):
                    key = name, frame, mode, trial
                    expected.add(key)
                    if key not in results or results[key]["raw_bytes"] != min(4 * MIB, size - offset):
                        raise ValueError("Missing trial or wrong frame length")
                    packed.add(results[key]["packed_bytes"])
                if len(packed) != 1:
                    raise ValueError("Unstable archive size")
    if expected != results.keys():
        raise ValueError("Unexpected records")
    return results


def report(data):
    print("| Input | Profile | Bytes | Encode MiB/s | Decode MiB/s | CPU ms encode / decode | Context MiB encode / decode |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for name, (size, _) in CORPORA.items():
        for mode in MODES:
            rounds = [[row for (n, _, m, r), row in data.items()
                       if n == name and m == mode and r == t] for t in (1, 2, 3)]

            def total(field):
                return median(sum(row[field] for row in group) for group in rounds)

            def peak(field):
                return max(row[field] for group in rounds for row in group) / MIB

            print(f"| {name} | {mode} | {total('packed_bytes'):,} | "
                  f"{size / MIB * 1e9 / total('encode_ns'):,.2f} | "
                  f"{size / MIB * 1e9 / total('decode_ns'):,.2f} | "
                  f"{total('encode_cpu_ns') / 1e6:,.2f} / {total('decode_cpu_ns') / 1e6:,.2f} | "
                  f"{peak('cctx_bytes'):.2f} / {peak('dctx_bytes'):.2f} |")
    print()
    for name, (size, _) in CORPORA.items():
        frames = range((size + 4 * MIB - 1) // (4 * MIB))
        split, extra = [], 0
        for i in frames:
            raw = data[name, i, "level3", 0]["raw_bytes"]
            base, candidate, deep = (data[name, i, mode, 0]["packed_bytes"] for mode in MODES)
            split.append(base - candidate)
            eligible = raw >= 256 * 1024 and raw < base * 100 and base * 2 <= raw
            chosen = deep if eligible and deep <= base - (base + 14) // 15 else base
            extra += max(chosen - candidate, 0)
        print(f"- On {name.capitalize()}, the splitter saved {sum(split):,} bytes. "
              f"Frames smaller / unchanged / larger = {sum(x > 0 for x in split)} / "
              f"{split.count(0)} / {sum(x < 0 for x in split)}. "
              f"Picking the smaller of level 3 and split per frame saves {sum(max(x, 0) for x in split):,} bytes. "
              f"With deep selection already in use, an extra split trial saves {extra:,} bytes.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", nargs="?", type=Path, default=HERE / "runs.csv")
    report(load(parser.parse_args().csv))
