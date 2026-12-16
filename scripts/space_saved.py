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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "7za", "rar", "data"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = vars(parser.parse_args())
    data = args.pop("data").resolve()
    tools = {k: v.resolve(strict=True) for k, v in args.items()}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    with tempfile.TemporaryDirectory(dir=data) as td:
        tmp = Path(td)
        extended_benchmark.generate(tmp, data / "extended/large.tar.gz")
        project_versions.generate(tmp / "versions")
        src = data / "calgary.tar.gz"
        if (
            extended_benchmark.digest(src)
            != "e109eebdc19c5cee533c58bd6a49a4be3a77cc52f84ba234a089148a4f2093b7"
        ):
            raise ValueError("Calgary checksum")
        with tarfile.open(src, "r:gz") as t:
            t.extractall(tmp / "calgary", filter="data")
        for label in DATASETS:
            folder = (data if label in ("silesia", "canterbury") else tmp) / label
            size, h = identity(folder)
            methods = METHODS.copy()
            random.Random("070-savings-" + label).shuffle(methods)
            for run in range(4):
                for pos, method in enumerate(methods, 1):
                    print(label, run, pos, method, file=sys.stderr, flush=True)
                    with tempfile.TemporaryDirectory(dir=tmp) as work:
                        packed, times, peaks = trial(tools, folder, method, Path(work))
                    writer.writerow(
                        [label, size, h, method, run, pos, packed, *times, *peaks, "yes"]
                    )
                    sys.stdout.flush()
                methods = methods[5:] + methods[:5]
            if (size, h) != identity(folder):
                raise ValueError("Changed dataset " + label)


if __name__ == "__main__":
    main()
