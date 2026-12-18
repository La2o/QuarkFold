"""Matched archive trials. Run from the checkout. See BENCHMARKS.md for inputs."""
import argparse
import csv
import ctypes
from contextlib import ExitStack
import hashlib
import os
from pathlib import Path
import random
import shutil
import subprocess as sp
import sys
import tarfile
import tempfile
import time

import extended_benchmark
import project_versions
import qf_benchmark

PRESETS = ("fast", "balanced", "small")
CORE = [f"{fmt}/{p}" for fmt in ("qfold", "tar.zst") for p in PRESETS]
ZSTD = ["zstd/1", "zstd/3", "zstd/9"]
XZ = ["xz/1", "xz/6", "xz/9e"]
EXTERNAL = ["7za/zip5", "7za/1", "7za/5", "7za/9", "rar/1", "rar/3", "rar/5",
            "bsdtar/zip", "bsdtar/tar.zst", "python/zip", "hatchzip/zip"]
REUSE = ["qfold/dedup", "qfold/deep"]
FIELDS = ("dataset input_bytes input_sha256 method run position packed_bytes "
          "create_ms test_ms extract_ms create_peak_kib test_peak_kib extract_peak_kib verified").split()


def peak_kib(proc):
    """Win64 OS high-water mark, even for processes that already exited."""
    if sys.platform != "win32":
        return ""
    if ctypes.sizeof(ctypes.c_void_p) != 8:
        raise RuntimeError("Use 64-bit Python on Windows")
    # PROCESS_MEMORY_COUNTERS starts with two DWORDs and PeakWorkingSetSize.
    counters = (ctypes.c_size_t * 10)()
    ok = ctypes.windll.kernel32.K32GetProcessMemoryInfo(
        ctypes.c_void_p(int(proc._handle)), ctypes.byref(counters), ctypes.sizeof(counters))
    if not ok or not counters[1]:
        raise ctypes.WinError()
    return counters[1] // 1024


def timed(cmd, cwd, consumer=None, dest=None):
    with ExitStack() as stack:
        output = stack.enter_context(dest.open("xb")) if dest else sp.DEVNULL
        # wait4 on a child forked directly by Python may include Python's
        # pre-exec high-water mark. Opt in to GNU time as a small parent for
        # Linux RSS trials. Its launch is included in elapsed time.
        rss = None
        if sys.platform == "linux" and not consumer and os.environ.get("QFOLD_GNU_TIME") == "1":
            rss = Path(stack.enter_context(tempfile.TemporaryDirectory())) / "peak"
            cmd = ["/usr/bin/time", "-f", "%M", "-o", rss, "--", *cmd]
        start = time.perf_counter_ns()
        first = stack.enter_context(sp.Popen(cmd, cwd=cwd, stdin=sp.DEVNULL,
                                           stdout=sp.PIPE if consumer else output))
        processes = [first]
        if consumer:
            try:
                processes.append(stack.enter_context(sp.Popen(
                    consumer, cwd=cwd, stdin=first.stdout, stdout=output)))
            finally:
                first.stdout.close()
        codes = [p.wait() for p in processes]
        elapsed = (time.perf_counter_ns() - start) / 1e6
        for proc, code in zip(processes, codes):
            if code:
                raise sp.CalledProcessError(code, proc.args)
        if rss is not None:
            return round(elapsed, 4), int(rss.read_text().strip())
        # For a pipe these separate maxima need not be simultaneous.
        peaks = [peak_kib(p) for p in processes]
        return round(elapsed, 4), sum(peaks) if all(peaks) else ""


def members(source):
    if source.is_file():
        return [source]
    return sorted(p for p in source.rglob("*") if p.is_file())


def identity(source):
    h = hashlib.sha256()
    total = 0
    for p in members(source):
        total += p.stat().st_size
        h.update(p.relative_to(source.parent).as_posix().encode() + b"\0")
        h.update(bytes.fromhex(extended_benchmark.digest(p)))
    if not total:
        raise ValueError(source)
    return total, h.hexdigest()


def verify(source, restored, flat):
    base = source if flat else source.parent
    expected = {p.relative_to(base): p for p in members(source)}
    actual = {p.relative_to(restored): p for p in members(restored)}
    if expected.keys() != actual.keys():
        raise ValueError(f"Different paths: {expected.keys() ^ actual.keys()}")
    for name, original in expected.items():
        with original.open("rb") as a, actual[name].open("rb") as b:
            while True:
                block = a.read(1 << 20)
                if block != b.read(1 << 20):
                    raise ValueError(f"Different bytes: {name}")
                if not block:
                    break


