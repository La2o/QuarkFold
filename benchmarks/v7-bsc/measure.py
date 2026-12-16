"""Rerun complete restores from the locked Windows v7-small archive caches.

By default prepare a new work directory, then measure restores. Alternatively use
--prepare-only, inspect the results, then --read-only with the same --work.
Only reuse work directories created locally with this script. The per-archive
trust files contain encoder output and must never come from an archive sender.
"""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

BASE = Path(__file__).resolve().parents[1] / "v7-small"
CACHE = BASE.parents[1] / "artifacts"
sys.path.insert(0, str(BASE))
from trial import CODECS, digest, identity, inputs, timed

ORIGINAL = ("v7-pack", "v7-small", "7z")
METHODS = ("v6-fast", "v7-pack", "v7-small", "compact", "7z")
PARALLEL = {"small-parallel": "v7-small", "compact-parallel": "compact"}
TRUST = "QFOLD_BSC_TRUST"
FIELDS = ("group input bytes sha256 method archive_bytes archive_sha256 payload "
          "codecs round position ms peak_kib verified").split()


def cases():
    single = inputs()
    for group, table, cache in (
        ("single", "pack.csv", CACHE / "no-loss/trial"),
        ("full", "silesia.csv", CACHE / "release090/whole"),
    ):
        rows = {}
        with (BASE / table).open(newline="", encoding="utf8") as f:
            for row in csv.DictReader(f):
                if row.get("phase", "pack") == "pack" and row["method"] in ORIGINAL:
                    rows.setdefault(row["input"], {})[row["method"]] = row
        if len(rows) != (23 if group == "single" else 12):
            raise ValueError(f"Incomplete baseline in {table}")
        for name, records in rows.items():
            if group == "single":
                kind, n, tree = single[name]
                parent = cache / "prefixes" if kind == "samples" else CACHE / "round071/locked"
                if identity(parent / name) != (n, tree):
                    raise ValueError(f"Changed input tree for {name}")
                src, = (parent / name).iterdir()
            else:
                src = CACHE / "silesia" / name
            size, sha = src.stat().st_size, digest(src)
            paths = {}
            for method in ORIGINAL:
                row = records[method]
                ext = "7z" if method == "7z" else "q7lab"
                paths[method] = path = cache / f"{name}-{method}.{ext}"
                if (row["verified"] != "yes" or size != int(row["bytes"])
                        or sha != row.get("member_sha256", row.get("sha"))
                        or (group == "single" and row["sha256"] != tree)
                        or path.stat().st_size != int(row["archive_bytes"])
                        or digest(path) != row.get("archive_sha256", row.get("archive_sha"))):
                    raise ValueError(f"Changed source or archive for {path}")
            yield group, name, src, size, sha, paths


def frames(path, size, sha, revision, trusted=()):
    result = []
    fingerprints = []
    with path.open("rb") as f:
        if f.read(21) != struct.pack("<7sBQ5x", b"Q7LAB\r\n", revision, size):
            raise ValueError(f"Unexpected header in {path}")
        left = size
        while left:
            tag, n, packed, crc = struct.unpack("<BIII", f.read(13))
            if n != min(left, 4 << 20) or not 0 < packed <= n:
                raise ValueError(f"Unexpected frame in {path}")
            data = f.read(packed)
            if len(data) != packed:
                raise ValueError(f"Truncated frame in {path}")
            if revision >= 5 and tag in (17, 18):
                if packed < 28:
                    raise ValueError(f"Short BSC header in {path}")
                codec = ("Wrap" if tag == 18 else "") + f"BSC{(data[8] >> 5) & 7}"
                fingerprints.append(hashlib.sha256(data).hexdigest())
            elif revision >= 8 and tag == 22:
                codec = "JPEG"
            elif revision >= 7 and tag == 21:
                codec = "Mixed"
                fingerprints.append(hashlib.sha256(data).hexdigest())
            elif revision >= 6 and tag in (19, 20):
                codec = "Pairs" if tag == 19 else "Lanes"
            elif revision >= 5 and tag == 16:
                codec = "Predictor"
            else:
                codec = CODECS[tag]
            result.append((n, packed, crc, codec))
            left -= n
        if f.read(32).hex() != sha or len(f.read(5)) != 4:
            raise ValueError(f"Unexpected trailer in {path}")
    if fingerprints != list(trusted):
        raise ValueError(f"BSC frames differ from encoder fingerprints for {path}")
    return result


