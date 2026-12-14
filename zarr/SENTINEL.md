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
