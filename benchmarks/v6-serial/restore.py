"""Time full, byte-checked extraction of fixed v6 and 7-Zip archives on Linux."""

import argparse
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").digest()


def measure(args):
    work = args.work.resolve(strict=True)
    src = args.source.resolve(strict=True)
    archives = args.archives.resolve(strict=True)
    if work.is_relative_to(src) or args.csv.resolve().is_relative_to(src):
        raise ValueError("Keep scratch and results outside the source")
    if args.threads == 1 and len(os.sched_getaffinity(0)) != 1:
        raise ValueError("Pin serial trials to one CPU with taskset -c CPU")
    if args.rounds < 3 or args.threads < 1:
        raise ValueError("Require three or more rounds and a positive thread count")
    os.environ["QFOLD_GNU_TIME"] = "1"
    if args.cpu_time:
        # This runner waits for one CLI at a time. GNU time also waits for
        # its child, so child usage includes the CLI and the measuring wrapper.
        import resource

        def child_ms():
            usage = resource.getrusage(resource.RUSAGE_CHILDREN)
            return (usage.ru_utime + usage.ru_stime) * 1000

    snapshot = tree(src)
    sizes = [v[0] for v in snapshot.values() if v]
    total = sum(sizes)
    if not 0 < total <= 1 << 30:
        raise ValueError("Choose a nonempty sample up to 1 GiB")
    before, after, seven = [p.resolve(strict=True) for p in (args.before, args.after, args.seven)]
    if before.samefile(after):
        raise ValueError("Provide distinct baseline and candidate binaries")
    cases = {}
    cross_checks = []
    if args.release:
        release = args.release.resolve(strict=True)
        if before.samefile(release) or after.samefile(release):
            raise ValueError("Provide three distinct QFold binaries")
        archive = archives / f"{src.name}-release.qfold"
        current = archives / f"{src.name}-balanced-new.qfold"
        if current.stat().st_size > archive.stat().st_size:
            raise ValueError("Balanced grew relative to the release")
        cases["balanced-release"] = (release, archive)
        cross_checks.extend([(release, current), (after, archive)])
    presets = ("balanced",) if args.release or args.balanced_only else ("small", "balanced")
    if args.small_budget:
        # Measure the optional restore policy separately from the default.
        candidate = archives / f"{src.name}-small-{args.small_budget}pct.qfold"
        cases[f"small-{args.small_budget}pct"] = (after, candidate)
        cross_checks.append((before, candidate))
        presets = ()
    for preset in ([args.pair] if args.pair else presets):
        path = archives / f"{src.name}-{preset}.qfold"
        candidate = archives / f"{src.name}-{preset}-new.qfold"
        compare = args.compare_small if preset == "small" else args.compare_balanced
        if compare:
            if candidate.stat().st_size > path.stat().st_size:
                raise ValueError(f"{preset} regressed in size")
            cross_checks.extend([(before, candidate), (after, path)])
        elif digest(path) != digest(candidate):
            raise ValueError(f"Writer changed {preset} archive bytes")
        else:
            candidate = path
        cases[f"{preset}-old"] = (before, path)
        cases[f"{preset}-new"] = (after, candidate)
        if args.time_cross_reads:
            cases[f"{preset}-old-on-new"] = (before, candidate)
            cases[f"{preset}-new-on-old"] = (after, path)
    if not args.pair:
        cases[f"7z-{args.seven_preset}"] = (seven, archives / f"{src.name}.7z")
    saved = {path: digest(path) for _, path in cases.values()}
    # These commands open only the local archives built for the trial.
    # Test once separately, keeping integrity-test time out of restore time.
    for method, (exe, path) in cases.items():
        test = ([exe, "t", f"-mmt={args.threads}", path] if exe == seven
                else [exe, "test", path, "--threads", str(args.threads)])
        subprocess.run(test, cwd=work, check=True, stdout=subprocess.DEVNULL)
    # A changed size is useful only if both generations can still fully restore
    # the other writer's archive. These are untimed checks, outside every trial.
    for cli, archive in cross_checks:
        with tempfile.TemporaryDirectory(dir=work) as tmp:
            dest = Path(tmp) / "cross"
            subprocess.run([cli, "extract", archive, dest, "--threads", str(args.threads)],
                           check=True, cwd=work, stdout=subprocess.DEVNULL)
            verify(src, dest, snapshot)
    with args.csv.open("x", encoding="utf8", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        columns = "input_bytes files threads round position reader archive_bytes restore_ms peak_kib verified".split()
        if args.cpu_time:
            columns.append("cpu_ms")
        writer.writerow(columns)
        order = list(cases)
        shift = 2 if len(order) == 5 else 1
        for trial in range(args.rounds + 1):
            if trial:
                order = order[shift:] + order[:shift]
            for pos, method in enumerate(order, 1):
                exe, path = cases[method]
                with tempfile.TemporaryDirectory(dir=work) as tmp:
                    out = Path(tmp) / "out"
                    if exe == seven:
                        cmd = [exe, "x", f"-mmt={args.threads}", path, f"-o{out}"]
                    else:
                        cmd = [exe, "extract", path, out, "--threads", str(args.threads)]
                    if args.cpu_time:
                        start_cpu = child_ms()
                    elapsed, peak = timed(cmd, work)
                    if args.cpu_time:
                        cpu_ms = round(child_ms() - start_cpu, 4)
                    verify(src, out, snapshot)
                row = [total, len(sizes), args.threads, trial, pos, method,
                       path.stat().st_size, elapsed, peak, "yes"]
                if args.cpu_time:
                    row.append(cpu_ms)
                writer.writerow(row)
                output.flush()
                print(trial, method, elapsed, peak, flush=True)
    if snapshot != tree(src) or any(digest(p) != h for p, h in saved.items()):
        raise ValueError("Source or archive changed during measurement")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("source", "work", "archives", "before", "after", "seven", "csv"):
        parser.add_argument("--" + arg, required=True, type=Path)
    parser.add_argument("--seven-preset", choices=("fast", "normal", "normal-type", "ultra"), default="ultra",
                        help="Label the prebuilt 7z archive (normal-type means -mx=5 -mqs=on)")
    parser.add_argument("--threads", type=int, default=1)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--compare-balanced", action="store_true",
                        help="Use each writer's Balanced output, reject growth and cross-restore")
    parser.add_argument("--compare-small", action="store_true",
                        help="Use each writer's Small output, reject growth and cross-restore")
    parser.add_argument("--pair", choices=("balanced", "small"),
                        help="Repeat only the two QFold readers in alternating order")
    parser.add_argument("--cpu-time", action="store_true",
                        help="Also record aggregate child CPU milliseconds, excluding verification")
    parser.add_argument("--time-cross-reads", action="store_true",
                        help="Also time each reader on the opposite writer's Balanced archive")
    parser.add_argument("--balanced-only", action="store_true",
                        help="Compare two Balanced generations and 7-Zip, cross-restoring both")
    parser.add_argument("--release", type=Path,
                        help="Compare three Balanced generations and 7-Zip using NAME-release.qfold")
    parser.add_argument("--small-budget", type=int, metavar="PCT",
                        help="Compare NAME-small-PCTpct.qfold with 7-Zip and check the older reader")
    args = parser.parse_args()
    if args.time_cross_reads and not (args.pair == "balanced" and args.compare_balanced):
        parser.error("--time-cross-reads requires --pair balanced --compare-balanced")
    if args.small_budget is not None:
        if not 1 <= args.small_budget <= 100:
            parser.error("--small-budget requires a percentage from 1 to 100")
        if args.pair or args.release or args.balanced_only or args.compare_small or args.compare_balanced:
            parser.error("--small-budget runs separately from default presets")
    if args.balanced_only:
        if args.release or args.pair or args.compare_small:
            parser.error("--balanced-only needs two Balanced archives and 7-Zip")
        args.compare_balanced = True
    if args.release:
        if args.pair or args.compare_small:
            parser.error("--release compares only Balanced and 7-Zip")
        args.compare_balanced = True
    if args.compare_small and args.pair == "balanced":
        parser.error("--compare-small needs both Small archives")
    if args.compare_balanced and args.pair == "small":
        parser.error("--compare-balanced needs both Balanced archives")
    measure(args)
