"""Full file follow-up to trial.py. Invoke with fresh --work and --csv paths."""
import argparse
import csv
from pathlib import Path
import struct

from trial import CODECS, METHODS, create, digest, identity, orders, restore, timed


CORPUS = (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825")


def frames(path, src, method):
    if method in ("7z", "v7-pack"):
        return []
    lab = method == "v7-small"
    left = src.stat().st_size
    result = []
    with path.open("rb") as f:
        if f.read(8) != (b"Q7LAB\r\n\x04" if lab else b"QFAR\r\n\x1a\x06"):
            raise ValueError(path)
        if lab and f.read(13) != struct.pack("<Q5x", left):
            raise ValueError("Unexpected v7 header")
        while left:
            code, n, packed, crc = struct.unpack("<BIII", f.read(13))
            if n != min(left, 4 << 20) or not 0 < packed <= n:
                raise ValueError("Unexpected frame")
            result.append((n, packed, CODECS[code], crc))
            f.seek(packed, 1)
            left -= n
        if (lab and len(f.read()) != 36) or (not lab and f.read(1) != b"\xff"):
            raise ValueError("Unexpected trailer")
    return result


def benchmark(a):
    if identity(a.silesia) != CORPUS:
        raise ValueError("Different Silesia files")
    a.work.mkdir(parents=True)
    with a.csv.open("x", newline="", encoding="utf8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow("input bytes sha method archive_bytes archive_sha payload codecs "
                   "phase round position ms peak_kib verified".split())
        for src in sorted(a.silesia.iterdir()):
            name = src.name
            print(name, flush=True)
            paths, meta, blocks = {}, {}, {}
            sha = digest(src)
            for i, m in enumerate(METHODS, 1):
                ext = "q7lab" if m.startswith("v7-") else "7z" if m == "7z" else "qfold"
                paths[m] = p = a.work / f"{name}-{m}.{ext}"
                timing = timed(create(a, src, p, m), src.parent)
                restore(a, src, p, m)
                blocks[m] = q = frames(p, src, m)
                meta[m] = [name, src.stat().st_size, sha, m, p.stat().st_size, digest(p),
                           sum(b[1] for b in q) if q else "", "+".join(b[2] for b in q)]
                w.writerow([*meta[m], "pack", 0, i, *timing, "yes"])
                f.flush()
            for sm, lab in zip(blocks["small"], blocks["v7-small"], strict=True):
                if sm[0] != lab[0] or sm[1] < lab[1] or sm[3] != lab[3]:
                    raise ValueError("Different frames or larger v7 payload")
            for k, order in enumerate(orders("read")):
                for pos, m in enumerate(order, 1):
                    timing = restore(a, src, paths[m], m)
                    w.writerow([*meta[m], "read", k, pos, *timing, "yes"])
                f.flush()
            if sha != digest(src) or any(digest(p) != meta[m][5] for m, p in paths.items()):
                raise ValueError("Source or archive changed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cli", "lab", "seven", "silesia", "work", "csv"):
        parser.add_argument("--" + name, type=lambda s: Path(s).resolve(), required=True)
    benchmark(parser.parse_args())
