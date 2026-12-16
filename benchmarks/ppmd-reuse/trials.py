"""Alternate complete archive extracts. Requires Python 3.11+ on Windows x64."""
import argparse
import csv
from pathlib import Path
from statistics import median
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest


SINGLES = [
    "xml-prefix", "objc2-0.6.5", "objc2-core-foundation-0.3.2",
    "objc2-foundation-0.2.2", "rustls-0.23.49", "syn-3.0.10",
    "wgpu-core-27.0.3", "zip-9.9.0",
]
MULTI = ["naga-27.0.3", "bundle", "calgary", "canterbury"]
FOLLOWUP = MULTI + ["xml-shards"]
METHODS = ["previous", "reuse", "7z"]
FIELDS = ("input input_bytes input_sha256 frames threads method archive_bytes archive_sha256 "
          "round position extract_ms peak_kib verified").split()


def tags(archive):
    kinds = []
    with archive.open("rb") as src:
        if src.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError("Expected a v6 archive")
        while True:
            kind, _, packed, _ = struct.unpack("<BIII", src.read(13))
            if kind == 255:
                return "-".join(map(str, kinds))
            src.seek(packed, 1)
            kinds.append(kind)


def run(args):
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    tools = dict(zip(METHODS, [args.previous.resolve(), args.reuse.resolve(), args.seven.resolve()]))
    names = FOLLOWUP if args.followup else SINGLES + MULTI
    sources = {name: args.packages.resolve() / name for name in names}
    sources.update(calgary=args.calgary.resolve(), canterbury=args.canterbury.resolve())
    with args.xml.open("rb") as f:
        chunk = f.read(4 << 20)
        if len(chunk) != 4 << 20:
            raise ValueError("Expected at least 4 MiB of XML")
    name = "xml-shards" if args.followup else "xml-prefix"
    sources[name] = work / name
    sources[name].mkdir(exist_ok=True)
    if args.followup:
        for i in range(32):
            (sources[name] / f"xml-{i:02}.txt").write_bytes(chunk[i << 17 : (i + 1) << 17])
    else:
        (sources[name] / "xml").write_bytes(chunk)
    with args.output.open("x", newline="", encoding="utf8") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(FIELDS)
        for name, src in sources.items():
            archive = work / (name + ".qfold")
            seven = work / (name + ".7z")
            if not archive.exists():
                subprocess.run([tools["previous"], "create", archive, src.name,
                                "--threads", "8", "--preset", "small"], cwd=src.parent,
                               stdout=subprocess.DEVNULL, check=True)
            if not seven.exists():
                subprocess.run([tools["7z"], "a", "-t7z", "-mx=9", "-ms=on", "-mmt=8",
                                seven, src.name], cwd=src.parent,
                               stdout=subprocess.DEVNULL, check=True)
            frames = tags(archive)
            if (name in SINGLES and frames != "10") or "10" not in frames.split("-"):
                raise ValueError((name, frames))
            source = identity(src)
            packed = {f: (f.stat().st_size, digest(f)) for f in [archive, seven]}
            for threads in ([1] if name in SINGLES else [1, 8]):
                results = {k: [] for k in METHODS}
                for r in range(7):
                    i = r % len(METHODS)
                    for pos, method in enumerate(METHODS[i:] + METHODS[:i], 1):
                        with tempfile.TemporaryDirectory(dir=work) as folder:
                            out = Path(folder) / "restored"
                            if method == "7z":
                                f = seven
                                cmd = [tools[method], "x", f"-mmt={threads}", f, f"-o{out}"]
                            else:
                                f = archive
                                cmd = [tools[method], "extract", f, out, "--threads", str(threads)]
                            ms, kib = timed(cmd, folder)
                            verify(src, out, False)
                            if r:
                                results[method].append(ms)
                            writer.writerow([name, *source, frames, threads, method, *packed[f],
                                             r, pos, ms, kib, "yes"])
                            stream.flush()
                print(name, threads, {k: round(median(v), 2) for k, v in results.items()}, flush=True)
            if identity(src) != source or any(digest(f) != val[1] for f, val in packed.items()):
                raise ValueError("Input changed during trial")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("previous", "reuse", "seven", "packages", "calgary", "canterbury", "xml",
                "work", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--followup", action="store_true")
    run(parser.parse_args())
