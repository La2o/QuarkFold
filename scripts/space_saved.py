"""Fresh-process creation rates. See benchmarks/efficiency/README.md."""

import argparse
import csv
import random
import sys
import tarfile
import tempfile
from pathlib import Path
from archive_trials import FIELDS, identity, trial
import extended_benchmark
import project_versions

FORMATS = (
    "qfold tar.zst tar.lz4 tar.sz tar.gz tar.br tar.bz2 tar.xz tar.lzma tar.lz tar zip 7z".split()
)
METHODS = [f"{name}/balanced" for name in FORMATS] + ["7za/5", "rar/3"]
DATASETS = ("canterbury", "calgary", "large", "silesia", "versions", "noise")


# Small comparison for routine development. Retain the full suite above
# for broader claims. The synthetic workloads isolate two different codecs.
QUICK_DATASETS = ("canterbury", "calgary", "telemetry", "shifted")
QUICK_METHODS = [
    "baseline/balanced", "qfold/balanced", "qfold/small", "tar.zst/balanced",
    "tar.lz4/balanced", "7za/5", "7za/ppmd", "rar/3",
]


SIZE_DATASETS = ("canterbury", "calgary", "large", "silesia", "telemetry", "shifted", "noise")
SIZE_METHODS = ["qfold/small", "7za/9", "7za/ppmd9", "rar/5", "tar.xz/small"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "7za", "rar", "data"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument(
        "--scratch", type=Path,
        help="Existing directory for generated data, archives and restores. Use a RAM disk for large trials."
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--size-check", action="store_true",
        help="Compare high-compression settings once, reporting only verified sizes"
    )
    mode.add_argument(
        "--compare-v6", type=Path, metavar="PREVIOUS_CLI",
        help="Run the short comparison and require byte-identical Balanced archives"
    )
    args = vars(parser.parse_args())
    sizes = args.pop("size_check")
    previous = args.pop("compare_v6")
    if previous:
        previous = previous.resolve(strict=True)
    data = args.pop("data").resolve()
    scratch = (args.pop("scratch") or data).resolve(strict=True)
    tools = {k: v.resolve(strict=True) for k, v in args.items()}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    if sizes:
        writer.writerow(["dataset", "input_bytes", "input_sha256", "method", "packed_bytes", "verified"])
        datasets, modes = SIZE_DATASETS, SIZE_METHODS
    else:
        writer.writerow(FIELDS + (["balanced_sha256"] if previous else []))
        datasets, modes = (QUICK_DATASETS, QUICK_METHODS) if previous else (DATASETS, METHODS)
    with tempfile.TemporaryDirectory(dir=scratch) as td:
        tmp = Path(td)
        extended_benchmark.generate(tmp, None if previous else data / "extended/large.tar.gz")
        if not previous and not sizes:
            project_versions.generate(tmp / "versions")
        src = data / "calgary.tar.gz"
        if (
            extended_benchmark.digest(src)
            != "e109eebdc19c5cee533c58bd6a49a4be3a77cc52f84ba234a089148a4f2093b7"
        ):
            raise ValueError("Calgary checksum")
        with tarfile.open(src, "r:gz") as t:
            t.extractall(tmp / "calgary", filter="data")
        for label in datasets:
            folder = (data if label in ("silesia", "canterbury") else tmp) / label
            size, h = identity(folder)
            methods = modes.copy()
            expected = None
            random.Random("070-savings-" + label).shuffle(methods)
            for run in range(1 if sizes else 4):
                for pos, method in enumerate(methods, 1):
                    print(label, run, pos, method, file=sys.stderr, flush=True)
                    with tempfile.TemporaryDirectory(dir=tmp) as work:
                        baseline = method == "baseline/balanced"
                        packed, times, peaks = trial(
                            dict(tools, cli=previous) if baseline else tools, folder,
                            "qfold/balanced" if baseline else method, Path(work)
                        )
                        digest = ""
                        if previous and (baseline or method == "qfold/balanced"):
                            digest = extended_benchmark.digest(Path(work) / "archive.qfold")
                            if expected is not None and digest != expected:
                                raise ValueError("Balanced output changed on " + label)
                            expected = digest
                    if sizes:
                        writer.writerow([label, size, h, method, packed, "yes"])
                    else:
                        writer.writerow(
                            [label, size, h, method, run, pos, packed, *times, *peaks, "yes"]
                            + ([digest] if previous else [])
                        )
                    sys.stdout.flush()
                methods = methods[5:] + methods[:5]
            if (size, h) != identity(folder):
                raise ValueError("Changed dataset " + label)


if __name__ == "__main__":
    main()
