"""Rotate readers over fixed Small and solid 7z archives, verifying every restore."""
import argparse
import csv
from pathlib import Path
import sys
import tempfile

from archive_trials import identity, timed, verify
from v6_archive import suffix, validate_header


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("previous", "current", "seven"):
        p.add_argument(key, type=Path)
    p.add_argument("inputs", nargs="+", type=Path)
    p.add_argument("--work", type=Path, default=Path("artifacts"))
    args = p.parse_args()
    prev, new, seven = (f.resolve(strict=True) for f in (args.previous, args.current, args.seven))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("input input_bytes input_sha256 method run position archive_bytes extract_ms extract_peak_kib verified".split())
    for source in args.inputs:
        source = source.resolve(strict=True)
        if args.work.resolve().is_relative_to(source):
            p.error("Choose a work directory outside the input")
        size, digest = identity(source)
        with tempfile.TemporaryDirectory(dir=args.work.resolve()) as root:
            small = Path(root) / ("out" + suffix(prev))
            solid = Path(root) / "out.7z"
            timed([prev, "create", small, source.name, "--preset", "small", "--threads", "8",
                   "--memory-mib", "256"], source.parent)
            with small.open("rb") as f:
                validate_header(f, small)
            timed([seven, "a", "-t7z", "-mx=9", "-mmt=8", "-ms=on", solid, source.name], source.parent)
            methods = [("previous", prev, 256), ("current", new, 256), ("limited", new, 64), ("7z", seven, 0)]
            for i in range(5):
                start = i % len(methods)
                for j, (name, cli, mib) in enumerate(methods[start:] + methods[:start], 1):
                    with tempfile.TemporaryDirectory(dir=root) as work:
                        out = Path(work) / "out"
                        if name == "7z":
                            archive = solid
                            cmd = [cli, "x", "-mmt=8", solid, f"-o{out}"]
                        else:
                            archive = small
                            cmd = [cli, "extract", small, out, "--threads", "8", "--memory-mib", str(mib)]
                        ms, peak = timed(cmd, work)
                        verify(source, out, False)
                        if i:
                            writer.writerow([source.name, size, digest, name, i, j, archive.stat().st_size,
                                             ms, peak, "yes"])
                            sys.stdout.flush()
                        print(source.name, i, name, ms, peak, file=sys.stderr, flush=True)
        if identity(source) != (size, digest):
            raise ValueError("Input changed during run")


if __name__ == "__main__":
    main()
