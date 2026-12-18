"""Prepare and compare individual folders from the same frozen RAM sample."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify


def commands(args, folder, label):
    archive = args.work / f"{folder.name}-{label}.{'7z' if label == 'ultra' else 'qfold'}"
    if label == "ultra":
        return archive, [args.seven, "a", "-t7z", "-mmt=1", "-mx=9", "-ms=on", archive, folder.name]
    cli = args.before if label in ("previous", "previous-balanced") else args.after
    preset = "balanced" if label in ("balanced", "previous-balanced") else "small"
    return archive, [cli, "create", archive, folder.name, "--preset", preset, "--threads", "1"]


def prepare(args, folders):
    # Each process gets one logical CPU. Creation times under concurrent
    # load are excluded. Use a different, idle phase for restore times.
    jobs = [(folder, label) for folder in folders for label in args.labels]
    cpus = sorted(os.sched_getaffinity(0))

    def worker(pair):
        index, cpu = pair
        for folder, label in jobs[index::len(cpus)]:
            path, cmd = commands(args, folder, label)
            if path.exists():
                raise ValueError("Choose a new output folder")
            subprocess.run(["taskset", "-c", str(cpu), *cmd], cwd=args.source,
                           check=True, stdout=subprocess.DEVNULL)
            print(folder.name, label, path.stat().st_size, flush=True)

    with ThreadPoolExecutor(len(cpus)) as pool:
        list(pool.map(worker, enumerate(cpus)))


LABELS = ("small", "ultra", "previous", "balanced")


def restore(args, folders):
    if len(os.sched_getaffinity(0)) != 1:
        raise ValueError("Pin restores to a single CPU")
    os.environ["QFOLD_GNU_TIME"] = "1"
    with args.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("group input_bytes files round position method archive_bytes "
                        "restore_ms peak_kib verified".split())
        for folder in folders:
            snapshot = tree(folder)
            sizes = [x[0] for x in snapshot.values() if x]
            previous = "previous-balanced" if args.balanced else "previous"
            opponent = previous if args.previous else "ultra"
            preset = "balanced" if args.balanced else "small"
            cases = (preset, opponent) if args.repeat else args.labels
            if args.balanced:
                candidate, baseline = (commands(args, folder, m)[0]
                                       for m in ("balanced", "previous-balanced"))
                if candidate.stat().st_size > baseline.stat().st_size:
                    raise ValueError(f"Balanced size regression on {folder.name}")
            for trial in range(11 if args.repeat else len(cases) + 1):
                for pos, label in enumerate(cases, 1):
                    path, create = commands(args, folder, label)
                    with tempfile.TemporaryDirectory(dir=args.work) as tmp:
                        dest = Path(tmp) / "restored"
                        cmd = ([args.seven, "x", "-mmt=1", path, f"-o{dest}"] if label == "ultra"
                               else [create[0], "extract", path, dest, "--threads", "1"])
                        elapsed, peak = timed(cmd, args.work)
                        verify(folder, dest, snapshot)
                    writer.writerow([folder.name, sum(sizes), len(sizes), trial, pos, label,
                                     path.stat().st_size, elapsed, peak, "yes"])
                    out.flush()
                cases = cases[1:] + cases[:1]
            if snapshot != tree(folder):
                raise ValueError("Source changed during restore trials")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("before", "after", "seven", "source", "work"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--balanced", action="store_true",
                        help="Compare both Balanced versions with Ultra")
    parser.add_argument("--repeat", metavar="GROUP",
                        help="Recheck the chosen preset and Ultra on one prepared folder in ten pairs")
    parser.add_argument("--previous", action="store_true",
                        help="Use the previous build instead of Ultra in a repeat")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", action="store_true")
    mode.add_argument("--csv", type=Path)
    options = parser.parse_args()
    for key in ("before", "after", "seven", "source", "work"):
        setattr(options, key, getattr(options, key).resolve(strict=True))
    if options.work.is_relative_to(options.source) or (
        options.csv and options.csv.resolve().is_relative_to(options.source)
    ):
        parser.error("Choose separate input, scratch and report paths")
    sample = tree(options.source)
    if not 0 < sum(v[0] for v in sample.values() if v) <= 1 << 30:
        parser.error("Use a nonempty sample up to 1 GiB")
    groups = sorted(options.source.iterdir())
    if not all(p.is_dir() for p in groups):
        parser.error("Choose a sample organized into folders with public group names")
    options.labels = ("balanced", "ultra", "previous-balanced") if options.balanced else LABELS
    if options.previous and options.repeat is None:
        parser.error("--previous requires --repeat")
    if options.repeat is not None:
        groups = [folder for folder in groups if folder.name == options.repeat]
        if options.prepare or not groups:
            parser.error("--repeat requires --csv and an existing group")
    if options.prepare:
        prepare(options, groups)
    else:
        restore(options, groups)
