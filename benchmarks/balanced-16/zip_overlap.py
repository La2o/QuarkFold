"""Synthetic ZIP pair and standalone file for the v6 Balanced placement check."""
import argparse
import hashlib
import os
import subprocess
import tempfile
import zipfile
from pathlib import Path

MIB = 1 << 20


def generate(folder):
    folder.mkdir()
    member = hashlib.shake_256(b"QuarkFold shared ZIP member v1").digest(15 * MIB)
    # Two different prefixes shift the middle samples. The ZIPs account for
    # over half of this 98 MiB fixture, enabling the 32 MiB rolling history.
    for name, prefix, suffix, fill in (("a.zip", 7, 5, 1), ("c.zip", 4, 5, 2)):
        pad = bytes([fill]) * MIB
        with zipfile.ZipFile(folder / name, "x") as z:
            for key, data in (("prefix", pad * prefix), ("shared", member), ("suffix", pad * suffix)):
                info = zipfile.ZipInfo(key, (2025, 1, 1, 0, 0, 0))
                info.create_system = 0
                z.writestr(info, data, compress_type=zipfile.ZIP_STORED)
    # Member starts are initially 38 MiB apart. Pairing the two ZIPs still
    # leaves the standalone file 38 MiB away, outside the rolling history.
    for name, count, fill in (("b.bin", 14, 3), ("d.bin", 18, 4)):
        with (folder / name).open("xb") as f:
            pad = bytes([fill]) * MIB
            for _ in range(count):
                f.write(pad)
    (folder / "e.bin").write_bytes(member)
    for path in folder.iterdir():
        os.utime(path, (1735689600, 1735689600))


def run(root, before, after):
    if before.samefile(after):
        raise ValueError("Provide distinct baseline and candidate binaries")
    source = root / "standalone"
    generate(source)
    files = sorted(source.iterdir())
    print("Source bytes", sum(p.stat().st_size for p in files))
    for writer, exe in enumerate((before, after)):
        archive = root / f"trial-{writer}.qfold"
        subprocess.run([exe, "create", archive, *files, "--threads", "1",
                        "--preset", "balanced"], check=True, cwd=root)
        for cli in (before, after):
            with tempfile.TemporaryDirectory(dir=root) as restore:
                target = Path(restore) / "out"
                subprocess.run([cli, "extract", archive, target, "--threads", "1"],
                               check=True, cwd=root)
                if sorted(p.name for p in target.iterdir()) != [p.name for p in files]:
                    raise ValueError("Restored filenames differ")
                for p in files:
                    if p.read_bytes() != (target / p.name).read_bytes():
                        raise ValueError(f"Restored content differs for {p.name}")
        print("Candidate bytes" if writer else "Baseline bytes", archive.stat().st_size)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ["before", "after", "work"]:
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.work.resolve(strict=True)) as scratch:
        run(Path(scratch), args.before.resolve(strict=True), args.after.resolve(strict=True))
