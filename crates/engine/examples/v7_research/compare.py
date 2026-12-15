# Single-file checks. Run from the repository root with Python 3.11+.
import argparse
import csv
import hashlib
from pathlib import Path
import sys
import sqlite3
import struct
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "scripts"))
from archive_trials import timed

MIB = 1 << 20


def scenarios(root, files):
    raw = hashlib.shake_256(b"repeat").digest(8 * MIB)
    src = root / "far.bin"
    src.write_bytes(raw + hashlib.shake_256(b"gap").digest(34 * MIB) + b"insert" + raw)
    yield src, None
    base = root / "before.bin"
    base.write_bytes(raw)
    src = root / "edited.bin"
    src.write_bytes(raw[:103] + b"edit" + raw[321:] + b"end")
    yield src, base
    for path in files:
        yield path.resolve(strict=True), None


def specialized(root, files):
    db = root / "events.sqlite"
    connection = sqlite3.connect(db)
    try:
        with connection:
            connection.execute("PRAGMA page_size = 4096")
            connection.execute("CREATE TABLE events(id INTEGER PRIMARY KEY, station TEXT, time INT, level INT, message TEXT)")
            connection.executemany("INSERT INTO events VALUES (?, ?, ?, ?, ?)",
                                   ((i, f"unit-{i % 40:02}", 1700000000 + i, i % 10, "sensor reading")
                                    for i in range(1, 50001)))
    finally:
        connection.close()
    yield db, None
    raster = root / "raster16.bin"
    noise = hashlib.shake_256(b"raster").digest(MIB)
    with raster.open("wb") as f:
        for i, n in enumerate(noise):
            y, x = divmod(i, 1024)
            f.write(struct.pack("<H", 1000 + 11*x + 5*y + (n & 15)))
    yield raster, None
    for path in files:
        yield path.resolve(strict=True), None


def filters(arc):
    # Count bytes represented by each new tag after the real decoder succeeds.
    counts = [0, 0, 0]
    with arc.open("rb") as f:
        f.seek(8)
        size, has_base = struct.unpack("<QB", f.read(9))
        if has_base:
            f.seek(32, 1)
        f.seek(int.from_bytes(f.read(4), "little"), 1)
        while size > 0:
            tag, raw, stored = struct.unpack("<BII", f.read(9))
            if tag in (6, 7, 8):
                counts[tag - 6] += raw
            f.seek(stored, 1)
            size -= raw
    return counts


def trial(v6, v7, path, base, mode, work, profiles):
    restored = work / "restored"
    if mode.startswith("v6"):
        threads = ["--threads", "1"] if mode == "v6-single" else []
        arc = work / "test.qfold"
        pack = [v6, "create", arc, path, *threads]
        unpack = [v6, "extract", arc, restored, *threads]
        restored = restored / path.name
    else:
        arc = work / "test.q7lab"
        refs = [base] if mode == "incremental" else []
        operation = {"trained": "train", "control": "control"}.get(mode, "pack")
        pack = [v7, operation, path, arc, *refs]
        unpack = [v7, "unpack", arc, restored, *refs]
    write_ms, write_kib = timed(pack, work)
    read_ms, read_kib = timed(unpack, work)
    with path.open("rb") as a, restored.open("rb") as b:
        while True:
            block = a.read(MIB)
            if block != b.read(MIB):
                raise ValueError(f"Byte mismatch with {mode} on {path}")
            if not block:
                break
    with arc.open("rb") as f:
        expected = b"QFAR\r\n\x1a\x06" if mode.startswith("v6") else b"Q7LAB\r\n\x02"
        if mode == "control":
            expected = b"Q7LAB\r\n\x01"
        if f.read(8) != expected:
            raise ValueError("Unexpected archive version")
    row = [arc.stat().st_size, write_ms, read_ms, write_kib, read_kib]
    if profiles:
        row.extend(filters(arc) if not mode.startswith("v6") else [""]*3)
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("v6", type=Path)
    p.add_argument("v7", type=Path)
    p.add_argument("files", type=Path, nargs="*")
    p.add_argument("--profiles", action="store_true",
                   help="Generate SQLite and raster data and compare filter revisions")
    args = p.parse_args()
    v6, v7 = (path.resolve(strict=True) for path in (args.v6, args.v7))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    fields = ("input bytes sha256 mode run position packed_bytes create_ms "
              "restore_ms create_peak_kib restore_peak_kib").split()
    if args.profiles:
        fields.extend(["x86_bytes", "sqlite_bytes", "raster_bytes"])
    writer.writerow(fields + ["base_bytes", "verified"])
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        generate = specialized if args.profiles else scenarios
        for src, base in generate(root, args.files):
            modes = ["v6", "v6-single", "v7", "trained" if not base else "incremental"]
            if args.profiles:
                modes = ["v6", "control", "v7", "trained"]
            with src.open("rb") as f:
                digest = hashlib.file_digest(f, "sha256").hexdigest()
            for i in range(len(modes) + 1):
                for j, mode in enumerate(modes, 1):
                    with tempfile.TemporaryDirectory(dir=root) as dest:
                        row = trial(v6, v7, src, base, mode, Path(dest), args.profiles)
                        if i:
                            extra = base.stat().st_size if mode == "incremental" else 0
                            writer.writerow([src.name, src.stat().st_size, digest, mode,
                                             i, j, *row, extra, "yes"])
                            sys.stdout.flush()
                modes = modes[1:] + modes[:1]


if __name__ == "__main__":
    main()