def trial(tools, source, method, work):
    tool, level = method.split("/")
    here, name = source.parent, source.name
    out = work / "restored"
    q = tools["cli"]
    exe = tools.get(tool)
    ext = {"7za": "zip" if level.startswith("zip") else "7z",
           "bsdtar": level, "hatchzip": "zip", "python": "zip",
           "xz": "tar.xz", "zstd": "tar.zst"}.get(tool, tool)
    path = work / ("archive." + ext)
    if exe is None and tool in ("xz", "zstd", "rar", "7za", "hatchzip", "bsdtar"):
        raise FileNotFoundError(f"Provide --{tool} or install it on PATH")
    if tool in ("xz", "zstd"):
        if "tar" not in tools:
            raise FileNotFoundError("Provide --tar with the GNU tar executable")
        tar = tools["tar"]
        flags = (["-9", "-e", "--threads=24"] if level == "9e" else
                 [f"-{level}", "-T8"])
        out.mkdir()
        pack = timed([tar, "-cf", "-", name], here, [exe, *flags, "-c"], path)
        test = timed([exe, "-t", path], here)
        extract = timed([exe, "-dc", path], out, [tar, "-xf", "-"])
    elif tool == "7za":
        if level in ("ppmd", "ppmd9"):
            flags = ["-mx=9" if level == "ppmd9" else "-mx=5", "-m0=PPMd"]
        else:
            flags = ["-mx=" + level[-1]]
        pack = timed([exe, "a", "-t" + ext, *flags, "-mmt=8", path, name], here)
        test = timed([exe, "t", "-mmt=8", path], here)
        extract = timed([exe, "x", "-mmt=8", path, f"-o{out}"], here)
    elif tool == "rar":
        flags = ["-cfg-", "-idq", "-mt8"]
        pack = timed([exe, "a", *flags, "-m" + level, path, "--", name], here)
        test = timed([exe, "t", *flags, path], here)
        extract = timed([exe, "x", *flags, path, str(out) + "/"], here)
    elif tool == "bsdtar":
        flags = ["--zstd"] if level == "tar.zst" else ["--format", "zip"]
        out.mkdir()
        pack = timed([exe, "-c", *flags, "-f", path, "./" + name], here)
        test = timed([exe, "-xOf", path], here)
        extract = timed([exe, "-xf", path, "-C", out], here)
    elif tool == "hatchzip":
        pack = timed([exe, "pack", "-q", "--keep-source", name, "-o", path], here)
        test = timed([exe, "test", "-q", path], here)
        extract = timed([exe, "extract", "-q", "--keep-archive", path, "-o", out], here)
    elif tool == "python":
        base = [sys.executable, "-I", "-m", "zipfile"]
        pack = timed([*base, "-c", path, name], here)
        test = timed([*base, "-t", path], here)
        extract = timed([*base, "-e", path, out], here)
    else:
        flags = {"dedup": ["--deduplicate"], "deep": ["--deep-deduplicate"]}.get(level, [])
        opts = ["--threads", "8", "--preset", "balanced" if flags else level]
        pack = timed([q, "create", path, name, *opts, *flags], here)
        test = timed([q, "test", path, *opts], here)
        extract = timed([q, "extract", path, out, *opts], here)
    verify(source, out, tool == "hatchzip")
    return path.stat().st_size, *zip(pack, test, extract)


