"""Compare paired v6 readers, Small encoders or external size presets."""
import argparse
import csv
from pathlib import Path
import sys
import tempfile

from archive_trials import identity, timed, verify

LIMITS = ["--memory-mib", "256", "--threads", "8"]
FIELDS = ("input input_bytes input_sha256 method run position archive_bytes "
          "create_ms extract_ms create_peak_kib extract_peak_kib verified").split()


def trial(args, source, method, work, reference):
    archive = work / "out.q6lab"
    out = work / "restored"
    if method == "7z":
        archive = archive.with_suffix(".7z")
        pack = [args.seven, "a", "-t7z", "-mx=9", "-mmt=8", "-ms=on", archive, source.name]
        restore = [args.seven, "x", "-mmt=8", archive, f"-o{out}"]
    elif method == "rar":
        archive = archive.with_suffix(".rar")
        flags = ["-cfg-", "-idq", "-mt8"]
        pack = [args.rar, "a", *flags, "-m5", "-s", archive, "--", source.name]
        restore = [args.rar, "x", *flags, archive, str(out) + "/"]
    else:
        cli = args.previous if method == "previous" else args.current
        preset = "balanced" if args.mode == "balanced" else "small"
        pack = [cli, "create", archive, source.name, "--preset", preset, *LIMITS]
        restore = [cli, "extract", reference or archive, out, *LIMITS]
    encode, write_peak = timed(pack, source.parent)
    if archive.suffix == ".q6lab":
        with archive.open("rb") as f:
            if f.read(8) != b"Q6LAB\r\n\x02":
                raise ValueError("Unexpected format")
    decode, read_peak = timed(restore, work)
    verify(source, out, False)
    if reference:
        # Input timestamps are stable during this run. Make sure the newly
        # produced archive matches every byte of the one actually extracted.
        with reference.open("rb") as a, archive.open("rb") as b:
            while True:
                block = a.read(1 << 20)
                if block != b.read(1 << 20):
                    raise ValueError("Balanced archive bytes changed")
                if not block:
                    break
    return archive.stat().st_size, encode, decode, write_peak, read_peak


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["balanced", "adaptive", "size"])
    parser.add_argument("current", type=Path)
    parser.add_argument("inputs", type=Path, nargs="+")
    for item in ["previous", "seven", "rar"]:
        parser.add_argument("--" + item, type=Path)
    parser.add_argument("--work", type=Path, default=Path("artifacts"))
    parser.add_argument("--runs", type=int)
    args = parser.parse_args()
    balanced = args.mode == "balanced"
    paired = args.mode != "size"
    names = ["previous", "current"] if paired else ["small", "7z", "rar"]
    runs = args.runs or (6 if paired else 3)
    if runs < 1 or runs % len(names):
        parser.error("Use a positive multiple of the method count")
    for key in (["current", "previous"] if paired else ["current", "seven", "rar"]):
        if getattr(args, key) is None:
            parser.error(f"Missing {key} executable")
        setattr(args, key, getattr(args, key).resolve(strict=True))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    for item in args.inputs:
        source = item.resolve(strict=True)
        if args.work.resolve().is_relative_to(source):
            parser.error("Choose a work directory outside the input")
        size, digest = identity(source)
        with tempfile.TemporaryDirectory(dir=args.work.resolve()) as root:
            reference = None
            if balanced:
                reference = Path(root) / "reference.q6lab"
                timed([args.previous, "create", reference, source.name, *LIMITS], source.parent)
            for i in range(runs + 1):
                start = i % len(names)
                for j, method in enumerate(names[start:] + names[:start], 1):
                    with tempfile.TemporaryDirectory(dir=root) as tmp:
                        row = trial(args, source, method, Path(tmp), reference)
                    if i:
                        writer.writerow([source.name, size, digest, method, i, j, *row, "yes"])
                        sys.stdout.flush()
                    print(source.name, i, method, *row, file=sys.stderr, flush=True)
        if identity(source) != (size, digest):
            raise ValueError("Source changed during run")


if __name__ == "__main__":
    main()
