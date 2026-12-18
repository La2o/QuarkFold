# QFold v6 competition

Windows 11, AMD Ryzen 7 9800X3D, eight requested threads. The tools can use fewer threads. The Windows CLI baseline has the same engine and CLI sources as 0.11.1 (`f8ff283`). The shared-buffer build is `7a3c986`. The final build `bb781c7` also changes how Small handles revisions with one long shared region. No decoder or format changes.

## Size at high compression

Final build, one creation per method and dataset, complete archives in bytes. ✅ marks the smallest. Every archive passed its integrity check and extraction matched every file byte for byte. The first four inputs are public corpora. The last three are generated. The shifted workload specifically favors cross-file reuse. For random data, container overhead can decide the outcome.

| Input | QFold Small | 7-Zip LZMA2 | 7-Zip PPMd | RAR Best | TAR.XZ Small |
|---|---:|---:|---:|---:|---:|
| Canterbury | ✅ 416,851 | 483,673 | 571,501 | 510,802 | 485,152 |
| Calgary | ✅ 758,125 | 853,151 | 786,027 | 954,468 | 853,148 |
| Large Corpus | ✅ 2,295,645 | 2,556,416 | 2,324,910 | 2,778,416 | 2,555,412 |
| Silesia | ✅ 46,085,463 | 48,688,206 | 48,056,247 | 53,136,998 | 48,917,996 |
| Sensor CSV | ✅ 524,145 | 582,750 | 1,375,816 | 1,102,916 | 581,476 |
| Shifted revisions | ✅ 1,081,935 | 1,083,697 | 5,416,434 | 8,422,462 | 1,084,356 |
| Random bytes | ✅ 8,388,785 | 8,389,307 | 8,540,697 | 8,388,820 | 8,390,808 |

QFold Small produced the smallest archive on **7 of 7** inputs under these settings. Its advantage on shifted revisions was just 1,762 bytes. The random input expanded with every method. For a counterexample on speed, see the [earlier one-thread Silesia test](../reliability-010/README.md), where 7-Zip LZMA2 restored much faster.

[Raw sizes and input hashes](sizes.csv). 7-Zip 26.06 at `-mx=9` with the default method or explicit `-m0=PPMd`, RAR 7.23 at `-m5`, and QuarkFold Small for QFold and TAR.XZ. This is a size check only. Scratch files were on a RAM filesystem across the Windows–WSL boundary. Silesia was run separately with the same commands and settings. The public trials use the same contents across tools within each run. Metadata differences between runs can affect the last few bytes.

## Mixed backup

In Ubuntu 24.04 on WSL 2, Balanced reduced median creation time by **7.0%** and peak resident memory during creation by **18.0%**. It was faster to create in six of six measured pairs. Full extraction was effectively tied. The decoder did not change.

| Balanced | Create ms | Create MiB/s | Peak MiB | Restore ms | Restore MiB/s | Restore peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| 0.11.1 engine | 610.71 | 1,618.65 | 240.70 | 483.86 | 2,043.02 | 99.26 |
| Revised v6 | 567.94 | 1,740.55 | 197.46 | 482.66 | 2,048.08 | 95.46 |

The frozen private sample held 936 files in 1,327 directories (1,036,544,307 bytes). It included tables, arrays, documents, images, video, program binaries, source, packages and archives. Each of the 14 runs, including warmups, produced the same 597,918,586-byte archive and restored every file byte for byte. Input, output and working files were in RAM. These are warm-cache CPU and filesystem measurements. Actual drive throughput can limit the result.

[Raw Linux runs](native.csv) · [Runner](../v6-real/run.py). Both builds used the Linux release profile, eight requested threads and GNU time for peak RSS. Reproduce with `QFOLD_GNU_TIME=1 python3 -B benchmarks/v6-real/run.py --before "$old" --after "$new" --source "$sample" --work "$ram" --rounds 6 --csv native.csv`. The private sample is excluded. A separate Windows run across the WSL boundary stopped after one verified warmup pair because transfer overhead dominated. Those two archives also matched each other. No Windows mixed-backup timing claim is made.

## Windows timing comparison

[Raw trials](quick.csv) include warmups (round 0). One warmup and three measured trials per method in rotating order, one fresh process per phase, 128 complete round trips. The timed comparison used the shared-buffer build **before** Small gained longer matches. The revised Small result appears in the separate size and paired studies. Times include launch, file I/O and process exit. Test checks integrity. Restore extracts to a fresh directory. Byte comparisons follow timing. Peak working sets are process high-water marks. Saved MiB/s divides the difference between input and archive bytes by creation time.

