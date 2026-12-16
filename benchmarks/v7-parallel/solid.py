"""One archive per writer, one requested thread, full Silesia directory."""
import argparse
import csv
from pathlib import Path
import subprocess
import sys
import tempfile
from statistics import median

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest


def compare(args):
    source = args.source
    with (HERE.parent / "v7-entropy/read.csv").open(newline="", encoding="utf8") as f:
        expected = {r["input"]: r["sha256"] for r in csv.DictReader(f)
                    if r["group"] == "full" and r["round"] == "0" and r["method"] == "compact"}
    if len(expected) != 12 or {p.name: digest(p) for p in source.iterdir()} != expected:
        raise ValueError("Expected the twelve unchanged Silesia files")
    size, tree = identity(source)
    args.work.mkdir(parents=True)
    archives = {"small": args.work / "small.qfold", "lzma2": args.work / "lzma2.7z",
                "ppmd": args.work / "ppmd.7z"}
    hashes = {}
    for name, archive in archives.items():
        print("create", name, flush=True)
        if name == "small":
            cmd = [args.cli, "create", archive, source.name, "--preset", "small", "--threads", "1"]
        else:
            codec = "PPMd" if name == "ppmd" else "LZMA2"
            cmd = [args.seven, "a", "-t7z", "-mx=9", "-m0=" + codec, "-ms=on", "-mmt=1",
                   archive, source.name]
        subprocess.run(cmd, cwd=source.parent, check=True, stdout=subprocess.DEVNULL)
        if name != "small":
            listing = subprocess.check_output([args.seven, "l", "-slt", archive], text=True)
            method = next(line for line in listing.splitlines() if line.startswith("Method = "))
            if (codec.casefold() not in method.casefold() or "Solid = +" not in listing.splitlines()
                    or "Blocks = 1" not in listing.splitlines()):
                raise ValueError(f"Unexpected 7z settings for {name}")
            print(method, flush=True)
        hashes[name] = digest(archive)

    methods = list(archives)
    measured = {m: [] for m in methods}
    with args.csv.open("x", newline="", encoding="utf8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("bytes tree_sha256 method archive_bytes archive_sha256 round position ms peak_kib verified".split())
        for trial in range(len(methods) + 1):
            offset = max(0, trial - 1)
            for pos, name in enumerate(methods[offset:] + methods[:offset], 1):
                archive = archives[name]
                with tempfile.TemporaryDirectory(dir=args.work) as folder:
                    dest = Path(folder) / "out"
                    cmd = ([args.cli, "extract", archive, dest, "--threads", "1"] if name == "small"
                           else [args.seven, "x", "-mmt=1", archive, f"-o{dest}"])
                    ms, peak = timed(cmd, args.work)
                    verify(source, dest, False)
                writer.writerow([size, tree, name, archive.stat().st_size, hashes[name],
                                 trial, pos, ms, peak, "yes"])
                out.flush()
                if trial:
                    measured[name].append(ms)
                print(trial, name, ms, flush=True)
    if identity(source) != (size, tree) or any(digest(archives[m]) != hashes[m] for m in methods):
        raise ValueError("Input or archive changed during the test")
    for name in methods:
        print(name, archives[name].stat().st_size, median(measured[name]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("source", "work", "csv", "cli", "seven"):
        parser.add_argument("--" + arg, type=lambda s: Path(s).resolve(), required=True)
    compare(parser.parse_args())
