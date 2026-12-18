"""Check locally generated, unencrypted v6 trial frames independently of the reader."""

import argparse
import csv
from pathlib import Path
import struct
import sys


def frames(path):
    with path.open("rb") as f:
        if f.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError("Expected v6")
        while True:
            tag, raw, size, crc = struct.unpack("<BIII", f.read(13))
            if tag == 255:
                return
            if not 0 < size <= raw <= 4 << 20:
                raise ValueError("Bad frame length")
            data = f.read(size)
            if len(data) != size:
                raise ValueError("Short payload")
            yield tag, raw, crc, data


def dependencies(tag, data, position):
    if tag & 127 != 5:
        return set(), 0, 0
    count = int.from_bytes(data[:2], "little")
    end = 2 + count * 13
    if not count or len(data) <= end:
        raise ValueError(f"Invalid copy table at frame {position}")
    distances = set(data[2:end:13])
    dictionary = data[end]
    if dictionary > 1:
        distances.add(dictionary - 1)
    if any(d < 1 or d > min(8, position) for d in distances):
        raise ValueError(f"Bad distance at frame {position}")
    copied = sum(n for _, _, _, n in struct.iter_unpack("<BIII", memoryview(data)[2:end]))
    return distances, count, copied


def audit(old, new, *, details=False):
    counts = dict.fromkeys(("frames", "marked_before", "marked_after", "changed_payloads",
                            "smaller_frames", "payload_savings"), 0)
    # Count graph edges once per referenced frame, including dictionary use.
    # A chain of N edges requires N earlier frames before the last can run.
    depth = {"before": [], "after": []}
    if details:
        for name in depth:
            for field in ("references", "max_depth", "copies", "copied_bytes"):
                counts[f"{field}_{name}"] = 0
    required = set()
    marked = set()
    for i, (a, b) in enumerate(zip(frames(old), frames(new), strict=True)):
        if a[1:3] != b[1:3] or len(a[3]) < len(b[3]):
            raise ValueError(f"Frame {i} changed input or grew")
        counts["frames"] += 1
        counts["marked_before"] += a[0] >> 7
        counts["marked_after"] += b[0] >> 7
        counts["changed_payloads"] += a[3] != b[3]
        counts["smaller_frames"] += len(a[3]) > len(b[3])
        counts["payload_savings"] += len(a[3]) - len(b[3])
        if b[0] & 128:
            marked.add(i)
        for name, frame in (("before", a), ("after", b)):
            distances, commands, copied = dependencies(frame[0], frame[3], i)
            if name == "after":
                required.update(i - d for d in distances)
            if details:
                chain = max((depth[name][-d] + 1 for d in distances), default=0)
                depth[name].append(chain)
                counts[f"references_{name}"] += len(distances)
                counts[f"max_depth_{name}"] = max(counts[f"max_depth_{name}"], chain)
                counts[f"copies_{name}"] += commands
                counts[f"copied_bytes_{name}"] += copied
    if required != marked:
        raise ValueError("Retained sources differ from actual dependencies")
    # The compressed index includes the winning payload sizes.
    counts["archive_savings"] = old.stat().st_size - new.stat().st_size
    if counts["archive_savings"] < 0:
        raise ValueError("Archive grew")
    return counts


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("archives", type=Path)
    p.add_argument("cases", nargs="+")
    p.add_argument("--balanced-only", action="store_true", help="Audit just the Balanced archives")
    p.add_argument("--dependencies", action="store_true",
                   help="Report reference counts, longest chains and bytes copied")
    args = p.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    header = False
    for case in args.cases:
        for preset in (("balanced",) if args.balanced_only else ("balanced", "small")):
            name = f"{case}-{preset}"
            result = audit(args.archives / f"{name}.qfold", args.archives / f"{name}-new.qfold",
                           details=args.dependencies)
            if not header:
                writer.writerow(["case", "preset", *result])
                header = True
            writer.writerow([case, preset, *result.values()])
