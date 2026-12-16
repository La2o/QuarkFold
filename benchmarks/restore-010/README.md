# V6 Balanced extraction on Windows

[Raw trials](windows.csv) · [Reproduce](compare.py) · [Previous comparison with v5](../reliability-010/README.md#hosted-compatibility-and-performance)

This comparison isolates the reader change. Both builds wrote **identical archives** for all six workloads. The original [0.10.0 development reader](https://github.com/La2o/QuarkFold/commit/5c3744e5001d089b64570c8eadb82919618bb) and the revised reader used the same archive for each pair. The table shows medians **before → after**. All 144 restores, including warmups, passed path and byte comparisons.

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

A [second run](repeat.csv) used the same archive hash and 24 measured pairs after one warmup pair. Extraction rose from 69.25 to 70.07 ms (1.2% slower). Verification rose from 52.11 to 53.14 ms. Median peak extraction memory was 31.49 and 31.48 MiB respectively. All 50 additional restores matched. The archive has 68 frames and no patches, so this workload does not exercise the new parallel reconstruction path. The observed slowdown remains open.

## Reproduce

Windows 11 Pro x64, Ryzen 7 9800X3D, release CLI builds. Use 64-bit Python and place the 12 [Silesia files](../../BENCHMARKS.md#public-data) in `artifacts/silesia`. Five synthetic inputs are generated locally. Save the original CLI as `before.exe` before rebuilding with the revised code.

```powershell
cargo build --release --locked -p quarkfold
python -B benchmarks/restore-010/compare.py --before before.exe --after target/release/quarkfold.exe --silesia artifacts/silesia --csv artifacts/reader-comparison.csv
```

Use `--repeat-silesia` with a fresh CSV path to repeat only that workload with 24 measured pairs.

Each writer creates a Balanced archive using three threads. Only verification and extraction are timed. After one warmup per reader, each pair runs eight times in alternating order. The timers include process startup and, for extraction, writing to a fresh folder. The runner compares paths and every file byte outside the timer. Throughput divides original MiB by the median elapsed seconds. Peak memory is the median of Windows peak working sets for extraction. These are warm-cache measurements.
