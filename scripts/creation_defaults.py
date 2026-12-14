"""Compare the previous and current ZIP / 7Z creation defaults and explicit Fast."""
import argparse
import csv
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import zipfile

from archive_trials import identity, timed, verify


def generate(path, enwik9):
    # Deterministic 64 MiB file cases. No captures from a real machine.
    rng = random.Random(942)
    empty = bytes(4096)
    with (path / "sparse.bin").open("xb") as dst:
        for _ in range(16384):
            dst.write(rng.randbytes(4096) if rng.randrange(5) == 0 else empty)
    with (path / "dense.bin").open("xb") as dst:
        for _ in range(64):
            dst.write(rng.randbytes(1 << 20))
    with enwik9.open("rb") as src, (path / "text-prefix").open("xb") as dst:
        for _ in range(64):
            chunk = src.read(1 << 20)
            if len(chunk) != 1 << 20:
                raise ValueError("Short text input")
            dst.write(chunk)


def check_zip(archive, original):
    with zipfile.ZipFile(archive) as z:
        entry, = z.infolist()
        if entry.filename != original.name or entry.file_size != original.stat().st_size:
            raise ValueError("Wrong ZIP entry")
        with original.open("rb") as f, z.open(entry) as g:
            while True:
                data = f.read(1 << 20)
                if g.read(1 << 20) != data:
                    raise ValueError("Independent ZIP check failed")
                if not data:
                    break
        return entry.compress_type


def compare(args, work):
    generate(work, args.enwik9)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset input_bytes input_sha256 format mode run position packed_bytes "
                     "create_ms extract_ms create_peak_kib extract_peak_kib zip_method verified").split())
    inputs = [("zip", work / n) for n in ("sparse.bin", "dense.bin", "text-prefix")]
    inputs += [("7z", p.resolve()) for p in args.folders]
    for fmt, src in inputs:
        size, digest = identity(src)
        modes = [("baseline", args.previous, []), ("default", args.current, []),
                 ("fast", args.current, ["--preset", "fast"])]
        random.Random(src.name).shuffle(modes)
        for run in range(1, 4):
            for pos, (mode, cli, flags) in enumerate(modes, 1):
                with tempfile.TemporaryDirectory(dir=work) as folder:
                    arc = Path(folder) / ("archive." + fmt)
                    dest = Path(folder) / "out"
                    ms, mem = timed([cli, "create", arc, src.name, "--threads", "8", *flags], src.parent)
                    subprocess.run([cli, "test", arc], check=True, stdout=subprocess.DEVNULL)
                    dec, ram = timed([cli, "extract", arc, dest], src.parent)
                    verify(src, dest, False)
                    method = check_zip(arc, src) if fmt == "zip" else ""
                    if args.seven:
                        subprocess.run([args.seven, "t", arc], check=True, stdout=subprocess.DEVNULL)
                    writer.writerow([src.name, size, digest, fmt, mode, run, pos, arc.stat().st_size,
                                     ms, dec, mem, ram, method, "yes"])
                    sys.stdout.flush()
            modes = modes[1:] + modes[:1]
        if identity(src) != (size, digest):
            raise ValueError("Inputs changed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("enwik9", type=Path)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--seven", type=Path, help="Also run an independent 7-Zip integrity test")
    parser.add_argument("--work", type=Path)
    opts = parser.parse_args()
    opts.previous = opts.previous.resolve(strict=True)
    opts.current = opts.current.resolve(strict=True)
    if opts.previous.samefile(opts.current):
        parser.error("Use two different builds")
    with tempfile.TemporaryDirectory(dir=opts.work) as temp:
        compare(opts, Path(temp).resolve())
