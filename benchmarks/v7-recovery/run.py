"""Run identical 0.6.0 retention archives through the old and new lab readers."""
import argparse
import csv
import hashlib
import itertools
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-followup"))
from versions import fixtures

from archive_trials import peak_kib


def source_pairs(root, args):
    for i, (new, base) in enumerate(fixtures(root, args)):
        platform = "crate" if i < 5 else ("windows", "ubuntu", "macos")[(i - 5) // 2]
        yield platform, new, base

    # Above the cache cap, move the last 4 MiB to the start. This forces
    # backward seeks and exercises the spill file on the same volume.
    base, new = root / "large-base.bin", root / "large-update.bin"
    data = hashlib.shake_256(b"v7-spill-probe").digest((36 << 20) + 7)
    base.write_bytes(data)
    cut = -(4 << 20)
    new.write_bytes(data[cut:] + b"added" + data[:cut])
    yield "synthetic", new, base


def measure(old, new, platform, current, base, root, writer):
    def retain(src, name, *args):
        subprocess.run([old, "retain", src, root / name, *args], check=True,
                       stdout=subprocess.DEVNULL, cwd=root)
        result, = root.glob(name + ".*")
        return result

    first = retain(base, "base")
    full = retain(current, "full")
    choice = retain(current, "selected", first)
    delta = choice.suffix == ".q7lab"
    if choice.stat().st_size > full.stat().st_size:
        raise ValueError("Expected size guard")
    if platform == "synthetic" and not delta:
        raise ValueError("Large-base test requires an incremental archive")
    args = [choice, *([first] if delta else [])]
    methods = {"old": (old, args), "new": (new, args), "full": (new, [full])}
    expected = current.read_bytes()
    base_size = base.stat().st_size
    meta = [platform, current.name, hashlib.sha256(base.read_bytes()).hexdigest(),
            hashlib.sha256(expected).hexdigest(), base_size, len(expected), first.stat().st_size,
            full.stat().st_size, choice.suffix, choice.stat().st_size]

    # Discard one warmup of each. Each method then occupies every slot twice.
    orders = [tuple(methods), *itertools.permutations(methods)]
    for i, order in enumerate(orders):
        for j, method in enumerate(order):
            exe, (arc, *refs) = methods[method]
            with tempfile.TemporaryDirectory(dir=root) as folder:
                output = Path(folder) / "restored"
                start = time.perf_counter_ns()
                with subprocess.Popen([exe, "recover", arc, output, *refs], cwd=folder,
                                      stdin=subprocess.DEVNULL, stdout=subprocess.PIPE) as proc:
                    report, _ = proc.communicate()
                    elapsed = (time.perf_counter_ns() - start) / 1e6
                    if proc.returncode:
                        raise subprocess.CalledProcessError(proc.returncode, proc.args)
                    peak = peak_kib(proc)
                if output.read_bytes() != expected or list(output.parent.iterdir()) != [output]:
                    raise ValueError(f"Failed restore or unclean scratch folder for {current}")
                # Logical scratch beyond staged output. Old recovery always
                # materializes one raw base. New recovery reports actual spooling.
                scratch = 0
                if refs:
                    scratch = base_size
                    if method == "new":
                        match = re.search(rb"base_scratch_bytes=(\d+)", report)
                        if not match:
                            raise ValueError(report)
                        scratch = int(match[1])
                        if scratch != (base_size if base_size > (32 << 20) else 0):
                            raise ValueError("Unexpected spill")
                if i:
                    writer.writerow([*meta, method, i, j + 1, round(elapsed, 4), peak, scratch, "yes"])
                    sys.stdout.flush()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("old", "new", "cache", "before", "after"):
        p.add_argument(key, type=Path)
    args = p.parse_args()
    old, new = args.old.resolve(strict=True), args.new.resolve(strict=True)
    if old.samefile(new):
        p.error("Provide two separate builds")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("platform name base_sha256 new_sha256 base_bytes new_bytes "
                     "compressed_base full_bytes selected selected_bytes mode run "
                     "position restore_ms peak_kib base_scratch_bytes verified").split())
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for platform, current, base in source_pairs(root, args):
            with tempfile.TemporaryDirectory(dir=root) as pair:
                measure(old, new, platform, current, base, Path(pair), writer)


if __name__ == "__main__":
    main()
