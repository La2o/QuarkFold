# QFold for Zarr

QuarkFold and QFold were created by [La2o](https://github.com/La2o/QuarkFold). See [community terms](LICENSE.md) and [commercial licensing](https://github.com/La2o/QuarkFold/blob/main/COMMERCIAL.md).

Use the Rust QFold engine to compress each chunk of a [Zarr array](https://zarr.dev/) independently. A reader can load a small region without downloading an entire image. A chunk may use spatial prediction for 16-bit grids. Each chunk contains all the information needed to undo its own transforms.

**Experimental Python plugin.** The identifier `quarkfold.qfzc` is specific to this project. It has no registration in the [Zarr extension registry](https://extensions.zarr.dev/). Anyone opening these stores needs the plugin or a compatible decoder. Keep an original copy when trying it. The desktop app and CLI operate on whole files and archives. They do not interpret the pixels in a Zarr store.

## Install from source

Use a fresh Python environment with CPython 3.11 or later, stable Rust and the [native build tools](../CONTRIBUTING.md#build-and-test). From the repository root run

```sh
python -m pip install ./zarr
```

The package installs entry points for Zarr-Python 3 and Numcodecs. It supports **Zarr storage formats 2 and 3** through Zarr-Python 3. The Rust extension has its own Cargo workspace so building the desktop app requires no Python installation.

## Write an array and read one tile

```python
import numpy as np
import zarr
from quarkfold_zarr import QFoldCodec

pixels = np.arange(1024 * 1024, dtype=np.uint16).reshape(1024, 1024)
image = zarr.create_array(
    store="image.zarr",
    data=pixels,
    chunks=(256, 256),
    zarr_format=3,
    compressors=[QFoldCodec(preset="fast")],
)

reopened = zarr.open_array("image.zarr", mode="r")
tile = reopened[256:512, 512:768]
assert tile.tobytes() == pixels[256:512, 512:768].tobytes()
```

The example creates a new store and leaves existing paths untouched. In a fresh Python process with the plugin installed, `import zarr` is enough to reopen the store. For a **format 2** store, use the Numcodecs adapter instead.

```python
from quarkfold_zarr import QFold

legacy = zarr.create_array(
    store="image-v2.zarr", data=pixels, chunks=(256, 256),
    zarr_format=2, compressors=QFold(preset="fast"),
)
assert legacy[:].tobytes() == pixels.tobytes()
```

The presets are `fast`, `balanced` (default) and `small`. They control search effort. Measure them on your data because more search can also produce a larger chunk. Decoded chunks are capped at 256 MiB each. Multiple concurrent operations and temporary buffers can use several times the size of one chunk. Start with chunks around 512 KiB to 2 MiB.

## Convert an existing local array

Give the converter a single array directory and a **new** sibling path. The example reads the `image.zarr` array above. Other stores can use the same command with a different source path. For group data, point the source at one standalone array directory inside the group.

```sh
python -m quarkfold_zarr convert image.zarr image-qfold.zarr --preset fast
```

The Python helper returns the verified output as a read-only Zarr array.

```python
from quarkfold_zarr import convert_array

result = convert_array("image.zarr", "image-balanced.zarr", preset="balanced")
print(result.shape, result.dtype, result.chunks)
```

The converter keeps the source format (2 or 3), shape, numeric dtype, chunk shape, fill value, attributes and dimension names. It preserves format 2 storage order. It replaces the previous filters and compressors with QFold. Verification compares the **decoded source** bytes with the restored bytes, including signed zeros and NaN payloads. Earlier lossy processing cannot be undone.

- Use a trusted, local, unsharded array with a regular grid of boolean, integer, floating-point or complex values. Whole groups, remote stores, variable-length data and rechunking are unsupported.
- Keep the source unchanged. The destination parent must exist. The destination must be new and outside the source. Reserve space there for one temporary converted store. The converter checks for an existing destination before starting and before renaming the verified store into place.
- One logical chunk is copied and read back at a time. Chunks may contain up to 256 MiB of uncompressed data including edge padding. Decoding, re-encoding and verification use several buffers. Memory depends on chunk shape and codecs. A full conversion visits each chunk position, including missing fill regions. Chunks whose values exactly match the fill bits can stay unwritten.
- The converter verifies the output metadata and reads each converted region through a separate read-only handle. It stops on the first mismatch and discards the temporary store. Keep the source until you have checked the result with your application.

## How much RAM does it need?

On the [Sentinel-2B memory test](SENTINEL.md#peak-memory), reading one 512 × 512 tile peaked at about 52 MiB including Python as the store grew from 8 to 512 MiB. Request only the region you need. Reading the whole array into NumPy allocates the full result.

For floating-point data, see the [BitRound comparison](SENTINEL.md#bitround-on-float32) for compressed sizes and pixel errors at different precision settings.

## Chunk layout

The Zarr metadata stores `{"name":"quarkfold.qfzc","configuration":{"preset":"fast"}}` for the format 3 example. Format 2 stores `{"id":"quarkfold.qfzc","preset":"fast"}`. The encoded bytes support both layouts below. All multi-byte integers are little-endian.

| Signature in hex | Extra header | Contents |
|---|---|---|
| `51 46 5a 43 0d 0a 1a 01` | None | Serialized input bytes |
| `51 46 5a 43 0d 0a 1a 02` | Row width in words (u32), CRC-32 of the four width bytes followed by the original input (u32) | Two planes of predicted 16-bit differences |

After the signature and optional header, both layouts use [QFold v2 blocks and the stream end record](../QFOLD.md#framing-for-v1-through-v4), with no additional archive signature, TAR records, directory or cross-chunk references. Block and stream CRCs cover the contents in the table. These checks detect accidental damage and do not establish authenticity. The chunk version is independent of the Zarr format version and the `.qfold` archive version.

### Why the grid transform is reversible

The [encoder](../crates/engine/src/chunk.rs) can use a row-width hint on buffers with two-byte elements. It probes neighboring values to avoid applying the transform to most noisy data. The decision only affects encoding. The decoder uses the stored layout and width.

Interpret the input as little-endian unsigned 16-bit words in rows. For each cell, let $L$, $U$ and $D$ be its left, upper and upper-left neighbors. Predict the median of $L$, $U$ and $L+U-D$. The first cell predicts zero. The first row uses the left neighbor and the first column uses the upper neighbor. Store the signed representative of the difference between the word and prediction modulo $2^{16}$ using [zigzag](../QFOLD-PROOF.md#2-each-block-has-a-left-inverse). Collect all low bytes followed by all high bytes.

The decoder rejoins byte pairs and inverts zigzag. At each cell its reconstructed neighbors give the same prediction by induction in row order. Adding the difference modulo $2^{16}$ recovers the exact original word, even across wraparound. Prediction never crosses a chunk boundary.

## Verify and compare

```sh
python -m pip install pytest
python -m pytest -q zarr/tests
cargo test --locked --release -p quarkfold-engine --lib chunk::
python zarr/benchmark.py --fetch
```

The last command downloads about 6 MB of public satellite data when needed. [See the Sentinel-2B results, provenance and methodology](SENTINEL.md). For another dataset, please [share measurements](https://github.com/La2o/QuarkFold/issues/new?template=benchmark.yml) including dtype, shape, chunk dimensions, codec options, timings and byte checks.
