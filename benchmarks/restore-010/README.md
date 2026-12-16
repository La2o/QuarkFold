# V6 Balanced extraction on Windows and Ubuntu

[Raw trials](windows.csv) · [Reproduce](compare.py) · [Previous comparison with v5](../reliability-010/README.md#hosted-compatibility-and-performance)

This comparison isolates the reader change. Both builds wrote **identical archives** for all six workloads. The original [0.10.0 development reader](https://github.com/La2o/QuarkFold/commit/5c3744e5001d089b64570c8eadb82919618bb) and the [revised reader](https://github.com/La2o/QuarkFold/commit/fb0ebf6744ffe7bfd0633fb92a1f22a033505ac2) used the same archive for each pair. The table shows medians **before → after**. All 388 restores across the two systems and both Silesia repeats passed path and byte comparisons.

## Windows 11

| Input | Threads | Archive bytes | Verify ms | Extract ms | Extract MiB/s | Peak MiB on extract |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| versions | 1 | 10,734,354 | 10.39 → 10.35 | 20.15 → 20.18 | 1,842.48 → 1,840.28 | 24.73 → 24.65 |
| versions | 3 | 10,734,354 | 11.53 → 9.33 | 21.47 → 17.85 | 1,729.37 → 2,079.88 | 32.07 → 26.11 |
| versions | 8 | 10,734,354 | 13.00 → 9.32 | 22.48 → 17.84 | 1,651.37 → 2,081.62 | 32.24 → 26.24 |
| shifted | 3 | 1,148,462 | 4.96 → 4.90 | 12.94 → 12.88 | 620.80 → 623.67 | 7.49 → 7.49 |
| noise | 3 | 8,388,896 | 6.27 → 6.31 | 9.12 → 9.07 | 877.40 → 881.81 | 13.45 → 13.46 |
| telemetry | 3 | 715,300 | 8.93 → 9.08 | 10.59 → 10.66 | 558.60 → 554.78 | 11.54 → 11.42 |
| duplicate_zips | 3 | 3,147,036 | 5.29 → 5.33 | 16.27 → 16.08 | 737.58 → 746.43 | 8.53 → 8.54 |
| silesia | 3 | 62,961,387 | 52.58 → 53.44 | 68.40 → 70.15 | 2,955.13 → 2,881.30 | 31.41 → 31.39 |

## What changed

The four synthetic ZIP snapshots share a 9 MiB asset with different edits. Their v6 archive contains four raw frames and fifteen patches. Previously the main thread rebuilt each patch in order. The new reader identifies every copy and dictionary source, then dispatches patches that already have validated sources. It still emits frames in order after checking their CRCs. It releases unreachable history earlier and limits how far it reads ahead on patches.

At three threads the snapshots took 16.9% less time to extract and the median peak working set fell by 5.96 MiB. The one-thread result barely moved. This test exercises repeated content. It does not establish an improvement for single streams or for the Small preset.

The Silesia median rose by 2.6% and the telemetry median rose by 0.7%. The other three controls changed by less than 1.2%. Small differences in short runs can reflect background activity. The earlier hosted comparison used v5 as its baseline, so its percentages are separate.

### Longer Silesia repeat

A [second run](repeat.csv) used the same archive hash and 24 measured pairs after one warmup pair. Extraction rose from 69.25 to 70.07 ms (1.2% slower). Verification rose from 52.11 to 53.14 ms. Median peak extraction memory was 31.49 and 31.48 MiB respectively. All 50 additional restores matched. The archive has 68 frames and no patches, so this workload does not exercise the new parallel reconstruction path. See the [follow-up measurements](../decode-010/README.md) for the next reader and the repeat against the original build.

## Ubuntu 24.04 in WSL 2

[Raw trials](ubuntu.csv) · [Silesia repeat](ubuntu-repeat.csv)

The same computer ran the Linux binaries with the source data and output on the WSL ext4 filesystem. The runner collects peak working set on Windows only. Compare each row within its platform. Separate target directories kept the Cargo builds independent.

| Input | Threads | Archive bytes | Verify ms | Extract ms | Extract MiB/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| versions | 1 | 10,734,354 | 11.92 → 11.92 | 19.16 → 18.96 | 1,937.56 → 1,958.67 |
| versions | 3 | 10,734,354 | 15.69 → 10.21 | 22.88 → 15.67 | 1,622.49 → 2,369.64 |
| versions | 8 | 10,734,354 | 19.90 → 10.79 | 27.65 → 16.03 | 1,342.80 → 2,316.76 |
| shifted | 3 | 1,148,462 | 2.53 → 2.47 | 5.88 → 5.90 | 1,364.97 → 1,361.74 |
| noise | 3 | 8,388,896 | 5.49 → 5.44 | 7.50 → 7.43 | 1,066.73 → 1,076.85 |
| telemetry | 3 | 715,300 | 6.91 → 6.90 | 8.00 → 7.94 | 739.19 → 744.44 |
| duplicate_zips | 3 | 3,147,036 | 3.04 → 2.99 | 8.30 → 8.09 | 1,446.25 → 1,483.16 |
| silesia | 3 | 62,961,387 | 48.15 → 47.87 | 59.51 → 60.09 | 3,396.54 → 3,363.89 |

The three-thread snapshot restore took 31.5% less time with the updated reader. At eight threads it took 42.0% less time. The one-thread measurement changed by about 1%. Silesia extraction rose from 59.51 to 60.09 ms in the first run and from 59.40 to 59.70 ms in the 24-pair repeat.

## Hosted v5 comparison

The [Ubuntu and Intel Mac regression run](https://github.com/La2o/QuarkFold/actions/runs/49795989503) compared **0.3.0 v5 → 0.10.0 development v6** on each host with three threads, Balanced. These rows compare two application versions. They do not isolate the reader change. The [runner](../../scripts/v5_regression.py) rotates five configurations over five passes without a separate warmup. All 300 measured restores and twelve additional v5 compatibility restores matched. The raw files include all five configurations.

[Ubuntu trials](hosted-ubuntu.csv) · [Intel Mac trials](hosted-intel.csv) · [Earlier v5 comparison](../reliability-010/README.md#hosted-compatibility-and-performance)

| Host | Input | Archive bytes | Extract ms | Extract MiB/s |
| --- | --- | ---: | ---: | ---: |
| Ubuntu | silesia | 63,591,097 → 62,961,384 | 142.74 → 126.18 | 1,416.01 → 1,601.80 |
| Ubuntu | versions | 11,249,053 → 10,734,354 | 26.87 → 21.45 | 1,382.11 → 1,731.06 |
| Ubuntu | shifted | 1,213,262 → 1,148,462 | 8.41 → 7.93 | 954.46 → 1,012.49 |
| Ubuntu | duplicate_zips | 3,147,036 → 3,147,036 | 9.42 → 9.08 | 1,274.27 → 1,321.81 |
| Ubuntu | noise | 8,388,896 → 8,388,896 | 10.58 → 9.84 | 756.33 → 813.15 |
| Ubuntu | telemetry | 734,149 → 715,300 | 13.70 → 13.71 | 431.54 → 431.12 |
| Intel Mac | silesia | 63,591,108 → 62,961,392 | 351.79 → 270.89 | 574.54 → 746.14 |
| Intel Mac | versions | 11,249,053 → 10,734,354 | 54.01 → 48.31 | 687.42 → 768.55 |
| Intel Mac | shifted | 1,213,262 → 1,148,462 | 20.12 → 20.22 | 399.20 → 397.11 |
| Intel Mac | duplicate_zips | 3,147,036 → 3,147,036 | 26.94 → 25.36 | 445.57 → 473.43 |
| Intel Mac | noise | 8,388,896 → 8,388,896 | 28.72 → 24.68 | 278.58 → 324.21 |
| Intel Mac | telemetry | 734,149 → 715,300 | 33.15 → 34.64 | 178.38 → 170.68 |

V6 restored the snapshots and Silesia faster than v5 on both hosts in this run. On the Intel Mac it was slower for shifted data and telemetry. Ubuntu telemetry was essentially tied. In the [earlier run](../reliability-010/README.md#hosted-compatibility-and-performance), Intel Mac Silesia took 240.72 ms with v5 and 263.82 ms with v6. The v5 timing changed considerably between runs, so the new ranking alone cannot establish a v6 Silesia speedup.

## Reproduce

Windows 11 Pro x64, Ryzen 7 9800X3D, release CLI builds. Use 64-bit Python and place the 12 [Silesia files](../../BENCHMARKS.md#public-data) in `artifacts/silesia`. Five synthetic inputs are generated locally. Save the original CLI as `before.exe` before rebuilding with the revised code.

```powershell
cargo build --release --locked -p quarkfold
python -B benchmarks/restore-010/compare.py --before before.exe --after target/release/quarkfold.exe --silesia artifacts/silesia --csv artifacts/reader-comparison.csv
```

Use `--repeat-silesia` with a fresh CSV path to repeat only that workload with 24 measured pairs.

Each writer creates a Balanced archive using three threads. Only verification and extraction are timed. After one warmup per reader, each pair runs eight times in alternating order. The timers include process startup and, for extraction, writing to a fresh folder. The runner compares paths and every file byte outside the timer. Throughput divides original MiB by the median elapsed seconds. Peak memory is the median of Windows peak working sets for extraction. These are warm-cache measurements.
