"""Build and verify the QLFC-3 range replacement in an x64 VS developer prompt."""
from pathlib import Path
import argparse
import shutil
import hashlib
import sys
import tarfile

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "entropy"
sys.path.insert(0, str(BASE))
from build import REVISION, ROOT, run
from check import check, load


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name", default="entropy-native", help="fresh directory under artifacts")
    args = parser.parse_args()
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
    for patch in (BASE / "qlfc.patch", BASE / "select.patch", BASE / "marks.patch", HERE / "range.patch"):
        run("git", "apply", "--no-index", "--unidiff-zero",
            "--directory=" + src.relative_to(ROOT).as_posix(), patch)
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
    check([load("reference", work, ROOT / "artifacts/v7text/native/libbsc.lib"),
           load("replacement", work, lib)])


if __name__ == "__main__":
    main()
