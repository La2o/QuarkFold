"""Compare two readers against a fixed v6 archive from a reference CLI.

Run with reference and candidate executable paths, then one or more input
folders. Select --preset small or balanced. With --selection, also restore
the largest file of each input in isolation. With --each, restore every file
individually. Use --check-writer to require byte-identical candidate archives.
Use --non-solid with --seven for independent access. The optional --noise-mib N
adds a deterministic incompressible folder to measure raw frame reuse.
--read-threads changes both readers while keeping writer settings fixed.
"""
import argparse
import csv
import hashlib
from pathlib import Path
import sys
import tempfile

from archive_trials import identity, members, timed, verify


def targets(source, selection, each):
    if each:
        return members(source)
    if selection:
        return [None, max(members(source), key=lambda p: p.stat().st_size)]
    return [None]


def compare(args, source, root, output):
    size, digest = identity(source)
    archive = root / (source.name + ".qfold")
    ms, mem = timed([args.reference, "create", archive, source.name,
                     "--preset", args.preset, "--threads", "8", "--memory-mib", "256"],
                    source.parent)
    # Both readers restore the same bytes. The single creation measurement
    # belongs to the reference writer, not the candidate, and is only context.
    creation = (archive.stat().st_size, ms, mem)
    if args.check_writer:
        with tempfile.TemporaryDirectory(dir=root) as tmp:
            candidate = Path(tmp) / archive.name
            timed([args.candidate, "create", candidate, source.name, "--preset", args.preset,
                   "--threads", "8", "--memory-mib", "256"], source.parent)
            with archive.open("rb") as a, candidate.open("rb") as b:
                if hashlib.file_digest(a, "sha256").digest() != hashlib.file_digest(b, "sha256").digest():
                    raise ValueError(f"Candidate writer changed the archive for {source.name}")
    seven_method = "7z-independent" if args.non_solid else "7z"
    if args.seven:
        seven_archive = root / (source.name + ".7z")
        solid_flag = "-ms=off" if args.non_solid else "-ms=on"
        ms, mem = timed([args.seven, "a", "-t7z", "-mx=9", solid_flag, "-mmt=8",
                         seven_archive, source.name], source.parent)
        seven_creation = (seven_archive.stat().st_size, ms, mem)
    with archive.open("rb") as stream:
        if stream.read(8) != b"QFAR\r\n\x1a\x06":
            raise ValueError("Expected a v6 reference archive")
    for selected in targets(source, args.selection, args.each):
        relative = selected.relative_to(source.parent).as_posix() if selected else ""
        for budget in args.memory:
            extra = ["--memory-mib", str(budget)] if budget else []
            if selected:
                extra.extend(["--select", relative])
            methods = [("reference", args.reference), ("candidate", args.candidate)]
            if args.seven:
                methods.append((seven_method, args.seven))
            for n in range(args.runs + 1):
                for pos, (method, cli) in enumerate(methods, 1):
                    with tempfile.TemporaryDirectory(dir=root) as folder:
                        out = Path(folder) / "restored"
                        if args.seven and method == seven_method:
                            cmd = [cli, "x", f"-mmt={args.read_threads}", seven_archive, f"-o{out}"]
                            if selected:
                                cmd.extend(["-spd", "--", relative])
                            info = seven_creation
                        else:
                            cmd = [cli, "extract", archive, out, "--threads", str(args.read_threads), *extra]
                            info = creation
                        elapsed, peak = timed(cmd, folder)
                        if selected:
                            if members(out) != [out / relative]:
                                raise ValueError("Unexpected selected paths")
                            verify(selected, (out / relative).parent, False)
                        else:
                            verify(source, out, False)
                        if n:
                            output.writerow([source.name, size, digest, args.preset, args.read_threads,
                                             budget or "auto", relative, *info,
                                             n, pos, method, elapsed, peak, "yes"])
                            sys.stdout.flush()
                methods = methods[1:] + methods[:1]
    if identity(source) != (size, digest):
        raise ValueError("Source changed during comparison")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("inputs", nargs="*", type=Path)
    parser.add_argument("--preset", choices=["small", "balanced"], default="small")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--selection", action="store_true")
    mode.add_argument("--each", action="store_true", help="restore each member in isolation")
    parser.add_argument("--check-writer", action="store_true", help="require matching archive SHA-256")
    parser.add_argument("--seven", type=Path, help="optional 7z CLI, solid level 9")
    parser.add_argument("--non-solid", action="store_true", help="disable 7z solid blocks for random access")
    parser.add_argument("--noise-mib", type=int, default=0)
    parser.add_argument("--memory", nargs="+", type=int, default=[0],
                        help="worker memory targets in MiB, 0 means automatic")
    parser.add_argument("--read-threads", type=int, default=8,
                        help="requested extraction threads for all readers (default 8)")
    parser.add_argument("--runs", type=int)
    parser.add_argument("--work", type=Path)
    args = parser.parse_args()
    if args.read_threads < 1:
        parser.error("--read-threads must be positive")
    if args.non_solid and not args.seven:
        parser.error("--non-solid requires --seven")
    if args.seven:
        args.seven = args.seven.resolve(strict=True)
    methods = 3 if args.seven else 2
    if args.runs is None:
        args.runs = methods * 2
    if args.runs < 1 or args.runs % methods:
        parser.error("Use a positive multiple of the reader count for --runs")
    if not 0 <= args.noise_mib <= 1024 or not (args.noise_mib or args.inputs):
        parser.error("Supply input folders or --noise-mib from 1 to 1024")
    if any(b and not 64 <= b <= 65536 for b in args.memory):
        parser.error("Expected a memory target of 0 or 64 to 65536 MiB")
    args.reference = args.reference.resolve(strict=True)
    args.candidate = args.candidate.resolve(strict=True)
    if args.reference.samefile(args.candidate):
        parser.error("Expected two different executables")
    with tempfile.TemporaryDirectory(dir=args.work) as folder:
        root = Path(folder).resolve()
        sources = [src.resolve(strict=True) for src in args.inputs]
        if any(not src.is_dir() or root.is_relative_to(src) for src in sources):
            parser.error("Choose input folders outside the temporary work path")
        if args.noise_mib:
            noise = root / "noise"
            noise.mkdir()
            (noise / "random.bin").write_bytes(
                hashlib.shake_256(b"QFold v6 decoder benchmark").digest(args.noise_mib << 20))
            sources.append(noise)
        if len({s.name for s in sources}) != len(sources):
            parser.error("Choose distinct dataset names")
        output = csv.writer(sys.stdout, lineterminator="\n")
        output.writerow("input input_bytes input_sha256 preset read_threads memory_mib selection archive_bytes "
                        "source_create_ms source_create_peak_kib run "
                        "position method extract_ms extract_peak_kib verified".split())
        for source in sources:
            compare(args, source, root, output)


if __name__ == "__main__":
    main()
