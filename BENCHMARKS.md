# QuarkFold benchmarks

## All writable formats

These tables compare the [QuarkFold v2 build](https://github.com/La2o/QuarkFold/commit/f6b5d2402ba6e59ccfdcd9e3d3a9062577219ebf) with [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) on Windows x64, Ryzen 7 9800X3D, 16 logical processors. The QuarkFold rows use the release CLI's balanced preset. The external 7-Zip rows use `7za` at its default compression levels. Both tools were given an eight-worker limit for creation. Some codecs are single-threaded. RAR is read-only in QuarkFold.

The script hashes the input files once to warm the file cache. It rotates method order over three passes with no discarded runs. Each pass uses a new destination and times creation, testing and extraction separately with the same tool. Times include process startup and file I/O. After extraction the script compares every file path and SHA-256 with the source outside the timed section. Each column reports its own median. **Bold numbers** mark the smallest or fastest compressed result. TAR is an uncompressed reference. Percentage of input includes all archive headers. The computer was in normal use and a desktop build overlapped part of the third Silesia pass. Small timing gaps can reverse. The raw files show all individual timings.

### Silesia

12 files, 211,938,580 bytes. [Raw runs](benchmarks/formats-silesia.csv)

| Writer | Format | Archive (bytes) | % of input | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| QuarkFold | `.tar` (store) | 211,948,544 | 100.00% | 94.22 | 33.90 | 93.76 |
| QuarkFold | **.qfold v2** | 63,588,768 | 30.00% | **126.50** | 180.63 | 239.50 |
| QuarkFold | `.tar.zst` | 66,217,133 | 31.24% | 130.51 | 189.77 | 251.69 |
| QuarkFold | `.tar.sz` | 103,114,145 | 48.65% | 343.92 | 135.71 | 191.97 |
| QuarkFold | `.tar.lz4` | 101,809,576 | 48.04% | 362.31 | **85.78** | **152.57** |
| QuarkFold | `.tar.gz` | 68,915,321 | 32.52% | 1,986.23 | 284.72 | 350.67 |
| QuarkFold | `.zip` | 68,896,184 | 32.51% | 2,021.91 | 300.22 | 364.38 |
| QuarkFold | `.tar.br` | 69,433,357 | 32.76% | 4,233.32 | 404.15 | 423.84 |
| 7-Zip | `.zip` | 65,636,396 | 30.97% | 4,258.41 | 625.12 | 692.76 |
| QuarkFold | `.tar.bz2` | 55,375,713 | 26.13% | 9,199.36 | 3,236.98 | 3,339.19 |
| 7-Zip | `.7z` | 49,597,377 | 23.40% | 15,675.82 | 737.86 | 829.51 |
| QuarkFold | `.tar.xz` | 49,964,932 | 23.58% | 42,205.78 | 1,808.26 | 1,899.45 |
| QuarkFold | `.7z` | **49,207,166** | 23.22% | 51,469.70 | 1,528.34 | 1,573.42 |

### Canterbury

11 files, 2,810,784 bytes. [Raw runs](benchmarks/formats-canterbury.csv)

| Writer | Format | Archive (bytes) | % of input | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| QuarkFold | `.tar` (store) | 2,821,632 | 100.39% | 13.69 | 11.05 | 17.54 |
| QuarkFold | `.tar.lz4` | 1,234,343 | 43.91% | **17.26** | **11.75** | 19.08 |
| QuarkFold | `.tar.sz` | 1,279,943 | 45.54% | 17.30 | 12.55 | **18.42** |
| QuarkFold | **.qfold v2** | 629,760 | 22.41% | 17.63 | 13.14 | 20.01 |
| QuarkFold | `.zip` | 745,585 | 26.53% | 21.22 | 14.95 | 21.44 |
| QuarkFold | `.tar.zst` | 632,879 | 22.52% | 21.50 | 13.90 | 20.46 |
| QuarkFold | `.tar.gz` | 746,541 | 26.56% | 39.24 | 15.37 | 24.44 |
| QuarkFold | `.tar.br` | 568,791 | 20.24% | 73.45 | 15.69 | 21.51 |
| 7-Zip | `.zip` | 681,407 | 24.24% | 74.43 | 22.90 | 29.05 |
| QuarkFold | `.tar.bz2` | 557,701 | 19.84% | 100.47 | 44.72 | 53.56 |
| 7-Zip | `.7z` | **485,804** | 17.28% | 279.04 | 28.85 | 34.87 |
| QuarkFold | `.tar.xz` | 487,028 | 17.33% | 567.08 | 34.26 | 41.42 |
| QuarkFold | `.7z` | 493,167 | 17.55% | 623.26 | 30.68 | 37.65 |

### Reproduce the tables

See [public data](#public-data) below for corpus preparation. Use Python 3.10 or newer. Omit `--seven` to run just the 11 QuarkFold formats. Substitute `canterbury` for `silesia` for the second table. The separate two-format comparison below uses a different run order, a discarded warm-up and more repetitions, so its timing medians will differ.

```sh
cargo build --release --locked -p quarkfold
python scripts/format_benchmark.py target/release/quarkfold.exe artifacts/silesia --seven /path/to/7za.exe --runs 3 > silesia.csv
python scripts/format_table.py silesia.csv --detailed
```

## Synthetic ZIP and 7Z comparison


Windows x64, Ryzen 7 9800X3D, 16 logical processors. Rust release builds used the balanced preset and up to eight workers. [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) used its command-line defaults with the format specified. Times are median wall-clock seconds over three runs after a warm-up. They include process startup and local file I/O. The order alternates each round. The warm-up checks SHA-256 after extraction and uses 7-Zip to test ZIP and 7Z archives.

| 32 MiB input | Writer | Seconds | Output bytes |
|---|---|---:|---:|
| Logs | QuarkFold QFOLD | 0.045 | 1,392,740 |
| Logs | QuarkFold ZIP | 0.051 | 4,250,998 |
| Logs | 7-Zip ZIP | 0.292 | 3,816,111 |
| Mixed | QuarkFold QFOLD | 0.036 | 17,475,813 |
| Mixed | QuarkFold ZIP | 0.041 | 18,903,457 |
| Mixed | 7-Zip ZIP | 0.260 | 18,685,836 |
| Logs | QuarkFold TAR.ZST | 0.034 | 4,214,248 |
| Logs | 7-Zip 7Z | 3.106 | 2,425,322 |
| Mixed | QuarkFold TAR.ZST | 0.033 | 18,887,873 |
| Mixed | 7-Zip 7Z | 2.102 | 17,988,324 |

The initial .NET prototype took 0.265 s and 0.154 s to write the two ZIPs in a separate run. It compressed entries serially. The Rust implementation also changed the compression library and concurrency, so language alone cannot explain the difference.

Each workload has eight 4 MiB files. The first uses synthetic event logs. The second replaces four files with seeded random bytes. QuarkFold ZIP was faster on both and wrote larger files. TAR.ZST and 7Z use different formats and represent different speed and size choices. These samples favor parallel entry compression. The .qfold writer made the smallest archives in this synthetic comparison. Streaming Zstandard was faster. Performance on other operating systems and memory consumption need separate measurements.

Run with Python 3.10 or newer after building the release binaries. Supply your own 7za executable.

```sh
python scripts/compare.py target/release/quarkfold.exe /path/to/7za.exe --runs 3
```

## Experimental .qfold v2 versus .tar.zst

These Windows x64 measurements used the same Ryzen 7 9800X3D, Rust release profile and CLI for both formats. The Zstandard baseline uses streaming libzstd 1.6.0 with checksums. QuarkFold v2 uses the same library for ordinary and transformed binary blocks. It also has its own row encoder and raw storage. The comparison measures archive creation. It does not establish a lead over every Zstandard configuration or measure extraction speed.

### Public data

The [Silesia corpus](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) was used for tuning. The [Canterbury corpus](https://corpus.canterbury.ac.nz/descriptions/) was tested after tuning. Each row below covers one archive containing the whole directory. MB uses decimal units.

| Corpus | Writer | Archive bytes | Median creation time |
|---|---|---:|---:|
| Silesia, 211.94 MB | [QuarkFold v1](https://github.com/La2o/QuarkFold/commit/6bd4e9d) | 69,682,063 | 786.42 ms |
| Silesia | QuarkFold v2 | 63,588,768 | 130.03 ms |
| Silesia | TAR.ZST | 66,217,133 | 138.94 ms |
| Canterbury, 2.81 MB | QuarkFold v2 | 629,760 | 14.85 ms |
| Canterbury | TAR.ZST | 632,879 | 16.85 ms |

On Silesia v2 took 6.4% less time and used 4.0% fewer bytes than TAR.ZST. For [individual Silesia files](benchmarks/silesia.csv), v2 was smaller on 12 of 12 and faster on 10 of 12. The slowdowns were on nci and samba. The largest size reductions were on x-ray and mr. On [individual Canterbury files](benchmarks/canterbury.csv), v2 was smaller on 3 of 11 and faster on 6 of 11. Startup takes up much of the time for those small files. Sub-millisecond leads can reverse across runs. In a [single-worker run](benchmarks/silesia-single.csv) on all of Silesia, v2 took 620.49 ms and TAR.ZST took 661.62 ms.

The CLI script rotates method order, performs one warm-up followed by seven measured runs (five for single-worker), and includes process startup and file I/O. On warm-up the new reader tests and extracts each archive, including v1, then the script compares SHA-256 for every original file. Archive sizes are from the final run and can vary with TAR metadata. Both formats use the balanced preset with up to eight workers unless specified. Streaming Zstandard uses level 3 and starts multiple workers at 8 MiB. [QuarkFold](QFOLD.md) can use more workers on small inputs and select levels 3–5. Both whole Silesia runs used level 3. V1 processes blocks serially.

To reproduce, unpack the 12 individual ZIPs from the linked Silesia revision into a directory named `silesia` containing just the 12 files. Unpack [cantrbry.tar.gz](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) into `canterbury`. Use the extracted files only as input data. The scripts also accept other directories. Optionally add `--previous PATH` for an older CLI.

```sh
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/silesia --runs 7
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/canterbury --runs 7
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/silesia --threads 1 --combined-only
```

### Compression in memory

Both writers received the same 211,948,544-byte Silesia TAR in 128 KiB chunks. This test includes encoder initialization, worker setup, compression, checksum calculation and finalization. The input and output buffers were allocated before timing. Each method ran one verified warm-up and seven timed passes in alternating order. The table gives median throughput in decimal MB/s. Fast uses Zstandard level 1 and Balanced uses level 3 on this input.

| Workers | Preset | v2 MB/s | Zstandard MB/s | v2 bytes | Zstandard bytes |
|---:|---|---:|---:|---:|---:|
| 1 | Fast | 452.3 | 488.2 | 68,940,794 | 73,221,740 |
| 1 | Balanced | 314.5 | 305.9 | 63,588,768 | 66,497,469 |
| 8 | Fast | 2,839.4 | 3,188.0 | 68,940,794 | 73,306,178 |
| 8 | Balanced | 2,062.8 | 1,985.1 | 63,588,768 | 66,217,133 |

The Balanced lead was small. Streaming Zstandard was faster in Fast mode at both worker counts. To repeat in PowerShell, choose a TAR destination that does not exist yet.

```powershell
target/release/quarkfold.exe create artifacts/input.tar artifacts/silesia
$env:QF_BENCH_INPUT = (Resolve-Path artifacts/input.tar).Path
cargo test --release --locked -p quarkfold-engine --lib compare_in_memory -- --ignored --nocapture
```

### Synthetic inputs

The script alternates order and checks extracted bytes on warm-up. Times are medians of five CLI runs with the balanced preset.

| Input | Input bytes | .qfold bytes | .tar.zst bytes | .qfold time | .tar.zst time |
|---|---:|---:|---:|---:|---:|
| Correlated sensor CSV | 9,027,777 | 1,296,038 | 3,563,923 | 27.6 ms | 46.4 ms |
| Event log | 7,987,465 | 332,586 | 1,013,234 | 18.8 ms | 20.7 ms |
| Repeated text | 8,400,000 | 1,247 | 890 | 11.6 ms | 12.3 ms |
| Seeded random bytes | 8,388,608 | 8,389,278 | 8,389,340 | 15.9 ms | 15.6 ms |

The row encoder won all eight blocks in each structured workload. The synthetic sensor columns deliberately have a predictable relationship. The log contains a counter and changing numeric fields. The repeated text used eight independent Zstandard frames, losing compression across block boundaries. Neither format shrank the random input.

```sh
python scripts/qf_benchmark.py target/release/quarkfold.exe
```