def prepare(a, old, new):
    result = subprocess.run([a.lab, "refine", old, new], cwd=a.work, check=True,
                            stdout=subprocess.PIPE, text=True)
    lines = [line[6:] for line in result.stdout.splitlines() if line.startswith("trust=")]
    if any(not re.fullmatch("[0-9a-fA-F]{64}", line) for line in lines):
        raise ValueError(f"Malformed trust output for {new}")
    with new.with_suffix(".txt").open("x", encoding="ascii") as out:
        print(digest(new), *lines, sep="\n", file=out)


def restore(a, src, method, path, trust):
    with tempfile.TemporaryDirectory(dir=a.work) as directory:
        dest = Path(directory) / "output"
        threads = 8 if method.endswith("-parallel") else 1
        if method in ("v6-fast", "v6-fast-parallel"):
            cmd = [a.cli, "extract", path, dest, "--threads", str(threads)]
            result = dest / src.name
        elif method in ("7z", "7z-parallel"):
            cmd = [a.seven, "x", f"-mmt={threads}", path, f"-o{dest}"]
            result = dest / src.name
        else:
            lab = a.previous_lab if method.startswith("previous") else a.lab
            cmd = [lab, "unpack-parallel" if method.endswith("-parallel") else "unpack", path, dest]
            result = dest
        if trust:
            os.environ[TRUST] = trust
        try:
            stats = timed(cmd, a.work)
        finally:
            os.environ.pop(TRUST, None)
        if list(result.parent.iterdir()) != [result] or src.read_bytes() != result.read_bytes():
            raise ValueError(f"Unexpected restore for {path}")
        return stats


PARALLEL_SINGLE = {"v6-fast-parallel": "v6-fast", "previous-parallel": "previous",
                   "compact-parallel": "compact", "7z-parallel": "7z"}


def rotate(a, src, paths, fingerprints, blocks, group, name, size, sha, methods, parallel, writer, out):
    metadata = {}
    for m in methods:
        key = parallel.get(m, m)
        records = blocks.get(key, [])
        path = paths[key]
        metadata[m] = [group, name, size, sha, m, path.stat().st_size, digest(path),
                       sum(b[1] for b in records) if records else "",
                       "+".join(b[3] for b in records) or key]
    # After warmup every method occupies each position in this rotation once.
    for r in range(len(methods) + 1):
        offset = max(0, r - 1)
        for pos, m in enumerate(methods[offset:] + methods[:offset], 1):
            key = parallel.get(m, m)
            stats = restore(a, src, m, paths[key], fingerprints.get(key))
            writer.writerow([*metadata[m], r, pos, *stats, "yes"])
            out.flush()


