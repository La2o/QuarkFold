"""Verify and compare full extraction from the same v6 Balanced archives on Windows."""
import argparse
import csv
from pathlib import Path
import random
import subprocess
import sys
import tempfile
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest
from workload_trials import SOURCES


def sources(inputs, silesia, folder):
    amalgamation, _, taxi = SOURCES
    for name in (amalgamation, taxi):
        if digest(inputs / name) != SOURCES[name]:
            raise ValueError("Source checksum failed")
    with ZipFile(inputs / amalgamation) as arch:
        (folder / "sqlite3.c").write_bytes(arch.read("sqlite-amalgamation-3490100/sqlite3.c"))
    rng = random.Random(805)
    with (folder / "noise.bin").open("xb") as f:
        for _ in range(96):
            f.write(rng.randbytes(1 << 20))
    return {
        "taxi": inputs / taxi,
        "sqlite": folder / "sqlite3.c",
        "noise": folder / "noise.bin",
        "silesia": silesia,
    }


def run(args, work):
    data = sources(args.inputs.resolve(), args.silesia.resolve(), work)
    readers = {"release": (args.baseline or args.release).resolve(), "candidate": args.candidate.resolve()}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("dataset input_bytes input_sha256 packed_bytes archive_sha256 threads "
                    "memory_mib run position reader extract_ms peak_kib verified".split())
    for label, source in data.items():
        archive = work / (label + ".qfold")
        original = identity(source)
        subprocess.run([args.release.resolve(), "create", archive, source.name,
                        "--threads", "8", "--preset", "balanced"],
                       cwd=source.parent, stdout=subprocess.DEVNULL, check=True)
        packed = (archive.stat().st_size, digest(archive))
        for threads, memory in [(8, 0), (8, 64), (1, 0)]:
            opts = ["--threads", str(threads)]
            if memory:
                opts += ["--memory-mib", str(memory)]
            for i in range(args.rounds + 1):
                order = list(readers) if i % 2 else list(reversed(readers))
                for position, key in enumerate(order, 1):
                    with tempfile.TemporaryDirectory(dir=work) as d:
                        dest = Path(d) / "output"
                        ms, peak = timed([readers[key], "extract", archive, dest, *opts], work)
                        verify(source, dest, False)
                    writer.writerow([label, *original, *packed, threads, memory, i, position,
                                     key, ms, peak, "yes"])
                    sys.stdout.flush()
        if identity(source) != original or digest(archive) != packed[1]:
            raise ValueError("Input or archive changed during the run")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "silesia", "release", "candidate", "scratch"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--baseline", type=Path, help="Optional matched reference reader. Release still writes the archive.")
    parser.add_argument("--rounds", type=int, default=6)
    args = parser.parse_args()
    if sys.platform != "win32" or args.rounds < 2 or args.rounds % 2:
        parser.error("Use Windows and a positive even number of measured rounds")
    with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as root:
        run(args, Path(root))
