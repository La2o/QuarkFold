"""Measure single-thread creation plus immediate extraction on the locked TARs."""
import argparse
import csv
import hashlib
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import identity, timed, verify
from samples import frame_types


def trial(method, cli, source, root):
    with tempfile.TemporaryDirectory(dir=root) as folder:
        out = Path(folder) / "restored"
        if method == "7z":
            arc = Path(folder) / "data.7z"
            create = [cli, "a", "-t7z", "-mx=9", "-mmt=1", "-ms=on", arc, source.name]
            extract = [cli, "x", "-mmt=1", arc, f"-o{out}"]
        else:
            arc = Path(folder) / "data.qfold"
            create = [cli, "create", arc, source.name, "--preset", "small", "--threads", "1"]
            extract = [cli, "extract", arc, out, "--threads", "1"]
        enc = timed(create, source.parent)
        dec = timed(extract, folder)
        verify(source, out, False)
        with arc.open("rb") as data:
            digest = hashlib.file_digest(data, "sha256").hexdigest()
            data.seek(0)
            frames = frame_types(data) if method != "7z" else ""
        return arc.stat().st_size, digest, frames, *enc, *dec


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("reference", "candidate", "seven", "work"):
        parser.add_argument(key, type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    args = parser.parse_args()
    methods = [(key, path.resolve(strict=True)) for key, path in (
        ("reference", args.reference), ("candidate", args.candidate), ("7z", args.seven))]
    if len({p for _, p in methods}) != 3:
        parser.error("Choose three distinct executables")
    root = args.work.resolve(strict=True)
    output = csv.writer(sys.stdout, lineterminator="\n")
    output.writerow("input input_bytes input_sha256 method run position archive_bytes archive_sha256 frames "
                    "create_ms create_peak_kib extract_ms extract_peak_kib verified".split())
    for src in args.inputs:
        src = src.resolve(strict=True)
        if root.is_relative_to(src):
            parser.error("The work folder must be outside each input")
        meta = identity(src)
        expected = None
        for n in range(4):
            order = methods[n % 3:] + methods[:n % 3]
            for pos, (name, cli) in enumerate(order, 1):
                result = trial(name, cli, src, root)
                if name != "7z":
                    expected = expected or result[1]
                    if result[1] != expected:
                        raise ValueError(f"Different QFold bytes for {src.name}")
                if n:
                    output.writerow([src.name, *meta, name, n, pos, *result, "yes"])
                    sys.stdout.flush()
        if identity(src) != meta:
            raise ValueError(f"Input changed for {src.name}")


if __name__ == "__main__":
    main()
