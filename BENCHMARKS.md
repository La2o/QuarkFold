# QuarkFold benchmarks

[Zarr satellite data](zarr/SENTINEL.md) · [Project versions](#project-versions) · [Small preset](#small-preset) · [Whole folders](#whole-folders) · [New workloads](#extended-benchmark) · [Small files](#small-files-without-process-startup) · [All six tools](#all-writable-formats) · [Reproduce](#public-data) · [0.1.0 measurements](https://github.com/La2o/QuarkFold/blob/4dd8c20/BENCHMARKS.md)

## Project versions

The [desktop screenshot](assets/compare-preview.png) shows one Windows x64 Balanced run on four **synthetic ZIP snapshots** totaling 38,934,150 bytes. Each contains a 9 MiB binary asset with a different 192 KiB replacement, revision notes and a build log. This deliberately exercises shared sections. All ten writers received the same four files. QuarkFold used indexed v5 and 7Z used Balanced (non-solid). QFold produced the smallest archive and had the fastest Test. Snappy was fastest to create. Other development work was running concurrently. Treat the times as illustrative.

| Format | Bytes | Create (ms) | Test (ms) |
|---|---:|---:|---:|
| QFold v5 | ![Best](assets/best.svg) 11,248,989 | 44.91 | ![Best](assets/best.svg) 7.29 |
| .tar.br | 37,811,195 | 183.72 | 24.24 |
| .7z | 37,818,347 | 9,232.38 | 40.77 |
| .tar.xz | 37,820,444 | 9,128.20 | 84.65 |
| .tar.zst | 37,887,119 | 35.08 | 11.87 |
| .zip | 37,935,667 | 173.84 | 12.36 |
| .tar.gz | 37,943,823 | 581.71 | 12.57 |
| .tar.lz4 | 38,059,580 | 23.66 | 12.54 |
| .tar.bz2 | 38,074,944 | 2,282.81 | 1,106.80 |
| .tar.sz | 38,085,727 | ![Best](assets/best.svg) 22.57 | 12.07 |

[Raw results](benchmarks/v0.2.0/project-versions.csv) · [Generator](scripts/project_versions.py) · [Canterbury results](#canterbury-results)

```sh
python scripts/project_versions.py versions
quarkfold bench --indexed --extended versions/project-v1.zip versions/project-v2.zip versions/project-v3.zip versions/project-v4.zip
```

In the desktop app, select all four ZIP files and choose **Benchmark → Use indexed QFold v5 → Include 7Z, XZ and Bzip2**. CLI and desktop trial order differs. Test checks archive integrity. It does not time writing all restored files.

## Small preset

Windows x64 release builds, eight-worker limit. These are archive sizes in bytes. The [previous writer](https://github.com/La2o/QuarkFold/tree/dbdf9f7) used shorter QFold blocks for medium inputs and compressed 7Z files separately. The new Small preset uses up to 2 MiB of QFold history per block and groups 7Z files in solid blocks. Each archive passed Test, then the previous build extracted it and we compared every file byte for byte.

| Input | Format | Previous | New | Reduction |
|---|---|---:|---:|---:|
| Canterbury folder | QFold | 608,652 | 597,542 | 1.83% |
| Canterbury folder | 7Z | 493,169 | 485,356 | 1.58% |
| Silesia xml | QFold | 531,651 | 513,174 | 3.48% |
| Silesia dickens | QFold | 3,350,273 | 3,284,477 | 1.96% |
| Silesia ooffice | QFold | 2,988,632 | 2,901,447 | 2.92% |
| Silesia sao | QFold | 4,896,427 | 4,751,034 | 2.97% |
| Silesia x-ray | QFold | 3,769,164 | 3,768,290 | 0.02% |
| Silesia reymont | QFold | 1,675,395 | 1,625,127 | 3.00% |
| Silesia osdb | QFold | 3,311,674 | 3,276,502 | 1.06% |
| Silesia mr | QFold | 2,568,034 | 2,560,473 | 0.29% |
| Synthetic revisions | QFold | 891,292 | 181,696 | 79.61% |
| Synthetic revisions | 7Z | 1,622,493 | 181,587 | 88.81% |

The eight Silesia files above are the ones smaller than 16 MiB, where the QFold block size could change. The synthetic case deliberately rewards shared history. Python 3.12 `random.Random(235)` generated one 128 KiB prefix and twelve independent 4 KiB suffixes with `randbytes`. Each file used the same prefix and one suffix. QFold deduplication was off. That result is specific to the construction.

Run `quarkfold bench canterbury --extended --preset small` for a ten-format comparison. In one run XZ was smallest at 485,084 bytes, followed by 7Z at 485,350, Brotli at 518,967, Bzip2 at 568,398, Zstandard at 592,686 and QFold at 597,542. Metadata can shift sizes slightly between runs, particularly 7Z timestamps. The tables below use Balanced unless specified otherwise.

## QuarkFold vs Zstandard

The following v2 results predate the switch to v5 in 0.2.1. Use `--legacy` with create or bench to select v2 on newer builds.

Both writers use the Balanced preset in the same Windows x64 release build on a Ryzen 7 9800X3D with up to eight workers. QFold means experimental `.qfold` v2. It can use its own numeric row encoder, Zstandard with or without transforms, or stored blocks. Zstd means streaming `.tar.zst` with checksums. It can use multiple workers for inputs of 8 MiB or more. These results apply to those configurations.

### Whole folders

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,462 | 66,217,133 | ![Best](assets/best.svg) QFold by 4.0% | 105.94 | 113.85 | ![Best](assets/best.svg) QFold by 6.9% |
| Canterbury | 629,736 | 632,879 | ![Best](assets/best.svg) QFold by 0.5% | 13.91 | 16.22 | ![Best](assets/best.svg) QFold by 14.2% |
| Rust source | 35,251 | 38,006 | ![Best](assets/best.svg) QFold by 7.2% | 10.07 | 9.43 | Close |
| Extra checks | 67,799,174 | 67,805,631 | ![Best](assets/best.svg) QFold by <0.1% | 38.80 | 46.88 | ![Best](assets/best.svg) QFold by 17.2% |

The 0.1.1 development build at [333f67f](https://github.com/La2o/QuarkFold/tree/333f67f) ran each CLI command nine times after one warm-up, rotating the order. Times include startup and local I/O. We report the median creation time and final archive size. Percentages use the larger value as the denominator. **Close** marks time differences under 1 ms. It is a display rule, not a significance test.

During warm-up we tested and extracted all archives and compared SHA-256 hashes with the inputs. All 49 default QFold outputs were the same size as or smaller than those from [0.1.0](https://github.com/La2o/QuarkFold/commit/4dd8c20). The encoder omits redundant frame sizes, so archive bytes can change. The 0.1.0 reader also restored all 49 new default archives and a separate whole-file deduplication sample. The new partial references need a v4 reader.

The improvements to default compression were small. On Silesia the new writer saved 306 bytes versus 0.1.0 and took 105.94 ms versus 104.31 ms. The [individual CSV files](#individual-files) include the earlier CLI as `previous`.

These measurements predate password support and the later reuse of filesystem metadata. All timings on this page are for unencrypted archives.

## Read operations in deep mode

This follow-up compares the [previous preview](https://github.com/La2o/QuarkFold/tree/cb11d25) with the combined matching pass. Both use `--deep-deduplicate` and eight workers. Each row gives medians from nine alternating Windows x64 runs. The first, untimed run tested both outputs, extracted them, compared every restored file with its source and confirmed identical archive bytes between builds. [Raw measurements](benchmarks/v0.1.1/read-operations.csv)

| Input | Previous read calls | New read calls | Previous creation (ms) | New creation (ms) |
|---|---:|---:|---:|---:|
| 320 equal-size files | 1,664 | 1,152 | 74.90 | ![Best](assets/best.svg) 54.04 |
| Shifted snapshots | 248 | 152 | 17.81 | ![Best](assets/best.svg) 13.19 |
| Duplicate ZIPs | 90 | 34 | ![Best](assets/best.svg) 12.65 | 15.11 |
| Random noise | 65 | 65 | 13.20 | 13.15 |

The Windows process counters include all reads by the creation process. They cannot measure physical disk reads or antivirus activity. The merged pass reads each candidate once during planning. It still computes section hashes for exact duplicates, so whole-file matching alone can be faster on repeated ZIPs.

Three workloads use the [extended generator](scripts/extended_benchmark.py). For the equal-size case, generate 320 files named `part0000.bin` through `part0319.bin` with `hashlib.shake_256(str(i % 256).encode()).digest(128 << 10)` in Python. The new writer read 72 MiB compared with 104 MiB. Small timestamp differences in the test directory can change archive sizes by a few bytes.

## Extended benchmark

[Ten runs per setting and input](benchmarks/v0.1.1/extended.csv) · [Benchmark script](scripts/extended_benchmark.py)

- **Shifted snapshots** share 1 MiB at different offsets across eight files. Whole-file checks find no copies. Matching sections cut the archive by 79.9% versus default QFold, with a longer creation time.
- **Duplicate ZIPs** contain four exact copies of one compressed backup. Whole-file matching already removes the repetition. Both options take longer to extract than default QFold.
- **Large Corpus** includes two texts and a DNA sequence. The additional scan found no useful overlap. Default QFold was smaller and faster to create than `.tar.zst` on this set.
- **Telemetry CSV** tests correlated counters and sensor readings. Numeric prediction improved size and creation time, while Zstd tested and extracted faster. All methods expanded **random noise**.

`QFold` uses the v2 writer that was the default at the time. `+ dedup` checks whole files. `+ Deep` enables **Find matching sections** too. All three use the same development binary. `4dd8c20` is the release baseline. The reference is the development CLI's `.tar.zst` writer.

| Input | Method | Archive (bytes) | Saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| Telemetry CSV | QFold (4dd8c20) | ![Best](assets/best.svg) 736,197 | 88.1% | 17.45 (close) | 18.04 | 20.05 |
| Telemetry CSV | QFold | ![Best](assets/best.svg) 736,197 | 88.1% | 17.72 (close) | 17.91 | 19.75 |
| Telemetry CSV | QFold + dedup | ![Best](assets/best.svg) 736,197 | 88.1% | 17.72 (close) | 17.93 | 19.43 |
| Telemetry CSV | QFold + Deep | ![Best](assets/best.svg) 736,197 | 88.1% | 17.52 (close) | 18.00 | 19.54 |
| Telemetry CSV | Zstd | 1,038,953 | 83.2% | 21.46 | ![Best](assets/best.svg) 13.85 | ![Best](assets/best.svg) 15.85 |
| Shifted snapshots | QFold (4dd8c20) | 8,003,890 | 5.0% | 14.35 (close) | 11.10 | 15.36 |
| Shifted snapshots | QFold | 8,003,869 | 5.0% | 14.33 (close) | 10.89 | 15.24 (close) |
| Shifted snapshots | QFold + dedup | 8,003,869 | 5.0% | 14.74 (close) | 11.02 | 15.44 |
| Shifted snapshots | QFold + Deep | ![Best](assets/best.svg) 1,607,742 | 80.9% | 19.18 | 9.34 (close) | 17.19 |
| Shifted snapshots | Zstd | 3,221,441 | 61.7% | 14.50 (close) | 9.58 (close) | 14.27 (close) |
| Duplicate ZIPs | QFold (4dd8c20) | 12,593,595 | -0.050% | 16.77 | 11.50 | 15.80 |
| Duplicate ZIPs | QFold | 12,593,592 | -0.050% | 16.70 | 11.57 | 15.79 (close) |
| Duplicate ZIPs | QFold + dedup | ![Best](assets/best.svg) 3,148,652 | 75.0% | 14.37 (close) | 9.65 (close) | 19.65 |
| Duplicate ZIPs | QFold + Deep | ![Best](assets/best.svg) 3,148,652 | 75.0% | 14.15 (close) | 9.54 (close) | 19.69 |
| Duplicate ZIPs | Zstd | 12,593,563 | -0.050% | 16.32 | 10.67 | 14.80 (close) |
| Random noise | QFold (4dd8c20) | 8,389,790 | -0.014% | 14.37 (close) | 10.70 (close) | 12.91 (close) |
| Random noise | QFold | ![Best](assets/best.svg) 8,389,789 | -0.014% | 14.29 (close) | 10.55 (close) | 12.80 (close) |
| Random noise | QFold + dedup | ![Best](assets/best.svg) 8,389,789 | -0.014% | 14.26 (close) | 10.63 (close) | 12.85 (close) |
| Random noise | QFold + Deep | ![Best](assets/best.svg) 8,389,789 | -0.014% | 14.34 (close) | 10.57 (close) | 12.73 (close) |
| Random noise | Zstd | 8,389,854 | -0.015% | 14.46 (close) | 9.84 (close) | 12.25 (close) |
| Large Corpus | QFold (4dd8c20) | 3,111,944 | 72.1% | 23.54 (close) | 11.45 (close) | 14.43 (close) |
| Large Corpus | QFold | ![Best](assets/best.svg) 3,111,920 | 72.1% | 23.77 (close) | 11.32 (close) | 14.42 (close) |
| Large Corpus | QFold + dedup | ![Best](assets/best.svg) 3,111,920 | 72.1% | 24.20 (close) | 11.44 (close) | 14.34 (close) |
| Large Corpus | QFold + Deep | ![Best](assets/best.svg) 3,111,920 | 72.1% | 34.15 | 11.24 (close) | 14.31 (close) |
| Large Corpus | Zstd | 3,221,116 | 71.1% | 32.83 | 17.29 | 20.88 |

One untimed warm-up precedes ten measured runs per method with a rotating start order and up to eight workers. Every trial tests and extracts its archive, then compares the full directory tree and file SHA-256 hashes outside the timing window. The CSV includes input and binary fingerprints. Times and sizes are medians. Green badges indicate a minimum. If several times fall within 1 ms of the minimum, each is marked close.

### Small files without process startup

The [engine example](crates/engine/examples/small_files.rs) alternates writers in one process, verifies the warm-up by testing and extracting, then times 31 creations per file including I/O. Green badges mark the lower median even for small differences. QFold led on 3 of 11 Canterbury files and 11 of 17 Rust files. [Medians and quartiles](benchmarks/v0.1.1/engine.csv)

| Input | Bytes | QFold (µs) | Zstd (µs) |
|---|---:|---:|---:|
| alice29.txt | 152,089 | 1916.70 | ![Best](assets/best.svg) 1536.50 |
| asyoulik.txt | 125,179 | 1570.70 | ![Best](assets/best.svg) 1381.70 |
| cp.html | 24,603 | 1141.00 | ![Best](assets/best.svg) 950.80 |
| crates-app-src-drives.rs | 1,647 | ![Best](assets/best.svg) 701.10 | 855.60 |
| crates-app-src-icons.rs | 5,221 | ![Best](assets/best.svg) 871.50 | 899.90 |
| crates-app-src-main.rs | 10,383 | 982.00 | ![Best](assets/best.svg) 922.30 |
| crates-app-src-tasks.rs | 2,678 | ![Best](assets/best.svg) 752.30 | 900.80 |
| crates-app-src-theme.rs | 3,852 | ![Best](assets/best.svg) 758.80 | 873.90 |
| crates-app-src-view.rs | 30,891 | 1317.70 | ![Best](assets/best.svg) 969.40 |
| crates-cli-src-main.rs | 4,277 | ![Best](assets/best.svg) 881.00 | 882.20 |
| crates-engine-src-lib.rs | 7,696 | ![Best](assets/best.svg) 817.80 | 863.90 |
| crates-engine-src-pack-auto.rs | 5,091 | ![Best](assets/best.svg) 875.20 | 895.80 |
| crates-engine-src-pack.rs | 14,116 | 1064.40 | ![Best](assets/best.svg) 915.50 |
| crates-engine-src-qf-delta.rs | 1,802 | ![Best](assets/best.svg) 709.20 | 827.70 |
| crates-engine-src-qf-encoder.rs | 7,004 | ![Best](assets/best.svg) 818.20 | 875.50 |
| crates-engine-src-qf-rows.rs | 14,522 | 1079.60 | ![Best](assets/best.svg) 884.30 |
| crates-engine-src-qf-shuffle.rs | 1,456 | ![Best](assets/best.svg) 724.20 | 846.90 |
| crates-engine-src-qf.rs | 8,125 | 909.30 | ![Best](assets/best.svg) 881.80 |
| crates-engine-src-read.rs | 9,423 | 870.20 | ![Best](assets/best.svg) 851.30 |
| crates-engine-tests-workflows.rs | 7,445 | ![Best](assets/best.svg) 853.60 | 887.70 |
| fields.c | 11,150 | 951.70 | ![Best](assets/best.svg) 844.50 |
| grammar.lsp | 3,721 | ![Best](assets/best.svg) 755.70 | 817.10 |
| kennedy.xls | 1,029,744 | ![Best](assets/best.svg) 2010.90 | 2591.00 |
| lcet10.txt | 426,754 | 2353.20 | ![Best](assets/best.svg) 2245.90 |
| plrabn12.txt | 481,861 | 2896.00 | ![Best](assets/best.svg) 2667.80 |
| ptt5 | 513,216 | 1450.30 | ![Best](assets/best.svg) 1430.50 |
| sum | 38,240 | ![Best](assets/best.svg) 796.90 | 903.20 |
| xargs.1 | 4,227 | 855.70 | ![Best](assets/best.svg) 846.70 |

### Individual files

QFold was smaller on 44 files and tied Zstd at 813 bytes on `crates-engine-src-qf-shuffle.rs`. Already compressed data can grow in both formats.

#### Silesia

[CSV with all CLI timings](benchmarks/v0.1.1/silesia.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| dickens | 3,605,245 | 3,664,350 | ![Best](assets/best.svg) QFold by 1.6% | 22.52 | 39.64 | ![Best](assets/best.svg) QFold by 43.2% |
| mozilla | 18,231,437 | 18,278,237 | ![Best](assets/best.svg) QFold by 0.3% | 39.44 | 45.86 | ![Best](assets/best.svg) QFold by 14.0% |
| mr | 2,580,376 | 3,547,989 | ![Best](assets/best.svg) QFold by 27.3% | 26.63 | 34.11 | ![Best](assets/best.svg) QFold by 21.9% |
| nci | 2,748,679 | 2,835,761 | ![Best](assets/best.svg) QFold by 3.1% | 21.40 | 25.16 | ![Best](assets/best.svg) QFold by 14.9% |
| ooffice | 3,051,295 | 3,136,448 | ![Best](assets/best.svg) QFold by 2.7% | 17.66 | 31.42 | ![Best](assets/best.svg) QFold by 43.8% |
| osdb | 3,486,800 | 3,501,624 | ![Best](assets/best.svg) QFold by 0.4% | 19.33 | 30.31 | ![Best](assets/best.svg) QFold by 36.2% |
| reymont | 1,905,599 | 1,946,774 | ![Best](assets/best.svg) QFold by 2.1% | 16.90 | 29.33 | ![Best](assets/best.svg) QFold by 42.4% |
| samba | 4,943,341 | 4,959,294 | ![Best](assets/best.svg) QFold by 0.3% | 25.09 | 27.86 | ![Best](assets/best.svg) QFold by 9.9% |
| sao | 4,923,655 | 5,544,253 | ![Best](assets/best.svg) QFold by 11.2% | 24.86 | 41.83 | ![Best](assets/best.svg) QFold by 40.6% |
| webster | 12,082,725 | 12,108,481 | ![Best](assets/best.svg) QFold by 0.2% | 33.19 | 43.17 | ![Best](assets/best.svg) QFold by 23.1% |
| x-ray | 3,780,591 | 6,085,582 | ![Best](assets/best.svg) QFold by 37.9% | 24.08 | 44.15 | ![Best](assets/best.svg) QFold by 45.5% |
| xml | 603,248 | 635,743 | ![Best](assets/best.svg) QFold by 5.1% | 13.62 | 16.01 | ![Best](assets/best.svg) QFold by 14.9% |

#### Canterbury

[CSV with all CLI timings](benchmarks/v0.1.1/canterbury.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| alice29.txt | 53,523 | 55,926 | ![Best](assets/best.svg) QFold by 4.3% | 9.49 | 8.98 | Close |
| asyoulik.txt | 49,931 | 50,133 | ![Best](assets/best.svg) QFold by 0.4% | 9.11 | 8.90 | Close |
| cp.html | 8,011 | 8,556 | ![Best](assets/best.svg) QFold by 6.4% | 8.60 | 8.41 | Close |
| fields.c | 3,195 | 3,492 | ![Best](assets/best.svg) QFold by 8.5% | 8.44 | 8.40 | Close |
| grammar.lsp | 1,340 | 1,392 | ![Best](assets/best.svg) QFold by 3.7% | 8.19 | 8.32 | Close |
| kennedy.xls | 111,163 | 111,424 | ![Best](assets/best.svg) QFold by 0.2% | 9.83 | 10.08 | Close |
| lcet10.txt | 141,119 | 141,136 | ![Best](assets/best.svg) QFold by <0.1% | 9.93 | 9.78 | Close |
| plrabn12.txt | 189,514 | 191,807 | ![Best](assets/best.svg) QFold by 1.2% | 10.24 | 10.24 | Equal |
| ptt5 | 53,644 | 54,517 | ![Best](assets/best.svg) QFold by 1.6% | 8.93 | 8.94 | Close |
| sum | 13,008 | 13,472 | ![Best](assets/best.svg) QFold by 3.4% | 8.27 | 8.36 | Close |
| xargs.1 | 1,852 | 1,927 | ![Best](assets/best.svg) QFold by 3.9% | 7.96 | 8.20 | Close |

#### Rust source

[CSV with all CLI timings](benchmarks/v0.1.1/rust-source.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| crates-app-src-drives.rs | 895 | 900 | ![Best](assets/best.svg) QFold by 0.6% | 8.21 | 8.31 | Close |
| crates-app-src-icons.rs | 1,475 | 1,582 | ![Best](assets/best.svg) QFold by 6.8% | 8.19 | 8.21 | Close |
| crates-app-src-main.rs | 3,265 | 3,516 | ![Best](assets/best.svg) QFold by 7.1% | 8.75 | 8.57 | Close |
| crates-app-src-tasks.rs | 1,021 | 1,044 | ![Best](assets/best.svg) QFold by 2.2% | 8.53 | 8.82 | Close |
| crates-app-src-theme.rs | 1,598 | 1,644 | ![Best](assets/best.svg) QFold by 2.8% | 8.41 | 8.52 | Close |
| crates-app-src-view.rs | 6,651 | 7,454 | ![Best](assets/best.svg) QFold by 10.8% | 8.96 | 8.67 | Close |
| crates-cli-src-main.rs | 1,705 | 1,745 | ![Best](assets/best.svg) QFold by 2.3% | 8.35 | 8.51 | Close |
| crates-engine-src-lib.rs | 2,989 | 3,122 | ![Best](assets/best.svg) QFold by 4.3% | 8.41 | 8.36 | Close |
| crates-engine-src-pack-auto.rs | 1,982 | 2,078 | ![Best](assets/best.svg) QFold by 4.6% | 8.21 | 8.27 | Close |
| crates-engine-src-pack.rs | 4,583 | 4,923 | ![Best](assets/best.svg) QFold by 6.9% | 8.60 | 8.37 | Close |
| crates-engine-src-qf-delta.rs | 844 | 854 | ![Best](assets/best.svg) QFold by 1.2% | 8.15 | 8.31 | Close |
| crates-engine-src-qf-encoder.rs | 2,399 | 2,562 | ![Best](assets/best.svg) QFold by 6.4% | 8.41 | 8.35 | Close |
| crates-engine-src-qf-rows.rs | 4,279 | 4,629 | ![Best](assets/best.svg) QFold by 7.6% | 8.71 | 8.28 | Close |
| crates-engine-src-qf-shuffle.rs | 813 | 813 | Equal | 8.21 | 8.29 | Close |
| crates-engine-src-qf.rs | 2,745 | 2,927 | ![Best](assets/best.svg) QFold by 6.2% | 8.29 | 8.25 | Close |
| crates-engine-src-read.rs | 3,034 | 3,250 | ![Best](assets/best.svg) QFold by 6.6% | 8.38 | 8.23 | Close |
| crates-engine-tests-workflows.rs | 2,525 | 2,678 | ![Best](assets/best.svg) QFold by 5.7% | 8.18 | 8.19 | Close |

#### Extra checks

[CSV with all CLI timings](benchmarks/v0.1.1/extra-checks.csv)

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| code.7z | 22,962 | 22,992 | ![Best](assets/best.svg) QFold by 0.1% | 8.22 | 8.46 | Close |
| code.tar | 20,475 | 21,763 | ![Best](assets/best.svg) QFold by 5.9% | 8.45 | 8.56 | Close |
| QuarkFold-6bd4e9d.exe | 2,077,316 | 2,221,127 | ![Best](assets/best.svg) QFold by 6.5% | 17.83 | 23.19 | ![Best](assets/best.svg) QFold by 23.1% |
| QuarkFold-qfold.png | 96,958 | 103,023 | ![Best](assets/best.svg) QFold by 5.9% | 9.02 | 8.73 | Close |
| silesia.zip | 65,451,085 | 65,452,420 | ![Best](assets/best.svg) QFold by <0.1% | 38.25 | 42.38 | ![Best](assets/best.svg) QFold by 9.7% |

### Synthetic data

The [synthetic script](scripts/qf_benchmark.py) measures five CLI runs after warm-up, alternating writers and checking the restored bytes. Numeric prediction helped on logs and sensor rows. Zstd compressed repeated text more tightly. Both expanded random noise.

[Block counts and medians](benchmarks/v0.1.1/synth.txt)

| Input | QFold (bytes) | Zstd (bytes) | QFold (ms) | Zstd (ms) |
|---|---:|---:|---:|---:|
| Sensor CSV | ![Best](assets/best.svg) 1,296,038 | 3,563,343 | ![Best](assets/best.svg) 23.3 | 42.4 |
| Event log | ![Best](assets/best.svg) 332,586 | 1,013,233 | ![Best](assets/best.svg) 16.5 | 19.6 |
| Repeated text | 1,222 | ![Best](assets/best.svg) 889 | 11.3 | 11.8 |
| Random noise | ![Best](assets/best.svg) 8,389,277 | 8,389,340 | 13.2 | 13.5 |

## All writable formats

This separate comparison covers 11 QuarkFold writers and seven external tool and format combinations. Green badges mark the smallest archive and the shortest times among compressed formats. TAR provides a baseline. All times include startup and I/O. Space saved is the percentage removed from the original.

### Silesia results

12 files, 211,938,580 bytes. [Raw measurements](benchmarks/v0.1.1/apps-silesia.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| QuarkFold v2 (`.qfold`) | QuarkFold | 63,588,462 | 70.0% | ![Best](assets/best.svg) 109.29 | ![Best](assets/best.svg) 34.84 | ![Best](assets/best.svg) 77.42 |
| Zstandard (`.tar.zst`) | QuarkFold | 66,217,133 | 68.8% | 127.42 | 158.66 | 225.63 |
| Snappy (`.tar.sz`) | QuarkFold | 103,114,145 | 51.3% | 320.55 | 127.30 | 183.42 |
| LZ4 (`.tar.lz4`) | QuarkFold | 101,809,576 | 52.0% | 333.66 | 82.63 | 138.29 |
| Zstandard (`.tar.zst`) | bsdtar | 66,497,519 | 68.6% | 651.30 | 165.42 | 217.29 |
| ZIP (`.zip`) | QuarkFold | 68,896,184 | 67.5% | 1,823.39 | 319.46 | 377.96 |
| ZIP (`.zip`) | HatchZip | 68,896,369 | 67.5% | 1,955.28 | 84.65 | 154.33 |
| Gzip (`.tar.gz`) | QuarkFold | 68,915,321 | 67.5% | 1,998.43 | 344.10 | 410.86 |
| RAR (`.rar`) | WinRAR | 54,211,743 | 74.4% | 2,137.76 | 344.30 | 382.98 |
| Brotli (`.tar.br`) | QuarkFold | 69,433,357 | 67.2% | 3,668.32 | 353.02 | 415.46 |
| ZIP (`.zip`) | 7-Zip | 65,636,396 | 69.0% | 3,781.06 | 574.39 | 631.59 |
| ZIP (`.zip`) | bsdtar | 68,198,883 | 67.8% | 4,306.97 | 233.26 | 281.13 |
| ZIP (`.zip`) | Python zipfile | 68,221,753 | 67.8% | 5,501.38 | 565.89 | 618.48 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 55,375,713 | 73.9% | 7,982.23 | 2,896.85 | 3,034.50 |
| 7Z (`.7z`) | 7-Zip | 49,597,377 | 76.6% | 13,583.83 | 673.86 | 716.87 |
| XZ (`.tar.xz`) | QuarkFold | 49,964,932 | 76.4% | 36,652.80 | 1,695.72 | 1,744.75 |
| 7Z (`.7z`) | QuarkFold | ![Best](assets/best.svg) 49,207,164 | 76.8% | 46,774.35 | 1,396.54 | 1,454.24 |
| TAR (no compression) (`.tar`) | QuarkFold | 211,948,544 | None | 86.19 | 29.46 | 84.62 |

### Canterbury results

11 files, 2,810,784 bytes. [Raw measurements](benchmarks/v0.1.1/apps-canterbury.csv)

| Format | App | Archive (bytes) | Space saved | Create (ms) | Test (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|---:|
| Snappy (`.tar.sz`) | QuarkFold | 1,279,943 | 54.5% | ![Best](assets/best.svg) 14.42 | 10.27 | 16.49 |
| LZ4 (`.tar.lz4`) | QuarkFold | 1,234,343 | 56.1% | 14.70 | ![Best](assets/best.svg) 9.61 | 16.25 |
| QuarkFold v2 (`.qfold`) | QuarkFold | 629,736 | 77.6% | 15.42 | 10.58 | 17.66 |
| Zstandard (`.tar.zst`) | QuarkFold | 632,879 | 77.5% | 17.78 | 12.04 | 18.13 |
| Zstandard (`.tar.zst`) | bsdtar | 632,885 | 77.5% | 19.25 | 14.93 | ![Best](assets/best.svg) 15.47 |
| ZIP (`.zip`) | QuarkFold | 745,585 | 73.5% | 19.49 | 12.63 | 18.31 |
| Gzip (`.tar.gz`) | QuarkFold | 746,541 | 73.4% | 34.14 | 12.99 | 18.40 |
| ZIP (`.zip`) | HatchZip | 745,447 | 73.5% | 43.47 | 15.23 | 35.38 |
| Brotli (`.tar.br`) | QuarkFold | 568,791 | 79.8% | 60.50 | 11.85 | 18.54 |
| RAR (`.rar`) | WinRAR | 514,484 | 81.7% | 67.52 | 47.14 | 51.42 |
| ZIP (`.zip`) | bsdtar | 737,209 | 73.8% | 71.04 | 17.14 | 16.74 |
| ZIP (`.zip`) | 7-Zip | 681,407 | 75.8% | 74.71 | 19.80 | 24.87 |
| Bzip2 (`.tar.bz2`) | QuarkFold | 557,701 | 80.2% | 86.30 | 38.59 | 44.01 |
| ZIP (`.zip`) | Python zipfile | 732,278 | 73.9% | 132.12 | 61.81 | 60.21 |
| 7Z (`.7z`) | 7-Zip | ![Best](assets/best.svg) 485,804 | 82.7% | 224.05 | 25.44 | 30.60 |
| XZ (`.tar.xz`) | QuarkFold | 487,028 | 82.7% | 486.46 | 30.57 | 36.44 |
| 7Z (`.7z`) | QuarkFold | 493,163 | 82.5% | 531.57 | 26.61 | 32.72 |
| TAR (no compression) (`.tar`) | QuarkFold | 2,821,632 | None | 10.66 | 8.70 | 15.34 |

### What the differences mean

- For a fast local copy, QFold led all three time columns on Silesia. On Canterbury, Snappy created the archive faster but used more than twice as much space.
- For storage, RAR produced a smaller archive than QFold on both folders. Standalone 7-Zip won Canterbury for size. On Silesia, QuarkFold's 7Z saved less than 1% over standalone 7-Zip and took over three times as long to create.
- For sharing, the recipient's software matters. Desktop **Compare formats** tests ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and QFold. It offers the smallest of those seven and ZIP. External apps and the slower 7Z, XZ and Bzip2 trials are only in the six-tool script.

### How we measured

The script runs three passes, rotates the starting position and reports medians without a discarded warm-up. Each pass creates, tests and extracts each archive. Every extraction must match the relative file paths and SHA-256 hashes of the inputs. The test commands provide different checks. For bsdtar the script reads all file contents to the null device. HatchZip omits the parent folder, so the verification adjusts paths. Other header and metadata differences can affect sizes.

The six-tool trial used a development CLI with the updated default writer before the optional partial matching feature was added. Its QFold sizes match the final folder results above. Some compilation overlapped the six-tool comparison. We reran the focused benchmarks with the finished release build after compilation. All measurements are local to this Windows machine. Both Silesia and Canterbury informed tuning.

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

Use Python 3.10+ and a release build. Replace paths as needed. Omit external flags for the built-in writers. Repeat with `canterbury` for the second corpus. For the previous CLI, build tag `v0.1.0` separately. Download [large.tar.gz](https://corpus.canterbury.ac.nz/resources/large.tar.gz) for the Large Corpus. The extended script validates its SHA-256 digest. Omit `--large` to run only the four synthetic inputs.

```sh
cargo build --release --workspace --locked
python scripts/corpus_benchmark.py target/release/quarkfold artifacts/silesia --previous /path/to/0.1.0/quarkfold --runs 9 > silesia.csv
python scripts/corpus_table.py --combined silesia.csv
python scripts/corpus_table.py silesia.csv
python scripts/format_benchmark.py target/release/quarkfold artifacts/silesia --seven /path/to/7za --rar /path/to/rar --hatchzip /path/to/hatchzip --bsdtar /path/to/bsdtar --python-zip --runs 3 > apps.csv
python scripts/format_table.py apps.csv --detailed
python scripts/extended_benchmark.py run target/release/quarkfold --previous /path/to/0.1.0/quarkfold --large /path/to/large.tar.gz --runs 10 > extended.csv
python scripts/extended_benchmark.py render extended.csv
python scripts/qf_benchmark.py target/release/quarkfold
cargo run --release --locked -p quarkfold-engine --example small_files -- artifacts/canterbury/* artifacts/rust-source/*
```

The last command uses shell wildcard expansion. In PowerShell, pass the list of file paths from `Get-ChildItem -File` to the example executable.
