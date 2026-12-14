# Sentinel-2B benchmark

Contains modified Copernicus Sentinel data 2023. See the [Copernicus Sentinel data licence](https://ewds.climate.copernicus.eu/licences/ec-sentinel).
The [Sentinel-2 Cloud-Optimized GeoTIFFs collection](https://registry.opendata.aws/sentinel-2-l2a-cogs/)
was accessed on 2026-12-14 through Element 84 Earth Search and public S3.

The [scene over Riyadh, Saudi Arabia](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2B_38RPN_20230629_0_L2A)
was acquired on 2023-06-29. The fixture uses the [Level-2A red band B04](https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs/38/R/PN/2023/6/S2B_38RPN_20230629_0_L2A/B04.tif)
at 10 m resolution. The zero-based window `[5120:7168, 5120:7168]` contains
2048 × 2048 unscaled digital numbers in little-endian uint16 format (8 MiB).
The SHA-256 of the C-order pixel bytes excluding the NPY header is
`5d71e7fca353c8305c673b7198ea4a1ebddb20e9dce0dba873a86c27f50ddbab`.

## Results

Windows x64, AMD Ryzen 7 9800X3D, Python 3.12.10, NumPy 2.5.5, Zarr-Python 3.4.2 and Numcodecs 0.17.1. The QFold plugin was built in release mode. Each row uses the same 8,388,608 input bytes. Lower byte counts and times are better.

| Codec | Stored chunk bytes | Ratio | Write (ms) | Read (ms) |
|---|---:|---:|---:|---:|
| QFold Fast | ![Best](../assets/best.svg) 4,794,253 | 1.750× | 12.90 | 8.59 |
| QFold Balanced | 4,850,614 | 1.729× | 13.87 | 8.75 |
| Blosc Zstd 3 + shuffle | 5,513,203 | 1.522× | 14.17 | 4.82 |
| Blosc Zstd 3 + bitshuffle | 5,702,303 | 1.471× | 12.59 | 4.67 |
| Blosc Zstd 1 + shuffle | 5,954,709 | 1.409× | 8.79 | 5.26 |
| Zstd 3 | 6,213,435 | 1.350× | 9.33 | 4.76 |
| Zstd 1 | 6,340,446 | 1.323× | ![Best](../assets/best.svg) 7.97 | ![Best](../assets/best.svg) 4.59 |

QFold Fast saved 22.8% relative to Zstd 3 and 13.0% relative to Blosc Zstd 3 with shuffle. Zstd 1 had the shortest write and read times. All 56 round trips matched the original pixels byte for byte. The same crop informed development of the predictor, so these measurements describe one development sample. Other bands, data types, chunk sizes and access patterns may give different results.

## Peak memory

We grew a disk-backed array by repeating the same crop. Every write and streamed read used an 8 MiB window. Each window has sixteen 512 × 512 chunks of 512 KiB each. Zarr's async concurrency setting was 8. The last column reads only the final chunk of the array. Every window read matched the source SHA-256 and each individual tile matched the corresponding pixels.

| Logical array size | QFold Fast write | Streamed read | Single tile read |
|---|---:|---:|---:|
| 8 MiB | 76.6 MiB | 63.3 MiB | 51.9 MiB |
| 32 MiB | 81.2 MiB | 64.7 MiB | 52.0 MiB |
| 128 MiB | 82.0 MiB | 68.6 MiB | 52.0 MiB |
| 512 MiB | 82.9 MiB | 69.0 MiB | 52.0 MiB |

These are median peak process working sets across three fresh Windows processes for each operation. The totals include Python, NumPy, Zarr, the plugin and I/O buffers. The median peak after imports was about 49 MiB. The table describes these workloads, without specifying a minimum RAM requirement. Memory stayed near a plateau as the store grew because the program released each window before requesting the next. Larger chunks, extra concurrent work and larger requested regions can raise the peak. Reading `array[:]` requires memory for the entire returned array.

For a direct comparison, we also wrote the original 8 MiB array in one call, reopened it in a fresh process for a full read and read one tile in another process. The same plugins were imported in each process.

| Codec | Write | Full read | Single tile read |
|---|---:|---:|---:|
| QFold Fast | 75.3 MiB | 63.2 MiB | 51.9 MiB |
| Zstd 3 | 69.5 MiB | 61.9 MiB | 50.8 MiB |
| Blosc Zstd 3 + shuffle | 72.1 MiB | 62.4 MiB | 51.0 MiB |

## BitRound on float32

Numcodecs 0.17.1 BitRound accepts floating-point arrays. We converted all 4,194,304 integer pixel values exactly to float32 before giving **every** compressor the same 16,777,216-byte input. The original uint16 comparison above uses a different representation and the QFold 16-bit predictor. This experiment measures rounding on integer-valued floats. A scientific array with fractional measurements may behave differently.

Each row applies the same BitRound setting before QFold Fast, Blosc Zstd level 3 with shuffle and Blosc Zstd level 3 with bitshuffle. We used four-byte elements for Blosc. Output columns give total compressed chunk bytes. We reopened each store and checked that all three compressors decoded to the exact same filtered bytes. Error is measured against the original digital numbers.

| Mantissa bits kept | QFold Fast | Blosc shuffle | Blosc bitshuffle | Changed pixels | Max absolute error | RMSE |
|---|---:|---:|---:|---:|---:|---:|
| Off | 5,658,414 | 5,988,902 | 5,623,624 | 0 | 0 | 0 |
| 23, 12 or 11 | 5,658,414 | 5,988,902 | 5,623,624 | 0 | 0 | 0 |
| 10 | 5,655,272 | 5,988,792 | 5,623,712 | 34 | 8 | 0.022777 |
| 9 | 5,368,184 | 5,377,230 | 5,139,584 | 1,189,578 | 8 | 1.796737 |
| 8 | 6,297,224 | 4,850,338 | 4,577,581 | 2,685,294 | 24 | 3.562506 |

Blosc with bitshuffle produced the smallest exact float32 output by 34,790 bytes. BitRound gave no further size reduction without changing values on this sample. At eight bits it changed about 64% of the pixels. QFold compressed that particular rounded input less efficiently than the original floats. BitRound is optional and has no role in the default lossless codec.

## Reproduce the comparison

From the repository root, use a Python environment with the release build of
`quarkfold-zarr` and Zarr 3.4.2 installed. Run the first command once to fetch
and benchmark the crop. The second command runs offline.

```sh
python zarr/benchmark.py --fetch
python zarr/benchmark.py target/zarr-data/earth.npy
```

If the file is missing, `--fetch` retrieves about 6 MB in two anonymous HTTP
range requests, checks each range, decodes four TIFF tiles and verifies the
pixel hash before saving under the ignored `target/` directory. Existing files
are verified and reused.

Each codec gets one warmup and seven measured trials in rotating order. Each
trial uses a fresh Zarr format 3 MemoryStore with 16 chunks of 512 × 512.
The table reports the sum of stored chunk bytes excluding metadata, raw bytes
divided by stored bytes, and median whole-array write and read times in ms.
Array creation and byte-for-byte verification are outside the timed sections.
Timings include Zarr scheduling and memory transfers and depend on the host.

After preparing the crop, run the [memory](memory_benchmark.py) and [precision](bitround_benchmark.py) comparisons separately. The Windows memory sampler needs psutil. The BitRound test used Zarr-Python 3.4.2 and Numcodecs 0.17.1.

```sh
python -m pip install psutil
python zarr/memory_benchmark.py --scale --concurrency 8
python zarr/memory_benchmark.py --concurrency 8
python zarr/bitround_benchmark.py
```
