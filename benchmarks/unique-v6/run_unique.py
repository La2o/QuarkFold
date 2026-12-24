"""Linux CLI creation and full restore trials on unique files in RAM."""
import argparse
import csv
import hashlib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify

FIELDS = ("dataset files input_bytes cpus round position method archive_bytes "
          "create_ms extract_ms create_kib extract_kib verified").split()
METHODS = ("qfold-old", "qfold", "7z", "7z-type", "rar", "zip", "zstd", "gzip", "lz4",
           "snappy", "brotli", "bzip2", "ppmd", "xz", "7z-ultra", "rar-best", "xz-extreme")


def inventory(folder, seen):
    expected = tree(folder)
    total = count = 0
    for key, meta in expected.items():
        if meta is None:
            continue
        with (folder.parent / key).open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").digest()
        if digest in seen:
            raise ValueError("Duplicate file content")
        seen.add(digest)
        total += meta[0]
        count += 1
    if not 0 < total <= 1 << 30:
        raise ValueError("Use a nonempty sample of at most 1 GiB")
    return expected, count, total


def commands(method, a, scratch):
    """Return separate process invocations. tar owns both filter and archive I/O."""
    name, n = a.source.name, a.cpus
    out = scratch / "out"
    archive = scratch / "backup"
    if method in ("qfold", "qfold-old", "snappy"):
        tool = a.before if method == "qfold-old" else a.after
        archive = archive.with_suffix(".tar.sz" if method == "snappy" else ".qfold")
        flags = ["--threads", str(n)]
        create = [tool, "create", archive, name, "--preset", "balanced", *flags]
        extract = [tool, "extract", archive, out, *flags]
    elif method in ("7z", "7z-type", "7z-ultra", "ppmd", "zip"):
        archive = archive.with_suffix(".zip" if method == "zip" else ".7z")
        mt = f"-mmt={n}"
        if method == "zip":
            options = ["-tzip", "-mm=Deflate", "-mx=5"]
        else:
            options = ["-t7z", "-mx=9" if method == "7z-ultra" else "-mx=5",
                       "-m0=PPMd" if method == "ppmd" else "-m0=lzma2", "-ms=on",
                       "-mqs=off" if method == "7z" else "-mqs=on"]
        create = ["7zz", "a", *options, mt, archive, "--", name]
        extract = ["7zz", "x", mt, f"-o{out}", archive]
    elif method in ("rar", "rar-best"):
        archive = archive.with_suffix(".rar")
        common = ["-cfg-", "-idq", f"-mt{n}"]
        create = ["rar", "a", *common, "-s", "-m3" if method == "rar" else "-m5",
                  archive, "--", name]
        out.mkdir()
        extract = ["rar", "x", *common, archive, str(out) + "/"]
    else:
        zthreads = "--single-thread" if n == 1 else f"-T{n}"
        filters = {
            "zstd": (f"zstd -q -3 {zthreads}", "zstd -q"),
            "gzip": ("gzip -6", "gzip"),
            "lz4": ("lz4 -q -1", "lz4 -q"),
            "brotli": ("brotli -q 5", "brotli"),
            "bzip2": ("bzip2 -6", "bzip2"),
            "xz": (f"xz -6 -T{n}", f"xz -T{n}"),
            "xz-extreme": (f"xz -9 -e -T{n}", f"xz -T{n}"),
        }
        pack, read = filters[method]
        out.mkdir()
        create = ["tar", "--sort=name", "-I", pack, "-cf", archive, "--", name]
        extract = ["tar", "-I", read, "-xf", archive, "-C", out]
    return create, extract, archive, out


def seven_method(archive):
    """Read the archive-level filter chain without logging any member names."""
    result = subprocess.run(["7zz", "l", "-slt", "--", archive],
                            check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    header = result.stdout.split(b"----------", 1)[0]
    match = re.search(rb"(?m)^Method = ([a-zA-Z0-9:+ ._-]+)\r?$", header)
    if not match:
        raise ValueError("Missing 7-Zip archive method")
    return match[1].decode("ascii")


def measure(a):
    if len(os.sched_getaffinity(0)) != a.cpus:
        raise ValueError("Use taskset to match the requested CPU limit")
    if not a.source.is_dir() or not a.source.name.isascii() or not a.source.name.isalnum():
        raise ValueError("Use a public alphanumeric dataset label")
    if a.work.is_relative_to(a.source) or a.output.resolve().is_relative_to(a.source):
        raise ValueError("Keep temporary and result files outside the dataset")
    if a.before.samefile(a.after):
        raise ValueError("Use two different CLI paths")
    if a.rounds < 2 or len(set(a.methods)) != len(a.methods):
        raise ValueError("Need at least two measured rounds with distinct methods")
    for name in ("XZ_DEFAULTS", "XZ_OPT", "TAR_OPTIONS", "ZSTD_CLEVEL", "ZSTD_NBTHREADS",
                 "GZIP", "BZIP", "BZIP2", "RAR"):
        os.environ.pop(name, None)
    os.environ["QFOLD_GNU_TIME"] = "1"
    snapshot, files, size = inventory(a.source, set())
    hashes = {}
    with a.output.open("x", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(FIELDS)
        for trial in range(a.rounds + 1):
            start = (max(0, trial - 1) // 2 + a.offset) % len(a.methods)
            order = a.methods[start:] + a.methods[:start]
            if trial and trial % 2 == 0:
                # Reverse each timed pair, changing the starting point between pairs.
                order = list(reversed(order))
            for pos, method in enumerate(order, 1):
                with tempfile.TemporaryDirectory(dir=a.work) as temp:
                    scratch = Path(temp)
                    create, extract, archive, out = commands(method, a, scratch)
                    print(a.source.name, trial, method, flush=True)
                    ct, cr = timed(create, a.source.parent)
                    et, er = timed(extract, scratch)
                    verify(a.source, out, snapshot)
                    if a.record_methods and trial == 0 and method in ("7z", "7z-type"):
                        print(f"Method {method} {seven_method(archive)}", flush=True)
                    if method.startswith("qfold"):
                        with archive.open("rb") as arc:
                            if arc.read(8) != b"QFAR\r\n\x1a\x06":
                                raise ValueError("Unexpected archive version")
                            arc.seek(0)
                            h = hashlib.file_digest(arc, "sha256").digest()
                        if hashes.setdefault(method, h) != h:
                            raise ValueError("Inconsistent QFold output")
                    writer.writerow([a.source.name, files, size, a.cpus, trial, pos,
                                     method, archive.stat().st_size, ct, et, cr, er, "yes"])
                    f.flush()
    if tree(a.source) != snapshot:
        raise ValueError("Input changed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("source", "before", "after", "work"):
        parser.add_argument("--" + arg, type=lambda p: Path(p).resolve(strict=True), required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cpus", type=int, required=True)
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--record-methods", action="store_true",
                        help="Log the 7-Zip filter chain after each Normal warmup")
    parser.add_argument("--methods", nargs="+", choices=METHODS, default=list(METHODS))
    measure(parser.parse_args())
