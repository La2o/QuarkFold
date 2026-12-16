"""Check both reader versions against the locally generated benchmark archives."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-bsc"))
from measure import TRUST, cases, digest, frames, restore


def hashes(folder):
    with (folder / "creation.csv").open(newline="", encoding="utf8") as f:
        return {(r["group"], r["input"]): r["archive_sha256"] for r in csv.DictReader(f)}


def verify_pair(args, src, size, sha, old, new):
    keys = old.with_suffix(".txt").read_text(encoding="ascii").splitlines()[1:]
    frames(old, size, sha, args.previous_revision, keys)
    restore(args, src, "compact", old, ",".join(keys))
    if args.previous_revision >= 7:
        # Revision 8 can use parallelism within a single old native frame.
        restore(args, src, "compact-parallel", old, ",".join(keys))
    with new.open("rb") as stream:
        header = stream.read(8)
    if header == b"Q7LAB\r\n" + bytes([args.previous_revision]):
        # Unchanged format. Test the other direction too, with fingerprints
        # from this run's local encoder, never from the archive itself.
        expected, *keys = new.with_suffix(".txt").read_text(encoding="ascii").splitlines()
        if expected != digest(new):
            raise ValueError(f"Changed archive for {new.name}")
        frames(new, size, sha, args.previous_revision, keys)
        restore(args, src, "previous", new, ",".join(keys))
        restore(args, src, "previous-parallel", new, ",".join(keys))
        return
    # The previous reader has no support for the new revision. Check clean rejection
    # even on records that happen to use a shared codec.
    with tempfile.TemporaryDirectory(dir=args.work) as d:
        dest = Path(d) / "output"
        trial = subprocess.run([args.previous_lab, "unpack", new, dest],
                               capture_output=True, check=False)
        if (trial.returncode != 1 or b"Unknown research format" not in trial.stderr
                or list(Path(d).iterdir())):
            raise ValueError(f"Expected clean refusal for {new.name}")


def check(args):
    old_hashes = hashes(args.previous_results)
    new_hashes = hashes(args.results)
    os.environ.pop(TRUST, None)
    for group, name, src, size, sha, _ in cases():
        rel = Path(group) / f"{name}-compact.q7lab"
        old = args.previous_work / rel
        new = args.work / rel
        if digest(old) != old_hashes[group, name] or digest(new) != new_hashes[group, name]:
            raise ValueError(f"Archive mismatch for {rel}")
        verify_pair(args, src, size, sha, old, new)
        print(group, name, "verified", flush=True)

    if args.extra_work:
        from extra import CASES, PACKAGES
        with (args.results / "extra.csv").open(newline="", encoding="utf8") as f:
            expected = {(r["input"], r["method"]): r["archive_sha256"]
                        for r in csv.DictReader(f) if r["round"] == "0"}
        for name, sha in (CASES | PACKAGES).items():
            src = args.extra_work / f"{name}.tar"
            old = args.extra_work / f"{name}-previous.q7lab"
            new = args.extra_work / f"{name}-compact.q7lab"
            if (digest(src) != sha or digest(old) != expected[name, "previous"]
                    or digest(new) != expected[name, "compact"]):
                raise ValueError(f"Extra input or archive changed for {name}")
            verify_pair(args, src, src.stat().st_size, sha, old, new)
            print("extra", name, "verified", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("lab", "work", "previous-lab", "previous-work"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=True)
    parser.add_argument("--previous-revision", type=int, choices=(5, 6, 7, 8), default=5)
    parser.add_argument("--previous-results", type=Path, default=HERE.parent / "v7-restore")
    parser.add_argument("--extra-work", type=lambda s: Path(s).resolve(), help="Also verify the eight whole TARs")
    parser.add_argument("--results", type=Path, default=HERE)
    check(parser.parse_args())
