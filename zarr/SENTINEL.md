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

**Scope.** This crop informed development of the QFold predictor. It is a single development sample. A different scene, band, chunk shape or data type can change the ranking. These are Zarr chunk measurements, separate from the desktop archive benchmarks.

QFold Fast produced the smallest stored uint16 chunks. Zstd 1 had the lowest median write and read times. Blosc Zstd 9 with shuffle produced the smallest of the nine Zstd and Blosc outputs. On the same pixels converted exactly to float32, [Blosc Zstd 3 with bitshuffle](#bitround-on-float32) produced a smaller output than QFold Fast.

| Codec | Stored chunk bytes | Ratio | Write (ms) | Read (ms) |
|---|---:|---:|---:|---:|
| QFold Fast | ![Best](../assets/best.svg) 4,794,253 | 1.750× | 9.24 | 6.29 |
| QFold Balanced | 4,850,614 | 1.729× | 11.41 | 6.30 |
| QFold Small | 4,803,554 | 1.746× | 34.31 | 6.89 |
| Zstd 1 | 6,340,446 | 1.323× | ![Best](../assets/best.svg) 5.90 | ![Best](../assets/best.svg) 3.66 |
| Blosc Zstd 1 + shuffle | 5,954,709 | 1.409× | 7.33 | 4.81 |
| Blosc Zstd 1 + bitshuffle | 5,760,726 | 1.456× | 6.72 | 4.49 |
| Zstd 3 | 6,213,435 | 1.350× | 8.85 | 3.93 |
| Blosc Zstd 3 + shuffle | 5,513,203 | 1.522× | 12.35 | 4.56 |
| Blosc Zstd 3 + bitshuffle | 5,702,303 | 1.471× | 10.09 | 4.13 |
| Zstd 9 | 6,100,821 | 1.375× | 19.88 | 3.96 |
| Blosc Zstd 9 + shuffle | 5,095,263 | 1.646× | 135.75 | 4.85 |
| Blosc Zstd 9 + bitshuffle | 5,436,937 | 1.543× | 117.66 | 4.86 |

[All 144 measured runs](results/sentinel.csv) · [Benchmark code](benchmark.py)

We tested all three QFold presets and levels 1, 3 and 9 for Zstd and both Blosc filters. Preset names and level numbers are specific to each codec and can involve different amounts of work. Every configuration ran once in each position across 12 measured rounds. All 156 round trips, including one warmup per configuration, matched the source pixels byte for byte. The raw input size divided by total stored chunk bytes gives the ratio. Lower sizes and times are better.

## Peak memory

We grew a disk-backed array by repeating the same crop. Every write and streamed read used an 8 MiB window. Each window has sixteen 512 × 512 chunks of 512 KiB each. Zarr's async concurrency setting was 8. The last column reads only the final chunk of the array. Every window read matched the source SHA-256 and each individual tile matched the corresponding pixels.

| Logical array size | QFold Fast write | Streamed read | Single tile read |
|---|---:|---:|---:|
| 8 MiB | 76.7 MiB | 63.3 MiB | 52.0 MiB |
| 32 MiB | 80.9 MiB | 64.7 MiB | 52.0 MiB |
| 128 MiB | 82.0 MiB | 66.5 MiB | 51.9 MiB |
| 512 MiB | 82.6 MiB | 67.8 MiB | 52.1 MiB |

These are median peak process working sets across three fresh Windows processes for each operation. The totals include Python, NumPy, Zarr, the plugin and I/O buffers. The median peak after imports was about 49 MiB. The table describes these workloads, without specifying a minimum RAM requirement. Memory stayed near a plateau as the store grew because the program released each window before requesting the next. Larger chunks, extra concurrent work and larger requested regions can raise the peak. Reading `array[:]` requires memory for the entire returned array.

For a direct comparison, we also wrote the original 8 MiB array in one call, reopened it in a fresh process for a full read and read one tile in another process. The same plugins were imported in each process.

| Codec | Write | Full read | Single tile read |
|---|---:|---:|---:|
| QFold Fast | 77.3 MiB | 63.8 MiB | 52.0 MiB |
| Zstd 3 | 69.8 MiB | 61.6 MiB | 50.8 MiB |
| Blosc Zstd 3 + shuffle | 72.1 MiB | 61.8 MiB | 50.9 MiB |

Zstd 3 used the least peak RAM for each of the three operations on the 8 MiB array. The single-tile comparison uses the first chunk. We rotated case order across three passes. See [27 individual operations](results/memory.csv) and [36 scaling measurements](results/scale.csv).

## BitRound on float32

**Lossy preprocessing.** BitRound can change pixel values. Only the rows with zero changed pixels preserve this input exactly. [See all 21 configurations and errors](results/bitround.txt).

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

The run used Windows x64 on an AMD Ryzen 7 9800X3D with CPython 3.12.10. We built the experimental plugin 0.1.0.dev1 against [QuarkFold 0.3.0](https://github.com/La2o/QuarkFold/tree/v0.3.0) in release mode using the locked Rust dependencies. From the repository root, use a fresh environment with [build tools](README.md#install-from-source) and run the following commands. The CSV files below go to the ignored build directory.

```sh
python -m pip install numpy==2.5.5 zarr==3.4.2 numcodecs==0.17.1 psutil==7.2.2 ./zarr
python zarr/benchmark.py --fetch --csv target/zarr-data/sentinel.csv
python zarr/bitround_benchmark.py
python zarr/memory_benchmark.py --concurrency 8 --csv target/zarr-data/memory.csv
python zarr/memory_benchmark.py --scale --concurrency 8 --csv target/zarr-data/scale.csv
```

If the file is missing, `--fetch` retrieves about 6 MB in two anonymous HTTP
range requests, checks each range, decodes four TIFF tiles and verifies the
pixel hash before saving under the ignored `target/` directory. Existing files
are verified and reused. The remaining scripts run offline.

For the lossless timing comparison, each trial uses a fresh Zarr format 3 MemoryStore with 16 chunks of 512 × 512 and async concurrency 8. Blosc uses two-byte elements for uint16. We time the whole-array write and immediate read separately. The table gives medians in milliseconds. Array creation, counting chunk bytes and byte-for-byte verification are outside the timers. Sizes exclude Zarr metadata. Timings include scheduling and memory transfers and depend on the host.