def run(a, writer=None, out=None):
    for group, name, src, size, sha, paths in cases():
        print("read" if writer else "prepare", group, name, flush=True)
        paths["compact"] = new = a.work / group / f"{name}-compact.q7lab"
        paths["v6-fast"] = fast = a.work / group / f"{name}-fast.qfold"
        if not writer:
            subprocess.run([a.cli, "create", fast, src.name, "--preset", "fast", "--threads", "8"],
                           cwd=src.parent, check=True, stdout=subprocess.DEVNULL)
            prepare(a, paths["v7-small"], new)
        expected, *trust = new.with_suffix(".txt").read_text(encoding="ascii").splitlines()
        hashes = {key: digest(p) for key, p in paths.items()}
        if hashes["compact"] != expected or any(not re.fullmatch("[0-9a-fA-F]{64}", s) for s in trust):
            raise ValueError(f"Changed archive or invalid trust file for {new}")
        blocks = {"v7-small": frames(paths["v7-small"], size, sha, 4),
                  "compact": frames(new, size, sha, a.revision, trust)}
        serial = METHODS
        parallel = PARALLEL.copy()
        if a.parallel_controls:
            parallel.update({"v6-fast-parallel": "v6-fast", "7z-parallel": "7z"})
        fingerprints = {"compact": ",".join(trust)}
        baseline = "v7-small"
        if a.previous_lab:
            baseline = "previous"
            paths[baseline] = previous = a.previous_work / group / new.name
            expected, *keys = previous.with_suffix(".txt").read_text(encoding="ascii").splitlines()
            hashes[baseline] = digest(previous)
            if hashes[baseline] != expected or hashes[baseline] != a.reference[group, name]:
                raise ValueError(f"Previous archive differs from the published measurements for {name}")
            blocks[baseline] = frames(previous, size, sha, a.previous_revision, keys)
            fingerprints[baseline] = ",".join(keys)
            serial = METHODS + ("previous",)
            parallel["previous-parallel"] = baseline
        for old, current in zip(blocks[baseline], blocks["compact"], strict=True):
            if current[0] != old[0] or current[1] > old[1] or current[2] != old[2]:
                raise ValueError(f"Changed frame or payload over budget in {new}")
        if not writer:
            continue
        methods = serial + tuple(parallel) if len(blocks["compact"]) > 1 else serial
        rotate(a, src, paths, fingerprints, blocks, group, name, size, sha,
               methods, parallel, writer, out)
        if a.parallel_frames and len(blocks["compact"]) == 1:
            rotate(a, src, paths, fingerprints, blocks, group, name, size, sha,
                   tuple(PARALLEL_SINGLE), PARALLEL_SINGLE, writer, out)
        if digest(src) != sha or any(digest(p) != hashes[key] for key, p in paths.items()):
            raise ValueError(f"Source or archive changed for {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--parallel-frames", action="store_true",
                        help="Also run a separate parallel rotation on one-frame inputs")
    parser.add_argument("--parallel-controls", action="store_true",
                        help="Include v6 Fast and 7-Zip with eight threads requested on full files")
    parser.add_argument("--revision", type=int, choices=(5, 6, 7, 8), default=5)
    parser.add_argument("--previous-revision", type=int, choices=(5, 6, 7, 8), default=5)
    parser.add_argument("--previous-csv", type=Path, default=BASE.parent / "v7-bsc" / "creation.csv")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare-only", action="store_true")
    mode.add_argument("--read-only", action="store_true")
    for key in ("lab", "cli", "seven", "work", "csv", "previous-lab", "previous-work"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=key in ("cli", "lab", "work"))
    args = parser.parse_args()
    if args.parallel_frames and not args.previous_lab:
        parser.error("--parallel-frames requires a paired comparison")
    if bool(args.previous_work) != bool(args.previous_lab):
        parser.error("The paired comparison requires --previous-lab and --previous-work together")
    if args.previous_lab:
        with args.previous_csv.open(newline="", encoding="utf8") as f:
            args.reference = {(r["group"], r["input"]): r["archive_sha256"] for r in csv.DictReader(f)}
    if not args.prepare_only and (args.csv is None or args.seven is None):
        parser.error("Restores require --seven and --csv")
    os.environ.pop(TRUST, None)
    if not args.read_only:
        args.work.mkdir(parents=True)
        for group in ("single", "full"):
            (args.work / group).mkdir()
        run(args)
    if not args.prepare_only:
        with args.csv.open("x", newline="", encoding="utf8") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow(FIELDS)
            run(args, w, f)
