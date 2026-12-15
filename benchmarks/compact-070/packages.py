"""Recreate the twelve fixed TAR inputs from locally cached crates. Never extract TAR entries."""
import argparse
import gzip
from hashlib import sha256
import os
from pathlib import Path
import tomllib

PACKAGES = """
ms-cabinet-0.1.5 portable-atomic-1.15.0 naga-27.0.3 zip-9.9.0
objc2-0.6.5 objc2-foundation-0.2.2 wgpu-core-27.0.3 objc2-core-foundation-0.3.2
ms-compress-0.2.1 icu_normalizer-2.4.0 syn-3.0.10 rustls-0.23.49
""".split()
STAMP = 946684800


def prepare(cache, root):
    with (Path(__file__).resolve().parents[2] / "Cargo.lock").open("rb") as src:
        checks = {f"{p['name']}-{p['version']}": p.get("checksum")
                  for p in tomllib.load(src)["package"]}
    root.mkdir()
    bundle = root / "bundle"
    bundle.mkdir()
    for name in PACKAGES:
        source, = cache.glob(f"*/{name}.crate")
        packed = source.read_bytes()
        if sha256(packed).hexdigest() != checks[name]:
            raise ValueError(f"Source checksum mismatch for {name}")
        data = gzip.decompress(packed)
        if not 1 << 20 <= len(data) <= 8 << 20:
            raise ValueError(f"Unexpected length for {name}")
        folder = root / name
        folder.mkdir()
        for dest in (folder, bundle):
            path = dest / f"{name}.tar"
            path.write_bytes(data)
            os.utime(path, (STAMP, STAMP))
            os.utime(dest, (STAMP, STAMP))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("root", type=Path)
    args = parser.parse_args()
    prepare(args.cache, args.root)
