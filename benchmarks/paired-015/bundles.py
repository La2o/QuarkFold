"""A synthetic v6 multi-pair ZIP test, intentionally separate from real backups."""
import argparse
import os
import random
import subprocess
import tempfile
import zipfile
from pathlib import Path

MIB = 1 << 20


def generate(folder):
    folder.mkdir()
    for i, seed in enumerate((131, 277)):
        member = random.Random(seed).randbytes(15 * MIB)
        for j, size in ((i, 7), (i + 2, 5)):
            fill = bytes((j + 1,)) * MIB
            name = "abcd"[j] + ".zip"
            with zipfile.ZipFile(folder / name, "x") as z:
                for key, data in (("prefix", fill * size), ("shared", member), ("suffix", fill * 9)):
                    z.writestr(zipfile.ZipInfo(key), data)
    for path in folder.iterdir():
        os.utime(path, (1735689600, 1735689600))


def run(root, before, after):
    source = root / "bundles"
    generate(source)
    files = sorted(source.iterdir())
    print("Source bytes", sum(p.stat().st_size for p in files))
    for writer, exe in enumerate((before, after)):
        archive = root / f"trial-{writer}.qfold"
        subprocess.run([exe, "create", archive, *files, "--threads", "1",
                        "--preset", "balanced"], check=True, cwd=root)
        for reader, cli in enumerate((before, after)):
            target = root / f"restored-{writer}-{reader}"
            subprocess.run([cli, "extract", archive, target, "--threads", "1"],
                           check=True, cwd=root)
            if sorted(p.name for p in target.iterdir()) != [p.name for p in files]:
                raise ValueError("Restored filenames differ")
            for p in files:
                if p.read_bytes() != (target / p.name).read_bytes():
                    raise ValueError("Restored content differs")
        print("Candidate bytes" if writer else "Baseline bytes", archive.stat().st_size)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ["before", "after", "work"]:
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.work.resolve(strict=True)) as scratch:
        run(Path(scratch), args.before.resolve(strict=True), args.after.resolve(strict=True))
