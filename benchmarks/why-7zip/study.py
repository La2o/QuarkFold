"""Size-only study on the public Silesia corpus. Run under Linux on tmpfs."""
import argparse
import csv
import hashlib
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import queue
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import tree, verify
from archive_trials import identity

SILESIA = (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825")
BASE = ("qfold", "normal", "by-name")
VARIANTS = {
    "normal": "",
    "by-name": "",
    "no-solid": "",
    "no-filter": "",
    "explicit": ":a=1:mf=bt4:fb=32:mc=32",
    "fast-bt4": ":a=0:mf=bt4:fb=32:mc=32",
    "normal-hc4": ":a=1:mf=hc4:fb=32:mc=32",
    "dict4": ":d=4m",
    "block4": ":c=4m",
}
FIELDS = ("input", "input_bytes", "cpus", "setting", "archive_bytes",
          "codec", "blocks", "header_bytes", "sha256", "verified")


def trial(source, kind, cores, scratch):
    expected = tree(source)
    total = sum(x[0] for x in expected.values() if x)
    n = len(cores)

    def run(*args):
        cmd = ["taskset", "-c", ",".join(map(str, cores)), *args]
        return subprocess.check_output(cmd, cwd=source.parent)

    with tempfile.TemporaryDirectory(dir=scratch) as folder:
        out = Path(folder) / "out"
        if kind == "qfold":
            arc = Path(folder) / "a.qfold"
            run("quarkfold", "create", arc, source.name, "--preset", "balanced", "--threads", str(n))
            run("quarkfold", "extract", arc, out, "--threads", str(n))
            codec, blocks, header = "v6", "", ""
        else:
            arc = Path(folder) / "a.7z"
            opts = ["-m0=lzma2" + VARIANTS[kind], "-ms=off" if kind == "no-solid" else "-ms=on",
                    "-mqs=off" if kind == "by-name" else "-mqs=on", f"-mmt={n}"]
            if kind == "no-filter":
                opts.append("-mf=off")
            run("7zz", "a", "-t7z", "-mx=5", *opts, arc, "--", source.name)
            run("7zz", "x", f"-mmt={n}", f"-o{out}", arc)
            info = run("7zz", "l", "-slt", arc).decode().split("----------")[0]
            props = dict(line.split(" = ", 1) for line in info.splitlines() if " = " in line)
            codec, blocks, header = props["Method"], props["Blocks"], props["Headers Size"]
        verify(source, out, expected)
        with arc.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        return source.name, total, n, kind, arc.stat().st_size, codec, blocks, header, digest, "yes"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--work", type=Path, default=Path("/dev/shm"))
    args = parser.parse_args()
    root, work = args.source.resolve(), args.work.resolve()
    if work.is_relative_to(root) or args.output.resolve().is_relative_to(root):
        parser.error("Keep outputs separate from the corpus")
    tree(root)
    if root.name != "silesia" or identity(root) != SILESIA:
        parser.error("Expected the original 12 Silesia files under silesia/")
    cores = tuple(range(0, 16, 2))
    if not set(cores) <= os.sched_getaffinity(0):
        parser.error("Adjust cores for this host")
    pool = queue.Queue()
    for cpu in cores:
        pool.put(cpu)

    def single(job):
        cpu = pool.get()
        try:
            return trial(*job, (cpu,), work)
        finally:
            pool.put(cpu)

    # Each one-CPU trial has its own CPU. No wall times are reported.
    jobs = [(root, kind) for kind in ("qfold", *VARIANTS)]
    jobs.extend((p, k) for p in sorted(root.iterdir())
                for k in ("qfold", "normal", "fast-bt4", "dict4"))
    with args.output.open("x", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(FIELDS)
        with ThreadPoolExecutor(len(cores)) as executor:
            for row in executor.map(single, jobs):
                writer.writerow(row)
                f.flush()
        for kind in BASE:
            writer.writerow(trial(root, kind, cores, work))
            f.flush()
    if identity(root) != SILESIA:
        raise ValueError("Changed corpus")


if __name__ == "__main__":
    main()
