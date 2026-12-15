"""Compare a released CLI with the 0.6.0 writer on identical inputs."""
import argparse
import csv
import hashlib
from pathlib import Path
import shutil
import sys
import sysconfig
import tempfile

from archive_trials import identity, timed, verify


def examples(root):
    # Hold out independent standard library packages from codec development.
    stdlib = Path(sysconfig.get_path("stdlib"))
    dest = root / "python-source"
    for package in ("asyncio", "xml", "json", "email"):
        for item in sorted((stdlib / package).rglob("*.py")):
            copy = dest / item.relative_to(stdlib)
            copy.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(item, copy)
    if not dest.is_dir():
        raise RuntimeError("Need Python standard library sources")
    yield dest
    numeric = root / "linear-rows"
    numeric.mkdir()
    with (numeric / "data.csv").open("wb") as f:
        for i in range(120_000):
            f.write(f"time={i+1000000:010},sensor={i*37:08}\n".encode())
    yield numeric


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("release", type=Path)
    p.add_argument("current", type=Path)
    p.add_argument("inputs", nargs="*", type=Path)
    p.add_argument("--work", type=Path, default=Path("artifacts"))
    p.add_argument("--large-mib", type=int, default=256)
    p.add_argument("--runs", type=int, default=4)
    args = p.parse_args()
    if args.runs < 2 or args.runs % 2 or not 8 <= args.large_mib <= 1024:
        p.error("Use an even run count >=2 and 8–1024 MiB")
    tools = [(name, path.resolve(strict=True)) for name, path in
             (("release", args.release), ("current", args.current))]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("dataset input_bytes sha256 preset build iteration position archive_bytes create_ms extract_ms create_peak_kib extract_peak_kib verified".split())
    with tempfile.TemporaryDirectory(dir=args.work.resolve()) as temp:
        root = Path(temp)
        mixed = root / "mixed"
        mixed.mkdir()
        (mixed / "a.txt").write_text("Short header before large file", encoding="ascii")
        with (mixed / "b.bin").open("wb") as f:
            for i in range(args.large_mib):
                f.write(hashlib.shake_256(i.to_bytes(4, "little")).digest(1 << 20)
                        if i % 4 == 0 else bytes(1 << 20))
        for src in [*examples(root), *(item.resolve(strict=True) for item in args.inputs), mixed]:
            if root.is_relative_to(src):
                p.error("Keep temporary files outside the inputs")
            size, digest = identity(src)
            for preset in (["balanced"] if src == mixed else ["balanced", "small"]):
                for i in range(args.runs + 1):
                    for pos, (name, cli) in enumerate(tools[::1 if i % 2 else -1], 1):
                        with tempfile.TemporaryDirectory(dir=root) as d:
                            arc, out = Path(d) / "data.qfold", Path(d) / "out"
                            enc, ep = timed([cli, "create", arc, src.name,
                                             "--preset", preset, "--threads", "8"], src.parent)
                            dec, dp = timed([cli, "extract", arc, out, "--threads", "8"], src.parent)
                            verify(src, out, False)
                            if i:
                                writer.writerow([src.name, size, digest, preset, name, i, pos,
                                                 arc.stat().st_size, enc, dec, ep, dp, "yes"])
                                sys.stdout.flush()
            if (size, digest) != identity(src):
                raise ValueError("Source changed during test")


if __name__ == "__main__":
    main()
