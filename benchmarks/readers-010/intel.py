"""Separate the effect of reader changes from the archive version on Intel macOS."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import identity, verify
from extended_benchmark import digest


def measure(cmd):
    start = time.perf_counter_ns()
    with subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL) as proc:
        _, status, usage = os.wait4(proc.pid, 0)
        elapsed = (time.perf_counter_ns() - start) / 1e6
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise subprocess.CalledProcessError(proc.returncode, cmd)
    return round(elapsed, 4), round((usage.ru_utime + usage.ru_stime) * 1000, 4)


def comparison_cases(a, v5, v6, check, hashes):
    if not a.compare_writers and hashes[v6] != hashes[check]:
        raise ValueError("v6 writers differ")
    cases = [("legacy", a.legacy, v5), ("cross", a.current, v5),
             ("before", a.before, v6), ("current", a.current, v6)]
    if a.compare_writers:
        cases.extend([("before-new", a.before, check), ("current-new", a.current, check)])
    return cases


def rotation(cases, trial):
    cycle, offset = divmod(max(trial - 1, 0), len(cases))
    order = cases[offset:] + cases[:offset]
    return order[::-1] if cycle % 2 else order


def run(a, root, out):
    source = identity(a.silesia)
    if source != (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825"):
        raise ValueError("Wrong Silesia input")
    if len({digest(x) for x in (a.legacy, a.before, a.current)}) != 3:
        raise ValueError("Expected three distinct binaries")
    flags = ["--threads", "3", "--preset", "balanced"]
    v5, v6, check = [root / name for name in ("v5.qfold", "v6.qfold", "check.qfold")]
    for exe, path, version in ((a.legacy, v5, 5), (a.before, v6, 6), (a.current, check, 6)):
        subprocess.run([exe, "create", path, a.silesia.name, *flags], cwd=a.silesia.parent,
                       check=True, stdout=subprocess.DEVNULL)
        with path.open("rb") as f:
            if f.read(8) != b"QFAR\r\n\x1a" + bytes([version]):
                raise ValueError("Wrong format")
    hashes = {p: digest(p) for p in (v5, v6, check)}
    cases = comparison_cases(a, v5, v6, check, hashes)
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow("round position reader archive_bytes archive_sha256 test_ms test_cpu_ms extract_ms extract_cpu_ms verified".split())
    for trial in range(a.rounds + 1):
        order = rotation(cases, trial)
        for pos, (name, exe, path) in enumerate(order, 1):
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                dest = Path(tmp) / "out"
                test = measure([exe, "test", path, *flags])
                extract = measure([exe, "extract", path, dest, *flags])
                verify(a.silesia, dest, False)
            writer.writerow([trial, pos, name, path.stat().st_size, hashes[path], *test, *extract, "yes"])
            out.flush()
    if identity(a.silesia) != source or any(digest(p) != h for p, h in hashes.items()):
        raise ValueError("Input changed during trial")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("legacy", "before", "current", "silesia", "csv"):
        parser.add_argument("--" + name, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--compare-writers", action="store_true",
                        help="Read both v6 archives with both readers, even if compression changed")
    parser.add_argument("--rounds", type=int)
    args = parser.parse_args()
    cycle = 12 if args.compare_writers else 8
    if args.rounds is None:
        args.rounds = 12 if args.compare_writers else 16
    if args.rounds <= 0 or args.rounds > 24 or args.rounds % cycle:
        parser.error(f"Use a multiple of {cycle} rounds between 1 and 24")
    with tempfile.TemporaryDirectory(dir=args.csv.parent) as tmp, args.csv.open("x", newline="") as f:
        run(args, Path(tmp), f)
