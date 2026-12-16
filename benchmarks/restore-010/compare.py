"""Compare two QFold v6 readers on fixed Balanced archives. No network access."""
import argparse
import csv
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from archive_trials import identity, timed, verify
from extended_benchmark import digest, generate
import project_versions


def run(args, root, out):
    inputs = []
    if not args.repeat_silesia:
        generate(root, None)
        project_versions.generate(root / "versions")
        inputs = [root / name for name in ("versions", "shifted", "noise", "telemetry", "duplicate_zips")]
    if args.silesia:
        if identity(args.silesia) != (211938580, "04768cc4e377268514c9d1a67459ce57fb754c4e92b692b943e9ddb0f6bac825"):
            raise ValueError("Expected the full Silesia directory")
        inputs.append(args.silesia)

    writer = csv.writer(out, lineterminator="\n")
    writer.writerow("dataset bytes sha256 archive_bytes archive_sha256 workers round position reader test_ms test_peak_kib extract_ms extract_peak_kib verified".split())
    for src in inputs:
        size, tree = identity(src)
        archive = root / f"{src.name}.qfold"
        flags = ["--preset", "balanced", "--threads", "3"]
        for cli, path in [(args.before, archive), (args.after, root / f"{src.name}-new.qfold")]:
            subprocess.run([cli, "create", path, src.name, *flags], cwd=src.parent,
                           check=True, stdout=subprocess.DEVNULL)
        checksum = digest(archive)
        if digest(path) != checksum:
            raise ValueError(f"Writers produced different archives for {src}")
        for threads in ([1, 3, 8] if src.name == "versions" else [3]):
            results = {"before": [], "after": []}
            opts = ["--threads", str(threads)]
            for trial in range(25 if args.repeat_silesia else 9):
                order = ["before", "after"] if trial % 2 else ["after", "before"]
                for pos, name in enumerate(order, 1):
                    cli = getattr(args, name)
                    with tempfile.TemporaryDirectory(dir=root) as tmp:
                        dest = Path(tmp) / "restored"
                        test, tpeak = timed([cli, "test", archive, *opts], root)
                        ms, peak = timed([cli, "extract", archive, dest, *opts], root)
                        verify(src, dest, False)
                    writer.writerow([src.name, size, tree, archive.stat().st_size, checksum,
                                     threads, trial, pos, name, test, tpeak, ms, peak, "yes"])
                    out.flush()
                    if trial:
                        results[name].append(ms)
            print(src.name, threads, *(round(statistics.median(v), 3) for v in results.values()), flush=True)
        if identity(src) != (size, tree) or digest(archive) != checksum:
            raise ValueError("Inputs changed during the comparison")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for param in ("before", "after", "csv", "silesia"):
        parser.add_argument("--" + param, type=lambda p: Path(p).resolve(), required=param != "silesia")
    parser.add_argument("--repeat-silesia", action="store_true",
                        help="Only compare Silesia with 24 measured pairs")
    args = parser.parse_args()
    if args.repeat_silesia and not args.silesia:
        parser.error("--repeat-silesia requires --silesia")
    if args.before.samefile(args.after):
        parser.error("Use different binaries")
    with args.csv.open("x", newline="", encoding="utf8") as out, tempfile.TemporaryDirectory(dir=args.csv.parent) as temp:
        run(args, Path(temp).resolve(), out)
