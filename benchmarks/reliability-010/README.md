# Silesia full extraction on one thread

[Raw trials](solid.csv) · [Runner](../v7-parallel/solid.py) · [Earlier 0.9.0 run](../v7-parallel/README.md#one-thread-one-archive-with-all-12-files)

Windows 11 Pro x64 on an AMD Ryzen 7 9800X3D. The QuarkFold release-mode CLI from the 0.10.0 development tree and 7-Zip 26.06 x64 each archived the same 12 Silesia files in a single directory (211,938,580 bytes). Creation and extraction requested one thread. The two 7-Zip archives used `-mx=9 -ms=on -mmt=1`. The runner checked the reported codec and block count. QFold used `--preset small --threads 1`.

| Archiver and setting | Archive bytes | Extract MiB/s ↑ | Time | Peak working set |
| --- | ---: | ---: | ---: | ---: |
| QuarkFold 0.10.0 dev · v6 Small | ✅ 46,514,373 | 47.41 | 4.263 s | ✅ 24.49 MiB |
| 7-Zip 26.06 · LZMA2 | 48,686,799 | ✅ 184.04 | ✅ 1.098 s | 210.47 MiB |
| 7-Zip 26.06 · PPMd | 48,056,247 | 12.39 | 16.314 s | 264.36 MiB |

Small produced the smallest archive here. LZMA2 extracted 3.88 times as fast. Both 7-Zip runs used level 9 and one solid block. The presets use different memory budgets. Results depend on the workload and machine.

Time includes process startup, decoding and writing the complete directory to a fresh location. The runner checks all relative file paths and compares contents byte for byte outside the timer. All 12 restores passed. Round zero warms up each method. The next three rounds rotate the order so every method goes first, second and last. Throughput is original MiB divided by median elapsed seconds. Memory is the median of the Windows process peak working sets during extraction. These are warm-cache measurements on one computer. They say nothing about relative creation times.

## Reproduce

Place the [uncompressed Silesia files](../../BENCHMARKS.md#public-data) under `artifacts/silesia` and 7-Zip's standalone `7za.exe` in `artifacts/x64`. Use 64-bit Python, a fresh working directory and a new output CSV. Run from the repository root.

```powershell
cargo build --release --locked -p quarkfold
python -B benchmarks/v7-parallel/solid.py --source artifacts/silesia --work artifacts/silesia-010 --cli target/release/quarkfold.exe --seven artifacts/x64/7za.exe --csv artifacts/silesia-010.csv
```

## Hosted compatibility and performance

The [regression workflow](https://github.com/La2o/QuarkFold/actions/runs/49730583504) compared QuarkFold 0.3.0 v5 with [0.10.0 development](https://github.com/La2o/QuarkFold/commit/3e78ec7ee59be66078b4272c04995e0b9c794126) v6. Both used Balanced and requested three threads. Compare each pair on the same host. These runs use a different preset and thread count from the one-thread Small test above.

Each cell shows **v5 → v6**. Silesia is the public corpus. The other five workloads are synthetic. The [runner](../../scripts/v5_regression.py) rotates five configurations over five passes, with no separate warmup. The tables show median archive size and throughput based on median time including startup and disk I/O. Raw CSVs also include v6 Thorough, a 64 MiB memory target and TAR + Zstandard. No peak memory figures were collected on these hosts.

### Ubuntu

[All 150 verified restores](ubuntu.csv) · The current reader also restored a v5 archive for each input.

| Workload | Archive bytes | Create MiB/s | Extract MiB/s |
| --- | ---: | ---: | ---: |
| silesia | 63,591,094 → 62,961,381 | 256.10 → 431.57 | 1,516.87 → 1,657.41 |
| versions | 11,249,053 → 10,734,354 | 566.46 → 854.01 | 1,436.77 → 1,168.07 |
| shifted | 1,213,262 → 1,148,462 | 560.69 → 534.84 | 1,015.32 → 1,111.35 |
| duplicate_zips | 3,147,036 → 3,147,036 | 536.81 → 507.77 | 1,330.20 → 1,397.05 |
| noise | 8,388,896 → 8,388,896 | 524.60 → 524.71 | 798.50 → 869.72 |
| telemetry | 734,149 → 715,300 | 202.36 → 371.15 | 440.09 → 434.84 |

### Intel macOS

[All 150 verified restores](intel.csv) · The current reader also restored a v5 archive for each input.

| Workload | Archive bytes | Create MiB/s | Extract MiB/s |
| --- | ---: | ---: | ---: |
| silesia | 63,591,098 → 62,961,385 | 98.70 → 338.06 | 839.66 → 766.12 |
| versions | 11,249,053 → 10,734,354 | 162.77 → 680.78 | 714.12 → 620.61 |
| shifted | 1,213,262 → 1,148,462 | 165.11 → 175.18 | 362.07 → 416.46 |
| duplicate_zips | 3,147,036 → 3,147,036 | 134.85 → 132.12 | 481.82 → 440.54 |
| noise | 8,388,896 → 8,388,896 | 339.69 → 343.71 | 341.46 → 399.77 |
| telemetry | 734,149 → 715,300 | 164.28 → 226.01 | 230.32 → 229.94 |

### Where v6 still trails v5

The synthetic project snapshots shrank on both hosts. Median extraction rose from 25.84 to 31.79 ms on Ubuntu and from 52.00 to 59.83 ms on Intel macOS. Silesia extraction fell from 133.25 to 121.95 ms on Ubuntu and rose from 240.72 to 263.82 ms on Intel macOS. Both hosts produced smaller Silesia archives with v6 and completed creation faster.

The two CLI versions differ in more than the archive format. These figures cover the complete programs. Short trials on shared runners can vary. Repeat on dedicated hardware before changing defaults.
