# QuarkFold benchmarks

[Whole folders](#whole-folders) · [Small files](#small-files-without-process-startup) · [All six tools](#all-writable-formats) · [Reproduce](#public-data) · [Earlier measurements](https://github.com/La2o/QuarkFold/blob/3f21ef4/BENCHMARKS.md)

## QuarkFold vs Zstandard

Both writers use the Balanced preset in the same Windows x64 release build on a Ryzen 7 9800X3D with up to eight workers. QFold means experimental `.qfold` v2. It can use its own numeric row encoder, Zstandard with or without transforms, or stored blocks. Zstd means streaming `.tar.zst` with checksums. It can use multiple workers for inputs of 8 MiB or more. These results apply to those configurations.

### Whole folders

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,768 | 66,217,133 | ![Best](assets/best.svg) QFold by 4.0% | 138.43 | 155.68 | ![Best](assets/best.svg) QFold by 11.1% |
| Canterbury | 629,760 | 632,879 | ![Best](assets/best.svg) QFold by 0.5% | 14.81 | 16.86 | ![Best](assets/best.svg) QFold by 12.2% |
| Rust source | 35,254 | 38,006 | ![Best](assets/best.svg) QFold by 7.2% | 10.93 | 10.47 | Close |
| Extra checks | 67,799,186 | 67,805,631 | ![Best](assets/best.svg) QFold by <0.1% | 44.96 | 54.92 | ![Best](assets/best.svg) QFold by 18.1% |

The CLI times include startup and local I/O. The script rotates the order, discards a warm-up and reports median creation time over nine runs. Size comes from the last run. Each percentage gives the reduction from the larger value. **Close** means the medians differ by less than 1 ms. This display threshold is not a significance test.

During warm-up, the script tested each archive, extracted it and compared SHA-256 hashes against the source files. All 45 individual files and all four folders also produced byte-identical QFold archives to [the previous build](https://github.com/La2o/QuarkFold/commit/3f21ef4). Silesia creation was slightly slower than the previous 135.71 ms. This update focused on parallel reading and short-file overhead.

### Small files without process startup

The [engine example](crates/engine/examples/small_files.rs) alternates the two writers, verifies the first round by testing and extracting, then measures 31 rounds per file. Times cover one complete creation with file I/O. The badges identify the lower current median, even for tiny differences. The previous column uses the same harness with the engine at `3f21ef4`. The sum of medians summarizes separate jobs.

- Canterbury QFold creation fell from 19.26 to 18.80 ms in total. QFold beat Zstd on 3 of 11 files.
- Rust source fell from 17.42 to 16.39 ms. QFold beat Zstd on 7 of 17 files.
- Zstd still led both groups overall. Individual regressions and timing variation remain visible. The 28 files include `kennedy.xls`, which exceeds the 768 KiB single-file optimization limit.

[Current medians and quartiles](benchmarks/engine-current.csv) · [Previous medians and quartiles](benchmarks/engine-previous.csv)

| File | Previous QFold (µs) | QFold (µs) | Zstd (µs) |
|---|---:|---:|---:|
| alice29.txt | 2,381.4 | 2,244.6 | ![Best](assets/best.svg) 1,579.9 |
| asyoulik.txt | 1,945.0 | 1,890.7 | ![Best](assets/best.svg) 1,467.3 |
| cp.html | 1,435.0 | 1,338.4 | ![Best](assets/best.svg) 979.9 |
| fields.c | 1,376.0 | 1,103.3 | ![Best](assets/best.svg) 875.5 |
| grammar.lsp | 782.2 | ![Best](assets/best.svg) 783.8 | 837.2 |
| kennedy.xls | 2,366.3 | ![Best](assets/best.svg) 2,516.2 | 2,782.5 |
| lcet10.txt | 2,533.2 | 2,473.9 | ![Best](assets/best.svg) 2,323.5 |
| plrabn12.txt | 3,094.7 | 3,029.5 | ![Best](assets/best.svg) 2,792.7 |
| ptt5 | 1,570.5 | 1,563.5 | ![Best](assets/best.svg) 1,533.0 |
| sum | 954.3 | 983.8 | ![Best](assets/best.svg) 949.2 |
| xargs.1 | 816.4 | ![Best](assets/best.svg) 868.5 | 886.1 |
| Sum of medians | 19,255.0 | 18,796.2 | ![Best](assets/best.svg) 17,006.8 |

| File | Previous QFold (µs) | QFold (µs) | Zstd (µs) |
|---|---:|---:|---:|
| crates-app-src-drives.rs | 814.8 | ![Best](assets/best.svg) 747.4 | 861.9 |
| crates-app-src-icons.rs | 1,179.3 | 894.2 | ![Best](assets/best.svg) 889.8 |
| crates-app-src-main.rs | 1,131.1 | 1,098.6 | ![Best](assets/best.svg) 867.4 |
| crates-app-src-tasks.rs | 886.7 | ![Best](assets/best.svg) 782.7 | 895.8 |
| crates-app-src-theme.rs | 873.6 | ![Best](assets/best.svg) 809.7 | 882.9 |
| crates-app-src-view.rs | 1,719.4 | 1,464.0 | ![Best](assets/best.svg) 943.8 |
| crates-cli-src-main.rs | 880.2 | ![Best](assets/best.svg) 859.3 | 873.2 |
| crates-engine-src-lib.rs | 1,015.8 | ![Best](assets/best.svg) 1,103.9 | 1,122.3 |
| crates-engine-src-pack-auto.rs | 880.1 | 885.4 | ![Best](assets/best.svg) 864.7 |
| crates-engine-src-pack.rs | 1,255.8 | 1,199.6 | ![Best](assets/best.svg) 922.5 |
| crates-engine-src-qf-delta.rs | 809.9 | ![Best](assets/best.svg) 752.3 | 851.3 |
| crates-engine-src-qf-encoder.rs | 980.5 | 970.0 | ![Best](assets/best.svg) 887.9 |
| crates-engine-src-qf-rows.rs | 1,252.0 | 1,222.2 | ![Best](assets/best.svg) 898.9 |
| crates-engine-src-qf-shuffle.rs | 828.1 | ![Best](assets/best.svg) 727.9 | 852.2 |
| crates-engine-src-qf.rs | 937.8 | 940.4 | ![Best](assets/best.svg) 924.5 |
| crates-engine-src-read.rs | 975.1 | 979.2 | ![Best](assets/best.svg) 942.4 |
| crates-engine-tests-workflows.rs | 1,004.7 | 954.9 | ![Best](assets/best.svg) 861.9 |
| Sum of medians | 17,424.9 | 16,391.7 | ![Best](assets/best.svg) 15,343.4 |

### Individual files

QFold produced smaller archives on all 12 Silesia files, all 11 Canterbury files, 16 of 17 Rust files and five extra files. Zstd beat it by one byte on `crates-engine-src-qf-shuffle.rs`. Already compressed data can grow in both formats.

#### Silesia

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| dickens | 3,605,269 | 3,664,350 | ![Best](assets/best.svg) QFold by 1.6% | 26.09 | 43.63 | ![Best](assets/best.svg) QFold by 40.2% |
| mozilla | 18,231,512 | 18,278,237 | ![Best](assets/best.svg) QFold by 0.3% | 58.08 | 57.48 | Close |
| mr | 2,580,400 | 3,547,989 | ![Best](assets/best.svg) QFold by 27.3% | 31.52 | 38.99 | ![Best](assets/best.svg) QFold by 19.2% |
| nci | 2,748,728 | 2,835,761 | ![Best](assets/best.svg) QFold by 3.1% | 25.17 | 29.14 | ![Best](assets/best.svg) QFold by 13.6% |
| ooffice | 3,051,319 | 3,136,448 | ![Best](assets/best.svg) QFold by 2.7% | 20.78 | 33.52 | ![Best](assets/best.svg) QFold by 38.0% |
| osdb | 3,486,824 | 3,501,624 | ![Best](assets/best.svg) QFold by 0.4% | 23.41 | 34.01 | ![Best](assets/best.svg) QFold by 31.2% |
| reymont | 1,905,623 | 1,946,774 | ![Best](assets/best.svg) QFold by 2.1% | 18.98 | 31.05 | ![Best](assets/best.svg) QFold by 38.9% |
| samba | 4,943,374 | 4,959,294 | ![Best](assets/best.svg) QFold by 0.3% | 29.22 | 35.20 | ![Best](assets/best.svg) QFold by 17.0% |
| sao | 4,923,679 | 5,544,253 | ![Best](assets/best.svg) QFold by 11.2% | 30.39 | 45.53 | ![Best](assets/best.svg) QFold by 33.3% |
| webster | 12,082,785 | 12,108,481 | ![Best](assets/best.svg) QFold by 0.2% | 45.53 | 56.97 | ![Best](assets/best.svg) QFold by 20.1% |
| x-ray | 3,780,615 | 6,085,582 | ![Best](assets/best.svg) QFold by 37.9% | 28.91 | 47.60 | ![Best](assets/best.svg) QFold by 39.3% |
| xml | 603,272 | 635,743 | ![Best](assets/best.svg) QFold by 5.1% | 15.30 | 17.58 | ![Best](assets/best.svg) QFold by 13.0% |

[CSV with all CLI timings](benchmarks/current-silesia.csv)

#### Canterbury

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| alice29.txt | 53,526 | 55,926 | ![Best](assets/best.svg) QFold by 4.3% | 10.00 | 9.39 | Close |
| asyoulik.txt | 49,934 | 50,133 | ![Best](assets/best.svg) QFold by 0.4% | 9.53 | 9.14 | Close |
| cp.html | 8,012 | 8,556 | ![Best](assets/best.svg) QFold by 6.4% | 8.95 | 8.65 | Close |
| fields.c | 3,196 | 3,492 | ![Best](assets/best.svg) QFold by 8.5% | 8.67 | 8.52 | Close |
| grammar.lsp | 1,341 | 1,392 | ![Best](assets/best.svg) QFold by 3.7% | 8.50 | 8.44 | Close |
| kennedy.xls | 111,175 | 111,424 | ![Best](assets/best.svg) QFold by 0.2% | 10.56 | 10.41 | Close |
| lcet10.txt | 141,122 | 141,136 | ![Best](assets/best.svg) QFold by <0.1% | 10.15 | 10.20 | Close |
| plrabn12.txt | 189,517 | 191,807 | ![Best](assets/best.svg) QFold by 1.2% | 10.68 | 10.64 | Close |
| ptt5 | 53,647 | 54,517 | ![Best](assets/best.svg) QFold by 1.6% | 9.37 | 9.38 | Close |
| sum | 13,009 | 13,472 | ![Best](assets/best.svg) QFold by 3.4% | 9.05 | 8.78 | Close |
| xargs.1 | 1,853 | 1,927 | ![Best](assets/best.svg) QFold by 3.8% | 8.47 | 8.39 | Close |

[CSV with all CLI timings](benchmarks/current-canterbury.csv)

#### Rust source

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| crates-app-src-drives.rs | 896 | 900 | ![Best](assets/best.svg) QFold by 0.4% | 8.35 | 8.50 | Close |
| crates-app-src-icons.rs | 1,476 | 1,582 | ![Best](assets/best.svg) QFold by 6.7% | 8.39 | 8.43 | Close |
| crates-app-src-main.rs | 3,266 | 3,516 | ![Best](assets/best.svg) QFold by 7.1% | 8.67 | 8.57 | Close |
| crates-app-src-tasks.rs | 1,022 | 1,044 | ![Best](assets/best.svg) QFold by 2.1% | 8.41 | 8.48 | Close |
| crates-app-src-theme.rs | 1,599 | 1,644 | ![Best](assets/best.svg) QFold by 2.7% | 9.98 | 9.94 | Close |
| crates-app-src-view.rs | 6,652 | 7,454 | ![Best](assets/best.svg) QFold by 10.8% | 9.12 | 8.72 | Close |
| crates-cli-src-main.rs | 1,706 | 1,745 | ![Best](assets/best.svg) QFold by 2.2% | 8.52 | 8.61 | Close |
| crates-engine-src-lib.rs | 2,990 | 3,122 | ![Best](assets/best.svg) QFold by 4.2% | 8.42 | 8.51 | Close |
| crates-engine-src-pack-auto.rs | 1,983 | 2,078 | ![Best](assets/best.svg) QFold by 4.6% | 8.53 | 8.54 | Close |
| crates-engine-src-pack.rs | 4,584 | 4,923 | ![Best](assets/best.svg) QFold by 6.9% | 8.74 | 8.77 | Close |
| crates-engine-src-qf-delta.rs | 845 | 854 | ![Best](assets/best.svg) QFold by 1.1% | 8.54 | 8.46 | Close |
| crates-engine-src-qf-encoder.rs | 2,400 | 2,562 | ![Best](assets/best.svg) QFold by 6.3% | 8.53 | 8.53 | Equal |
| crates-engine-src-qf-rows.rs | 4,280 | 4,629 | ![Best](assets/best.svg) QFold by 7.5% | 8.94 | 8.59 | Close |
| crates-engine-src-qf-shuffle.rs | 814 | 813 | ![Best](assets/best.svg) Zstd by 0.1% | 8.34 | 8.61 | Close |
| crates-engine-src-qf.rs | 2,746 | 2,927 | ![Best](assets/best.svg) QFold by 6.2% | 8.48 | 8.60 | Close |
| crates-engine-src-read.rs | 3,035 | 3,250 | ![Best](assets/best.svg) QFold by 6.6% | 8.85 | 8.59 | Close |
| crates-engine-tests-workflows.rs | 2,526 | 2,678 | ![Best](assets/best.svg) QFold by 5.7% | 8.71 | 8.61 | Close |

[CSV with all CLI timings](benchmarks/current-rust-source.csv)

#### Extra checks

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| code.7z | 22,963 | 22,992 | ![Best](assets/best.svg) QFold by 0.1% | 8.44 | 8.54 | Close |
| code.tar | 20,478 | 21,763 | ![Best](assets/best.svg) QFold by 5.9% | 9.12 | 8.81 | Close |
| QuarkFold-6bd4e9d.exe | 2,077,340 | 2,221,127 | ![Best](assets/best.svg) QFold by 6.5% | 22.40 | 28.56 | ![Best](assets/best.svg) QFold by 21.6% |
| QuarkFold-qfold.png | 96,961 | 103,023 | ![Best](assets/best.svg) QFold by 5.9% | 9.57 | 9.10 | Close |
| silesia.zip | 65,451,088 | 65,452,420 | ![Best](assets/best.svg) QFold by <0.1% | 43.97 | 48.86 | ![Best](assets/best.svg) QFold by 10.0% |

[CSV with all CLI timings](benchmarks/current-extra-checks.csv)

### Synthetic data

The [synthetic script](scripts/qf_benchmark.py) measures five CLI runs after warm-up, alternating writers and checking the restored bytes. Numeric prediction helped on logs and sensor rows. Zstd compressed repeated text more tightly. Both expanded random noise.

| Input | QFold (bytes) | Zstd (bytes) | QFold (ms) | Zstd (ms) |
|---|---:|---:|---:|---:|
| Sensor CSV | ![Best](assets/best.svg) 1,296,038 | 3,563,343 | ![Best](assets/best.svg) 28.4 | 46.1 |
| Event log | ![Best](assets/best.svg) 332,586 | 1,013,232 | ![Best](assets/best.svg) 18.5 | 20.7 |
| Repeated text | 1,247 | ![Best](assets/best.svg) 890 | 12.1 | 12.2 |
| Random noise | ![Best](assets/best.svg) 8,389,278 | 8,389,340 | 14.6 | 14.3 |

## All writable formats

This separate comparison covers 11 QuarkFold writers and seven external tool and format combinations. Green badges mark the smallest archive and the shortest times among compressed formats. TAR provides a baseline. All times include startup and I/O. Space saved is the percentage removed from the original.

### Silesia results

12 files, 211,938,580 bytes. [Raw measurements](benchmarks/apps-silesia.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| QuarkFold v2 (`.qfold`) | QuarkFold | 63,588,768 | 70.0% | ![Best](assets/best.svg) 109.32 | ![Best](assets/best.svg) 35.79 | ![Best](assets/best.svg) 81.53 |
| Zstandard (`.tar.zst`) | QuarkFold | 66,217,133 | 68.8% | 123.34 | 160.44 | 221.40 |
| Snappy (`.tar.sz`) | QuarkFold | 103,114,145 | 51.3% | 306.17 | 128.18 | 184.60 |
| LZ4 (`.tar.lz4`) | QuarkFold | 101,809,576 | 52.0% | 335.99 | 83.87 | 141.19 |
| Zstandard (`.tar.zst`) | bsdtar | 66,497,519 | 68.6% | 647.22 | 163.47 | 219.23 |
| ZIP (`.zip`) | QuarkFold | 68,896,184 | 67.5% | 1,806.34 | 312.83 | 374.86 |
| ZIP (`.zip`) | HatchZip | 68,896,369 | 67.5% | 1,935.10 | 87.80 | 148.50 |
| Gzip (`.tar.gz`) | QuarkFold | 68,915,321 | 67.5% | 2,076.98 | 345.60 | 419.63 |
| RAR (`.rar`) | WinRAR | 54,211,743 | 74.4% | 2,217.54 | 348.72 | 386.51 |
| Brotli (`.tar.br`) | QuarkFold | 69,433,357 | 67.2% | 3,659.34 | 360.14 | 423.68 |
| ZIP (`.zip`) | 7-Zip | 65,636,396 | 69.0% | 3,894.26 | 583.78 | 640.04 |
| ZIP (`.zip`) | bsdtar | 68,198,883 | 67.8% | 4,292.27 | 230.66 | 282.45 |
| ZIP (`.zip`) | Python zipfile | 68,221,753 | 67.8% | 5,545.46 | 577.27 | 603.27 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 55,375,713 | 73.9% | 7,993.84 | 2,975.67 | 3,434.47 |
| 7Z (`.7z`) | 7-Zip | 49,597,377 | 76.6% | 14,545.73 | 683.11 | 728.23 |
| XZ (`.tar.xz`) | QuarkFold | 49,964,932 | 76.4% | 41,478.50 | 1,669.14 | 1,774.38 |
| 7Z (`.7z`) | QuarkFold | ![Best](assets/best.svg) 49,207,164 | 76.8% | 48,906.35 | 1,403.05 | 1,478.82 |
| TAR (no compression) (`.tar`) | QuarkFold | 211,948,544 | None | 86.43 | 31.09 | 90.77 |

### Canterbury results

11 files, 2,810,784 bytes. [Raw measurements](benchmarks/apps-canterbury.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| Snappy (`.tar.sz`) | QuarkFold | 1,279,943 | 54.5% | ![Best](assets/best.svg) 14.37 | 10.63 | 16.39 |
| LZ4 (`.tar.lz4`) | QuarkFold | 1,234,343 | 56.1% | 15.20 | ![Best](assets/best.svg) 9.92 | 16.45 |
| QuarkFold v2 (`.qfold`) | QuarkFold | 629,760 | 77.6% | 15.92 | 11.20 | 17.05 |
| Zstandard (`.tar.zst`) | QuarkFold | 632,879 | 77.5% | 18.10 | 11.51 | 17.08 |
| ZIP (`.zip`) | QuarkFold | 745,585 | 73.5% | 19.97 | 12.20 | 18.55 |
| Zstandard (`.tar.zst`) | bsdtar | 632,885 | 77.5% | 20.05 | 14.32 | ![Best](assets/best.svg) 15.65 |
| Gzip (`.tar.gz`) | QuarkFold | 746,541 | 73.4% | 33.36 | 12.13 | 17.97 |
| ZIP (`.zip`) | HatchZip | 745,447 | 73.5% | 51.01 | 14.51 | 35.67 |
| Brotli (`.tar.br`) | QuarkFold | 568,791 | 79.8% | 60.84 | 12.68 | 17.74 |
| RAR (`.rar`) | WinRAR | 514,484 | 81.7% | 68.48 | 47.65 | 50.36 |
| ZIP (`.zip`) | 7-Zip | 681,407 | 75.8% | 69.23 | 19.35 | 24.31 |
| ZIP (`.zip`) | bsdtar | 737,209 | 73.8% | 70.88 | 15.43 | 16.40 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 557,701 | 80.2% | 85.50 | 38.46 | 47.07 |
| ZIP (`.zip`) | Python zipfile | 732,278 | 73.9% | 133.55 | 69.92 | 63.09 |
| 7Z (`.7z`) | 7-Zip | ![Best](assets/best.svg) 485,804 | 82.7% | 264.97 | 25.61 | 31.60 |
| XZ (`.tar.xz`) | QuarkFold | 487,028 | 82.7% | 494.95 | 30.68 | 36.79 |
| 7Z (`.7z`) | QuarkFold | 493,157 | 82.5% | 548.31 | 26.80 | 32.50 |
| TAR (no compression) (`.tar`) | QuarkFold | 2,821,632 | None | 11.20 | 9.07 | 14.07 |

### What the differences mean

- For a fast local copy, QFold led all three time columns on Silesia. On Canterbury, Snappy created the archive faster but used more than twice as much space.
- For storage, RAR produced a smaller archive than QFold on both folders. Standalone 7-Zip won Canterbury for size. On Silesia, QuarkFold's 7Z saved less than 1% over standalone 7-Zip and took over three times as long to create.
- For sharing, the recipient's software matters. Desktop **Compare formats** tests ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and QFold. It offers the smallest of those seven and ZIP. External apps and the slower 7Z, XZ and Bzip2 trials are only in the extended script.

### How we measured

The script runs three passes, rotates the starting position and reports medians without a discarded warm-up. Each pass creates, tests and extracts each archive. Every extraction must match the relative file paths and SHA-256 hashes of the inputs. The test commands provide different checks. For bsdtar the script reads all file contents to the null device. HatchZip omits the parent folder, so the verification adjusts paths. Other header and metadata differences can affect sizes.

These are local measurements on the same Windows machine. Some builds and development work overlapped the Silesia runs. That suite used a development build before the last desktop and single-file changes, which do not affect these folder operations. The separate nine-run table above gives another estimate of the two main writers' speed. Both public corpora informed tuning.

| Tool | Settings |
|---|---|
| QuarkFold | Rust release build, Balanced, up to eight workers. Some writers are single-threaded. |
| [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) | `7za`, ZIP and 7Z, default levels, eight-worker limit for creation |
| [WinRAR 7.23 x64](https://www.rarlab.com/download.htm) | Trial `Rar.exe`, default RAR compression, configuration disabled, eight workers. QuarkFold only reads RAR. |
| HatchZip 0.1.14 | ZIP with `--keep-source` and `--keep-archive` |
| Windows bsdtar 3.8.9 | libarchive ZIP and TAR with Zstandard, default levels |
| Python 3.12.10 | Standard `python -m zipfile` interface |

### Public data

Unpack the 12 ZIPs at this [Silesia revision](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) into a directory called `silesia` containing just the 12 files. Unpack [cantrbry.tar.gz](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) into `canterbury`. The Rust set contains the 17 tracked `.rs` files under `crates/` at [4a71586](https://github.com/La2o/QuarkFold/tree/4a71586) using their original Git bytes with slashes in the paths replaced by hyphens. The extra set contains local test artifacts (7Z, TAR, EXE, PNG and ZIP). Only their measurements are included. Names and timestamps can affect results.

Use Python 3.10+ and a release build. Replace paths as needed. Omit external flags for the built-in writers. Repeat with `canterbury` for the second corpus. To check exact compatibility, add `--previous PATH --check-identical` to the corpus command with a CLI built from `3f21ef4`.

```sh
cargo build --release --workspace --locked
python scripts/corpus_benchmark.py target/release/quarkfold artifacts/silesia --runs 9 > silesia.csv
python scripts/corpus_table.py --combined silesia.csv
python scripts/corpus_table.py silesia.csv
python scripts/format_benchmark.py target/release/quarkfold artifacts/silesia --seven /path/to/7za --rar /path/to/rar --hatchzip /path/to/hatchzip --bsdtar /path/to/bsdtar --python-zip --runs 3 > apps.csv
python scripts/format_table.py apps.csv --detailed
python scripts/qf_benchmark.py target/release/quarkfold
cargo run --release --locked -p quarkfold-engine --example small_files -- artifacts/canterbury/* artifacts/rust-source/*
```

The last command uses shell wildcard expansion. In PowerShell, pass the list of file paths from `Get-ChildItem -File` to the example executable.
