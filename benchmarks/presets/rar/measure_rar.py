"""Run matched Windows CLI comparisons on the pinned public corpora."""
import argparse
import csv
import ctypes
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "v6-real"))
from run import timed, tree, verify
from archive_trials import identity

LEVELS = {"fast": 2, "balanced": 3, "small": 5}
PUBLIC = {
    "canterbury": (2810784, "39ea500140ee00502ea13d09a904e96ecaccab175b749350976cce69cd24625c"),
    "silesia": (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825"),
}
SUBSET = ("dickens", "mr", "ooffice", "osdb", "x-ray", "xml")
FIELDS = ("dataset input_bytes files folders threads round position preset format "
          "archive_bytes create_ms create_kib extract_ms extract_kib verified "
          "input_sha256 exe_sha256").split()


def pin(threads):
    # Both children inherit this process affinity. No change to system settings.
    win = ctypes.WinDLL("kernel32", use_last_error=True)
    win.GetCurrentProcess.restype = ctypes.c_void_p
    proc = ctypes.c_void_p(win.GetCurrentProcess())
    mask = sum(1 << cpu for cpu in ([10] if threads == 1 else range(0, 16, 2)))
    if not win.SetProcessAffinityMask(proc, ctypes.c_size_t(mask)):
        raise ctypes.WinError(ctypes.get_last_error())


def commands(exe, source, fmt, preset, threads, archive, out):
    if fmt == "rar":
        flags = ["-cfg-", "-idq", f"-mt{threads}"]
        return ([exe, "a", *flags, "-s", f"-m{LEVELS[preset]}", archive, "--", source.name],
                [exe, "x", *flags, archive, str(out) + os.sep])
    return ([exe, "create", archive, source.name, "--preset", preset, "--threads", str(threads)],
            [exe, "extract", archive, out, "--threads", str(threads)])


def measure(a, source):
    size, fingerprint = identity(source)
    snapshot = tree(source)
    files = sum(v is not None for v in snapshot.values())
    if a.subset and (files != len(SUBSET) or size != 50220406):
        raise ValueError("Unexpected Silesia subset")
    tools = {"qfold": a.cli, "rar": a.rar}
    hashes = {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in tools.items()}
    digests = {}
    with a.csv.open("x", encoding="utf8", newline="") as output:
        w = csv.writer(output, lineterminator="\n")
        w.writerow(FIELDS)
        for threads in a.threads:
            pin(threads)
            base = [source.name, size, files, len(snapshot) - files, threads]
            for trial in range(a.rounds + 1):
                start = trial % len(a.presets)
                presets = a.presets[start:] + a.presets[:start]
                methods = list(tools)[::-1] if trial % 2 else list(tools)
                pairs = [(p, f) for p in presets for f in methods]
                for pos, (preset, fmt) in enumerate(pairs, 1):
                    with tempfile.TemporaryDirectory(dir=a.work) as tmp:
                        archive = Path(tmp) / f"backup.{fmt}"
                        out = Path(tmp) / "restore"
                        create, extract = commands(tools[fmt], source, fmt, preset, threads, archive, out)
                        cm, cp = timed(create, source.parent)
                        em, ep = timed(extract, a.work)
                        verify(source, out, snapshot)
                        if tree(source) != snapshot:
                            raise ValueError("Input changed during comparison")
                        with archive.open("rb") as stream:
                            digest = hashlib.file_digest(stream, "sha256").digest()
                        key = threads, preset, fmt
                        if digests.setdefault(key, digest) != digest:
                            raise ValueError(f"Changed archive digest for {key}")
                        row = [*base, trial, pos, preset, fmt, archive.stat().st_size,
                               cm, cp, em, ep, "yes", fingerprint, hashes[fmt]]
                        print(*row[:15], flush=True)
                        w.writerow(row)
                        output.flush()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "work", "csv", "cli", "rar"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--threads", nargs="+", type=int, choices=(1, 8), default=[1, 8])
    p.add_argument("--presets", nargs="+", choices=LEVELS, default=list(LEVELS))
    p.add_argument("--rounds", type=int, default=2, help="Measured rounds after warmup")
    p.add_argument("--subset", action="store_true", help="Use six Silesia files under 48 MiB")
    a = p.parse_args()
    if sys.platform != "win32" or sys.maxsize < 2 ** 32:
        p.error("Requires Windows x64 and logical CPUs 0 through 15")
    if a.rounds < 2 or a.rounds % 2 or any(len(b) != len(set(b)) for b in (a.threads, a.presets)):
        p.error("Use positive, even round counts and distinct presets and thread limits")
    for field in ("source", "work", "cli", "rar"):
        setattr(a, field, getattr(a, field).resolve(strict=True))
    if not a.work.is_dir() or any(path.is_relative_to(a.source) for path in (a.work, a.csv.resolve())):
        p.error("Work and output must be outside the corpus")
    if a.source.name not in PUBLIC or a.subset and a.source.name != "silesia":
        p.error("Use the pinned canterbury or silesia folder, --subset only for silesia")
    tree(a.source)
    if identity(a.source) != PUBLIC[a.source.name]:
        p.error("Input does not match the pinned public corpus")
    print(subprocess.check_output([a.cli, "--version"], text=True).strip())
    print(subprocess.check_output([a.rar, "-?"], stderr=subprocess.STDOUT).splitlines()[1].decode())
    if a.subset:
        with tempfile.TemporaryDirectory(dir=a.work) as tmp:
            selected = Path(tmp) / "silesia-six"
            selected.mkdir()
            for name in SUBSET:
                shutil.copy2(a.source / name, selected / name)
            measure(a, selected)
    else:
        measure(a, a.source)


if __name__ == "__main__":
    main()
