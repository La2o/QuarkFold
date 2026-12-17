# V6 with a 1 GiB limit

[Timings and memory](RESULTS.md) · [Raw trials](trials.csv) · [Earlier 10 GiB trials on NTFS](../memory/README.md)

The 975-file sample shrank from 1,071,728,924 to 608,452,326 bytes (43.23% saved). Both builds produced identical archives in all 20 cases and both repeats. All 244 full restores matched the originals, including warmups.

| Selected cases | Restore before | Restore after | Time change | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| Mixed | 12.806 s | 12.963 s | +1.23% | 2/4 |
| CSV | 1,156.73 ms | 1,084.81 ms | −6.22% | 4/4 |
| NumPy | 944.49 ms | 910.24 ms | −3.63% | 4/4 |
| PDF | 2,411.41 ms | 2,332.52 ms | −3.27% | 4/4 |
| Office | 1,268.66 ms | 1,232.78 ms | −2.83% | 3/4 |
| Parquet | 1,117.31 ms | 1,166.62 ms | +4.41% | 2/4 |
| Video | 1,070.31 ms | 1,157.38 ms | +8.14% | 0/4 |

The mixed result was inconclusive. Median peak working set during mixed restoration was 73.48 → 73.40 MiB. CSV used 0.69 MiB more. Parquet and video were the two largest slowdowns. They did not repeat in ten fresh pairs each, with time changes of −1.96% (9/10) and −0.43% (6/10) respectively. More testing on native Windows storage is needed before closing the earlier table regression.

## What the clocks measure

- **RAM verification** runs the revised engine directly. Load the plain archive once, then start each timer with a fresh reader over those bytes. This includes the index, decoding, checksums and reference checks. It excludes disk access, process startup, output files, file copies and timestamps. Frame throughput uses the sum of decoded frame lengths. Repeated content can make that sum smaller than the restored folder.
- **CLI test** starts the Windows executable and reads the archive through the WSL share. Both readers check the same archive and produce no extracted files.
- **Restore** starts the Windows executable and extracts the entire archive to a fresh directory on that share, including copies, metadata and publication. Throughput uses logical input bytes. After stopping the timer we compare every path, type and file byte with the source. Separate engine tests check timestamps, download marks and rollback.

These operations overlap work differently. Subtracting their medians cannot isolate pure write latency. The Windows-to-Linux bridge adds significant overhead even when both datasets are in RAM. Use this panel to compare readers on that path and to separate decoding from storage. It does not measure native NTFS speed, sustained large-file performance or SSD endurance.

## Setup

On a Ryzen 7 9800X3D running Windows, we used native release CLIs built with Rust 1.100.1, Balanced v6 and eight requested threads. The baseline was 7e9c383. The revision lets the reader share small-file writes with up to three workers and schedules directory timestamps concurrently from 32 directories. The format, compression settings and encoder stayed the same. Mixed trees with more directories than files continue to stream file data, so the mixed run is a control for those small-file changes.

We placed the sample, archives and extracted trees on an Ubuntu 24.04 WSL tmpfs. The harness still writes its small CSV. Toolchains, builds, logging and OS paging can cause physical writes. To minimize writes use a memory-backed workspace with adequate free RAM. The runner does **not** check the backing device. Full restores are off by default. The 1 GiB limit applies to input size, not cumulative traffic.

The private panel contains whole local files across 14 categories, with relative directory trees retained and per-category size and file-count limits. Five single-file Silesia controls fill part of the remaining budget. The mixed folder includes those controls. Avoid adding the group totals to the mixed result. This is a regression sample, with no claim that the mix represents every computer. No private paths, input files or content hashes are published.

For each case the runner creates an archive with each build, requires SHA-256 equality, and reads the fixed baseline archive thereafter. Creation is untimed. Each CLI phase has one warmup per build followed by four measured pairs with alternating order. The engine test has one warmup and eight measured runs. Round zero is excluded from all medians. Peak memory is the median of each CLI process's peak working set during restore. It excludes the WSL VM, the file cache outside the process and the separate in-memory verifier.

## Repeat with your own sample

Use Python 3.11+ and a folder containing ordinary files without links. For `--groups`, put files inside top-level category folders. Keep scratch space and the CSV outside the input. Provide two release CLIs and the engine test executable built from the revised source. Omit `--memory-test` to run only the CLI comparison. A new CSV path is required on each invocation.

```powershell
cargo build --locked --release -p quarkfold
cargo test --locked --release -p quarkfold-engine --lib --no-run
# Set $old, $sample, $ram and $engineTest to the paths described above.
python -B benchmarks/v6-real/low_write.py --before $old --after target/release/quarkfold.exe --source $sample --work $ram --memory-test $engineTest --groups --verify-pairs 4 --restore-pairs 4 --csv trials.csv
python -B benchmarks/v6-real/low_write_report.py trials.csv
```

To regenerate the table from this directory, run

```text
python -B ../low_write_report.py trials.csv --labels Archives Binaries CSV Images Manuals Notes NumPy Office PDF Packages Parquet Python Silesia-dickens Silesia-ooffice Silesia-osdb Silesia-reymont Silesia-xml Source Video
```
