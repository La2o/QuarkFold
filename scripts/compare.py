"""Run from the repo root with Python 3.10+ and paths to quarkfold and 7za."""
import argparse
import hashlib
import random
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("quarkfold", type=Path)
parser.add_argument("seven", type=Path)
parser.add_argument("--runs", type=int, default=3)
args = parser.parse_args()
quarkfold, seven = args.quarkfold.resolve(), args.seven.resolve()


def run(*cmd):
    start = time.perf_counter()
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
    return time.perf_counter() - start


def digest(folder):
    return {p.relative_to(folder): hashlib.sha256(p.read_bytes()).digest()
            for p in folder.rglob("*") if p.is_file()}


def compare(folder):
    expected = digest(folder)
    print(folder.name, sum(p.stat().st_size for p in folder.iterdir()), "bytes", flush=True)
    methods = {
        "QuarkFold QFOLD": ("qfold", [quarkfold, "create"]),
        "QuarkFold ZIP": ("zip", [quarkfold, "create"]),
        "7-Zip ZIP": ("zip", [seven, "a", "-tzip"]),
        "QuarkFold TAR.ZST": ("tar.zst", [quarkfold, "create"]),
        "7-Zip 7Z": ("7z", [seven, "a", "-t7z"]),
    }
    results = {key: [] for key in methods}
    for i in range(args.runs + 1):
        for key, (ext, cmd) in list(methods.items())[::1 if i % 2 == 0 else -1]:
            out = folder.parent / ("sample." + ext)
            duration = run(*cmd, out, folder)
            if i == 0:
                unpack = folder.parent / ("unpack-" + folder.name + key)
                run(quarkfold, "extract", out, unpack)
                if digest(unpack / folder.name) != expected:
                    raise ValueError("content mismatch " + key)
                if ext in ("7z", "zip"):
                    run(seven, "t", out)
            else:
                results[key].append((duration, out.stat().st_size))
            out.unlink()
    for key, values in results.items():
        print(f"{key:14} {statistics.median(v[0] for v in values):.3f} s  {values[-1][1]:,} bytes", flush=True)


with tempfile.TemporaryDirectory() as temp:
    for name in ["logs", "mixed"]:
        folder = Path(temp) / name
        folder.mkdir()
        rng = random.Random(42)
        for i in range(8):
            if name == "mixed" and i >= 4:
                data = rng.randbytes(4 << 20)
            else:
                data = b"".join(
                    f"event={k:08} id={rng.randrange(10000):04} action=read result=success duration={rng.randrange(100)}ms\n".encode()
                    for k in range(70000))[:4 << 20]
            (folder / f"{i}.bin").write_bytes(data)
        compare(folder)
