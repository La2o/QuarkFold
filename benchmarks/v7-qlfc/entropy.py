"""Measure only QLFC-3 on known local lab frames. Requires the x64 VS developer prompt."""
import argparse
import csv
import ctypes as C
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-ppmd"))
from extract import CACHE, frames, reference


def decoder(work, name, library):
    dll = work / (name + ".dll")
    subprocess.run(["link", "/nologo", "/MACHINE:X64", "/DLL", "/OUT:" + str(dll),
                    "/EXPORT:bsc_init", "/EXPORT:bsc_coder_decompress",
                    library.resolve(strict=True), "advapi32.lib"], cwd=work, check=True)
    lib = C.CDLL(str(dll))
    if lib.bsc_init(1):
        raise ValueError("libbsc initialization failed")
    decode = lib.bsc_coder_decompress
    decode.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int)
    decode.restype = C.c_int
    return decode


def streams(cache):
    for (group, name, method), meta in reference().items():
        if group != "full" or method != "compact":
            continue
        path = cache / group / (name + "-compact.q7lab")
        expected, *trusted = path.with_suffix(".txt").read_text().splitlines()
        blocks = frames(path, int(meta["bytes"]), meta["sha256"], 8, trusted)
        data = path.read_bytes()
        if (hashlib.sha256(data).hexdigest() != expected or expected != meta["archive_sha256"]
                or meta["verified"] != "yes"):
            raise ValueError("unknown archive")
        offset = 21
        for i, (_, length, _, kind) in enumerate(blocks):
            block = data[offset + 13:offset + 13 + length]
            offset += 13 + length
            if kind not in ("BSC3", "WrapBSC3"):
                continue
            packed, raw, mode = struct.unpack_from("<III", block)
            if not (28 < packed <= len(block) and 0 < raw <= 4 << 20 and (mode >> 5) & 7 == 3
                    and hashlib.sha256(block).hexdigest() in trusted):
                raise ValueError("invalid frame")
            yield name, i, block[28:packed], raw


def run(args):
    work = args.work.resolve(strict=True)
    readers = [("previous", decoder(work, "old_range", args.previous)),
               ("native", decoder(work, "new_range", args.native))]
    if args.control:
        readers.insert(1, ("control", decoder(work, "control", args.control)))
    count = 0
    with args.csv.open("x", encoding="utf8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["input", "frame", "method", "round", "position", "ms", "bytes", "decoded_sha256"])
        for name, i, block, raw in streams(args.cache):
            expected = None
            count += 1
            for r in range(13):
                first = r % len(readers)
                for pos, (label, decode) in enumerate(readers[first:] + readers[:first], 1):
                    out = C.create_string_buffer(raw)
                    start = perf_counter_ns()
                    size = decode(block, out, 3, 1)
                    ns = perf_counter_ns() - start
                    if not 0 < size <= raw:
                        raise ValueError("unexpected output size")
                    if expected is None:
                        expected = out[:size]
                        sha = hashlib.sha256(expected).hexdigest()
                    if out[:size] != expected:
                        raise ValueError("entropy output mismatch")
                    writer.writerow([name, i, label, r, pos, ns / 1e6, size, sha])
    if count != 17:
        raise ValueError("incomplete fast QLFC suite")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for field in ("work", "csv", "previous", "native"):
        p.add_argument("--" + field, type=Path, required=True)
    p.add_argument("--control", type=Path, help="include a second baseline in each rotation")
    p.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    run(p.parse_args())
