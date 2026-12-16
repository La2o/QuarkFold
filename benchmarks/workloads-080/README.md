# Source, ZIP, small files and Parquet

[Results](RESULTS.md) · [Input and tool hashes](manifest.json) · [240 verified trials](trials.csv) · [Runner](../../scripts/workload_trials.py)

These four Windows tests use the [published 0.8.0 CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.8.0). They stay separate from the [original four-corpus comparison](../efficiency/README.md), which used 0.7.0. Three inputs share a SQLite release, and one repeats the exact source bytes inside a ZIP. Combining them would overweight one project.

## What changed with the input?

| Workload | Highest positive savings rate | Smallest archive | Quickest complete extraction |
| --- | --- | --- | --- |
| SQLite C | QFold · 298.25 MiB/s | Built-in 7z · 1,678,989 bytes | TAR · 10.39 ms |
| SQLite ZIP | Every archive grew | ZIP · 2,379,685 bytes | ZIP · 9.04 ms |
| 1,021 scripts | QFold · 77.98 MiB/s | 7-Zip · 704,301 bytes | QFold · 294.39 ms |
| Taxi Parquet | TAR + Zstd · 3.50 MiB/s | 7-Zip · 48,840,767 bytes | TAR · 29.20 ms |

On the scripts, QFold restored the whole directory about 15% faster than standalone 7-Zip and took about 30% more space. On Parquet, QFold saved only 0.31% and used 47.96 MiB of peak memory to extract. TAR + Zstd saved 0.33% and used 7.66 MiB to extract. For the ZIP, keeping the existing file was smaller than every second archive.

## Inputs

Download these three files into `artifacts/workloads` without renaming them. The runner checks each SHA-256 before preparing the four jobs. No source data is included in this repository.

| Job | How to obtain it | Input bytes |
| --- | --- | ---: |
| SQLite C | Take only `sqlite3.c` from the [SQLite 3.49.1 amalgamation](https://www.sqlite.org/2025/sqlite-amalgamation-3490100.zip). | 9,232,683 |
| SQLite ZIP | Store that same file as the only member of `sqlite3.zip` using Deflate level 6. The runner fixes the timestamp and permissions, then compares the decoded member with the source. | 2,379,565 |
| Small files | From the [SQLite 3.49.1 source](https://www.sqlite.org/2025/sqlite-src-3490100.zip), include all 1,021 direct `test/*.test` files of at most 16 KiB. Preserve their original names under `tests/`. | 4,820,217 |
| NYC taxi | Use the complete [January 2024 Yellow Taxi Parquet](https://d37ci6vzurychx.cloudfront.net/trip-data/yellow_tripdata_2024-01.parquet) from [NYC TLC](https://www.nyc.gov/site/tlc/about/tlc-trip-record-data.page). | 49,961,641 |

The [manifest](manifest.json) distinguishes a direct file SHA-256 from the path-aware input hash used in the CSV. The latter hashes each relative UTF-8 path including the input name, a zero byte, and the binary SHA-256 of that file, in sorted Windows path order. The runner checks the input identity again after all trials for that workload. ZIP generation used Python 3.12.10 and zlib 1.3.1. Compare hashes before comparing different machines.

## Measurement

- Windows x64, Ryzen 7 9800X3D, 16 December 2026. All 13 QuarkFold writers used Balanced with eight requested threads. Standalone 7-Zip 26.06 used level 5 and RAR 7.23 used level 3 with configuration disabled. Both requested eight threads. Actual parallelism varies by format. These measurements cover complete archive jobs.
- Each job creates an archive, tests it and extracts it to a fresh directory. The [trial harness](../../scripts/archive_trials.py) compares every restored file path and byte outside the timed portion. Elapsed times include process startup and filesystem I/O. Peaks are process working sets measured independently for each operation.
- The runner shuffles the 15 methods using a fixed seed per workload. It records a warmup as run 0 and rotates the order by five places for each measured round. Each figure is a separate median across runs 1–3. The range shows the lowest and highest measured rate. Caches were warm. Android development and emulator checks overlapped portions of the sweep, so small timing differences need independent replication.
- **Saved MiB/s** equals (input bytes − complete archive bytes) divided by 1,048,576 and creation seconds. When every method expands the input, compare packed bytes. A slow writer can bring a negative rate closer to zero.

## Reproduce

In PowerShell from the repository root, point the executable arguments to local copies. Use a new output directory for each run. This command requires 64-bit Windows Python for peak working sets.

```powershell
python -B scripts/workload_trials.py --data artifacts/workloads --output artifacts/workloads/repeat --cli .\quarkfold.exe --7za .\7za.exe --rar .\Rar.exe
```

To regenerate and check the published tables from the committed CSV and manifest on any platform, run the following commands.

```sh
python -B benchmarks/workloads-080/render.py
python -B benchmarks/workloads-080/test_workloads.py
```
