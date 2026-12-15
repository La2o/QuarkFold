"""Measure the same single-thread reader on fixed package archives and corpus frames."""
import argparse
import csv
from pathlib import Path
import struct
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "compact-070"))
from packages import PACKAGES
from v6_restore_compare import compare

NAMES = "dickens mozilla mr nci ooffice osdb reymont samba sao webster x-ray xml".split()
SIZE = 4 << 20
TAGS = {0: "Raw", 1: "Rows", 2: "Zstd", 3: "Delta", 4: "Shuffle", 6: "Packed rows",
        7: "Four", 8: "Branch", 9: "LZMA", 10: "PPMd", 11: "LZMA + branch",
        12: "LZMA + delta", 13: "LZMA + shuffle"}


class Rows(list):
    """Hold the timing rows until the reference frame count is confirmed."""
    writerow = list.append


def frame_types(data, single=False):
    if data.read(8) != b"QFAR\r\n\x1a\x06":
        raise ValueError("Expected a v6 archive")
    frames = []
    while (tag := data.read(1)) != b"\xff":
        size, packed, _ = struct.unpack("<III", data.read(12))
        if single and (size != SIZE or frames):
            raise ValueError("Expected one full frame")
        frames.append(TAGS[tag[0]])
        data.seek(packed, 1)
    if not frames:
        raise ValueError("Missing data frames")
    return "+".join(frames)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("reference", "candidate", "seven", "work", "source"):
        parser.add_argument(field, type=lambda s: Path(s).resolve(strict=True))
    parser.add_argument("--packages", action="store_true", help="Use full locked TARs instead of Silesia prefixes")
    parser.set_defaults(preset="small", check_writer=True, each=False, selection=False,
                        memory=[0], read_threads=1, runs=6, non_solid=False)
    args = parser.parse_args()
    if args.reference.samefile(args.candidate) or args.work.is_relative_to(args.source):
        parser.error("Use distinct readers and a separate work directory")
    output = csv.writer(sys.stdout, lineterminator="\n")
    output.writerow("input input_bytes input_sha256 preset read_threads memory_mib selection archive_bytes "
                    "source_create_ms source_create_peak_kib run position method extract_ms extract_peak_kib "
                    "verified frames".split())
    for name in (sorted(PACKAGES) if args.packages else NAMES):
        with tempfile.TemporaryDirectory(dir=args.work) as tmp:
            root = Path(tmp)
            if args.packages:
                source = args.source / name
            else:
                source = root / "source" / name
                source.mkdir(parents=True)
                with (args.source / name).open("rb") as f:
                    chunk = f.read(SIZE)
                if len(chunk) != SIZE:
                    raise ValueError(f"Short source: {name}")
                (source / name).write_bytes(chunk)
            rows = Rows()
            compare(args, source, root, rows)
            with (root / (name + ".qfold")).open("rb") as f:
                frames = frame_types(f, single=not args.packages)
            output.writerows([*r, frames] for r in rows)
            sys.stdout.flush()


if __name__ == "__main__":
    main()
