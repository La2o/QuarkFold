"""Run every ordering of the previous, reuse, compact and standalone readers."""
import argparse
import csv
from itertools import permutations
from pathlib import Path
import random
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest

METHODS = ("previous", "reuse", "compact", "7za")
DATASETS = ("calgary", "canterbury")
FIELDS = ("input input_bytes input_sha256 archive_bytes archive_sha256 run "
          "position method extract_ms peak_kib verified").split()


def sequence(dataset, seed):
    orders = list(permutations(METHODS))
    random.Random(f"compact-{seed}-{dataset}").shuffle(orders)
    return [METHODS, *orders]


def run(args):
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    tools = {name: getattr(args, name).resolve(strict=True) for name in METHODS}
    with args.output.open("x", encoding="utf8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(FIELDS)
        for label in DATASETS:
            source = getattr(args, label).resolve(strict=True)
            if source.name != label:
                raise ValueError(f"Expected directory named {label}")
            original = identity(source)
            qf = work / (label + ".qfold")
            solid = work / (label + ".7z")
            if not qf.exists():
                subprocess.run([tools["previous"], "create", qf, source.name, "--threads", "8",
                                "--preset", "small", "--memory-mib", "256"], cwd=source.parent,
                               stdout=subprocess.DEVNULL, check=True)
            if not solid.exists():
                subprocess.run([tools["7za"], "a", "-t7z", "-mx=9", "-ms=on", "-mmt=8",
                                solid, source.name], cwd=source.parent,
                               stdout=subprocess.DEVNULL, check=True)
            packed = {p: (p.stat().st_size, digest(p)) for p in (qf, solid)}
            for r, order in enumerate(sequence(label, args.seed)):
                for pos, method in enumerate(order, 1):
                    with tempfile.TemporaryDirectory(dir=work) as d:
                        dest = Path(d) / "restored"
                        archive = solid if method == "7za" else qf
                        if archive == solid:
                            cmd = [tools[method], "x", "-mmt=8", solid, f"-o{dest}"]
                        else:
                            cmd = [tools[method], "extract", qf, dest, "--threads", "8"]
                        ms, peak = timed(cmd, Path(d))
                        verify(source, dest, False)
                    writer.writerow([label, *original, *packed[archive], r, pos, method, ms, peak, "yes"])
                    f.flush()
            if identity(source) != original or any(digest(p) != v[1] for p, v in packed.items()):
                raise ValueError("Input changed during measurement")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in (*METHODS, *DATASETS, "work", "output"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--seed", type=int, default=1)
    run(parser.parse_args())
