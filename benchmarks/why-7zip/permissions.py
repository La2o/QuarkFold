"""Test whether Linux executable bits affect 7-Zip's automatic filters."""
import argparse
import csv
from pathlib import Path
import shutil
import tempfile

from study import FIELDS, SILESIA, identity, tree, trial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--work", type=Path, default=Path("/dev/shm"))
    args = parser.parse_args()
    root, work = args.source.resolve(), args.work.resolve()
    if work.is_relative_to(root) or args.output.resolve().is_relative_to(root):
        parser.error("Keep outputs separate from the corpus")
    tree(root)
    if root.name != "silesia" or identity(root) != SILESIA:
        parser.error("Expected original Silesia files")
    with tempfile.TemporaryDirectory(dir=work) as tmp, args.output.open("x", newline="", encoding="utf-8") as f:
        target = shutil.copytree(root, Path(tmp) / root.name)
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["execute_bits", *FIELDS])
        for enabled in (True, False):
            for p in target.iterdir():
                p.chmod(0o755 if enabled else 0o644)
            for kind in ("normal", "no-filter", "qfold"):
                writer.writerow([int(enabled), *trial(target, kind, tuple(range(0, 16, 2)), work)])
                f.flush()


if __name__ == "__main__":
    main()
