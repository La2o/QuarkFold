"""One-frame full restores on the same 23 inputs as full-070. See README.md."""
import argparse
import csv
from itertools import permutations
import os
from pathlib import Path
import struct
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest

METHODS = ("small", "restore25", "7z")
TAGS = {0: "Raw", 1: "Rows", 2: "Zstd", 6: "Packed rows", 7: "Four",
        9: "LZMA", 10: "PPMd", 11: "Branch", 12: "Delta", 13: "Shuffle"}


def inputs(compact=False):
    if compact:
        with (HERE.parent / "ppmd-reuse" / "final.csv").open(newline="") as f:
            results = {row["input"]: ("compact", int(row["input_bytes"]), row["input_sha256"])
                       for row in csv.DictReader(f) if row["input"] in ("calgary", "canterbury")}
        if len(results) != 2:
            raise ValueError("Missing compact cases")
        return results
    cases = {}
    for table in ("samples", "package-one"):
        with (HERE.parent / "full-070" / f"{table}.csv").open(newline="") as f:
            for row in csv.DictReader(f):
                if row["input"] != "naga-27.0.3":
                    cases[row["input"]] = (table, int(row["input_bytes"]), row["input_sha256"])
    if len(cases) != 23:
        raise ValueError("Expected 12 Silesia prefixes and 11 one-frame packages")
    return cases


def inspect(path, size, compact):
    with path.open("rb") as f:
        if f.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError(path)
        tags, frames = [], []
        while (code := f.read(1)) != b"\xff":
            length, packed, _ = struct.unpack("<III", f.read(12))
            if not 0 < packed <= length:
                raise ValueError(path)
            tags.append(TAGS[code[0]])
            frames.append((length, packed))
            f.seek(packed, 1)
        if not compact and (len(tags) != 1 or frames[0][0] != size):
            raise ValueError(f"Expected a single frame in {path}")
        return "+".join(tags), frames


def run(a):
    compact = a.compact is not None
    table = inputs(compact)
    threads = 8 if compact else 1
    if a.phase == "pack":
        a.work.mkdir(parents=True)
    with a.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("input bytes sha256 method archive_bytes archive_sha256 codec payload "
                        "run position ms peak_kib verified".split())
        for name, (group, size, sha) in table.items():
            source_root = {"samples": a.work / "sources", "package-one": a.packages, "compact": a.compact}
            src = source_root[group] / name
            print(a.phase, name, flush=True)
            if group == "samples" and a.phase == "pack":
                src.mkdir(parents=True)
                with (a.silesia / name).open("rb") as f:
                    (src / name).write_bytes(f.read(4 << 20))
                for p in [src / name, src]:
                    os.utime(p, (946684800, 946684800))
            if identity(src) != (size, sha):
                raise ValueError(name)
            paths = {m: a.work / (name + "-" + m + (".7z" if m == "7z" else ".qfold"))
                     for m in METHODS}
            info, blocks = {}, {}
            for m, path in paths.items():
                if a.phase == "pack":
                    cmd = ([a.seven, "a", "-t7z", "-ms=on", "-mx=9", "-mmt=8", path, name]
                           if m == "7z" else [a.cli, "create", path, name, "--preset", "small",
                           "--threads", "8", *(["--restore-overhead", "25"] if m == "restore25" else [])])
                    ms, peak = timed(cmd, src.parent)
                codec, payload = "7z", ""
                if m != "7z":
                    codec, blocks[m] = inspect(path, size, compact)
                    payload = sum(n for _, n in blocks[m])
                info[m] = [name, size, sha, m, path.stat().st_size, digest(path), codec, payload]
                if a.phase == "pack":
                    with tempfile.TemporaryDirectory(dir=a.work) as d:
                        dest = Path(d) / "result"
                        timed(extract(a.release, a.seven, path, dest, threads), a.work)
                        verify(src, dest, False)
                    writer.writerow([*info[m], 0, METHODS.index(m) + 1, ms, peak, "yes"])
                    out.flush()
            for (r, n), (s, other) in zip(blocks["small"], blocks["restore25"], strict=True):
                if r != s or other * 100 > n * 125:
                    raise ValueError("Different frame boundaries or payload over budget")
            if a.phase == "read":
                for i, order in enumerate([METHODS, *permutations(METHODS)]):
                    for j, m in enumerate(order, 1):
                        with tempfile.TemporaryDirectory(dir=a.work) as d:
                            dest = Path(d) / "result"
                            ms, peak = timed(extract(a.cli, a.seven, paths[m], dest, threads), a.work)
                            verify(src, dest, False)
                        writer.writerow([*info[m], i, j, ms, peak, "yes"])
                        out.flush()
            if identity(src) != (size, sha) or any(digest(p) != info[m][5] for m, p in paths.items()):
                raise ValueError("Input or archive changed")


def extract(cli, seven, path, dest, threads):
    if path.suffix == ".7z":
        return [seven, "x", f"-mmt={threads}", path, f"-o{dest}"]
    return [cli, "extract", path, dest, "--threads", str(threads)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["pack", "read"])
    for key in ("cli", "seven", "packages", "silesia", "release", "work", "csv"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--compact", type=lambda s: Path(s).resolve(),
                        help="Instead run Calgary and Canterbury from this directory with 8 threads.")
    run(parser.parse_args())