Use the medians below as a screen. The short jobs are sensitive to startup and background load. Treat timing gaps below 5% as inconclusive. All timings are specific to this PC.

### Canterbury

| Tool | Bytes | Create ms | Test ms | Restore ms | Peak create MiB | Peak restore MiB | Saved MiB/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0.11.1 Balanced | 630,019 | 11.74 | 9.29 | 9.20 | 30.11 | 9.30 | 177.09 |
| v6 Balanced | 630,019 | 12.34 | 9.07 | 9.40 | 30.05 | 9.25 | 168.52 |
| v6 Small | 416,848 | 359.25 | 42.26 | 39.67 | 25.45 | 19.17 | 6.35 |
| TAR.Zst | 632,879 | 14.15 | 10.31 | 11.98 | 8.71 | 7.42 | 146.83 |
| TAR.LZ4 | 1,234,343 | 11.18 | 9.61 | 9.61 | 5.91 | 5.57 | 134.53 |
| 7-Zip 5 | 485,804 | 217.72 | 25.65 | 25.98 | 46.16 | 10.64 | 10.18 |
| 7-Zip PPMd 5 | 527,761 | 113.09 | 123.91 | 124.72 | 21.49 | 20.55 | 19.25 |
| RAR 3 | 514,484 | 57.30 | 38.73 | 40.62 | 47.92 | 22.61 | 38.22 |

### Calgary

| Tool | Bytes | Create ms | Test ms | Restore ms | Peak create MiB | Peak restore MiB | Saved MiB/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0.11.1 Balanced | 1,045,720 | 13.45 | 9.43 | 12.24 | 31.43 | 10.09 | 156.38 |
| v6 Balanced | 1,045,720 | 14.42 | 9.40 | 11.44 | 31.67 | 10.09 | 145.92 |
| v6 Small | 758,125 | 407.33 | 61.75 | 64.53 | 24.35 | 27.08 | 5.84 |
| TAR.Zst | 1,052,634 | 17.45 | 10.78 | 12.97 | 8.79 | 7.42 | 120.19 |
| TAR.LZ4 | 1,698,677 | 12.61 | 9.63 | 11.68 | 5.98 | 5.58 | 117.47 |
| 7-Zip 5 | 855,772 | 226.94 | 31.50 | 32.72 | 49.97 | 11.47 | 10.07 |
| 7-Zip PPMd 5 | 792,784 | 154.40 | 170.72 | 172.93 | 25.29 | 24.36 | 15.19 |
| RAR 3 | 957,896 | 66.02 | 42.45 | 45.24 | 47.69 | 22.81 | 33.13 |

### Sensor CSV

| Tool | Bytes | Create ms | Test ms | Restore ms | Peak create MiB | Peak restore MiB | Saved MiB/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0.11.1 Balanced | 715,300 | 10.61 | 10.80 | 9.23 | 15.30 | 14.26 | 493.06 |
| v6 Balanced | 715,300 | 10.58 | 10.71 | 9.16 | 15.75 | 14.58 | 494.27 |
| v6 Small | 524,145 | 1,115.55 | 17.39 | 14.73 | 47.47 | 12.38 | 4.85 |
| TAR.Zst | 1,038,953 | 18.66 | 13.62 | 12.90 | 8.67 | 7.45 | 263.80 |
| TAR.LZ4 | 2,732,875 | 16.32 | 10.29 | 9.34 | 5.84 | 5.52 | 202.64 |
| 7-Zip 5 | 582,764 | 560.95 | 32.35 | 29.34 | 83.27 | 13.98 | 9.55 |
| 7-Zip PPMd 5 | 1,078,290 | 95.31 | 103.46 | 102.73 | 22.68 | 21.75 | 51.25 |
| RAR 3 | 1,164,695 | 110.74 | 43.92 | 42.02 | 135.67 | 29.85 | 43.36 |

### Shifted revisions

