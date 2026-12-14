"""Compare experimental Q6LAB byte streams. This does not create .qfold archives."""
import argparse
import csv
import hashlib
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
from time import perf_counter_ns

from archive_trials import peak_kib


def stage(source, target):
    """Strip system-specific metadata and sort paths before either timer starts."""
    if source.is_symlink():
        raise ValueError("Symlinks are unsupported")
    files = [source]
    if source.is_dir():
        files.extend(sorted(source.rglob("*")))
    with tarfile.open(target, "x", format=tarfile.USTAR_FORMAT) as tar:
        for path in files:
            if path.is_symlink() or not (path.is_dir() or path.is_file()):
                raise ValueError("Use only regular files and directories")
            name = path.relative_to(source.parent).as_posix()
            info = tarfile.TarInfo(name)
            if path.is_dir():
                info.type = tarfile.DIRTYPE
                info.mode = 0o755
                tar.addfile(info)
            else:
                info.size = path.stat().st_size
                info.mode = 0o644
                with path.open("rb") as f:
                    tar.addfile(info, f)


def compare(a, b):
    with a.open("rb") as first, b.open("rb") as second:
        while True:
            buf = first.read(1 << 20)
            if second.read(1 << 20) != buf:
                raise ValueError("Byte mismatch")
            if not buf:
                return


def timed(args, mode, src, dst):
    cmd = [args.lab, mode, src, dst, str(args.threads), str(args.memory_mib)]
    start = perf_counter_ns()
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as proc:
        output, _ = proc.communicate()
        ms = round((perf_counter_ns() - start) / 1e6, 4)
        if proc.returncode:
            raise subprocess.CalledProcessError(proc.returncode, cmd)
        return ms, peak_kib(proc), output.decode("ascii").strip()


def benchmark(args, dataset, writer):
    with tempfile.TemporaryDirectory(dir=args.work) as tmp:
        root = Path(tmp)
        src = root / "canonical.tar"
        stage(dataset, src)
        with src.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        methods = ["control", "adaptive"]
        # Verify and discard one warmup of each, then alternate the order.
        for trial in range(args.runs + 1):
            for position, method in enumerate(methods, 1):
                packed = root / "stream.q6lab"
                restored = root / "decoded.tar"
                enc, enc_peak, stats = timed(args, method, src, packed)
                dec, dec_peak, _ = timed(args, "decode", packed, restored)
                compare(src, restored)
                counts = [int(n) for n in stats.split(",")]
                if len(counts) != 8 or sum(counts) == 0:
                    raise ValueError("Missing block counters")
                if trial:
                    writer.writerow([dataset.name, src.stat().st_size, digest, method, trial,
                                     position, args.threads, args.memory_mib, packed.stat().st_size,
                                     enc, dec, enc_peak, dec_peak, *counts, "yes"])
                    sys.stdout.flush()
                restored.unlink()
                packed.unlink()
            methods.reverse()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lab", type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--memory-mib", type=int, default=256)
    parser.add_argument("--work", type=Path, help="parent directory for temporary files")
    args = parser.parse_args()
    if args.runs < 1 or not 1 <= args.threads <= 8 or not 64 <= args.memory_mib <= 1024:
        parser.error("Use positive runs, 1 to 8 threads and 64 to 1024 MiB")
    if len({p.name for p in args.inputs}) != len(args.inputs):
        parser.error("Use distinct dataset names")
    args.lab = args.lab.resolve()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset tar_bytes tar_sha256 mode run position threads memory_mib "
                     "packed_bytes encode_ms decode_ms encode_peak_kib decode_peak_kib "
                     "raw zstd shared repeat page branch delta16 xor32 verified").split())
    for source in args.inputs:
        benchmark(args, source.absolute(), writer)


if __name__ == "__main__":
    main()
