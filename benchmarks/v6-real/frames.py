"""Count frame choices on a freshly created v6 archive. This is not a general-purpose reader."""

import argparse
import struct
import subprocess
import tempfile
from collections import Counter
from pathlib import Path


def inspect(path):
    counts = Counter()
    with path.open("rb") as f:
        if f.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError("Expected v6")
        while True:
            tag = f.read(1)
            if tag == b"\xff":
                break
            raw, packed, _crc = struct.unpack("<III", f.read(12))
            if not 0 < packed <= raw <= 4 << 20:
                raise ValueError("Bad frame length")
            kind = tag[0] & 127
            counts["frames"] += 1
            counts["payload_bytes"] += packed
            if kind == 0:
                counts["raw_frames"] += 1
                counts["raw_bytes"] += raw
            if kind == 5:
                counts["patch_frames"] += 1
                n = struct.unpack("<H", f.read(2))[0]
                if not 1 <= n <= 1024 or 3 + n * 13 > packed:
                    raise ValueError("Bad patch")
                counts["copies"] += n
                counts["copy_bytes"] += sum(
                    x[-1] for x in struct.iter_unpack("<BIII", f.read(n * 13))
                )
                f.seek(packed - 2 - 13 * n, 1)
            else:
                f.seek(packed, 1)
            if kind != 0 and raw - packed < 128:
                counts["near_raw_frames"] += 1
                counts["near_raw_bytes"] += raw
                counts["bytes_saved"] += raw - packed
    for name in (
        "frames",
        "payload_bytes",
        "raw_frames",
        "raw_bytes",
        "patch_frames",
        "copies",
        "copy_bytes",
        "near_raw_frames",
        "near_raw_bytes",
        "bytes_saved",
    ):
        print(name, counts[name])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("cli", "source", "work"):
        p.add_argument("--" + key, type=Path, required=True)
    a = p.parse_args()
    src = a.source.resolve(strict=True)
    work = a.work.resolve(strict=True)
    if work.is_relative_to(src):
        raise ValueError("Keep the archive outside the source")
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        archive = Path(tmp) / "frames.qfold"
        cmd = a.cli.resolve(strict=True)
        subprocess.run(
            [
                cmd,
                "create",
                archive,
                src.name,
                "--preset",
                "balanced",
                "--threads",
                "8",
            ],
            cwd=src.parent,
            check=True,
        )
        subprocess.run([cmd, "test", archive], cwd=work, check=True)
        inspect(archive)
