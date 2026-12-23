"""Profile the exact Small frames in fresh public benchmark archives on Linux."""
import argparse
import csv
import hashlib
import os
import resource
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from zlib import crc32

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts"))
from archive_trials import identity, timed

INPUTS = {
    "canterbury": (2810784, "39ea500140ee00502ea13d09a904e96ecaccab175b749350976cce69cd24625c"),
    "silesia": (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825"),
}
V6 = b"QFAR\r\n\x1a\x06"


def frames(archive, corpus):
    # Only the public corpora's simple, independent dense frames are supported.
    if corpus.name not in INPUTS or identity(corpus) != INPUTS[corpus.name]:
        raise ValueError("Unexpected input")
    raw = b"".join(p.read_bytes() for p in sorted(corpus.iterdir()))
    with archive.open("rb") as src:
        if src.read(8) != V6:
            raise ValueError("Expected v6")
        pos = 0
        while True:
            header = src.read(13)
            if len(header) != 13:
                raise ValueError("Truncated frame header")
            tag, n, size, checksum = struct.unpack("<BIII", header)
            if tag == 255:
                if pos != len(raw) or header[1:] != struct.pack("<QI", pos, crc32(raw)):
                    raise ValueError("Stream checksum or length mismatch")
                return
            if tag not in range(9, 14) or not 0 < size <= n <= 4 << 20:
                raise ValueError("Expected independent Small frames only")
            data = memoryview(raw)[pos:pos+n]
            if len(data) != n or crc32(data) != checksum:
                raise ValueError("Unexpected file order or CRC mismatch")
            payload = src.read(size)
            if len(payload) != size:
                raise ValueError("Truncated frame")
            yield tag, data, header + payload
            pos += n


def subset(path, group):
    # Keep each original frame including header and CRC. Rebuild only the
    # stream footer and a one-entry directory for the exact decoded bytes.
    raw = b"".join(data for _, data, _ in group)
    index = struct.pack("<IBQqQH", 1, 0, len(raw), 0, 0, 4) + b"data"
    index += struct.pack("<I", len(group)) + b"".join(b[1:13] for _, _, b in group)
    if not raw or len(index) > 128 << 10:
        raise ValueError("Expected a small directory and a nonempty group")
    # One uncompressed Zstandard block, single segment with 4-byte size.
    packed = (b"\x28\xb5\x2f\xfd\xa0" + struct.pack("<I", len(index))
              + (8 * len(index) + 1).to_bytes(3, "little") + index)
    with path.open("xb") as out:
        out.write(V6)
        for _, _, frame in group:
            out.write(frame)
        out.write(struct.pack("<BQI", 255, len(raw), crc32(raw)))
        out.write(packed)
        out.write(struct.pack("<QQ", len(packed), len(index)))
        out.write(hashlib.sha256(packed).digest() + b"QF5IDX\r\n")
    return raw


def run(args):
    if args.create_threads < 1:
        raise ValueError("Specify the number of workers used to create the source archive")
    if len(os.sched_getaffinity(0)) != 1:
        raise ValueError("Pin this run to one logical CPU with taskset")
    os.environ["QFOLD_GNU_TIME"] = "1"
    cli = args.cli.resolve(strict=True)
    version = subprocess.check_output([cli, "--version"], text=True).strip()
    src = args.source.resolve(strict=True)
    archive = args.archive.resolve(strict=True)
    items = list(frames(archive, src))
    groups = {
        "original": items,
        "ppmd": [frame for frame in items if frame[0] == 10],
        "lzma-family": [frame for frame in items if frame[0] != 10],
    }
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        paths = {"original": archive}
        for name, group in groups.items():
            out = work / (name + "-extracted")
            if name != "original":
                paths[name] = work / (name + ".qfold")
                expected = subset(paths[name], group)
            subprocess.run([cli, "extract", paths[name], out, "--threads", "1"],
                           check=True, stdout=subprocess.DEVNULL)
            if name == "original":
                if identity(out / src.name) != INPUTS[src.name]:
                    raise ValueError("Original extraction mismatch")
                for file in src.iterdir():
                    if file.read_bytes() != (out / src.name / file.name).read_bytes():
                        raise ValueError("Original extraction byte mismatch")
            elif (out / "data").read_bytes() != expected:
                raise ValueError("Subset extraction mismatch")

        def cpu_ms():
            r = resource.getrusage(resource.RUSAGE_CHILDREN)
            return (r.ru_utime + r.ru_stime) * 1000

        w = csv.writer(sys.stdout, lineterminator="\n")
        w.writerow(("version", "dataset", "create_threads", "test_threads", "round", "position",
                    "group", "frames", "raw_bytes", "payload_bytes", "archive_bytes",
                    "test_ms", "cpu_ms", "peak_kib", "verified"))
        names = list(groups)
        for trial in range(4):
            for position, name in enumerate(names, 1):
                group = groups[name]
                start = cpu_ms()
                elapsed, peak = timed([cli, "test", paths[name], "--threads", "1"], work)
                w.writerow((version, src.name, args.create_threads, 1, trial, position,
                            name, len(group), sum(len(d) for _, d, _ in group),
                            sum(len(f)-13 for _, _, f in group), paths[name].stat().st_size,
                            elapsed, round(cpu_ms() - start, 4), peak, "yes"))
                sys.stdout.flush()
            names = names[1:] + names[:1]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("cli", "source", "archive"):
        parser.add_argument("--" + option, type=Path, required=True)
    parser.add_argument("--create-threads", type=int, required=True)
    run(parser.parse_args())
