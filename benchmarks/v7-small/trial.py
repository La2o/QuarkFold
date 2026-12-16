"""Compare complete single-file restores. See README.md for inputs and caveats."""
import argparse
import csv
import os
from pathlib import Path
import struct
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "single-restore"))
from run import inputs, identity, timed, digest, TAGS

METHODS = ("small", "restore25", "v7-pack", "v7-small", "7z")
CODECS = {**TAGS, 8: "BranchZstd", 14: "Brotli", 15: "BranchBrotli"}
FIELDS = ("input bytes sha256 member_sha256 method codec payload archive_bytes archive_sha256 "
          "round position ms peak_kib verified").split()


def orders(phase):
    yield METHODS
    if phase != "pack":
        for i in range(len(METHODS)):
            row = METHODS[i:] + METHODS[:i]
            yield row if phase == "read" else row[::-1]


def frame(path, method, size):
    if method in ("7z", "v7-pack"):
        return method, ""
    lab = method == "v7-small"
    with path.open("rb") as f:
        if f.read(8) != (b"Q7LAB\r\n\x04" if lab else b"QFAR\r\n\x1a\x06"):
            raise ValueError(path)
        if lab and f.read(13) != struct.pack("<Q5x", size):
            raise ValueError("Unexpected v7 header")
        tag, raw, packed, _ = struct.unpack("<BIII", f.read(13))
        if not 0 < packed <= raw or raw != size:
            raise ValueError(path)
        f.seek(packed, 1)
        if (lab and len(f.read()) != 36) or (not lab and f.read(1) != b"\xff"):
            raise ValueError("Expected exactly one frame")
    return CODECS[tag], packed


def create(a, src, path, m):
    if m.startswith("v7-"):
        return [a.lab, m[3:], src, path]
    if m == "7z":
        return [a.seven, "a", "-t7z", "-ms=on", "-mx=9", "-mmt=8", path, src.name]
    cmd = [a.cli, "create", path, src.name, "--preset", "small", "--threads", "8"]
    return cmd + (["--restore-overhead", "25"] if m == "restore25" else [])


def restore(a, src, path, m):
    with tempfile.TemporaryDirectory(dir=a.work) as d:
        dest = Path(d) / "output"
        if m.startswith("v7-"):
            command = [a.lab, "unpack", path, dest]
            result = dest
        else:
            command = ([a.seven, "x", "-mmt=1", path, f"-o{dest}"] if m == "7z"
                       else [a.cli, "extract", path, dest, "--threads", "1"])
            result = dest / src.name
        measurement = timed(command, a.work)
        if list(result.parent.iterdir()) != [result] or src.read_bytes() != result.read_bytes():
            raise ValueError(f"Unexpected output for {path}")
        return measurement


def benchmark(a):
    if a.phase == "pack":
        a.work.mkdir(parents=True)
    with a.csv.open("x", newline="", encoding="utf8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(FIELDS)
        for name, (group, size, sha) in inputs().items():
            print(a.phase, name, flush=True)
            folder = a.work / "prefixes" / name if group == "samples" else a.packages / name
            if group == "samples" and a.phase == "pack":
                folder.mkdir(parents=True)
                with (a.silesia / name).open("rb") as raw:
                    (folder / name).write_bytes(raw.read(4 << 20))
                os.utime(folder / name, (946684800, 946684800))
            if identity(folder) != (size, sha):
                raise ValueError(name)
            src, = folder.iterdir()
            member = digest(src)
            paths, metadata = {}, {}
            for m in METHODS:
                ext = "q7lab" if m.startswith("v7-") else "7z" if m == "7z" else "qfold"
                paths[m] = path = a.work / f"{name}-{m}.{ext}"
                if a.phase == "pack":
                    create_stats = timed(create(a, src, path, m), folder)
                    restore(a, src, path, m)
                codec, packed = frame(path, m, size)
                metadata[m] = [name, size, sha, member, m, codec, packed, path.stat().st_size, digest(path)]
                if a.phase == "pack":
                    writer.writerow([*metadata[m], 0, METHODS.index(m) + 1, *create_stats, "yes"])
                    f.flush()
            if metadata["v7-small"][6] > metadata["small"][6]:
                raise ValueError("v7 exceeded the Small payload")
            if a.phase != "pack":
                for i, order in enumerate(orders(a.phase)):
                    for j, m in enumerate(order, 1):
                        result = restore(a, src, paths[m], m)
                        writer.writerow([*metadata[m], i, j, *result, "yes"])
                        f.flush()
            if identity(folder) != (size, sha) or any(digest(p) != metadata[m][-1] for m, p in paths.items()):
                raise ValueError("Input or archive changed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["pack", "read", "repeat"])
    for name in ("cli", "lab", "seven", "packages", "silesia", "work", "csv"):
        parser.add_argument("--" + name, type=lambda s: Path(s).resolve(), required=True)
    benchmark(parser.parse_args())
