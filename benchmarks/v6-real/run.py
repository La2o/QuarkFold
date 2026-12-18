"""Local paired v6 trials. Use a frozen, representative folder outside the work directory."""

import argparse
import csv
import hashlib
import re
import stat
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import timed

FIELDS = (
    "case",
    "files",
    "folders",
    "bytes",
    "threads",
    "round",
    "position",
    "build",
    "archive_bytes",
    "same_archive",
    "create_ms",
    "create_peak_kib",
    "extract_ms",
    "extract_peak_kib",
    "verified",
)


def measure(cmd, cwd, log):
    elapsed, peak = timed(cmd, cwd, dest=log)
    # The CLI prints its own elapsed time in seconds to three decimal places.
    # This excludes startup and exit. Read and parse after stopping the timer.
    result = re.search(
        rb"archive bytes [|] ([0-9]+)[.]([0-9]{3}) s\s*$", log.read_bytes()
    )
    if not result:
        raise ValueError("Missing CLI timer")
    return elapsed, peak, 1000 * int(result[1]) + int(result[2])


def tree(root):
    entries = {}

    def walk(path):
        m = path.lstat()
        if getattr(m, "st_file_attributes", 0) & 1024 or stat.S_ISLNK(m.st_mode):
            raise ValueError("Choose ordinary input without links or junctions")
        if stat.S_ISREG(m.st_mode):
            entries[path.relative_to(root.parent)] = (m.st_size, m.st_mtime_ns)
        elif stat.S_ISDIR(m.st_mode):
            entries[path.relative_to(root.parent)] = None
            for child in path.iterdir():
                walk(child)
        else:
            raise ValueError("Unexpected entry type")

    walk(root)
    return entries


def verify(source, restored, expected):
    if [p.name for p in restored.iterdir()] != [source.name]:
        raise ValueError("Unexpected output root")
    seen = tree(restored / source.name)
    if seen.keys() != expected.keys():
        raise ValueError("Changed names")

    def compare(key):
        meta = expected[key]
        if meta is None:
            return seen[key] is None
        if not seen[key] or seen[key][0] != meta[0]:
            return False
        with (source.parent / key).open("rb") as a, (restored / key).open("rb") as b:
            while True:
                block = a.read(1 << 20)
                if block != b.read(1 << 20):
                    return False
                if not block:
                    return True

    with ThreadPoolExecutor(4) as pool:
        if not all(pool.map(compare, expected)):
            raise ValueError("Different bytes or types")


def run(a):
    root = a.source.absolute()
    work = a.work.resolve(strict=True)
    if work.is_relative_to(root.resolve()) or a.csv.resolve().is_relative_to(
        root.resolve()
    ):
        raise ValueError("Keep work and results outside input")
    builds = ["before", "after"]
    if a.original:
        builds.insert(0, "original")
    for i, name in enumerate(builds):
        if any(getattr(a, name).samefile(getattr(a, b)) for b in builds[:i]):
            raise ValueError("Provide distinct executables")
    block = 6 if len(builds) == 3 and a.all_orders else len(builds)
    if a.rounds < block or a.rounds % block:
        raise ValueError(f"Use a positive multiple of {block} for measured rounds")
    flags = ["--threads", str(a.threads), "--preset", "balanced"]
    cases = [root] if not a.groups else sorted(root.iterdir())
    if not cases or not all(src.is_dir() for src in cases):
        raise ValueError("Each case must be a folder")
    with a.csv.open("x", encoding="utf8", newline="") as output:
        w = csv.writer(output, lineterminator="\n")
        w.writerow((*FIELDS, "create_cli_ms", "extract_cli_ms", "schedule"))
        for i, src in enumerate(cases):
            snapshot = tree(src)
            files = sum(v is not None for v in snapshot.values())
            size = sum(v[0] for v in snapshot.values() if v)
            label = f"group-{i + 1}" if a.groups else "mix"
            signatures = {}
            sizes = {}
            for trial in range(a.rounds + 1):
                start = (i + trial) % len(builds)
                order = builds[start:] + builds[:start]
                if block == 6 and trial and (trial - 1) // 3 % 2:
                    order.reverse()
                for pos, build in enumerate(order, 1):
                    cli = getattr(a, build).resolve(strict=True)
                    with tempfile.TemporaryDirectory(dir=work) as tmp:
                        dest = Path(tmp) / "restored"
                        arc = Path(tmp) / "backup.qfold"
                        cm, cp, ci = measure(
                            [cli, "create", arc, src.name, *flags],
                            src.parent,
                            Path(tmp) / "create.log",
                        )
                        em, ep, ei = measure(
                            [cli, "extract", arc, dest, *flags],
                            work,
                            Path(tmp) / "extract.log",
                        )
                        with arc.open("rb") as f:
                            if f.read(8) != b"QFAR\r\n\x1a\x06":
                                raise ValueError("Expected v6")
                            f.seek(0)
                            sha = hashlib.file_digest(f, "sha256").digest()
                        if signatures.setdefault(build, sha) != sha:
                            raise ValueError(f"{label} inconsistent archive bytes for {build}")
                        sizes[build] = arc.stat().st_size
                        identical = len(set(signatures.values())) == 1
                        if not identical and not a.compare_writers:
                            raise ValueError(f"{label} changed archive bytes")
                        if len(sizes) == len(builds) and sizes["after"] > sizes["before"]:
                            raise ValueError(f"{label} grew relative to the baseline")
                        same = "yes" if identical else "no"
                        verify(src, dest, snapshot)
                        w.writerow(
                            [
                                label,
                                files,
                                len(snapshot) - files,
                                size,
                                a.threads,
                                trial,
                                pos,
                                build,
                                arc.stat().st_size,
                                same if len(signatures) == len(builds) else "",
                                cm,
                                cp,
                                em,
                                ep,
                                "yes",
                                ci,
                                ei,
                                "permutations" if block == 6 else "rotate",
                            ]
                        )
                        output.flush()
                        print(label, trial, build, cm, em, cp, ep, flush=True)
            if tree(src) != snapshot:
                raise ValueError("Input changed")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "source", "work", "csv"):
        p.add_argument("--" + arg, type=Path, required=True)
    p.add_argument(
        "--original", type=Path, help="Optional third build as an earlier control"
    )
    p.add_argument(
        "--all-orders",
        action="store_true",
        help="With three builds run all six orders in each block",
    )
    p.add_argument("--threads", type=int, default=8)
    p.add_argument("--rounds", type=int, default=4)
    p.add_argument(
        "--groups",
        action="store_true",
        help="Measure each immediate subfolder separately",
    )
    p.add_argument(
        "--compare-writers",
        action="store_true",
        help="Allow smaller or equal output, checking repeatability for each build",
    )
    args = p.parse_args()
    run(args)
