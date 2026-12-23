"""Alternate two CLIs restoring the same known Small archive on one Linux CPU."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import resource
import sys
import tempfile

from frames import INPUTS, frames
from archive_trials import timed, verify


def cpu_ms():
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return (r.ru_utime + r.ru_stime) * 1000


def run(source, archive, baseline, candidate):
    if len(os.sched_getaffinity(0)) != 1:
        raise ValueError("Use taskset to pin both builds to the same CPU")
    os.environ["QFOLD_GNU_TIME"] = "1"
    # Check the pinned corpus, frame layout, length and checksums before timing.
    if not sum(tag == 10 for tag, _, _ in frames(archive, source)):
        raise ValueError("Expected a Small archive containing PPMd")
    size, _ = INPUTS[source.name]
    builds = [("baseline", baseline), ("candidate", candidate)]
    ids = {name: hashlib.sha256(cli.read_bytes()).hexdigest() for name, cli in builds}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset", "archive_bytes", "threads", "round", "position", "build",
                     "cli_sha256", "elapsed_ms", "cpu_ms", "peak_kib", "mib_s", "verified"))
    for trial in range(-1, 9):
        for position, (name, cli) in enumerate(builds, 1):
            with tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp)
                out = path / "out"
                start = cpu_ms()
                elapsed, peak = timed([cli, "extract", archive, out, "--threads", "1"], path)
                cpu = cpu_ms() - start
                verify(source, out, flat=False)
                writer.writerow((source.name, archive.stat().st_size, 1, trial, position,
                                 name, ids[name], elapsed, round(cpu, 4), peak,
                                 round(size * 1000 / 1048576 / elapsed, 4), "yes"))
        builds.reverse()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("source", "archive", "baseline", "candidate"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    run(*(path.resolve(strict=True) for path in
          (args.source, args.archive, args.baseline, args.candidate)))
