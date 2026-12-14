"""Compare float32 Zarr v3 pipelines on the Riyadh crop from SENTINEL.md."""

import argparse
import hashlib
from importlib.metadata import version
from pathlib import Path

import numcodecs
import numpy as np
import zarr
from zarr.codecs import BitRound, BloscCodec
from zarr.storage import MemoryStore

from benchmark import DEFAULT, PIXEL_SHA256
from quarkfold_zarr import QFoldCodec


def round_trip(pixels, compressor, keepbits):
    objects = {}
    store = MemoryStore(store_dict=objects)
    array = zarr.create_array(
        store=store,
        zarr_format=3,
        shape=pixels.shape,
        dtype=pixels.dtype,
        chunks=(512, 512),
        filters=[] if keepbits is None else [BitRound(keepbits=keepbits)],
        compressors=[compressor],
    )
    array[:] = pixels
    restored = zarr.open_array(store=store, mode="r")[:]
    sizes = [len(value) for key, value in objects.items() if key.startswith("c/")]
    if len(sizes) != 16:
        raise ValueError(f"Expected 16 chunks, found {len(sizes)}")
    return sum(sizes), restored


def pipelines():
    for keepbits in (None, 23, 12, 11, 10, 9, 8):
        yield "QFold fast", QFoldCodec(preset="fast"), keepbits
        for shuffle in ("shuffle", "bitshuffle"):
            codec = BloscCodec(cname="zstd", clevel=3, shuffle=shuffle, typesize=4)
            yield f"Blosc Zstd 3 {shuffle}", codec, keepbits


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", type=Path, default=DEFAULT)
    args = parser.parse_args()
    source = np.load(args.path, allow_pickle=False)
    if (
        source.shape != (2048, 2048)
        or source.dtype != "<u2"
        or hashlib.sha256(source.tobytes()).hexdigest() != PIXEL_SHA256
    ):
        parser.error("Unexpected Sentinel-2B fixture. See SENTINEL.md")

    # BitRound accepts floats only. Preserve the original digital numbers.
    pixels = source.astype("<f4")
    if not np.array_equal(pixels, source):
        raise ValueError("Conversion changed pixel values")
    pixels.flags.writeable = False
    print(
        f"Zarr {zarr.__version__} | Numcodecs {numcodecs.__version__} | "
        f"NumPy {np.__version__} | quarkfold-zarr {version('quarkfold-zarr')}"
    )
    print(
        f"Sentinel-2B B04 | {pixels.size} pixels | 16 chunks of 512 x 512 | "
        f"uint16 source {source.nbytes} bytes | float32 input {pixels.nbytes} bytes"
    )
    print("Ratios use raw bytes / stored chunk bytes. Error units are digital numbers.")
    print(
        f"{'Codec':24} {'keepbits':>8} {'Chunk bytes':>12} {'u16/stored':>11} "
        f"{'f32/stored':>11} {'Changed':>9} {'Max abs':>8} {'RMSE':>13}"
    )
    for name, compressor, keepbits in pipelines():
        stored, restored = round_trip(pixels, compressor, keepbits)
        # Compare every output bit with direct Numcodecs or the lossless input.
        expected = pixels
        if keepbits is not None and keepbits < 23:
            reference = numcodecs.BitRound(keepbits=keepbits)
            expected = reference.decode(reference.encode(pixels))
        if (
            restored.shape != pixels.shape
            or restored.dtype != pixels.dtype
            or restored.tobytes() != expected.tobytes()
        ):
            raise ValueError(f"Unexpected output for {name}, keepbits={keepbits}")

        error = np.subtract(restored, source, dtype=np.float64)
        changed = np.count_nonzero(error)
        max_abs = np.max(np.abs(error))
        rmse = np.sqrt(np.mean(np.square(error)))
        bits = "off" if keepbits is None else str(keepbits)
        print(
            f"{name:24} {bits:>8} {stored:12d} {source.nbytes / stored:11.4f} "
            f"{pixels.nbytes / stored:11.4f} {changed:9d} {max_abs:8g} {rmse:13.9f}"
        )


if __name__ == "__main__":
    main()
