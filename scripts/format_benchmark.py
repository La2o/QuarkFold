"""Compare all QuarkFold writers and optional external archivers on one directory."""
import argparse
import csv
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def fingerprint(root):
    result = {}
    for path in root.rglob("*"):
        if path.is_file():
            digest = hashlib.sha256()
            with path.open("rb") as f:
                for chunk in iter(lambda: f.read(1 << 20), b""):
                    digest.update(chunk)
            result[path.relative_to(root)] = digest.digest()
    return result


def run(*cmd, cwd=None):
    start = time.perf_counter()
    subprocess.run(cmd, cwd=cwd, check=True, stdout=subprocess.DEVNULL)
    return round((time.perf_counter() - start) * 1000, 2)


def trial(args, tool, ext, expected):
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / f"archive.{ext}"
        restored = Path(tmp) / "restored"
        if tool == "QuarkFold":
            pack = run(args.cli, "create", archive, args.corpus,
                       "--preset", args.preset, "--threads", str(args.threads))
            test = run(args.cli, "test", archive)
            extract = run(args.cli, "extract", archive, restored)
        elif tool == "7-Zip":
            pack = run(args.seven, "a", f"-t{ext}", f"-mmt={args.threads}", archive, args.corpus)
            test = run(args.seven, "t", archive)
            extract = run(args.seven, "x", archive, f"-o{restored}")
        elif tool == "WinRAR":
            switches = ["-cfg-", "-idq", f"-mt{args.threads}"]
            pack = run(args.rar, "a", *switches, archive, "--", args.corpus.name,
                       cwd=args.corpus.parent)
            test = run(args.rar, "t", *switches, archive)
            extract = run(args.rar, "x", *switches, archive, str(restored) + "/")
        elif tool == "HatchZip":
            pack = run(args.hatchzip, "pack", "-q", "--keep-source", args.corpus, "-o", archive)
            test = run(args.hatchzip, "test", "-q", archive)
            extract = run(args.hatchzip, "extract", "-q", "--keep-archive", archive, "-o", restored)
            # HatchZip stores paths relative to the contents of the input folder.
            expected = {p.relative_to(args.corpus.name): h for p, h in expected.items()}
        elif tool == "bsdtar":
            flags = ["--zstd"] if ext == "tar.zst" else ["--format", "zip"]
            pack = run(args.bsdtar, "-c", *flags, "-f", archive,
                       "-C", args.corpus.parent, "./" + args.corpus.name)
            # Listing alone need not decompress entry bodies. Read all data to the null device.
            test = run(args.bsdtar, "-xOf", archive)
            restored.mkdir()
            extract = run(args.bsdtar, "-xf", archive, "-C", restored)
        elif tool == "Python zipfile":
            cli = [sys.executable, "-m", "zipfile"]
            pack = run(*cli, "-c", archive, args.corpus)
            test = run(*cli, "-t", archive)
            extract = run(*cli, "-e", archive, restored)
        else:
            raise ValueError(tool)
        if fingerprint(restored) != expected:
            raise ValueError(f"Extracted files differ for {tool} {ext}")
        return archive.stat().st_size, pack, test, extract


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("--seven", type=Path, help="also time the external 7za executable")
    parser.add_argument("--rar", type=Path, help="path to the RAR console executable")
    parser.add_argument("--bsdtar", type=Path, help="bsdtar with ZIP and Zstandard support")
    parser.add_argument("--hatchzip", type=Path, help="HatchZip CLI with pack support")
    parser.add_argument("--python-zip", action="store_true", help="also time python -m zipfile")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--preset", choices=["fast", "balanced", "small"], default="balanced")
    args = parser.parse_args()
    if args.runs < 1 or not 1 <= args.threads <= 64:
        parser.error("Use at least one run and 1 to 64 threads")
    args.corpus = args.corpus.resolve()
    files = fingerprint(args.corpus)
    if not files:
        parser.error("Provide a directory containing files")
    expected = {Path(args.corpus.name) / p: h for p, h in files.items()}
    size = sum((args.corpus / p).stat().st_size for p in files)
    formats = subprocess.check_output([args.cli, "formats"], text=True).splitlines()
    methods = [("QuarkFold", line.split()[0]) for line in formats if "(read only)" not in line]
    if args.seven:
        methods.extend([("7-Zip", "zip"), ("7-Zip", "7z")])
    if args.rar:
        args.rar = args.rar.resolve()
        methods.append(("WinRAR", "rar"))
    if args.hatchzip:
        methods.append(("HatchZip", "zip"))
    if args.bsdtar:
        methods.extend([("bsdtar", "tar.zst"), ("bsdtar", "zip")])
    if args.python_zip:
        methods.append(("Python zipfile", "zip"))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["input", "bytes", "tool", "format", "run", "packed",
                     "create_ms", "test_ms", "extract_ms"])
    for i in range(args.runs):
        for tool, ext in methods:
            result = trial(args, tool, ext, expected)
            writer.writerow([args.corpus.name, size, tool, ext, i + 1, *result])
            sys.stdout.flush()
        # Move the midpoint of each pass to the front of the next.
        pos = len(methods) // 2
        methods = methods[pos:] + methods[:pos]


if __name__ == "__main__":
    main()
