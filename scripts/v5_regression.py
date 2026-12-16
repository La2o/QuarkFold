"""Paired v5 and v6 regressions. Compare only runs on the same machine."""
import argparse
import csv
from pathlib import Path
import random
import subprocess as sp
import sys
import tempfile
from statistics import median

from archive_trials import identity, timed, verify
import extended_benchmark
import project_versions

MODES = {
    "reference": [],
    "v6": [],
    "thorough": ["--thorough"],
    "budget64": ["--memory-mib", "64"],
    "tar.zst": [],
}


def run(args, root):
    extended_benchmark.generate(root, None)
    project_versions.generate(root / "versions")
    sources = [root / name for name in ("versions", "shifted", "duplicate_zips", "noise", "telemetry")]
    sources.extend(p.resolve() for p in args.inputs)
    if len({p.name for p in sources}) != len(sources):
        raise ValueError("Use distinct input names")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset input_bytes input_sha256 mode pass position archive_bytes "
                     "create_ms extract_ms create_peak_kib extract_peak_kib verified").split())
    for source in sources:
        size, digest = identity(source)
        modes = list(MODES)
        random.Random(source.name).shuffle(modes)
        sizes = {m: [] for m in modes}
        times = {m: [] for m in modes}
        for i in range(len(modes)):
            for j, mode in enumerate(modes):
                cli = args.reference if mode == "reference" else args.candidate
                opts = ["--threads", str(args.threads), "--preset", "balanced"]
                with tempfile.TemporaryDirectory(dir=root) as folder:
                    arc = Path(folder) / ("out.tar.zst" if mode == "tar.zst" else "out.qfold")
                    dest = Path(folder) / "restored"
                    ms, mem = timed([cli, "create", arc, source.name, *opts, *MODES[mode]], source.parent)
                    if mode != "tar.zst":
                        version = 5 if mode == "reference" else 6
                        with arc.open("rb") as stream:
                            if stream.read(8) != b"QFAR\r\n\x1a" + bytes([version]):
                                raise ValueError(f"Expected QFold v{version} for {mode}")
                    read_opts = MODES[mode] if mode == "budget64" else []
                    sp.run([cli, "test", arc, *opts, *read_opts], check=True, stdout=sp.DEVNULL)
                    dec, ram = timed([cli, "extract", arc, dest, *opts, *read_opts], source.parent)
                    verify(source, dest, False)
                    # Only the pinned 0.3.0 writer creates v5. Restore its output
                    # with today's reader to check backward compatibility.
                    if i == 0 and mode == "reference":
                        reader = args.candidate
                        other = Path(folder) / "cross"
                        sp.run([reader, "extract", arc, other], check=True, stdout=sp.DEVNULL)
                        verify(source, other, False)
                    packed = arc.stat().st_size
                    sizes[mode].append(packed)
                    times[mode].append(ms)
                    writer.writerow([source.name, size, digest, mode, i+1, j+1, packed, ms, dec, mem, ram, "yes"])
                    sys.stdout.flush()
            modes = modes[1:] + modes[:1]
        if identity(source) != (size, digest):
            raise ValueError(f"Input changed: {source.name}")
        base, current = median(times["reference"]), median(times["v6"])
        delta = median(sizes["v6"]) - median(sizes["reference"])
        print(f"{source.name} | {base:.2f} -> {current:.2f} ms | {delta:+,} bytes", file=sys.stderr)
        if current > base * 1.2 and current - base > 5:
            print(f"::warning::Check create time regression on {source.name}", file=sys.stderr)
        if delta > max(4096, median(sizes["reference"]) * 0.01):
            print(f"::warning::Check size regression on {source.name}", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("inputs", type=Path, nargs="*")
    parser.add_argument("--threads", type=int, default=8, choices=range(1, 65))
    parser.add_argument("--work", type=Path)
    args = parser.parse_args()
    args.reference = args.reference.resolve(strict=True)
    args.candidate = args.candidate.resolve(strict=True)
    if args.reference.samefile(args.candidate):
        parser.error("Provide separate reference and candidate binaries")
    with tempfile.TemporaryDirectory(dir=args.work) as tmp:
        run(args, Path(tmp).resolve())
