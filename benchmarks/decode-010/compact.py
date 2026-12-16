"""Time two native v7 readers on freshly created, locally trusted Silesia archives."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import FIELDS, TRUST, PARALLEL_SINGLE, digest, frames, identity, rotate

SILESIA = (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825")


def prepare(a, src):
    archive = a.work / (src.name + ".q7lab")
    result = subprocess.run([a.lab, "compact", src, archive], check=True,
                            stdout=subprocess.PIPE, text=True)
    keys = [s[6:] for s in result.stdout.splitlines() if s.startswith("trust=")]
    size, sha = src.stat().st_size, digest(src)
    blocks = frames(archive, size, sha, 8, keys)
    paths = {"compact": archive, "previous": archive,
             "v6-fast": archive.with_suffix(".qfold"), "7z": archive.with_suffix(".7z")}
    subprocess.run([a.cli, "create", paths["v6-fast"], src.name, "--preset", "fast",
                    "--threads", "8"], cwd=src.parent, check=True, stdout=subprocess.DEVNULL)
    subprocess.run([a.seven, "a", "-t7z", "-mx=9", "-m0=lzma2", "-mmt=1",
                    paths["7z"], src.name], cwd=src.parent, check=True, stdout=subprocess.DEVNULL)
    return src, size, sha, paths, keys, blocks, {p: digest(p) for p in set(paths.values())}


def run(a):
    os.environ.pop(TRUST, None)
    if identity(a.silesia) != SILESIA or a.lab.samefile(a.previous_lab):
        raise ValueError("Expected pinned Silesia inputs and distinct lab binaries")
    files = sorted(a.silesia.iterdir(), key=lambda p: -p.stat().st_size)
    with ThreadPoolExecutor(a.jobs) as pool:
        prepared = list(pool.map(lambda src: prepare(a, src), files))
    if not any(row[4] for row in prepared):
        raise ValueError("Expected native frames from the local encoder")
    with a.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(FIELDS)
        for src, size, sha, paths, keys, blocks, hashes in prepared:
            print(src.name, flush=True)
            fingerprints = dict.fromkeys(("previous", "compact"), ",".join(keys))
            records = dict.fromkeys(fingerprints, blocks)
            for methods in (tuple(PARALLEL_SINGLE.values()), tuple(PARALLEL_SINGLE)):
                if any(digest(p) != checksum for p, checksum in hashes.items()):
                    raise ValueError("Archive changed before timing")
                rotate(a, src, paths, fingerprints, records, "full", src.name, size, sha,
                       methods, PARALLEL_SINGLE, writer, out)
            if digest(src) != sha or any(digest(p) != h for p, h in hashes.items()):
                raise ValueError("Input changed during the comparison")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("lab", "previous-lab", "cli", "seven", "silesia", "csv"):
        parser.add_argument("--" + key, type=lambda p: Path(p).resolve(), required=True)
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=3,
                        help="Concurrent preparations only. Timed restores never overlap.")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.csv.parent) as tmp:
        args.work = Path(tmp)
        run(args)
