# QuarkFold benchmarks

[Per-file results](#individual-files) · [Test setup](#public-data) · [All formats](#all-writable-formats) · [Earlier measurements](#earlier-measurements)

## QuarkFold vs Zstandard

**QFold** creates `.qfold` archives. **Zstd** creates `.tar.zst` archives with streaming Zstandard level 3. Both use the same QuarkFold CLI, TAR writer and Balanced preset. QFold also uses Zstandard for ordinary and transformed binary blocks. Its [block sizes and search effort](QFOLD.md#writer-choices) vary with the input.

### Whole folders

Each row measures one archive. **Smaller** gives the reduction in bytes relative to the larger archive. **Faster** gives the reduction in median creation time relative to the slower method. A gap under 1 ms is marked **Close** to avoid overstating small differences. This cutoff is a display convention. Times include process startup and file I/O.

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,768 | 66,217,133 | QFold by 4.0% | 136.64 | 144.71 | QFold by 5.6% |
| Canterbury | 629,760 | 632,879 | QFold by 0.5% | 16.85 | 20.10 | QFold by 16.2% |
| Rust source | 35,254 | 38,006 | QFold by 7.2% | 13.71 | 12.39 | Zstd by 9.6% |

### What changed since the previous build

Short files now usually fit in a single block. This keeps repeated phrases available throughout the file. On Canterbury the count of individual files smaller than Zstd rose from **3 of 11 to 11 of 11**. The largest reduction was 14,761 bytes on `plrabn12.txt`. On `lcet10.txt` the lead over Zstd was only 14 bytes.

When a medium-sized input needs two batches of workers, the second batch uses a faster search. This reduced creation time for `nci` and `samba` by about 18% each. Their archives grew by 4.3% and 1.3% compared with the [previous build](https://github.com/La2o/QuarkFold/commit/4a71586d8956514940eaa38ea7407acce1c51a7b). Both stayed smaller than Zstd.

| Individual input | Previous bytes | New bytes | Previous time | New time |
|---|---:|---:|---:|---:|
| plrabn12.txt | 204,278 | **189,517** | **11.95 ms** | 12.94 ms |
| lcet10.txt | 149,831 | **141,122** | **12.28 ms** | 12.86 ms |
| alice29.txt | 57,128 | **53,526** | **11.98 ms** | 13.32 ms |
| nci | **2,634,400** | 2,748,728 | 28.59 ms | **23.36 ms** |
| samba | **4,877,657** | 4,943,374 | 35.11 ms | **28.59 ms** |

### Individual files

These runs created a separate archive for each file. Headers, dictionary resets and startup time affect the results. Individual archives and a single combined archive have different overhead.

#### Canterbury

[Raw runs including the previous build](benchmarks/tuned-canterbury.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| alice29.txt | 53,526 | 55,926 | QFold by 4.3% | 13.32 | 11.70 | Zstd by 12.2% |
| asyoulik.txt | 49,934 | 50,133 | QFold by 0.4% | 12.54 | 11.74 | Close |
| cp.html | 8,012 | 8,556 | QFold by 6.4% | 12.22 | 11.15 | Zstd by 8.8% |
| fields.c | 3,196 | 3,492 | QFold by 8.5% | 10.56 | 10.67 | Close |
| grammar.lsp | 1,341 | 1,392 | QFold by 3.7% | 10.29 | 10.26 | Close |
| kennedy.xls | 111,175 | 111,424 | QFold by 0.2% | 11.96 | 12.38 | Close |
| lcet10.txt | 141,122 | 141,136 | QFold by <0.1% | 12.86 | 12.83 | Close |
| plrabn12.txt | 189,517 | 191,807 | QFold by 1.2% | 12.94 | 12.89 | Close |
| ptt5 | 53,647 | 54,517 | QFold by 1.6% | 12.21 | 11.89 | Close |
| sum | 13,009 | 13,472 | QFold by 3.4% | 10.12 | 9.86 | Close |
| xargs.1 | 1,853 | 1,927 | QFold by 3.8% | 9.92 | 9.70 | Close |

#### Silesia

[Raw runs including the previous build](benchmarks/tuned-silesia.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| dickens | 3,605,269 | 3,664,350 | QFold by 1.6% | 25.66 | 44.63 | QFold by 42.5% |
| mozilla | 18,231,512 | 18,278,237 | QFold by 0.3% | 43.13 | 51.43 | QFold by 16.1% |
| mr | 2,580,400 | 3,547,989 | QFold by 27.3% | 28.30 | 35.08 | QFold by 19.3% |
| nci | 2,748,728 | 2,835,761 | QFold by 3.1% | 23.36 | 26.22 | QFold by 10.9% |
| ooffice | 3,051,319 | 3,136,448 | QFold by 2.7% | 20.61 | 35.19 | QFold by 41.4% |
| osdb | 3,486,824 | 3,501,624 | QFold by 0.4% | 23.31 | 34.55 | QFold by 32.5% |
| reymont | 1,905,623 | 1,946,774 | QFold by 2.1% | 19.31 | 31.95 | QFold by 39.6% |
| samba | 4,943,374 | 4,959,294 | QFold by 0.3% | 28.59 | 34.34 | QFold by 16.7% |
| sao | 4,923,679 | 5,544,253 | QFold by 11.2% | 30.48 | 47.83 | QFold by 36.3% |
| webster | 12,082,785 | 12,108,481 | QFold by 0.2% | 42.36 | 55.58 | QFold by 23.8% |
| x-ray | 3,780,615 | 6,085,582 | QFold by 37.9% | 28.75 | 51.12 | QFold by 43.8% |
| xml | 603,272 | 635,743 | QFold by 5.1% | 16.24 | 18.11 | QFold by 10.3% |

#### Other inputs

QFold was smaller on 16 of 17 individual Rust files. Zstd won on `shuffle.rs` by one byte. For an already compressed 65.45 MB ZIP, both outputs exceeded the original size. The archive, screenshot and executable samples below are local spot checks. They cannot represent whole file types.

[Raw Rust results](benchmarks/tuned-rust-source.csv) · [Raw spot checks](benchmarks/tuned-extra-checks.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| code.7z | 22,963 | 22,992 | QFold by 0.1% | 9.98 | 10.14 | Close |
| code.tar | 20,478 | 21,763 | QFold by 5.9% | 10.21 | 9.94 | Close |
| QuarkFold-6bd4e9d.exe | 2,077,340 | 2,221,127 | QFold by 6.5% | 23.47 | 30.83 | QFold by 23.9% |
| QuarkFold-qfold.png | 96,961 | 103,023 | QFold by 5.9% | 11.71 | 11.13 | Close |
| silesia.zip | 65,451,088 | 65,452,420 | QFold by <0.1% | 46.02 | 50.63 | QFold by 9.1% |

<details>
<summary>All 17 Rust source files</summary>

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| crates-app-src-drives.rs | 896 | 900 | QFold by 0.4% | 9.04 | 9.30 | Close |
| crates-app-src-icons.rs | 1,476 | 1,582 | QFold by 6.7% | 9.38 | 9.20 | Close |
| crates-app-src-main.rs | 3,266 | 3,516 | QFold by 7.1% | 10.24 | 10.01 | Close |
| crates-app-src-tasks.rs | 1,022 | 1,044 | QFold by 2.1% | 10.54 | 10.63 | Close |
| crates-app-src-theme.rs | 1,599 | 1,644 | QFold by 2.7% | 10.54 | 9.77 | Close |
| crates-app-src-view.rs | 6,652 | 7,454 | QFold by 10.8% | 10.00 | 9.33 | Close |
| crates-cli-src-main.rs | 1,706 | 1,745 | QFold by 2.2% | 9.32 | 9.18 | Close |
| crates-engine-src-lib.rs | 2,990 | 3,122 | QFold by 4.2% | 9.80 | 9.54 | Close |
| crates-engine-src-pack-auto.rs | 1,983 | 2,078 | QFold by 4.6% | 9.22 | 9.44 | Close |
| crates-engine-src-pack.rs | 4,584 | 4,923 | QFold by 6.9% | 9.82 | 9.29 | Close |
| crates-engine-src-qf-delta.rs | 845 | 854 | QFold by 1.1% | 8.52 | 8.47 | Close |
| crates-engine-src-qf-encoder.rs | 2,400 | 2,562 | QFold by 6.3% | 8.60 | 8.47 | Close |
| crates-engine-src-qf-rows.rs | 4,280 | 4,629 | QFold by 7.5% | 8.87 | 8.69 | Close |
| crates-engine-src-qf-shuffle.rs | 814 | 813 | Zstd by 0.1% | 8.57 | 8.73 | Close |
| crates-engine-src-qf.rs | 2,746 | 2,927 | QFold by 6.2% | 8.62 | 8.35 | Close |
| crates-engine-src-read.rs | 3,035 | 3,250 | QFold by 6.6% | 8.63 | 8.34 | Close |
| crates-engine-tests-workflows.rs | 2,526 | 2,678 | QFold by 5.7% | 9.53 | 9.61 | Close |

</details>

### Public data

The [Silesia corpus](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) and [Canterbury corpus](https://corpus.canterbury.ac.nz/descriptions/) both informed tuning. These are local results, with no claim of a universal win. The additional Rust inputs are the 17 tracked `.rs` files under `crates/` at commit `4a71586`, saved with Git's original bytes and slashes in their paths replaced with hyphens.

The Windows x64 release build ran on a Ryzen 7 9800X3D with up to eight compression workers. The script rotates the method order, discards one warm-up, and reports the median of nine timed runs. On warm-up it tests the archives, extracts them and compares SHA-256 against each input. Archive sizes come from the final run. TAR metadata can affect them. The previous build is the CLI from `4a71586`. Streaming Zstandard can use multiple threads starting at 8 MiB. See the raw CSVs for timing spread.

To reproduce, unpack the 12 individual ZIPs from the linked Silesia revision into a directory named `silesia` containing just the 12 files. Unpack [cantrbry.tar.gz](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) into `canterbury`. Use the extracted files only as input data. The scripts also accept other directories. Optionally add `--previous PATH` for an older CLI.

```sh
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/silesia --runs 9 > silesia.csv
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/canterbury --runs 9 > canterbury.csv
python scripts/corpus_table.py --combined silesia.csv canterbury.csv
python scripts/corpus_table.py canterbury.csv
```

## All writable formats

This earlier run compared the [QuarkFold v2 build](https://github.com/La2o/QuarkFold/commit/f6b5d2402ba6e59ccfdcd9e3d3a9062577219ebf) with [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) on Windows x64, Ryzen 7 9800X3D, 16 logical processors. The QuarkFold rows use the release CLI's balanced preset. The external 7-Zip rows use `7za` at its default compression levels. Both tools were given an eight-worker limit for creation. Some codecs are single-threaded. RAR is read-only in QuarkFold.

The script hashes the input files once to warm the file cache. It rotates method order over three passes with no discarded runs. Each pass uses a new destination and times creation, testing and extraction separately with the same tool. Times include process startup and file I/O. After extraction the script compares every file path and SHA-256 with the source outside the timed section. Each column reports its own median. **Bold numbers** mark the smallest or fastest compressed result. TAR is an uncompressed reference. Space saved is the percentage of original bytes removed, including the cost of archive headers. The computer was in normal use and a desktop build overlapped part of the third Silesia pass. Small timing gaps can reverse. The raw files show all individual timings.

### Silesia

12 files, 211,938,580 bytes. [Raw runs](benchmarks/formats-silesia.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| **QuarkFold v2** (`.qfold`) | QuarkFold | 63,588,768 | 70.0% | **126.50** | 180.63 | 239.50 |
| Zstandard (`.tar.zst`) | QuarkFold | 66,217,133 | 68.8% | 130.51 | 189.77 | 251.69 |
| Snappy (`.tar.sz`) | QuarkFold | 103,114,145 | 51.3% | 343.92 | 135.71 | 191.97 |
| LZ4 (`.tar.lz4`) | QuarkFold | 101,809,576 | 52.0% | 362.31 | **85.78** | **152.57** |
| Gzip (`.tar.gz`) | QuarkFold | 68,915,321 | 67.5% | 1,986.23 | 284.72 | 350.67 |
| ZIP (`.zip`) | QuarkFold | 68,896,184 | 67.5% | 2,021.91 | 300.22 | 364.38 |
| Brotli (`.tar.br`) | QuarkFold | 69,433,357 | 67.2% | 4,233.32 | 404.15 | 423.84 |
| ZIP (`.zip`) | 7-Zip | 65,636,396 | 69.0% | 4,258.41 | 625.12 | 692.76 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 55,375,713 | 73.9% | 9,199.36 | 3,236.98 | 3,339.19 |
| 7Z (`.7z`) | 7-Zip | 49,597,377 | 76.6% | 15,675.82 | 737.86 | 829.51 |
| XZ (`.tar.xz`) | QuarkFold | 49,964,932 | 76.4% | 42,205.78 | 1,808.26 | 1,899.45 |
| 7Z (`.7z`) | QuarkFold | **49,207,166** | 76.8% | 51,469.70 | 1,528.34 | 1,573.42 |
| TAR (no compression) (`.tar`) | QuarkFold | 211,948,544 | None | 94.22 | 33.90 | 93.76 |

### Canterbury

11 files, 2,810,784 bytes. [Raw runs](benchmarks/formats-canterbury.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| LZ4 (`.tar.lz4`) | QuarkFold | 1,234,343 | 56.1% | **17.26** | **11.75** | 19.08 |
| Snappy (`.tar.sz`) | QuarkFold | 1,279,943 | 54.5% | 17.30 | 12.55 | **18.42** |
| **QuarkFold v2** (`.qfold`) | QuarkFold | 629,760 | 77.6% | 17.63 | 13.14 | 20.01 |
| ZIP (`.zip`) | QuarkFold | 745,585 | 73.5% | 21.22 | 14.95 | 21.44 |
| Zstandard (`.tar.zst`) | QuarkFold | 632,879 | 77.5% | 21.50 | 13.90 | 20.46 |
| Gzip (`.tar.gz`) | QuarkFold | 746,541 | 73.4% | 39.24 | 15.37 | 24.44 |
| Brotli (`.tar.br`) | QuarkFold | 568,791 | 79.8% | 73.45 | 15.69 | 21.51 |
| ZIP (`.zip`) | 7-Zip | 681,407 | 75.8% | 74.43 | 22.90 | 29.05 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 557,701 | 80.2% | 100.47 | 44.72 | 53.56 |
| 7Z (`.7z`) | 7-Zip | **485,804** | 82.7% | 279.04 | 28.85 | 34.87 |
| XZ (`.tar.xz`) | QuarkFold | 487,028 | 82.7% | 567.08 | 34.26 | 41.42 |
| 7Z (`.7z`) | QuarkFold | 493,167 | 82.5% | 623.26 | 30.68 | 37.65 |
| TAR (no compression) (`.tar`) | QuarkFold | 2,821,632 | None | 13.69 | 11.05 | 17.54 |

### Reproduce the tables

See [public data](#public-data) above for corpus preparation. Use Python 3.10 or newer. Omit `--seven` to run just the 11 QuarkFold formats. Substitute `canterbury` for `silesia` for the second table. The separate two-format comparison above uses a different run order, a discarded warm-up and more repetitions, so its timing medians will differ.

```sh
cargo build --release --locked -p quarkfold
python scripts/format_benchmark.py target/release/quarkfold.exe artifacts/silesia --seven /path/to/7za.exe --runs 3 > silesia.csv
python scripts/format_table.py silesia.csv --detailed
```

## Earlier measurements

These results predate the short-file and second-batch changes. See [the earlier revision](https://github.com/La2o/QuarkFold/tree/4a71586) for the matching code.

### Synthetic ZIP and 7Z comparison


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

### Original v2 comparison

These Windows x64 measurements used the same Ryzen 7 9800X3D, Rust release profile and CLI for both formats. The Zstandard baseline uses streaming libzstd 1.6.0 with checksums. QuarkFold v2 uses the same library for ordinary and transformed binary blocks. It also has its own row encoder and raw storage. The comparison measures archive creation. It does not establish a lead over every Zstandard configuration or measure extraction speed.

#### Original public corpus runs

The [Silesia corpus](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) was used for tuning. Canterbury was a holdout in this earlier run. It later informed the small-file changes above. Each row below covers one archive containing the whole directory. MB uses decimal units.

| Corpus | Writer | Archive bytes | Median creation time |
|---|---|---:|---:|
| Silesia, 211.94 MB | [QuarkFold v1](https://github.com/La2o/QuarkFold/commit/6bd4e9d) | 69,682,063 | 786.42 ms |
| Silesia | QuarkFold v2 | 63,588,768 | 130.03 ms |
| Silesia | TAR.ZST | 66,217,133 | 138.94 ms |
| Canterbury, 2.81 MB | QuarkFold v2 | 629,760 | 14.85 ms |
| Canterbury | TAR.ZST | 632,879 | 16.85 ms |

On Silesia v2 took 6.4% less time and used 4.0% fewer bytes than TAR.ZST. For [individual Silesia files](benchmarks/silesia.csv), v2 was smaller on 12 of 12 and faster on 10 of 12. The slowdowns were on nci and samba. The largest size reductions were on x-ray and mr. On [individual Canterbury files](benchmarks/canterbury.csv), v2 was smaller on 3 of 11 and faster on 6 of 11. Startup takes up much of the time for those small files. Sub-millisecond leads can reverse across runs. In a [single-worker run](benchmarks/silesia-single.csv) on all of Silesia, v2 took 620.49 ms and TAR.ZST took 661.62 ms.

The CLI script rotates method order, performs one warm-up followed by seven measured runs (five for single-worker), and includes process startup and file I/O. On warm-up the new reader tests and extracts each archive, including v1, then the script compares SHA-256 for every original file. Archive sizes are from the final run and can vary with TAR metadata. Both formats use the balanced preset with up to eight workers unless specified. Streaming Zstandard uses level 3 and starts multiple workers at 8 MiB. [QuarkFold](QFOLD.md) can use more workers on small inputs and select levels 3–5. Both whole Silesia runs used level 3. V1 processes blocks serially.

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
