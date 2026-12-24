"""Check the study tables and print the differences in archive and payload bytes."""
import argparse
import csv
from pathlib import Path

BASE = Path(__file__).resolve().parent
MEMBERS = set("dickens mozilla mr nci ooffice osdb reymont samba sao webster x-ray xml".split())


def read(path):
    with path.open(encoding="utf8") as f:
        return list(csv.DictReader(f, strict=True))


def checked(rows, fields):
    data = {}
    for row in rows:
        key = tuple(row[f] for f in fields)
        if key in data or row["verified"] != "yes" or int(row["archive_bytes"]) <= 0:
            raise ValueError(f"Bad or repeated archive record {key}")
        data[key] = row
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, nargs="?", default=BASE)
    folder = parser.parse_args().folder
    runs = checked(read(folder / "results.csv"), ["input", "cpus", "setting"])
    modes = checked(read(folder / "modes.csv"), ["execute_bits", "setting"])
    if len(runs) != 61 or len(modes) != 6:
        raise ValueError("Unexpected number of trials")
    names = ("normal", "by-name", "no-solid", "no-filter", "explicit",
             "fast-bt4", "normal-hc4", "dict4", "block4", "qfold")
    for n, kinds in [("1", names), ("8", ("normal", "by-name", "qfold"))]:
        ref = runs["silesia", n, "normal"]
        for k in kinds:
            row = runs["silesia", n, k]
            if int(row["input_bytes"]) != 211938580:
                raise ValueError("Wrong input size")
            if k in ("explicit", "by-name") and ref["sha256"] != row["sha256"]:
                raise ValueError("Check sorting and parser defaults")
            print(n, k, int(row["archive_bytes"]) - int(ref["archive_bytes"]))
    for k in ("normal", "no-filter", "qfold"):
        print("0755 minus 0644", k, int(modes["1", k]["archive_bytes"]) - int(modes["0", k]["archive_bytes"]))
    frames = read(folder / "frames.csv")
    if {r["input"] for r in frames} != MEMBERS:
        raise ValueError("Unexpected frame inputs")
    total = gap = opportunity = 0
    for member in sorted(MEMBERS):
        def packed(k):
            row = runs[member, "1", k]
            if row["input_bytes"] != runs[member, "1", "normal"]["input_bytes"]:
                raise ValueError("Different input sizes")
            return int(row["archive_bytes"])

        offset = saved = 0
        for frame in (r for r in frames if r["input"] == member):
            sizes = [int(frame[f]) for f in ("packed", "z9", "z16", "z19")]
            saving = sizes[0] - min(sizes)
            if min(sizes) <= 0 or int(frame["offset"]) != offset or saving != int(frame["potential"]):
                raise ValueError(f"Unexpected candidate record on {member}")
            saved += saving
            offset += int(frame["raw"])
        if offset != int(runs[member, "1", "qfold"]["input_bytes"]):
            raise ValueError(f"Incomplete frame coverage on {member}")
        normal = packed("normal")
        difference = packed("qfold") - normal
        print(member, difference, packed("fast-bt4") - normal, packed("dict4") - normal, saved)
        total += offset
        gap += difference
        opportunity += saved
    if total != 211938580 or len(frames) != 136:
        raise ValueError("Wrong sample")
    print("Separate archives, net gap and candidate payload savings", gap, opportunity)


if __name__ == "__main__":
    main()
