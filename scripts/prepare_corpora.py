"""Expand the public archive benchmark inputs from pinned downloads. See BENCHMARKS.md."""
import hashlib
import io
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import zipfile


def pinned(path, sha):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != sha:
        raise ValueError(f"Unexpected SHA-256: {path}")
    return io.BytesIO(data)


def prepare(root):
    # Only write into new subdirectories. Never replace the caller's inputs.
    sets = ("canterbury", "silesia", "rust-source")
    if any((root / name).exists() for name in sets):
        raise FileExistsError(f"Use a clean data directory. Expected no {sets}.")
    canterbury = pinned(root / "cantrbry.tar.gz",
                       "f140e8a5b73d3f53198555a63bfb827889394a42f20825df33c810c3d5e3f8fb")
    silesia = pinned(root / "silesia.zip",
                    "9739637cd2fb36b4cf2c09c180a44ffc9417504bee1dc08bca11ef287801abb5")
    for name in sets:
        (root / name).mkdir()
    with tarfile.open(fileobj=canterbury, mode="r:gz") as src:
        src.extractall(root / "canterbury", filter="data")
    with zipfile.ZipFile(silesia) as outer:
        for item in outer.namelist():
            if not item.endswith(".zip"):
                continue
            with zipfile.ZipFile(io.BytesIO(outer.read(item))) as inner:
                member, = inner.namelist()
                with inner.open(member) as f, (root / "silesia" / Path(member).name).open("xb") as dst:
                    shutil.copyfileobj(f, dst)
    revision = "4a71586d8956514940eaa38ea7407acce1c51a7b"
    files = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", revision, "crates"],
                                    text=True).splitlines()
    for path in files:
        if path.endswith(".rs"):
            data = subprocess.check_output(["git", "show", f"{revision}:{path}"])
            (root / "rust-source" / path.replace("/", "-")).write_bytes(data)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
