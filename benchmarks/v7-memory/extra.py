"""Whole TAR controls, optionally including additional Cargo packages."""
import argparse
import csv
import gzip
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import FIELDS, METHODS, TRUST, digest, frames, restore, prepare

CASES = {
    "canterbury": "a251b9d99aca023e1cdb1e335fda520370cb243b72a85e7d5e87e0749593f354",
    "calgary": "ebed77a7f67e70b40840eefd867d8d284c870f11fbdb2a8745fb9ac391ee2601",
}


# Fixed before the v7 mixed-frame extraction trials. Keep the compressed
# package intact and restore the entire uncompressed TAR byte for byte.
PACKAGES = {
    "rar-reader-0.1.0": "8e06b01dd812d2944750243fada280471e1403d72482b6164332480c3b6b3c52",
    "lzma-turbo-0.12.2": "90ace45702106daa51c2b7a972bf2b8c1c38e700db0656494154a857115836dc",
    "winit-0.30.13": "dc2e47595644fba13beb3c27f8423684ad6053a8efea961c028569f70dc46443",
    "epaint_default_fonts-0.33.3": "4a1749b0f239c2cea4cb6a9d34c7d82000b9f5636f8f1d1e89fe24fb1b2967ae",
    "rust-embed-8.14.0": "8b12fd46c28f45544c1b1521df734c7cac0d3082e5c02ad44bae5f2c3704c59c",
    "window-vibrancy-0.8.1": "f2be2598c680b964f5e8a012d1b21558a2a1afc271f1f8631e297ccdaf29ba00",
}


def compare(args, name, sha, writer):
    src = args.work / f"{name}.tar"
    archive = (args.crates / f"{name}.crate" if name in PACKAGES
               else args.inputs / f"{name}.tar.gz")
    with gzip.open(archive, "rb") as stream:
        src.write_bytes(stream.read())
    if digest(src) != sha:
        raise ValueError(f"Unexpected TAR bytes for {name}")
    os.utime(src, (946684800, 946684800))
    size = src.stat().st_size
    methods = METHODS + ("previous",)
    paths = {m: args.work / f"{name}-{m}.q7lab" for m in methods}
    paths["7z"] = args.work / f"{name}.7z"
    paths["v6-fast"] = args.work / f"{name}.qfold"
    for cmd in ([args.seven, "a", "-t7z", "-mx=9", "-mmt=8", "-ms=on", paths["7z"], src.name],
                [args.cli, "create", paths["v6-fast"], src.name, "--preset", "fast", "--threads", "8"],
                [args.lab, "pack", src, paths["v7-pack"]],
                [args.lab, "small", src, paths["v7-small"]]):
        subprocess.run(cmd, cwd=args.work, check=True, stdout=subprocess.DEVNULL)
    records = {"v7-small": frames(paths["v7-small"], size, sha, 4)}
    trust = {}
    for key, lab, rev in (("previous", args.previous_lab, args.revision - 1), ("compact", args.lab, args.revision)):
        target = paths[key]
        prepare(argparse.Namespace(lab=lab, work=args.work), paths["v7-small"], target)
        expected, *ids = target.with_suffix(".txt").read_text(encoding="ascii").splitlines()
        if digest(target) != expected:
            raise ValueError(target)
        records[key] = frames(target, size, sha, rev, ids)
        trust[key] = ",".join(ids)
    for old, new in zip(records["previous"], records["compact"], strict=True):
        if new[0] != old[0] or new[2] != old[2] or new[1] > old[1]:
            raise ValueError(f"Frame exceeds previous budget for {name}")
    hashes = {k: digest(p) for k, p in paths.items()}
    for r in range(len(methods) + 1):
        offset = max(0, r - 1)
        for position, key in enumerate(methods[offset:] + methods[:offset], 1):
            path = paths[key]
            stats = restore(args, src, key, path, trust.get(key))
            blocks = records.get(key, [])
            writer.writerow(["extra", name, size, sha, key, path.stat().st_size, hashes[key],
                             sum(b[1] for b in blocks) if blocks else "",
                             "+".join(b[3] for b in blocks) or key, r, position, *stats, "yes"])
    if digest(src) != sha or any(digest(p) != hashes[k] for k, p in paths.items()):
        raise ValueError("Files changed during trial")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("lab", "previous-lab", "cli", "seven", "work", "inputs", "csv"):
        parser.add_argument("--" + arg, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--revision", type=int, choices=(6, 7), default=6)
    parser.add_argument("--crates", type=Path, help="Cargo registry cache directory with .crate files")
    args = parser.parse_args()
    os.environ.pop(TRUST, None)
    args.work.mkdir(parents=True)
    with args.csv.open("x", newline="", encoding="utf8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(FIELDS)
        for name, sha in (CASES | PACKAGES if args.crates else CASES).items():
            print(name, flush=True)
            compare(args, name, sha, writer)
            f.flush()
