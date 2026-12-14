"""Compare the normal worker ceiling with --max-threads on the same host."""
import argparse
import csv
from pathlib import Path
import random
import subprocess
import sys
import tempfile

from archive_trials import identity, timed, verify


def measure(cli, source, writer, work):
    size, digest = identity(source)
    for fmt in ("qfold", "tar.zst", "zip"):
        modes = [(preset, flag) for preset in ("balanced", "fast") for flag in (False, True)]
        random.Random(source.name + fmt).shuffle(modes)
        for run in range(1, 5):
            for position, (preset, maximum) in enumerate(modes, 1):
                with tempfile.TemporaryDirectory(dir=work) as tmp:
                    arc = Path(tmp) / ("backup." + fmt)
                    out = Path(tmp) / "restored"
                    opts = ["--preset", preset, *(["--max-threads"] if maximum else [])]
                    elapsed, peak = timed([cli, "create", arc, source.name, *opts], source.parent)
                    subprocess.run([cli, "test", arc], check=True, stdout=subprocess.DEVNULL)
                    subprocess.run([cli, "extract", arc, out], check=True, stdout=subprocess.DEVNULL)
                    verify(source, out, False)
                    writer.writerow([source.name, size, digest, fmt, preset, "max" if maximum else "normal",
                                     run, position, arc.stat().st_size, elapsed, peak, "yes"])
                    sys.stdout.flush()
            modes = modes[1:] + modes[:1]
    if identity(source) != (size, digest):
        raise ValueError("Input changed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("sources", type=Path, nargs="+")
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    args = parser.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset input_bytes input_sha256 format preset threads run position "
                     "packed_bytes create_ms create_peak_kib verified").split())
    for source in args.sources:
        measure(args.cli.resolve(strict=True), source.resolve(strict=True), writer, args.work.resolve())
