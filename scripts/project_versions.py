"""Create a synthetic, reproducible folder for the ten-format comparison.

Usage: python scripts/project_versions.py "Project versions"
The new directory contains four distinct ZIP snapshots. No network access.
"""
from hashlib import shake_256
from pathlib import Path
import os
import sys
from zipfile import ZipFile, ZipInfo


def generate(folder):
    folder.mkdir()
    # High-entropy binary assets model data already compressed by another tool.
    shared = shake_256(b"quarkfold-shared-assets").digest(9 << 20)
    for revision in range(1, 5):
        path = folder / f"project-v{revision}.zip"
        patch = shake_256(f"edit-{revision}".encode()).digest(192 << 10)
        offset = revision << 20
        with ZipFile(path, "x") as archive:
            for name, data in [
                ("notes.txt", (f"Project revision {revision}\n" * revision).encode()),
                ("assets.bin", shared[:offset] + patch + shared[offset + len(patch):]),
                ("build.log", "".join(
                    f"build={revision} item={i:06} offset={i*32:09}\n"
                    for i in range(8000)).encode()),
            ]:
                entry = ZipInfo(name, (2020, 1, 1, 0, 0, 0))
                entry.create_system = 3
                archive.writestr(entry, data)
        os.utime(path, (1577836800, 1577836800))
    os.utime(folder, (1577836800, 1577836800))


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
