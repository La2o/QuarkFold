"""Run the public-corpus Zstd block splitting microbenchmark (Linux, one CPU)."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
CORPORA = {
    "canterbury": (2810784, "39ea500140ee00502ea13d09a904e96ecaccab175b749350976cce69cd24625c"),
    "silesia": (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825"),
}
HEADER = ("corpus frame raw_bytes round position mode packed_bytes encode_ns decode_ns "
          "encode_cpu_ns decode_cpu_ns cctx_bytes dctx_bytes verified").split()


def load(source):
    expected_bytes, digest = CORPORA[source.name]
    names = sorted(p for p in source.rglob("*") if p.is_file())
    data = bytearray()
    identity = hashlib.sha256()
    for path in names:
        if path.is_symlink() or len(data) + path.stat().st_size > expected_bytes:
            raise ValueError("Expected an unpacked reference corpus")
        chunk = path.read_bytes()
        identity.update(path.relative_to(source.parent).as_posix().encode() + b"\0")
        identity.update(hashlib.sha256(chunk).digest())
        data.extend(chunk)
    if len(data) != expected_bytes or identity.hexdigest() != digest:
        raise ValueError(f"Unexpected input for {source.name}")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--include", type=Path, required=True, help="zstd/lib from the locked zstd-sys")
    p.add_argument("--lib", type=Path, required=True, help="Matching release libzstd.a")
    p.add_argument("--input", type=Path, required=True, help="Parent of canterbury/ and silesia/")
    p.add_argument("--csv", type=Path, required=True)
    args = p.parse_args()
    if len(os.sched_getaffinity(0)) != 1:
        p.error("Pin one CPU with taskset")
    if args.lib.name != "libzstd.a" or not (args.include / "zstd.h").is_file():
        p.error("Use the locked static library and matching headers")
    rows = []
    with tempfile.TemporaryDirectory() as scratch:
        exe = Path(scratch) / "split"
        subprocess.run(["cc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-O3", "-I",
                        args.include, HERE / "split.c", args.lib, "-pthread", "-o", exe], check=True)
        for name in CORPORA:
            data = load(args.input / name)
            run = subprocess.run([exe], input=data, stdout=subprocess.PIPE, check=True)
            rows.extend([name, *r] for r in csv.reader(run.stdout.decode("ascii").splitlines()))
            print(f"Verified {name}: {len(data):,} input bytes", flush=True)
    with args.csv.open("x", newline="", encoding="utf8") as out:
        w = csv.writer(out, lineterminator="\n")
        w.writerow(HEADER)
        w.writerows(rows)


if __name__ == "__main__":
    main()
