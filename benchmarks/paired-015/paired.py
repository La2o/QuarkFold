"""Compare v6 Balanced to published 0.14.0 or a pinned build on Windows or Linux."""
import argparse
import csv
import ctypes
import hashlib
import os
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
import sys
import tarfile
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-real"))
from run import timed, tree, verify
from archive_trials import identity

PINNED = "03f99726b6b712634d3e8a5a44937ea14bae87e6"
PACKAGES = {
    "QuarkFold-Linux-x64.tar.gz": "e68826e7d5170e2f770f48331e0c9dd53770a734f6a26afbb3e40f9f9b8e1549",
    "QuarkFold-Windows-x64.zip": "e0fb9de6f813ca8cffeb457ce8a92ed62b5cdd64adcdc2c9dcc131cb71d161a2",
}
SILESIA = (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825")
FIELDS = ("threads phase writer reader round position input_bytes archive_bytes "
          "ms peak_kib archive_sha256 verified").split()


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def cli_from_release(package, work):
    if PACKAGES.get(package.name) != digest(package):
        raise ValueError("Wrong 0.14.0 package or SHA-256")
    if sys.platform == "win32":
        cli = work / "quarkfold.exe"
        with zipfile.ZipFile(package) as src:
            cli.write_bytes(src.read(cli.name))
    else:
        cli = work / "quarkfold"
        with tarfile.open(package) as src:
            cli.write_bytes(src.extractfile("QuarkFold/quarkfold").read())
        cli.chmod(0o700)
    return cli


def cli_from_checkout(root):
    root = root.resolve(strict=True)
    git = ["git", "-C", root]
    if subprocess.check_output([*git, "rev-parse", "HEAD"], text=True).strip() != PINNED:
        raise ValueError("Unexpected baseline commit")
    if subprocess.check_output([*git, "status", "--porcelain"]):
        raise ValueError("Baseline checkout has local changes")
    name = "quarkfold.exe" if sys.platform == "win32" else "quarkfold"
    return (root / "target" / "release" / name).resolve(strict=True)


def programs_for(args, work):
    candidate = args.candidate.resolve(strict=True)
    if args.pinned_root is None:
        label, baseline = "0.14.0", cli_from_release(args.package, work)
    else:
        label, baseline = PINNED[:7], cli_from_checkout(args.pinned_root)
    if baseline.samefile(candidate):
        raise ValueError("Use separate baseline and candidate builds")
    return {label: baseline, "candidate": candidate}


def stage(corpus, source):
    source.mkdir()
    total = 0
    for archive in sorted(corpus.glob("*.zip")):
        with zipfile.ZipFile(archive) as z:
            item, = z.infolist()
            name = Path(item.filename).name
            total += item.file_size
            if not name.replace("-", "").isalnum() or total > SILESIA[0]:
                raise ValueError("Unexpected Silesia member")
            with z.open(item) as src, (source / name).open("xb") as dst:
                shutil.copyfileobj(src, dst)
    if identity(source) != SILESIA:
        raise ValueError("Unexpected Silesia input paths or content")


def affinity():
    """Return the available CPUs and a setter inherited by child processes."""
    if sys.platform == "linux":
        return sorted(os.sched_getaffinity(0)), lambda cpus: os.sched_setaffinity(0, cpus)
    if sys.platform != "win32" or ctypes.sizeof(ctypes.c_void_p) != 8:
        raise RuntimeError("Requires Windows x64 or Linux")
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    current = ctypes.c_void_p(-1)
    mask, system = ctypes.c_size_t(), ctypes.c_size_t()
    if not kernel.GetProcessAffinityMask(current, ctypes.byref(mask), ctypes.byref(system)):
        raise ctypes.WinError(ctypes.get_last_error())

    def pin(cpus):
        selected = ctypes.c_size_t(sum(1 << n for n in cpus))
        if not kernel.SetProcessAffinityMask(current, selected):
            raise ctypes.WinError(ctypes.get_last_error())

    return [n for n in range(64) if mask.value & (1 << n)], pin


def rotated(items, trial):
    offset = trial % len(items)
    return items[offset:] + items[:offset]


def measure(source, work, programs, threads, tmpfs, rounds=4):
    snapshot = tree(source)
    size = sum(v[0] for v in snapshot.values() if v)
    flags = ["--threads", str(threads)]
    archives = {}
    rows = []
    names = list(programs)
    # Retain the first archive for every read. Later creations must be byte identical.
    for trial in range(3):
        for pos, name in enumerate(rotated(names, trial), 1):
            archive = work / f"{threads}-{name}-{trial}.qfold"
            elapsed, peak = timed([programs[name], "create", archive, source.name,
                                   "--preset", "balanced", *flags], source.parent)
            with archive.open("rb") as stream:
                if stream.read(8) != b"QFAR\r\n\x1a\x06":
                    raise ValueError("Expected QFold v6")
            fingerprint = digest(archive)
            rows.append([threads, "create", name, "-", trial, pos, size,
                         archive.stat().st_size, elapsed, peak, fingerprint, "yes"])
            if trial == 0:
                archives[name] = (archive, fingerprint)
            elif fingerprint != archives[name][1]:
                raise ValueError("Inconsistent archive for the same writer and thread limit")
            else:
                archive.unlink()
    # Compare native combinations and cross-reads. Vary phase and pair order.
    phases = [("test", None), ("extract-fs", work)]
    if tmpfs is not None:
        phases.append(("extract-ram", tmpfs))
    pairs = [(writer, reader) for writer in names for reader in names]
    for trial in range(rounds + 1):
        for phase, location in rotated(phases, trial):
            for pos, (writer, reader) in enumerate(rotated(pairs, trial), 1):
                archive, fingerprint = archives[writer]
                cli = programs[reader]
                if location is None:
                    elapsed, peak = timed([cli, "test", archive, *flags], work)
                else:
                    with tempfile.TemporaryDirectory(dir=location) as tmp:
                        dest = Path(tmp) / "restored"
                        elapsed, peak = timed([cli, "extract", archive, dest, *flags], work)
                        verify(source, dest, snapshot)
                rows.append([threads, phase, writer, reader, trial, pos, size,
                             archive.stat().st_size, elapsed, peak, fingerprint, "yes"])
    if tree(source) != snapshot or any(digest(p) != h for p, h in archives.values()):
        raise ValueError("Source or archive changed")
    return rows


def report(rows):
    groups = {}
    for threads, phase, writer, reader, trial, _, size, n, ms, peak, _, _ in rows:
        if trial:
            groups.setdefault((threads, phase, writer, reader, size, n), []).append((ms, peak))
    lines = [
        "| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |",
        "|---:|---|---|---|---:|---:|---:|---:|---:|",
    ]
    for (threads, phase, writer, reader, size, n), runs in groups.items():
        times, peaks = zip(*runs)
        ms = median(times)
        lines.append(f"| {threads} | {phase} | {writer} | {reader} | {len(times)} | "
                     f"{n:,} | {ms:,.2f} | {size / 1048576 * 1000 / ms:,.2f} | "
                     f"{median(peaks) / 1024:,.2f} |")
    return "\n".join(lines)


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    baseline = parser.add_mutually_exclusive_group(required=True)
    baseline.add_argument("--package", type=Path, help="Original 0.14.0 release package")
    baseline.add_argument("--pinned-root", type=Path, help=f"Clean {PINNED[:7]} checkout with its own target/release")
    for name in ("candidate", "corpus", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    return parser.parse_args(argv)


def main():
    args = arguments()
    cpus, pin = affinity()
    tmpfs = None
    if sys.platform == "linux":
        os.environ["QFOLD_GNU_TIME"] = "1"
        tmpfs = Path("/dev/shm")
        if not tmpfs.is_mount() or shutil.disk_usage(tmpfs).free < SILESIA[0] + (64 << 20):
            raise ValueError("Need /dev/shm with space for a Silesia restore")
        model = next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                      if line.startswith("model name")), platform.processor())
    else:
        model = platform.processor()
    out = args.out
    out.mkdir()
    with tempfile.TemporaryDirectory(dir=os.environ.get("RUNNER_TEMP")) as tmp:
        work = Path(tmp).resolve()
        programs = programs_for(args, work)
        lines = [f"## Silesia · Balanced · {sys.platform}", "",
                 f"{model}, {len(cpus)} logical CPUs available.",
                 f"Candidate commit: `{os.environ.get('GITHUB_SHA', 'local')}`."]
        if args.pinned_root is not None:
            lines.append(f"Baseline commit: `{PINNED}`.")
        lines.append("")
        for label, cli in programs.items():
            version = subprocess.check_output([cli, "--version"], text=True).strip()
            if label != "candidate" and version != "quarkfold 0.14.0":
                raise ValueError("Unexpected baseline version")
            lines.append(f"- {label} · {version} · SHA-256 `{digest(cli)}`")
        source = work / "silesia"
        stage(args.corpus, source)
        rows = []
        try:
            for count in sorted({1, min(8, len(cpus))}):
                print(f"Balanced, {count} CPU(s), RAM destination: {bool(tmpfs)}", flush=True)
                pin(cpus[:count])
                rows.extend(measure(source, work, programs, count, tmpfs))
        finally:
            pin(cpus)
        if identity(source) != SILESIA:
            raise ValueError("Source changed")
    lines.extend(["", "Medians exclude round zero. All full restores matched byte for byte. "
                  "Test verifies without writing files. FS uses the runner filesystem with normal caching. "
                  "RAM uses Linux tmpfs for restored output only.", "", report(rows), ""])
    with (out / "runs.csv").open("x", encoding="utf8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(FIELDS)
        writer.writerows(rows)
    summary = "\n".join(lines)
    (out / "results.md").write_text(summary, encoding="utf8", newline="\n")
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as step:
            step.write(summary)


if __name__ == "__main__":
    main()
