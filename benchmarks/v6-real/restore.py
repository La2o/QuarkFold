"""Recheck every group with fixed archives and additional paired full extractions."""

import argparse
import csv
import hashlib
import subprocess
import tempfile
from pathlib import Path

from run import timed, tree, verify


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").digest()


def repeat(a):
    work = a.work.resolve(strict=True)
    src = a.source.resolve(strict=True)
    if (
        work.is_relative_to(src)
        or a.csv.resolve().is_relative_to(src)
        or a.before.samefile(a.after)
    ):
        raise ValueError("Use separate inputs, outputs and executables")
    folders = [src] if a.whole else sorted(src.iterdir())
    if not folders or a.group is not None and not 1 <= a.group <= len(folders):
        raise ValueError("Invalid group number")
    if a.rounds < 2 or a.rounds % 2:
        raise ValueError("Choose a positive even number of measured rounds")
    with a.csv.open("x", encoding="utf8", newline="") as out:
        w = csv.writer(out, lineterminator="\n")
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
        for i, folder in enumerate(folders):
            if a.group is not None and i + 1 != a.group:
                continue
            if not folder.is_dir():
                raise ValueError("Expected subfolders only")
            snapshot = tree(folder)
            size = sum(v[0] for v in snapshot.values() if v)
            flags = ["--threads", str(a.threads), "--preset", "balanced"]
            with tempfile.TemporaryDirectory(dir=work) as tmp:
                archive = Path(tmp) / "fixed.qfold"
                subprocess.run(
                    [
                        a.before.resolve(strict=True),
                        "create",
                        archive,
                        folder.name,
                        *flags,
                    ],
                    cwd=folder.parent,
                    check=True,
                    stdout=subprocess.DEVNULL,
                )
                sha = digest(archive)
                for trial in range(a.rounds + 1):
                    order = ["after", "before"]
                    if (i + trial) % 2:
                        order.reverse()
                    for j, name in enumerate(order, 1):
                        with tempfile.TemporaryDirectory(dir=tmp) as t:
                            dest = Path(t) / "restore"
                            ms, peak = timed(
                                [
                                    getattr(a, name).resolve(strict=True),
                                    "extract",
                                    archive,
                                    dest,
                                    *flags,
                                ],
                                work,
                            )
                            verify(folder, dest, snapshot)
                            w.writerow(
                                [
                                    "mix" if a.whole else f"group-{i + 1}",
                                    size,
                                    archive.stat().st_size,
                                    a.threads,
                                    trial,
                                    j,
                                    name,
                                    ms,
                                    peak,
                                    "yes",
                                ]
                            )
                            out.flush()
                if tree(folder) != snapshot or digest(archive) != sha:
                    raise ValueError("Inputs changed")
                print("verified", i + 1, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for k in ("before", "after", "source", "work", "csv"):
        p.add_argument("--" + k, type=Path, required=True)
    p.add_argument("--threads", type=int, default=8)
    which = p.add_mutually_exclusive_group()
    which.add_argument(
        "--whole",
        action="store_true",
        help="restore the entire source tree as one archive",
    )
    which.add_argument(
        "--group", type=int, help="one-based index in the sorted group list"
    )
    p.add_argument("--rounds", type=int, default=6)
    repeat(p.parse_args())
