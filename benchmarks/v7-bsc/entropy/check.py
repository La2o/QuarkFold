"""Run from an x64 VS developer prompt, using only test data encoded in this process."""
import argparse
import ctypes as C
from pathlib import Path
import random
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]


def load(name, work, archive, extra_exports=()):
    dll = work / (name + ".dll")
    subprocess.run(["link", "/nologo", "/MACHINE:X64", "/DLL", "/OUT:" + str(dll), "/EXPORT:bsc_init",
                    "/EXPORT:bsc_compress", "/EXPORT:bsc_decompress",
                    *("/EXPORT:" + name for name in extra_exports), archive, "advapi32.lib"],
                   check=True, cwd=work)
    lib = C.CDLL(str(dll))
    if lib.bsc_init(1):
        raise ValueError("libbsc initialization failed")
    return lib


def samples():
    rng = random.Random(3701)
    for width in (1, 2, 15, 16, 17, 31, 32, 33, 63, 127, 255, 256):
        # Bias towards small values but ensure all symbols appear in the alphabet.
        yield bytes(range(width)) + bytes(rng.randrange(width) if i % 3 else 0
                                          for i in range(65536))
    yield b"".join(bytes([i % 256]) * (1 + i % 79) for i in range(31001))
    yield (b"QuarkFold\r\n" + bytes(range(256))) * 15708


def check(libs):
    checked = 0
    for data in samples():
        n = len(data)
        for coder in (1, 2, 3):
            for slots, minimum in ((0, 0), (15, 72)):
                archives = []
                for lib in libs:
                    packed = C.create_string_buffer(n + 28)
                    size = lib.bsc_compress(data, packed, n, slots, minimum, 1, coder, 1)
                    if not 28 < size <= n + 28 or ((packed.raw[8] >> 5) & 7) != coder:
                        raise ValueError(f"unexpected mode or size for coder {coder}, length {n}")
                    archives.append(packed[:size])
                if archives[0] != archives[1]:
                    raise ValueError("encoder bytes changed")
                for lib in libs:
                    output = C.create_string_buffer(n)
                    rc = lib.bsc_decompress(archives[0], size, output, n, 1)
                    if rc or output.raw != data:
                        raise ValueError(f"restore failed for coder {coder}, length {n}")
                checked += 1
    print(f"Verified {checked} identical archives and {2 * checked} byte-for-byte restores")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--select", action="store_true", help="verify the direct mantissa build")
    parser.add_argument("--marks", action="store_true", help="verify the combined inverse BWT build")
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker is None:
        # Windows retains loaded DLL files until the worker exits.
        with tempfile.TemporaryDirectory() as directory:
            subprocess.run([sys.executable, "-B", __file__, "--worker", directory, *sys.argv[1:]],
                           check=True)
    else:
        variant = "qlfc-next" if args.select else "compact-entropy"
        variants = ("v7text", "qlfc-marks" if args.marks else variant)
        check([load(name, args.worker, ROOT / "artifacts" / name / "native/libbsc.lib")
               for name in variants])
