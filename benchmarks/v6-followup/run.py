"""Additional Windows follow-up suites. Run from the repository root."""
import argparse
import csv
from pathlib import Path
import random
import struct
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import FIELDS, identity, timed, trial, verify


def frames(path):
    count = ppmd = 0
    with path.open("rb") as f:
        if f.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError("Expected a v6 archive")
        while (tag := f.read(1)) != b"\xff":
            size, length, _ = struct.unpack("<III", f.read(12))
            count += 1
            if tag[0] & 127 == 10:
                ppmd += size
            f.seek(length, 1)
    return count, ppmd


def models(cli, src, root, writer):
    info = {}
    for threads in [1, 8]:
        arc = root / f"{threads}.qfold"
        timed([cli, "create", arc, src.name, "--preset", "small",
               "--threads", str(threads)], src.parent)
        info[threads] = (arc, arc.stat().st_size, *frames(arc))
    for i in range(5):
        for threads in ([1, 8] if i % 2 else [8, 1]):
            arc, size, count, ppmd = info[threads]
            with tempfile.TemporaryDirectory(dir=root) as d:
                out = Path(d) / "restore"
                ms, peak = timed([cli, "extract", arc, out, "--threads", "8"], root)
                verify(src, out, False)
                if i:
                    writer.writerow([src.name, src.stat().st_size, threads,
                                     2 if threads == 1 else 4, size, count, ppmd,
                                     i, ms, peak, "yes"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=["models", "formats"])
    parser.add_argument("cli", type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    for key in ("7za", "rar", "tar", "xz", "zstd"):
        parser.add_argument("--" + key, type=Path)
    args = parser.parse_args()
    tools = {key: value.resolve(strict=True) for key, value in vars(args).items()
             if isinstance(value, Path)}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS if args.suite == "formats" else
                    "input bytes writer_threads frame_cap_mib archive_bytes frames ppmd_bytes run restore_ms peak_kib verified".split())
    for src in args.inputs:
        src = src.resolve(strict=True)
        if tools["work"].is_relative_to(src):
            parser.error("Separate test and input directories")
        size, sha = identity(src)
        if args.suite == "models":
            with tempfile.TemporaryDirectory(dir=tools["work"]) as folder:
                models(tools["cli"], src, Path(folder), writer)
        else:
            methods = ["qfold/fast", "qfold/balanced", "qfold/small", "7za/5",
                       "7za/9", "rar/3", "rar/5", "zstd/3", "xz/9e"]
            random.Random(src.name).shuffle(methods)
            for i in range(4):
                for j, method in enumerate(methods, 1):
                    with tempfile.TemporaryDirectory(dir=tools["work"]) as temp:
                        packed, times, peaks = trial(tools, src, method, Path(temp))
                    if i:
                        writer.writerow([src.name, size, sha, method, i, j,
                                         packed, *times, *peaks, "yes"])
                        sys.stdout.flush()
                methods = methods[3:] + methods[:3]
        if identity(src) != (size, sha):
            raise ValueError("Input changed")


if __name__ == "__main__":
    main()
