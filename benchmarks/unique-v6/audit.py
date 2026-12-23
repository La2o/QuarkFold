"""Audit all datasets together. Emit only cohort counts, never filenames or hashes."""
import argparse
import csv
import hashlib
from pathlib import Path
import sys

from run_unique import tree


def inspect(directories):
    labels, seen, inventory = set(), set(), []
    for root in sorted(directories):
        if not root.name.isascii() or not root.name.isalnum() or root.name in labels:
            raise ValueError("Use distinct alphanumeric dataset labels")
        labels.add(root.name)
        entries = tree(root)
        count = total = signatures = 0
        for key, meta in entries.items():
            if meta is None:
                continue
            sha = hashlib.sha256()
            length = 0
            overlap = b""
            has_zip = False
            with (root.parent / key).open("rb") as f:
                while block := f.read(1 << 20):
                    sha.update(block)
                    length += len(block)
                    if not has_zip:
                        has_zip = b"PK\x03\x04" in overlap + block
                        overlap = block[-3:]
            if length != meta[0] or sha.digest() in seen:
                raise ValueError("Changed length or duplicate content in or across datasets")
            seen.add(sha.digest())
            count += 1
            total += length
            signatures += int(has_zip)
        if tree(root) != entries or not root.is_dir() or not 0 < total <= 1 << 30:
            raise ValueError("Use frozen directories containing up to 1 GiB each")
        inventory.append((root.name, count, total, len(entries) - count, signatures))
    return inventory


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("datasets", type=Path, nargs="+")
    rows = inspect(parser.parse_args().datasets)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("dataset", "files", "bytes", "folders", "zip_signatures"))
    writer.writerows(rows)
