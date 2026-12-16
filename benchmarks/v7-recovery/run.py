"""Run identical retention archives through the old and new lab readers."""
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
    if args.stream:
        # A permutation of 24 unique blocks. Include insertions to move
        # target offsets and force non-monotonic base references.
        base, new = root / "seek-base.bin", root / "seek-update.bin"
        block = 4 << 20
        data = hashlib.shake_256(b"v7-seek-probe").digest(24 * block)
        base.write_bytes(data)
        with new.open("wb") as dst:
            for i in range(24):
                start = ((11 * i + 7) % 24) * block
                dst.write(data[start:start + block])
                dst.write(b"extra")
        yield "synthetic", new, base

        if args.grouped:
            # Move a 2 MiB tail to the front of every 8 MiB group. The
            # completed prefix can advance eight times before the end.
            base, new = root / "group-base.bin", root / "group-update.bin"
            data = hashlib.shake_256(b"v7-group-probe").digest(64 << 20)
            base.write_bytes(data)
            with new.open("wb") as dst:
                for start in range(0, len(data), 8 << 20):
                    cut = start + (6 << 20)
                    dst.write(data[cut:start + (8 << 20)])
                    dst.write(data[start:cut])
            yield "synthetic", new, base


def measure(old, new, platform, current, base, root, writer, stream, cache_reader=None,
            record_rereads=False):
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
    if cache_reader:
        methods["cache"] = (cache_reader, args)
    expected = current.read_bytes()
    base_size = base.stat().st_size
    meta = [platform, current.name, hashlib.sha256(base.read_bytes()).hexdigest(),
            hashlib.sha256(expected).hexdigest(), base_size, len(expected), first.stat().st_size,
            full.stat().st_size, choice.suffix, choice.stat().st_size]

    # Discard one warmup of each. Each method then occupies every slot twice.
    if cache_reader:
        # Two four-way balanced Latin squares, including each reverse order.
        keys = tuple(methods)
        orders = [keys]
        for seed in ((0, 1, 3, 2), (0, 3, 1, 2)):
            orders.extend(tuple(keys[(k + i) % 4] for k in seed) for i in range(4))
    else:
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
                    if method == "new" or stream:
                        match = re.search(rb"base_scratch_bytes=(\d+)", report)
                        if not match:
                            raise ValueError(report)
                        scratch = int(match[1])
                        expected_scratch = base_size if base_size > (32 << 20) else 0
                        if stream and method == "new" and b"reader=stream" not in report:
                            raise ValueError(f"Did not schedule {current.name}")
                        if b"reader=stream" in report:
                            expected_scratch = 0
                        if scratch != expected_scratch:
                            raise ValueError("Unexpected spill")
                extra = []
                if cache_reader or record_rereads:
                    # Earlier builds lack the reread counter. Keep those
                    # entries blank rather than assuming no bytes were read.
                    replay = ""
                    if refs and (record_rereads or method == "new" or b"target_reread_bytes=" in report):
                        match = re.search(rb"target_reread_bytes=(\d+)", report)
                        if not match or int(match[1]) > len(expected):
                            raise ValueError("Missing or invalid output reread count")
                        replay = int(match[1])
                    extra = [replay]
                if i:
                    writer.writerow([*meta, method, i, j + 1, round(elapsed, 4), peak, scratch, *extra, "yes"])
                    sys.stdout.flush()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("old", "new", "cache", "before", "after"):
        p.add_argument(key, type=Path)
    p.add_argument("--stream", action="store_true",
                   help="Compare the bounded cache to scheduled recovery. Add the 96 MiB seek case.")
    p.add_argument("--cache-reader", type=Path,
                   help="Add the e8d463a reader, use eight four-way rounds and record target rereads.")
    p.add_argument("--record-rereads", action="store_true",
                   help="Require logical output reread counts on both patch readers.")
    p.add_argument("--grouped", action="store_true",
                   help="Include a 64 MiB file with eight local moves in the stream test.")
    args = p.parse_args()
    if args.grouped and not args.stream:
        p.error("--grouped requires --stream")
    if args.record_rereads and (not args.stream or args.cache_reader):
        p.error("--record-rereads requires --stream and two readers without --cache-reader")
    if args.cache_reader:
        if not args.stream:
            p.error("--cache-reader requires --stream")
        args.cache_reader = args.cache_reader.resolve(strict=True)
    old, new = args.old.resolve(strict=True), args.new.resolve(strict=True)
    if old.samefile(new):
        p.error("Provide two separate builds")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    fields = ("platform name base_sha256 new_sha256 base_bytes new_bytes "
              "compressed_base full_bytes selected selected_bytes mode run "
              "position restore_ms peak_kib base_scratch_bytes").split()
    if args.cache_reader or args.record_rereads:
        fields.append("target_reread_bytes")
    writer.writerow([*fields, "verified"])
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for platform, current, base in source_pairs(root, args):
            with tempfile.TemporaryDirectory(dir=root) as pair:
                measure(old, new, platform, current, base, Path(pair), writer, args.stream,
                        args.cache_reader, args.record_rereads)


if __name__ == "__main__":
    main()