| Tool | Bytes | Create ms | Test ms | Restore ms | Peak create MiB | Peak restore MiB | Saved MiB/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0.11.1 Balanced | 1,148,462 | 11.68 | 8.50 | 12.24 | 11.40 | 7.39 | 593.78 |
| v6 Balanced | 1,148,462 | 14.43 | 8.58 | 12.71 | 9.69 | 7.36 | 480.71 |
| v6 Small | 1,997,325 | 11.37 | 9.13 | 12.86 | 9.16 | 7.79 | 538.78 |
| TAR.Zst | 3,221,441 | 11.41 | 9.34 | 10.51 | 18.92 | 7.40 | 434.64 |
| TAR.LZ4 | 8,426,340 | 10.88 | 9.05 | 10.41 | 5.70 | 5.43 | -0.44 |
| 7-Zip 5 | 1,083,697 | 85.07 | 19.33 | 17.85 | 118.34 | 16.57 | 82.26 |
| 7-Zip PPMd 5 | 7,572,035 | 1,122.83 | 1,333.52 | 1,342.11 | 25.47 | 24.54 | 0.72 |
| RAR 3 | 8,422,446 | 107.16 | 41.61 | 39.30 | 72.17 | 19.71 | -0.01 |

Balanced saved more MiB per second than all tested external methods on Canterbury, Calgary, telemetry and shifted revisions. The older writer scored higher on three of the four. The creation recheck below found much smaller differences. LZ4 used less memory and often created archives faster. Small took substantially longer on the two public corpora than either 7-Zip setting.

## Creation recheck

[Ten alternating pairs](recheck.csv) after one warmup pair on the final build. Each pair used the same unchanged input. The installed 0.11.1 reader restored all five candidate warmups byte for byte. Subsequent runs had to match their respective archive hashes. Balanced also had to match the baseline across builds. This recheck measures creation only.

| Input and preset | Before bytes | After bytes | Create ms before → after | Peak MiB before → after | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Canterbury · Balanced | 630,019 | 630,019 | 10.50 → 10.68 | 30.11 → 30.17 | 4/10 |
| Calgary · Balanced | 1,045,720 | 1,045,720 | 12.02 → 12.21 | 31.48 → 31.46 | 5/10 |
| Sensor CSV · Balanced | 715,300 | 715,300 | 9.58 → 9.52 | 15.51 → 15.66 | 4/10 |
| Shifted revisions · Balanced | 1,148,462 | 1,148,462 | 9.96 → 9.90 | 11.41 → 9.58 | 8/10 |
| Shifted revisions · Small | 1,997,325 | 1,081,935 | 9.89 → 12.47 | 9.12 → 9.87 | 0/10 |

## Writer in isolation

[Ten alternating pairs](writer.csv) per thread count after a warmup pair. Each fresh Windows test process encoded an already compressed Silesia TAR.Zst file (66,217,133 bytes, SHA-256 `e8e40045118da6f8379e516ca8b1a60fd0ebb08976aff4cbf773bd2db32b7b22`). Only encoding into memory was timed. Peak working set includes the input, output and harness. Every recorded stream matched the baseline digest. The test excludes file discovery, disk writes, final archive indexing and extraction.

| Threads | Baseline ms | Shared ms | Time saved | Median peak MiB before → after |
|---:|---:|---:|---:|---:|
| 1 | 53.35 | 46.71 | 12.4% | 153.64 → 150.48 |
| 8 | 23.07 | 15.96 | 30.8% | 175.11 → 173.97 |

## Reproduction

Build each revision with `cargo build --release --locked -p quarkfold` and keep distinct CLI paths. Use a data directory containing the extracted Canterbury corpus under `canterbury/`, the original `calgary.tar.gz`, `extended/large.tar.gz` and the extracted `silesia/` directory. The [corpus guide](../../BENCHMARKS.md) describes the public data. Use the same filenames, timestamps and folder structure for both writers. Set `$ram` to an existing RAM scratch directory. Windows examples from the repository root follow.

```powershell
python -B scripts/space_saved.py --cli $shared --compare-v6 $baseline --7za $seven --rar $rar --data $data > quick.csv
python -B scripts/space_saved.py --cli $final --size-check --7za $seven --rar $rar --data $data --scratch $ram > sizes.csv
```

For the writer-only trial use the same precompressed input for both builds. Commit `3579dbc` adds only the harness to the baseline engine. Compare its test executable with `7a3c986`. Build using `cargo test --release --locked -p quarkfold-engine --lib --no-run`. Set `QFOLD_PROFILE_INPUT` to an absolute path and `QFOLD_PROFILE_THREADS` to 1 or 8, then invoke each test binary with `--ignored profile_v6_writer --nocapture`. Alternate order and compare the reported hashes. Different TAR metadata and Zstandard versions can change the input hash.
