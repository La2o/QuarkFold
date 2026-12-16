"""Build the optional QLFC overlay in an isolated local Windows x64 lab directory."""
from pathlib import Path
import argparse
import hashlib
import shutil
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REVISION = "6542faafd0c235975e77e219c77f8227f770fe91"


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--select", action="store_true", help="also select mantissa probabilities directly")
    parser.add_argument("--marks", action="store_true", help="also reduce inverse BWT chain marks")
    args = parser.parse_args()
    select = args.select or args.marks
    upstream = ROOT / "artifacts/v7text/libbsc"
    work = ROOT / ("artifacts/qlfc-next" if select else "artifacts/compact-entropy")
    if args.marks:
        work = ROOT / "artifacts/qlfc-marks"
    out = work / "native"
    src = work / "source"
    build = work / "build"
    head = subprocess.check_output(["git", "-C", upstream, "rev-parse", "HEAD"], text=True)
    if head.strip() != REVISION:
        raise ValueError("Run benchmarks/v7-bsc/build-bsc.ps1 for the pinned source first")
    src.mkdir(parents=True, exist_ok=False)
    out.mkdir(exist_ok=False)
    archive = work / "source.tar"
    run("git", "-C", upstream, "archive", "-o", archive, REVISION)
    with tarfile.open(archive) as tar:
        tar.extractall(src, filter="data")
    run("git", "apply", "--no-index", "--unidiff-zero",
        "--directory=" + src.relative_to(ROOT).as_posix(), HERE / "qlfc.patch")
    if select:
        run("git", "apply", "--no-index", "--unidiff-zero",
            "--directory=" + src.relative_to(ROOT).as_posix(), HERE / "select.patch")
    if args.marks:
        run("git", "apply", "--no-index", "--unidiff-zero",
            "--directory=" + src.relative_to(ROOT).as_posix(), HERE / "marks.patch")
    with (src / "CMakeLists.txt").open("a", encoding="utf8") as f:
        f.write('\n# QuarkFold local Ryzen benchmark only\n'
                'set_property(SOURCE libbsc/coder/qlfc/qlfc.cpp APPEND PROPERTY COMPILE_OPTIONS "/favor:AMD64")\n')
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


if __name__ == "__main__":
    main()
