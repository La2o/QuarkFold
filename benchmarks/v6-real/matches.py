"""Test equal-size patch sources on a generated file. Never operate on user archives."""

import argparse
import csv
import hashlib
import struct
import subprocess
import tempfile
from pathlib import Path

from run import timed, tree, verify


def generate(root):
    # 32 revisions of a 3 MiB incompressible asset with a 32 KiB new header.
    asset = hashlib.shake_256(b"shared").digest((3 << 20) - 32768)
    with root.open("xb") as f:
        for i in range(32):
            f.write(hashlib.shake_256(bytes([i])).digest(32768))
            f.write(asset)


def alternative(source, baseline, output):
    """Retarget only equal bytes at the same offset. Include dictionary dependencies."""
    data = bytearray(baseline.read_bytes())
    if data[:8] != b"QFAR\r\n\x1a\x06":
        raise ValueError("Expected v6")
    pos = 8
    old_depth, new_depth, retained = [], [], []
    changed = total = 0
    with source.open("rb") as src:
        while data[pos] != 255:
            tag, raw, packed, _ = struct.unpack_from("<BIII", data, pos)
            pos += 13
            if raw != 3 << 20:
                raise ValueError("Unexpected frame alignment")
            old, new = [], []
            if tag & 127 == 5:
                (n,) = struct.unpack_from("<H", data, pos)
                for i in range(n):
                    at = pos + 2 + 13 * i
                    back, start, offset, size = struct.unpack_from("<BIII", data, at)
                    old.append(old_depth[-back])
                    total += 1
                    src.seek(len(retained) * raw + start)
                    target = src.read(size)
                    choice = back
                    for d in range(1, min(len(retained), 8) + 1):
                        if not retained[-d] or new_depth[-d] >= new_depth[-choice]:
                            continue
                        src.seek((len(retained) - d) * raw + offset)
                        if src.read(size) == target:
                            choice = d
                    changed += int(choice != back)
                    data[at] = choice
                    new.append(new_depth[-choice])
                kind = data[pos + 2 + 13 * n]
                if kind > 1:
                    old.append(old_depth[1 - kind])
                    new.append(new_depth[1 - kind])
            retained.append(tag & 128)
            old_depth.append(1 + max(old, default=-1))
            new_depth.append(1 + max(new, default=-1))
            pos += packed
    if not changed:
        raise ValueError("No alternative match")
    output.write_bytes(data)
    print("copies", total, "changed", changed, "depth", max(old_depth), max(new_depth))


def run(args):
    cli = args.cli.resolve(strict=True)
    with tempfile.TemporaryDirectory(dir=args.work.resolve(strict=True)) as folder:
        work = Path(folder)
        src = work / "revisions.bin"
        generate(src)
        info = tree(src)
        baseline, alt = work / "normal.qfold", work / "alternative.qfold"
        subprocess.run(
            [
                cli,
                "create",
                baseline,
                src.name,
                "--threads",
                "8",
                "--preset",
                "balanced",
            ],
            cwd=work,
            check=True,
        )
        alternative(src, baseline, alt)
        with args.csv.open("x", encoding="utf8", newline="") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow(
                [
                    "case",
                    "bytes",
                    "archive_bytes",
                    "threads",
                    "round",
                    "position",
                    "build",
                    "extract_ms",
                    "extract_peak_kib",
                    "verified",
                ]
            )
            for trial in range(13):
                runs = [("after", alt), ("before", baseline)]
                if trial % 2:
                    runs.reverse()
                for pos, (label, path) in enumerate(runs, 1):
                    with tempfile.TemporaryDirectory(dir=work) as out:
                        dest = Path(out) / "dest"
                        ms, peak = timed(
                            [cli, "extract", path, dest, "--threads", "8"], work
                        )
                        verify(src, dest, info)
                        w.writerow(
                            [
                                "group-1",
                                src.stat().st_size,
                                path.stat().st_size,
                                8,
                                trial,
                                pos,
                                label,
                                ms,
                                peak,
                                "yes",
                            ]
                        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for k in ("cli", "work", "csv"):
        p.add_argument("--" + k, type=Path, required=True)
    run(p.parse_args())
