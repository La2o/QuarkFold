"""Build and verify the QLFC-3 range replacement in an x64 VS developer prompt."""
from pathlib import Path
import argparse
import ctypes as C
import random
import struct
import shutil
import hashlib
import sys
import tarfile

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "entropy"
sys.path.insert(0, str(BASE))
from build import REVISION, ROOT, run
from check import check, load
from check_moves import check_moves


def check_partitions(readers):
    """Exercise the dispatch with local encoder output only, including stored neighbors."""
    rng = random.Random(2211)
    seen = set()
    for lib in readers:
        lib.bsc_coder_compress.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int, C.c_int)
        lib.bsc_coder_decompress.argtypes = (C.c_char_p, C.c_void_p, C.c_int, C.c_int)
    for size, count in [(262143, 1), (262144, 2), (1 << 20, 4), (2359296, 6), (4 << 20, 8)]:
        # Short alternating runs keep the encoder's partition boundaries near
        # even splits. Insert incompressible bytes to trigger stored partitions.
        raw = bytearray((b"ab" * ((size + 1) // 2))[:size])
        if count >= 4:
            start = size // count * 2
            length = size // count
            raw[start:start + length] = rng.randbytes(length)
        source = bytes(raw)
        buf = C.create_string_buffer(size + 4096)
        used = readers[0].bsc_coder_compress(source, buf, size, 3, 1)
        if not 0 < used < size or buf.raw[0] != count:
            raise ValueError("unexpected fast QLFC partition")
        packed = buf[:used]
        if count > 1:
            stored = [n == m for n, m in struct.iter_unpack("<II", packed[1:1 + count * 8])]
            i = 0
            while i < count:
                if stored[i]:
                    seen.add("stored")
                elif i + 1 < count and not stored[i + 1]:
                    seen.add("pair")
                    i += 1
                else:
                    seen.add("single")
                i += 1
        for lib in readers:
            target = C.create_string_buffer(size + 32)
            C.memset(target, 165, len(target))
            if (lib.bsc_coder_decompress(packed, target, 3, 1) != size or target[:size] != source
                    or target[size:] != bytes([165]) * 32):
                raise ValueError("fast QLFC restore mismatch")
    if seen != {"stored", "pair", "single"}:
        raise ValueError(f"incomplete partition coverage {seen}")
    print("Verified single streams and 2, 4, 6, 8 partitions including stored neighbors")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", default="entropy-native", help="fresh directory under artifacts")
    parser.add_argument("--lanes", choices=("single", "control", "paired"), default="single",
                        help="single model, two models decoded in sequence, or interleaved models")
    parser.add_argument("--variant", default="default",
                        choices=("default", "counts", "avx2", "predict", "front", "adaptive", "local"),
                        help="select a single-stream QLFC profiling or symbol-list variant")
    args = parser.parse_args()
    if args.lanes != "single" and args.variant != "default":
        parser.error("the profiling variants require --lanes single")
    if not args.name or Path(args.name).name != args.name or args.name == "..":
        parser.error("expected a directory name")
    work = ROOT / "artifacts" / args.name
    src, build, out = work / "source", work / "build", work / "native"
    archive = work / "source.tar"
    upstream = ROOT / "artifacts/v7text/libbsc"
    src.mkdir(parents=True, exist_ok=False)
    out.mkdir(exist_ok=False)
    run("git", "-C", upstream, "archive", "-o", archive, REVISION)
    with tarfile.open(archive) as tar:
        tar.extractall(src, filter="data")
    patches = [BASE / "qlfc.patch", BASE / "select.patch", BASE / "marks.patch", HERE / "range.patch"]
    if args.lanes != "single":
        patches.append(HERE / "pair.patch")
    if args.variant in ("counts", "predict"):
        patches.append(HERE / (args.variant + ".patch"))
    if args.variant in ("front", "adaptive", "local"):
        patches.append(HERE / "front.patch")
    if args.variant in ("adaptive", "local"):
        patches.append(HERE / "adaptive.patch")
    if args.variant == "local":
        patches.append(HERE / "local.patch")
    for patch in patches:
        run("git", "apply", "--no-index", "--unidiff-zero",
            "--directory=" + src.relative_to(ROOT).as_posix(), patch)
    with (src / "CMakeLists.txt").open("a", encoding="utf8") as f:
        f.write('\n# QuarkFold local Ryzen benchmark only\n'
                'set_property(SOURCE libbsc/coder/qlfc/qlfc.cpp APPEND PROPERTY COMPILE_OPTIONS "/favor:AMD64")\n')
        if args.variant in ("avx2", "predict"):
            f.write('set_property(SOURCE libbsc/coder/qlfc/qlfc.cpp APPEND PROPERTY COMPILE_OPTIONS "/arch:AVX2")\n')
        if args.lanes == "control":
            f.write("target_compile_definitions(libbsc PRIVATE QF_SERIAL_CONTROL)\n")
    run("cmake", "-S", src, "-B", build, "-G", "Visual Studio 17 2022", "-A", "x64",
        "-DBSC_ENABLE_OPENMP=OFF", "-DBSC_ENABLE_CUDA=OFF",
        "-DBSC_ENABLE_NATIVE_COMPILATION=ON", "-DBSC_BUILD_SHARED_LIB=OFF")
    run("cmake", "--build", build, "--config", "Release", "--target", "libbsc", "--parallel", "4")
    lib = out / "libbsc.lib"
    shutil.copyfile(build / "Release/libbsc.lib", lib)
    for path, name in (("LICENSE", "libbsc-LICENSE"), ("AUTHORS", "libbsc-AUTHORS"),
                       ("libbsc/bwt/libsais/LICENSE", "libsais-LICENSE")):
        shutil.copyfile(src / path, out / (name + ".txt"))
    print(lib, hashlib.sha256(lib.read_bytes()).hexdigest())
    exports = ("bsc_coder_compress", "bsc_coder_decompress") if args.lanes != "single" or args.variant != "default" else ()
    readers = [load("reference", work, ROOT / "artifacts/v7text/native/libbsc.lib", exports),
               load("replacement", work, lib, exports)]
    check(readers)
    if exports:
        check_partitions(readers)
        check_moves(readers)


if __name__ == "__main__":
    main()
