"""Compare v6 writers on sparse synthetic inputs. Use an isolated scratch drive."""
import argparse
import csv
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from archive_trials import timed, verify
from v6_archive import same_payload, suffix


def sparse(path, n):
    path.touch(exist_ok=False)
    if sys.platform == "win32":
        subprocess.run(["fsutil", "sparse", "setflag", path], check=True, stdout=subprocess.DEVNULL)
    with path.open("r+b") as f:
        # A changing marker per GiB and a nonzero final byte check block edges.
        for i in range(n >> 30):
            f.seek((i << 30) + (4 << 20) - 4)
            f.write((123456 + i).to_bytes(8, "little"))
        f.seek(n - 1)
        f.write(b"!")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    parser.add_argument("--gib", nargs="+", type=int, default=[1])
    parser.add_argument("--restore-through", type=int, default=1)
    parser.add_argument("--validation-only", action="store_true",
                        help="Single pair with current writer first, intended for expensive byte checks")
    args = parser.parse_args()
    methods = [("previous", args.previous.resolve(strict=True)),
               ("current", args.current.resolve(strict=True))]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("gib run method bytes create_ms peak_kib test_ms test_peak_kib extract_ms verified".split())
    for gib in args.gib:
        if not 1 <= gib <= 200:
            parser.error("Choose between 1 and 200 GiB")
        restore = gib <= args.restore_through
        if shutil.disk_usage(args.work).free < (gib * (1 + int(restore)) + 4) << 30:
            parser.error("Insufficient scratch space")
        with tempfile.TemporaryDirectory(dir=args.work.resolve()) as tmp:
            root = Path(tmp)
            src = root / "sparse.bin"
            sparse(src, gib << 30)
            limits = ["--threads", "8", "--memory-mib", "256"]
            reference = None
            for i in range(1 if args.validation_only else 2):
                reverse = args.validation_only or i == 1
                for name, cli in methods[::-1 if reverse else 1]:
                    archive = root / f"{name}{i}{suffix(cli)}"
                    create, peak = timed([cli, "create", archive, src.name, *limits], root)
                    check, memory = timed([cli, "test", archive, *limits], root)
                    if reference is None:
                        reference = archive
                    elif not same_payload(reference, archive):
                        raise ValueError("Different archive payloads")
                    elapsed = ""
                    if restore and i == 0 and name == "current":
                        out = root / "out"
                        elapsed, _ = timed([cli, "extract", archive, out, *limits], root)
                        verify(src, out, False)
                    writer.writerow([gib, i+1, name, archive.stat().st_size, create, peak,
                                     check, memory, elapsed, "byte comparison" if elapsed else "integrity"])
                    sys.stdout.flush()


if __name__ == "__main__":
    main()