def inputs(group, data, scratch, enwik, writers):
    public = ["canterbury", "silesia"]
    others = ["rust-source"]
    if (data / "extra-checks").is_dir():
        others.append("extra-checks")
    if group in ("public", "synthetic"):
        extended_benchmark.generate(scratch, data / "extended/large.tar.gz" if group == "public" else None)
    if group == "public":
        for d in [data / "canterbury", scratch / "large", data / "silesia"]:
            yield d.name, d, CORE + ZSTD + XZ + REUSE
    elif group == "apps":
        for name in public:
            methods = [f"{w}/balanced" for w in writers if w not in ("qfold", "tar.zst")]
            yield name, data / name, methods + EXTERNAL
    elif group == "levels":
        sweep = [f"{w}/{p}" for w in writers if w not in ("qfold", "tar.zst", "tar", "tar.sz")
                 for p in ("fast", "small")]
        yield "canterbury", data / "canterbury", sweep
        # Additional public corpus, selected after the v0.3.0 binary was released.
        calgary = scratch / "calgary"
        calgary.mkdir()
        path = data / "calgary.tar.gz"
        if extended_benchmark.digest(path) != "e109eebdc19c5cee533c58bd6a49a4be3a77cc52f84ba234a089148a4f2093b7":
            raise ValueError("Expected the original Calgary Corpus calgary.tar.gz")
        with tarfile.open(path, "r:gz") as archive:
            archive.extractall(calgary, filter="data")
        yield "calgary", calgary, CORE + ZSTD + XZ + EXTERNAL + [
            f"{w}/balanced" for w in writers if w not in ("qfold", "tar.zst")]
    elif group == "enwik":
        if not enwik or enwik.stat().st_size != 1_000_000_000 or enwik.name != "enwik9":
            raise ValueError("Pass --enwik9 with the original billion-byte file")
        yield "enwik9", enwik, CORE + ZSTD + XZ
    elif group == "individual":
        for name in public + others:
            for p in members(data / name):
                yield f"{name}/{p.name}", p, ["qfold/balanced", "tar.zst/balanced"]
        for name in others:
            yield name, data / name, CORE
    elif group == "synthetic":
        project_versions.generate(scratch / "versions")
        more = [f"{w}/balanced" for w in writers if w not in ("qfold", "tar.zst")]
        yield "versions", scratch / "versions", CORE + REUSE + ZSTD + XZ + more + ["7za/5", "7za/9", "rar/5"]
        for name in ("shifted", "duplicate_zips", "noise", "telemetry"):
            yield name, scratch / name, CORE + REUSE + ["zstd/3", "xz/6"]
        for name, content in qf_benchmark.samples():
            source = scratch / name
            source.write_bytes(content)
            yield name, source, CORE + ["zstd/3", "xz/6"]
        for case, count, size in (("equal-size", 320, 128 << 10), ("revisions", 12, 128 << 10)):
            folder = scratch / case
            folder.mkdir()
            rng = random.Random(235)
            prefix = rng.randbytes(size)
            for i in range(count):
                content = (hashlib.shake_256(str(i % 256).encode()).digest(size)
                           if case == "equal-size" else prefix + rng.randbytes(4096))
                (folder / f"part{i:04}.bin").write_bytes(content)
            yield case, folder, CORE + REUSE + ["7z/small", "7za/5", "xz/6"]
    elif group == "smoke":
        yield "canterbury", data / "canterbury", CORE + REUSE + XZ + ZSTD + EXTERNAL + [
            f"{w}/balanced" for w in writers if w not in ("qfold", "tar.zst")]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("group", choices="public apps levels enwik individual synthetic smoke".split())
    parser.add_argument("cli", type=Path)
    parser.add_argument("--data", type=Path, default=Path("artifacts"))
    parser.add_argument("--enwik9", type=Path)
    external = ("tar", "bsdtar", "7za", "rar", "xz", "zstd", "hatchzip")
    for key in external:
        parser.add_argument("--" + key, default=key)
    args = parser.parse_args()
    data = args.data.resolve()
    tools = {"cli": args.cli.resolve()}
    for key in external:
        path = shutil.which(vars(args)[key])
        if path:
            tools[key] = Path(path).resolve()
    supports_legacy = b"--deduplicate" in sp.check_output([tools["cli"], "create", "--help"])
    formats = sp.check_output([tools["cli"], "formats"]).decode("utf-8")
    writers = [line.split()[0] for line in formats.splitlines() if "(read only)" not in line]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    with tempfile.TemporaryDirectory(dir=data) as scratch:
        root = Path(scratch)
        for label, source, methods in inputs(args.group, data, root, args.enwik9, writers):
            source = source.resolve()
            size, digest = identity(source)
            if not supports_legacy:
                methods = [m for m in methods if m not in REUSE]
            random.Random(label + args.group).shuffle(methods)
            for i in range(1 if args.group == "smoke" else 3):
                for j, method in enumerate(methods):
                    print(label, i + 1, method, file=sys.stderr, flush=True)
                    with tempfile.TemporaryDirectory(dir=root) as tmp:
                        packed, times, peaks = trial(tools, source, method, Path(tmp))
                    writer.writerow([label, size, digest, method, i+1, j+1, packed, *times, *peaks, "yes"])
                    sys.stdout.flush()
                step = max(1, len(methods) // 3)
                methods = methods[step:] + methods[:step]
            if (size, digest) != identity(source):
                raise ValueError(f"Input changed: {label}")


if __name__ == "__main__":
    main()
