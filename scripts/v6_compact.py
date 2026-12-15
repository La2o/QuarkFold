"""Compare published and candidate Small readers on fixed slices of all Silesia members."""
import argparse
import csv
from hashlib import sha256
import os
from pathlib import Path
import struct
import sys
import tempfile

from archive_trials import identity, timed, verify

SILESIA = (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825")
WIDTH = 256 << 10
COUNT = 8
STAMP = 946684800
HEADER = ("input input_bytes input_sha256 mode budget run position reader "
          "archive_bytes archive_sha256 frames ppmd_frames create_ms create_kib "
          "restore_ms restore_kib verified").split()


def sample(source, root):
    directory = root / source.name
    span = source.stat().st_size - WIDTH
    if span < (COUNT - 1) * WIDTH:
        raise ValueError("Input too short for disjoint samples")
    directory.mkdir()
    with source.open("rb") as stream:
        for index in range(COUNT):
            stream.seek(index * span // (COUNT - 1))
            block = stream.read(WIDTH)
            if len(block) != WIDTH:
                raise ValueError("Truncated source")
            path = directory / f"part{index:02d}.bin"
            path.write_bytes(block)
            os.utime(path, (STAMP, STAMP))
    os.utime(directory, (STAMP, STAMP))
    return directory


def layout(path):
    """Read the frame headers of our freshly generated, verified archive."""
    raw = path.read_bytes()
    if raw[:8] != b"QFAR\r\n\x1a\x06":
        raise ValueError("Expected v6")
    offset, frames, models = 8, 0, 0
    while offset < len(raw) and raw[offset] != 255:
        tag, size, packed, _ = struct.unpack_from("<BIII", raw, offset)
        if not 0 < packed <= size:
            raise ValueError("Invalid frame")
        frames += 1
        models += (tag & 127) == 10
        offset += 13 + packed
    if offset >= len(raw) or not frames:
        raise ValueError("Missing footer or frames")
    return len(raw), sha256(raw).hexdigest(), frames, models


def compare(tools, source, root, runs, writer):
    sample_info = identity(source)
    flags = ["--threads", "8", "--preset", "small"]

    def create(cli, archive):
        return timed([cli, "create", archive, source.name, *flags], source.parent)

    fixed = root / "fixed.qfold"
    create(tools[0][1], fixed)
    fixed_info = layout(fixed)
    for mode, budget in [("immediate", "auto"), ("existing", "auto"), ("existing", "64")]:
        for run in range(runs + 1):
            for position, (name, cli) in enumerate(tools[::1 if run % 2 else -1], 1):
                with tempfile.TemporaryDirectory(dir=root) as trial:
                    dest = Path(trial) / "restored"
                    archive = fixed if mode == "existing" else Path(trial) / "new.qfold"
                    cmd = [cli, "extract", archive, dest, "--threads", "8"]
                    if budget != "auto":
                        cmd.extend(["--memory-mib", budget])
                    enc = ("", "") if mode == "existing" else create(cli, archive)
                    # Do not touch the new archive between creation and extraction.
                    dec = timed(cmd, trial)
                    verify(source, dest, False)
                    info = layout(archive)
                    if info != fixed_info:
                        raise ValueError(f"Archive differs for {source.name} ({name})")
                    if run:
                        writer.writerow([source.name, *sample_info, mode, budget, run,
                                         position, name, *info, *enc, *dec, "yes"])
                        sys.stdout.flush()
    if identity(source) != sample_info:
        raise ValueError("Sample changed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("silesia", type=Path)
    parser.add_argument("--work", type=Path)
    parser.add_argument("--runs", type=int, default=4)
    args = parser.parse_args()
    tools = [(name, path.resolve(strict=True)) for name, path in
             [("reference", args.reference), ("candidate", args.candidate)]]
    if tools[0][1].samefile(tools[1][1]) or args.runs < 2 or args.runs % 2:
        parser.error("Use different readers and an even number of runs >= 2")
    corpus = args.silesia.resolve(strict=True)
    if identity(corpus) != SILESIA:
        parser.error("Expected the verified Silesia folder named silesia")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(HEADER)
    for source in sorted(corpus.iterdir()):
        with tempfile.TemporaryDirectory(dir=args.work) as tmp:
            root = Path(tmp).resolve()
            if root.is_relative_to(corpus):
                parser.error("Keep scratch space outside the corpus")
            compare(tools, sample(source, root), root, args.runs, writer)


if __name__ == "__main__":
    main()
