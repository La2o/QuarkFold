"""Count rank and run decisions on locally encoded QLFC-3 frames. Windows x64 only."""
import argparse
import csv
import ctypes as C
import hashlib
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-qlfc"))
from entropy import CACHE, streams


def reference():
    expected = {}
    with (HERE.parent / "v7-interleave" / "entropy.csv").open(newline="") as f:
        for row in csv.DictReader(f):
            if row["method"] == "previous" and row["round"] == "0":
                expected[row["input"], int(row["frame"])] = int(row["bytes"]), row["decoded_sha256"]
    if len(expected) != 17:
        raise ValueError("missing reference frames")
    return expected


def collect(work, library, cache, dest):
    expected = reference()
    dll = work.resolve(strict=True) / "counters.dll"
    subprocess.run(["link", "/nologo", "/MACHINE:X64", "/DLL", "/OUT:" + str(dll),
                    "/EXPORT:bsc_init", "/EXPORT:bsc_coder_decompress", "/EXPORT:qf_take_bins",
                    library.resolve(strict=True), "advapi32.lib"], cwd=work, check=True)
    lib = C.CDLL(str(dll))
    if lib.bsc_init(1):
        raise ValueError("libbsc initialization failed")
    lib.bsc_coder_decompress.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int)
    lib.qf_take_bins.argtypes = (C.POINTER(C.c_uint64),)
    lib.qf_take_bins.restype = None
    rows = []
    for name, i, block, raw in streams(cache):
        output = C.create_string_buffer(raw)
        bins = (C.c_uint64 * 40)()
        size = lib.bsc_coder_decompress(block, output, 3, 1)
        lib.qf_take_bins(bins)
        if not 0 < size <= raw:
            raise ValueError("unexpected output size")
        digest = hashlib.sha256(output[:size]).hexdigest()
        if (size, digest) != expected.pop((name, i)):
            raise ValueError("decoded bytes differ from prior benchmark")
        ranks, runs = bins[:8], bins[8:]
        if not 0 < sum(ranks) == sum(runs) <= size or any(runs[23:]):
            raise ValueError("invalid rank or run histogram")
        rows.append([name, i, size, digest, *ranks, *runs[:23]])
    if expected:
        raise ValueError("incomplete frame set")
    with dest.open("x", newline="", encoding="utf8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["input", "frame", "bytes", "decoded_sha256",
                         *(f"rank_{i}" for i in range(8)), *(f"run_{i}" for i in range(23))])
        writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("work", "library", "csv"):
        parser.add_argument("--" + field, type=Path, required=True)
    parser.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    args = parser.parse_args()
    collect(args.work, args.library, args.cache, args.csv)
