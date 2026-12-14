"""Reproducible .qfold vs .tar.zst trial. Run with Python 3.10+ and a release CLI."""
import argparse
import random
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


def run(*cmd):
    start = time.perf_counter()
    subprocess.run([args.quarkfold, *cmd], check=True, stdout=subprocess.DEVNULL)
    return time.perf_counter() - start


def count_blocks(path):
    counts = [0, 0, 0, 0, 0]
    with path.open("rb") as f:
        if f.read(8) not in (b"QFAR\r\n\x1a\x01", b"QFAR\r\n\x1a\x02", b"QFAR\r\n\x1a\x05"):
            raise ValueError("Expected QF v1, v2 or v5")
        while (kind := f.read(1)) != b"\xff":
            counts[kind[0]] += 1
            header = f.read(12)
            f.seek(int.from_bytes(header[4:8], "little"), 1)
    return counts


def compare(name, data):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        source = root / name
        source.write_bytes(data)
        print(f"{name} / {len(data):,} bytes")
        outputs = [root / "test.qfold", root / "test.tar.zst"]
        timings = {path: [] for path in outputs}
        for i in range(6):
            for path in outputs:
                seconds = run("create", path, source)
                if i:
                    timings[path].append(seconds)
                if i == 0:
                    run("test", path)
                    restored = root / ("restored" + path.suffix)
                    run("extract", path, restored)
                    if (restored / name).read_bytes() != data:
                        raise ValueError("Round trip failed")
                    if path.suffix == ".qfold":
                        print("  blocks [raw, rows, zstd, delta16, shuffle]", count_blocks(path))
                if i < 5:
                    path.unlink()
            outputs.reverse()
        for path, times in timings.items():
            print(f"  {path.name:14} {path.stat().st_size:11,} bytes  "
                  f"{1000 * statistics.median(times):6.1f} ms")


def samples():
    rng = random.Random(112)
    yield ("sensor.csv", b"".join(
        f"{i:09},{x},{x + 600 + (i % 3)},{i * 50}\n".encode()
        for i in range(250000) for x in [rng.randrange(10000000, 99999000)]))
    yield ("events.log", b"".join(
        f"event={i:08} id={rng.randrange(10000):04} action=read result=success duration={rng.randrange(100)}ms\n".encode()
        for i in range(125000)))
    yield ("repeated.txt", b"sample repeated line\n" * 400000)
    yield ("noise.bin", rng.randbytes(8 << 20))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("quarkfold", type=Path)
    args = parser.parse_args()
    for name, data in samples():
        compare(name, data)
