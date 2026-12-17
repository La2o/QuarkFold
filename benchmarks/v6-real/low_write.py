"""Compare v6 readers on a small sample. Use an explicitly chosen RAM workspace.

The default only builds two archives per case, checks SHA-256 equality and
repeats verification. Full restores are opt-in, because output volume grows
with the number of rounds. No input paths or digests are recorded.
"""

import argparse
import csv
import hashlib
import os
import subprocess
import tempfile
from pathlib import Path

from run import timed, tree, verify

FIELDS = (
    "case",
    "files",
    "folders",
    "bytes",
    "archive_bytes",
    "phase",
    "round",
    "position",
    "build",
    "ms",
    "peak_kib",
    "frame_bytes",
)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").digest()


def in_memory(binary, archive, size):
    result = subprocess.run(
        [
            binary,
            "--exact",
            "read::v5::tests::verify_v6_from_memory",
            "--ignored",
            "--nocapture",
        ],
        env={**os.environ, "QFOLD_BENCH_ARCHIVE": str(archive)},
        capture_output=True,
        check=True,
        text=True,
    )
    data = [
        line.split()
        for line in result.stdout.splitlines()
        if line.startswith("QF_MEMORY ")
    ]
    if len(data) != 9 or len({r[3] for r in data}) != 1:
        raise ValueError("Expected one warmup and eight in-memory runs")
    for index, (_, trial, ns, frames, total) in enumerate(data):
        if int(total) != size or int(trial) != index or int(ns) <= 0:
            raise ValueError("Invalid in-memory verification")
        yield index, int(ns) / 1e6, int(frames)


def study(a):
    root = a.source.resolve(strict=True)
    work = a.work.resolve(strict=True)
    if work.is_relative_to(root) or a.csv.resolve().is_relative_to(root):
        raise ValueError("Keep outputs outside the source")
    if a.before.samefile(a.after):
        raise ValueError("Provide two distinct binaries")
    if (
        a.verify_pairs < 2
        or a.restore_pairs < 0
        or a.verify_pairs % 2
        or a.restore_pairs % 2
    ):
        raise ValueError(
            "Use positive even verification pairs and zero or even restore pairs"
        )
    bins = {
        "before": a.before.resolve(strict=True),
        "after": a.after.resolve(strict=True),
    }
    flags = ["--threads", "8"]
    cases = [root]
    if a.groups:
        cases += sorted(root.iterdir(), key=lambda p: p.name)
    if not all(p.is_dir() for p in cases):
        raise ValueError("Groups must be folders")
    with a.csv.open("x", encoding="utf8", newline="") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(FIELDS)
        for i, src in enumerate(cases):
            label = "mixed" if i == 0 else f"group-{i}"
            snapshot = tree(src)
            sizes = [v[0] for v in snapshot.values() if v is not None]
            size = sum(sizes)
            if not size or size > 1 << 30:
                raise ValueError("Choose a nonempty sample of at most 1 GiB")
            prefix = [label, len(sizes), len(snapshot) - len(sizes), size]
            print(label, "input", size, flush=True)
            with tempfile.TemporaryDirectory(dir=work) as t:
                folder = Path(t)
                archives = []
                for name, binary in bins.items():
                    arc = folder / (name + ".qfold")
                    subprocess.run(
                        [
                            binary,
                            "create",
                            arc,
                            src.name,
                            *flags,
                            "--preset",
                            "balanced",
                        ],
                        cwd=src.parent,
                        stdout=subprocess.DEVNULL,
                        check=True,
                    )
                    archives.append(arc)
                archive, other = archives
                with archive.open("rb") as stream:
                    if stream.read(8) != b"QFAR\r\n\x1a\x06":
                        raise ValueError("Expected v6")
                checksum = digest(archive)
                if checksum != digest(other):
                    raise ValueError("Compressed bytes changed")
                prefix.append(archive.stat().st_size)
                other.unlink()
                if a.memory_test:
                    for trial, elapsed, frames in in_memory(
                        a.memory_test.resolve(strict=True), archive, size
                    ):
                        writer.writerow(
                            [*prefix, "memory", trial, 1, "after", elapsed, "", frames]
                        )
                for phase, pairs in [
                    ("test", a.verify_pairs),
                    ("extract", a.restore_pairs),
                ]:
                    if not pairs:
                        continue
                    for trial in range(pairs + 1):
                        order = list(bins)
                        if (i + trial) % 2:
                            order.reverse()
                        for pos, name in enumerate(order, 1):
                            cmd = [bins[name], phase, archive]
                            if phase == "test":
                                elapsed, peak = timed([*cmd, *flags], work)
                            else:
                                with tempfile.TemporaryDirectory(dir=folder) as temp:
                                    dest = Path(temp) / "out"
                                    elapsed, peak = timed([*cmd, dest, *flags], work)
                                    verify(src, dest, snapshot)
                            writer.writerow(
                                [*prefix, phase, trial, pos, name, elapsed, peak, ""]
                            )
                            out.flush()
                if digest(archive) != checksum or tree(src) != snapshot:
                    raise ValueError("Archive or source changed")
            print(label, "verified", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for k in ("before", "after", "source", "work", "csv"):
        p.add_argument("--" + k, required=True, type=Path)
    p.add_argument(
        "--memory-test", type=Path, help="Engine test executable for the revised reader"
    )
    p.add_argument(
        "--groups",
        action="store_true",
        help="Also test each top-level folder separately",
    )
    p.add_argument("--verify-pairs", type=int, default=4)
    p.add_argument(
        "--restore-pairs",
        type=int,
        default=0,
        help="Also extract and compare files. Use RAM-backed scratch space for repeated restores.",
    )
    study(p.parse_args())
