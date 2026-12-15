"""Interrupt and restart a large synthetic backup inside a private temporary directory."""
import argparse
import csv
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

from archive_trials import timed, verify


def generate(source, gib):
    source.mkdir()
    (source / "manifest.txt").write_bytes(b"synthetic restart test")
    for i in range(gib):
        with (source / f"part-{i:03d}.bin").open("xb") as f:
            for j in range(256):
                # Distinct 4 MiB blocks, regular text and a changing binary region.
                key = f"station={i:04} series={j:04} wind=052 rain=001".encode()
                record = key.ljust(64, b" ")
                f.write(record * (60 << 10))
                f.write(hashlib.shake_256(key).digest(256 << 10))


def interrupt(cmd, directory):
    with subprocess.Popen(cmd, cwd=directory, stdout=subprocess.DEVNULL) as child:
        try:
            deadline = time.monotonic() + 180
            while time.monotonic() < deadline:
                if child.poll() is not None:
                    raise RuntimeError("First creation exited before interruption")
                if len(list((directory / "frames").glob("*.qfc"))) >= 16:
                    child.kill()
                    child.wait()
                    break
                time.sleep(0.025)
            else:
                raise TimeoutError("No checkpoints available")
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
    if (directory / "data.qfold").exists():
        raise RuntimeError("Interrupted writer published an archive")
    if (directory / ".qfold-other").read_bytes() != b"unrelated":
        raise RuntimeError("Another job's file changed")
    residue = [p for p in directory.rglob("*") if p.is_file()
               and p.name != ".qfold-other" and p.name.startswith((".qfold-", ".tmp"))]
    return len(residue)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    parser.add_argument("--gib", type=int, default=1)
    args = parser.parse_args()
    if not 1 <= args.gib <= 100:
        parser.error("Choose 1 to 100 GiB")
    if shutil.disk_usage(args.work).free < ((5 * args.gib + 4) << 30):
        parser.error("Insufficient space for inputs, checkpoints, staging and restore")
    exe = args.cli.resolve(strict=True)
    with tempfile.TemporaryDirectory(dir=args.work.resolve()) as tmp:
        root = Path(tmp)
        source = root / "source"
        generate(source, args.gib)
        print("Generated inputs", file=sys.stderr, flush=True)
        limits = ["--threads", "8", "--memory-mib", "256"]
        cmd = [exe, "create", "data.qfold", "source", "--resume", "frames", *limits]
        (root / ".qfold-other").write_bytes(b"unrelated")
        leftover = interrupt(cmd, root)
        print("Interrupted writer before publication", file=sys.stderr, flush=True)
        with (root / "restart.log").open("wb") as log:
            start = time.monotonic()
            with subprocess.Popen(cmd, cwd=root, stdout=log, stderr=log) as process:
                if process.wait():
                    raise RuntimeError("Restart failed")
            elapsed = round((time.monotonic() - start) * 1000, 3)
        reused = re.search(rb"Reused ([0-9]+) bytes", (root / "restart.log").read_bytes())
        if not reused or int(reused[1]) == 0:
            raise RuntimeError("Expected independent checkpoint reuse")
        print("Restarted and reused frames", file=sys.stderr, flush=True)
        restore, memory = timed([exe, "extract", "data.qfold", "out", *limits], root)
        verify(source, root / "out", False)
        writer = csv.writer(sys.stdout, lineterminator="\n")
        writer.writerow("source_bytes files reused_bytes archive_bytes retry_ms restore_ms restore_peak_kib abandoned_stages verified".split())
        writer.writerow([sum(f.stat().st_size for f in source.iterdir()), args.gib + 1,
                         int(reused[1]), (root / "data.qfold").stat().st_size,
                         elapsed, restore, memory, leftover, "byte comparison"])


if __name__ == "__main__":
    main()
