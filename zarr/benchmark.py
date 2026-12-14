"""Benchmark the Sentinel-2B crop described in SENTINEL.md."""

import argparse
import csv
import hashlib
import zlib
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from urllib.request import Request, urlopen

import numpy as np
import zarr
from zarr.codecs import BloscCodec, ZstdCodec
from zarr.storage import MemoryStore

from quarkfold_zarr import QFoldCodec


DEFAULT = Path(__file__).resolve().parents[1] / "target/zarr-data/earth.npy"
SOURCE = (
    "https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs/"
    "38/R/PN/2023/6/S2B_38RPN_20230629_0_L2A/B04.tif"
)
PIXEL_SHA256 = "5d71e7fca353c8305c673b7198ea4a1ebddb20e9dce0dba873a86c27f50ddbab"


def fetch():
    """Read four native 1024-square tiles using the pinned TIFF tile directory."""
    pixels = np.empty((2048, 2048), dtype="<u2")
    # Adjacent DEFLATE streams in each row share one inclusive HTTP range.
    for row, (start, end, digest) in enumerate([
        (131658659, 134648649, "7385c477d306c5df136f523a26dbb585a7b56ba2b1af7afc149dac6efbf13042"),
        (145937691, 148915173, "d20242df677c4ea9bec12df9e56d9844a1ee66682c9602813c9aca63a5c98188"),
    ]):
        request = Request(SOURCE, headers={"Range": f"bytes={start}-{end}"})
        with urlopen(request, timeout=30) as response:
            if response.status != 206:
                raise ValueError("Server did not honor the byte range")
            data = response.read(end - start + 1)
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError("Sentinel-2B source bytes changed")
        for col in range(2):
            decoder = zlib.decompressobj()
            deltas = np.frombuffer(decoder.decompress(data), dtype="<u2")
            # TIFF horizontal predictor resets at the start of each tile scanline.
            tile = np.cumsum(deltas.reshape(1024, 1024), axis=1, dtype=np.uint16)
            y, x = row * 1024, col * 1024
            pixels[y:y + 1024, x:x + 1024] = tile
            data = decoder.unused_data
    return pixels


def trial(codec, pixels, expected):
    objects = {}
    array = zarr.create_array(
        store=MemoryStore(store_dict=objects), zarr_format=3, shape=pixels.shape,
        dtype=pixels.dtype, chunks=(512, 512), filters=[], compressors=[codec],
    )
    start = perf_counter_ns()
    array[:] = pixels
    written = perf_counter_ns()
    restored = array[:]
    read = perf_counter_ns()
    if restored.dtype != pixels.dtype or restored.shape != pixels.shape or restored.tobytes() != expected:
        raise ValueError(f"Lossless round trip failed for {codec}")
    chunks = [len(value) for key, value in objects.items() if key.startswith("c/")]
    if len(chunks) != 16:
        raise ValueError(f"Expected 16 stored chunks, found {len(chunks)}")
    return sum(chunks), (written - start) / 1e6, (read - written) / 1e6


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", type=Path, default=DEFAULT)
    parser.add_argument("--fetch", action="store_true", help="download the crop if missing")
    parser.add_argument("--csv", type=Path, help="write individual verified measurements")
    args = parser.parse_args()
    zarr.config.set({"async.concurrency": 8})
    download = args.fetch and not args.path.exists()
    pixels = fetch() if download else np.load(args.path, allow_pickle=False)
    expected = pixels.tobytes()
    if (pixels.shape != (2048, 2048) or pixels.dtype != "<u2"
            or hashlib.sha256(expected).hexdigest() != PIXEL_SHA256):
        parser.error("Unexpected Sentinel-2B fixture. See SENTINEL.md")
    if download:
        args.path.parent.mkdir(parents=True, exist_ok=True)
        with args.path.open("xb") as output:
            np.save(output, pixels, allow_pickle=False)

    codecs = [(f"QFold {preset}", QFoldCodec(preset=preset))
              for preset in ("fast", "balanced", "small")]
    for level in (1, 3, 9):
        codecs.append((f"Zstd {level}", ZstdCodec(level=level)))
        for shuffle in ("shuffle", "bitshuffle"):
            codecs.append((f"Blosc Zstd {level} {shuffle}",
                           BloscCodec(cname="zstd", clevel=level, shuffle=shuffle, typesize=2)))
    rows = []
    results = {name: [] for name, _ in codecs}
    print(f"Zarr {zarr.__version__} | Sentinel-2B B04 | {pixels.nbytes} bytes | 16 x 512 x 512")
    for _, codec in codecs:
        trial(codec, pixels, expected)
    for offset in range(len(codecs)):
        for position, (name, codec) in enumerate(codecs[offset:] + codecs[:offset], 1):
            sample = trial(codec, pixels, expected)
            results[name].append(sample)
            rows.append((offset + 1, position, name, pixels.nbytes, *sample))
    print(f"{'Codec':24} {'Chunk bytes':>12} {'Ratio':>8} {'Write ms':>10} {'Read ms':>10}")
    for name, samples in results.items():
        sizes, writes, reads = zip(*samples)
        if len(set(sizes)) != 1:
            raise ValueError(f"Inconsistent stored sizes for {name}")
        print(f"{name:24} {sizes[0]:12d} {pixels.nbytes / sizes[0]:7.3f}x "
              f"{median(writes):10.2f} {median(reads):10.2f}")

    if args.csv:
        with args.csv.open("w", encoding="utf-8", newline="") as output:
            writer = csv.writer(output, lineterminator="\n")
            writer.writerow(["round", "position", "codec", "raw_bytes", "stored_bytes", "write_ms", "read_ms"])
            writer.writerows(rows)


if __name__ == "__main__":
    main()
