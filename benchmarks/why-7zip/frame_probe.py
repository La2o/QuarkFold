"""Compare raw Zstd candidates against the payloads of freshly generated v6 archives."""
import argparse
import csv
import ctypes as c
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
import zlib

from study import SILESIA, identity, tree, verify

LEVELS = (9, 16, 19)
z = c.CDLL("libzstd.so.1")
z.ZSTD_compressBound.argtypes = (c.c_size_t,)
z.ZSTD_compressBound.restype = c.c_size_t
buffer_args = (c.c_void_p, c.c_size_t, c.c_void_p, c.c_size_t)
z.ZSTD_compress.argtypes = (*buffer_args, c.c_int)
z.ZSTD_decompress.argtypes = buffer_args
z.ZSTD_compress.restype = z.ZSTD_decompress.restype = c.c_size_t


def compare(raw, packed):
    out = c.create_string_buffer(z.ZSTD_compressBound(len(raw)))
    decoded = c.create_string_buffer(len(raw))
    choices = []
    for level in LEVELS:
        size = z.ZSTD_compress(out, len(out), raw, len(raw), level)
        if size > len(out):
            raise ValueError("Zstd compression failed")
        n = z.ZSTD_decompress(decoded, len(decoded), out, size)
        if n != len(raw) or decoded.raw != raw:
            raise ValueError("Zstd candidate failed verification")
        choices.append(size)
    return [*choices, max(0, packed - min(choices))]


def inspect(path, expected, work):
    snapshot = tree(path)
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        arc = Path(tmp) / "test.qfold"
        out = Path(tmp) / "out"
        subprocess.check_output(["quarkfold", "create", arc, path.name, "--preset", "balanced",
                                 "--threads", "1"], cwd=path.parent)
        subprocess.check_output(["quarkfold", "extract", arc, out, "--threads", "1"], cwd=path.parent)
        verify(path, out, snapshot)
        data = arc.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected or data[:8] != b"QFAR\r\n\x1a\x06":
        raise ValueError("Rerun study.py with the same build and file metadata")
    # Only use single ordinary files for which v6 emitted the original byte stream.
    pos = 8
    with path.open("rb") as src:
        while data[pos] != 255:
            tag, n, packed, crc = struct.unpack_from("<BIII", data, pos)
            if not 0 < n <= 4 << 20 or not 0 < packed < len(data) - pos - 13:
                raise ValueError("Unexpected frame size")
            raw = src.read(n)
            if len(raw) != n or zlib.crc32(raw) != crc:
                raise ValueError("Not a linear payload")
            yield [path.name, src.tell() - n, tag & 127, n, packed, *compare(raw, packed)]
            pos += 13 + packed
        if src.read(1):
            raise ValueError("Unaccounted data")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("study", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--work", type=Path, default=Path("/dev/shm"))
    args = parser.parse_args()
    root, work = args.source.resolve(), args.work.resolve()
    if work.is_relative_to(root) or args.output.resolve().is_relative_to(root):
        parser.error("Use separate folders for inputs and results")
    tree(root)
    if root.name != "silesia" or identity(root) != SILESIA:
        parser.error("Expected the original Silesia files")
    with args.study.open() as f:
        prior = {r["input"]: r["sha256"] for r in csv.DictReader(f)
                 if r["setting"] == "qfold" and r["cpus"] == "1" and r["verified"] == "yes"}
    print("libzstd", z.ZSTD_versionNumber())
    with args.output.open("x", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["input", "offset", "tag", "raw", "packed", "z9", "z16", "z19", "potential"])
        for path in sorted(root.iterdir()):
            writer.writerows(inspect(path, prior[path.name], work))
            f.flush()


if __name__ == "__main__":
    main()
