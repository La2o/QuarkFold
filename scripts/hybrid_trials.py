"""Compare indexed v5 with the opt-in hybrid, on original paths and identical TAR bytes."""
import argparse
import csv
from itertools import permutations
from pathlib import Path
import statistics
import sys
import tempfile

from archive_trials import identity, timed, verify
from v6_lab import compare, stage


def trial(cli, suffix, source, work, limits):
    with tempfile.TemporaryDirectory(dir=work) as folder:
        base = Path(folder)
        archive = base / ("archive." + suffix)
        restored = base / "restore"
        if suffix == "stream":
            params = [limits[1], limits[3]]
            enc, peak = timed([cli, "adaptive", source, archive, *params], base)
            with archive.open("rb") as stream:
                if stream.read(8) != b"Q6LAB\r\n\x01":
                    raise ValueError("Unexpected lab stream")
            dec, read_peak = timed([cli, "decode", archive, restored, *params], base)
            compare(source, restored)
            return archive.stat().st_size, enc, dec, peak, read_peak
        enc, peak = timed([cli, "create", archive, source, "--preset", "balanced", *limits], base)
        with archive.open("rb") as stream:
            expected = b"Q6LAB\r\n\x02" if suffix == "q6lab" else b"QFAR\r\n\x1a\x05"
            if stream.read(8) != expected:
                raise ValueError("Unexpected archive version")
        dec, read_peak = timed([cli, "extract", archive, restored, *limits], base)
        verify(source, restored, False)
        return archive.stat().st_size, enc, dec, peak, read_peak


def benchmark(args, item, layout, writer):
    with tempfile.TemporaryDirectory(dir=args.work) as folder:
        source = item
        if layout == "tar":
            source = Path(folder) / "canonical.tar"
            stage(item, source)
        size, digest = identity(source)
        methods = [(args.baseline, "qfold"), (args.hybrid, "q6lab")]
        if layout == "tar" and args.stream:
            methods.append((args.stream, "stream"))
        orders = list(permutations(methods))
        results = {name: [] for _, name in methods}
        limits = ["--threads", str(args.threads), "--memory-mib", str(args.memory_mib)]
        for i in range(args.runs + 1):
            for pos, (cli, suffix) in enumerate(orders[i % len(orders)], 1):
                row = trial(cli, suffix, source, folder, limits)
                if i:
                    writer.writerow([item.name, layout, size, digest, suffix, i, pos,
                                     args.threads, args.memory_mib, *row, "yes"])
                    results[suffix].append(row[:3])
                    sys.stdout.flush()
        if (size, digest) != identity(source):
            raise ValueError("Input changed during test")
        medians = {name: [round(statistics.median(x), 3) for x in zip(*r)]
                   for name, r in results.items()}
        print(item.name, layout, medians, file=sys.stderr, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("hybrid", type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--stream", type=Path, help="Also run the original Q6LAB on TAR")
    parser.add_argument("--layout", choices=["tar", "native", "both"], default="both")
    parser.add_argument("--runs", type=int, default=6)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--memory-mib", type=int, default=256)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    args = parser.parse_args()
    if args.runs < 1 or len({p.name for p in args.inputs}) != len(args.inputs):
        parser.error("Use positive runs and unique dataset names")
    if args.stream:
        args.stream = args.stream.resolve(strict=True)
    args.baseline = args.baseline.resolve(strict=True)
    args.hybrid = args.hybrid.resolve(strict=True)
    args.work = args.work.resolve(strict=True)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("input layout input_bytes input_sha256 method pass position threads "
                     "memory_mib archive_bytes create_ms extract_ms create_peak_kib "
                     "extract_peak_kib verified").split())
    for path in args.inputs:
        item = path.resolve(strict=True)
        if args.work.is_relative_to(item):
            parser.error("Choose a work directory outside the input")
        for layout in (["native", "tar"] if args.layout == "both" else [args.layout]):
            benchmark(args, item, layout, writer)


if __name__ == "__main__":
    main()
