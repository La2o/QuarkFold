# Releasing v6 history during full extraction

[Raw trials](trials.csv) · [Harness](run.py) · [Recalculate medians](report.py) · [Reader](../../crates/engine/src/qf/decoder.rs)

## Why fewer buffers are necessary

A retained frame in QFold v6 can supply bytes to a patch in the next eight frames. The original reader holds the full eight-frame history even when it has already read the upcoming tags. On the [taxi Parquet input](../workloads-080/README.md) the archive has 24 frames and many are marked for retention.

Only a patch can reference an earlier frame. If the first *k* queued tags are independent, the next possible patch is at least *k + 1* frames ahead of the frame just consumed. Only the newest *8 − k* history slots can still be reached. The reader reuses storage from the older slots. It counts empty slots when measuring backward distances and keeps the entire window if the next tag is unknown. The writer, queue depth, CRC checks and archive layout are unchanged. Both series used the same development executable (SHA-256 `b164ca3469f4524e2c8eeca9768a3315b04bae148a96ee71b1364bec704fd238`).

A regression test covers the boundary at distance eight with an empty intervening slot, rejects a distance of nine and checks output with one, two, four and eight workers.

## Measurements

**With eight threads and automatic memory, the new reader reduced median peak working set on Parquet by 33.5% and on random bytes by 39.1%.** Both extractions took less time in each series. The smaller SQLite file saw little change with eight threads. Single-thread readers have no queued tags, so this change cannot release history early there.

Each table contains 144 measured full restores and 24 warmups on Windows x64, Ryzen 7 9800X3D. Every restore matched. Medians exclude warmups. ✅ marks the lower rounded median within each pair. These tests used the development history change together with the initial [PPMd allocation experiment](../ppmd-reuse/README.md). Balanced used no PPMd frames on these inputs. A later adjustment to very short PPMd streams does not apply here.

### Against the installed 0.8.0 release

| Input | Threads | Target MiB | 0.8.0 ms | New ms | 0.8.0 peak MiB | New peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| taxi | 8 | Auto | 28.63 | ✅ 27.36 | 47.93 | ✅ 31.89 |
| taxi | 8 | 64 | 28.62 | ✅ 27.85 | 41.90 | ✅ 29.88 |
| taxi | 1 | Auto | 32.00 | ✅ 30.69 | 25.48 | ✅ 25.47 |
| sqlite | 8 | Auto | 10.42 | ✅ 10.29 | 17.16 | 17.16 |
| sqlite | 8 | 64 | ✅ 9.86 | 9.93 | 15.87 | ✅ 15.86 |
| sqlite | 1 | Auto | ✅ 14.45 | 15.62 | 6.86 | 6.86 |
| noise | 8 | Auto | 46.96 | ✅ 42.82 | 53.80 | ✅ 32.75 |
| noise | 8 | 64 | 46.39 | ✅ 42.18 | 47.71 | ✅ 32.67 |
| noise | 1 | Auto | ✅ 42.60 | 42.62 | 32.40 | ✅ 32.39 |
| silesia | 8 | Auto | ✅ 78.72 | 79.35 | 51.56 | ✅ 49.31 |
| silesia | 8 | 64 | 74.20 | ✅ 72.68 | 42.53 | ✅ 42.15 |
| silesia | 1 | Auto | ✅ 188.87 | 210.26 | 16.54 | ✅ 16.52 |

### Against a local rebuild of the baseline

The one-thread Silesia result was 11.3% slower than the installed build, so we repeated the experiment with both readers compiled locally using the same release profile. In the repeat, the time changed by −1.2% for Silesia. SQLite was 1.2% slower. The memory savings reproduced on Parquet and noise. Do not infer a consistent one-thread speed gain or loss from these runs.

[Matched build trials](matched.csv) · The `release` column in the second CSV means the local rebuild of the previous reader at `c1bb92a`. The published CLI still created the archives.

| Input | Threads | Target MiB | Local baseline ms | New ms | Local baseline peak MiB | New peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| taxi | 8 | Auto | 31.76 | ✅ 30.08 | 47.95 | ✅ 31.88 |
| taxi | 8 | 64 | 31.58 | ✅ 29.47 | 41.90 | ✅ 29.86 |
| taxi | 1 | Auto | ✅ 33.51 | 34.56 | 25.47 | 25.47 |
| sqlite | 8 | Auto | ✅ 11.77 | 11.81 | 17.19 | ✅ 17.15 |
| sqlite | 8 | 64 | ✅ 11.92 | 12.03 | ✅ 15.86 | 15.87 |
| sqlite | 1 | Auto | ✅ 18.38 | 18.60 | 6.86 | 6.86 |
| noise | 8 | Auto | 53.11 | ✅ 47.42 | 53.80 | ✅ 32.77 |
| noise | 8 | 64 | 50.94 | ✅ 49.01 | 47.71 | ✅ 32.69 |
| noise | 1 | Auto | 47.53 | ✅ 46.36 | 32.39 | 32.39 |
| silesia | 8 | Auto | 80.48 | ✅ 79.71 | 49.33 | ✅ 49.27 |
| silesia | 8 | 64 | ✅ 78.20 | 78.86 | 43.56 | ✅ 43.19 |
| silesia | 1 | Auto | 255.61 | ✅ 252.48 | 16.53 | ✅ 16.52 |

## Reproduction

Run from the repository root using 64-bit Python 3.12 on Windows. Place [SQLite and taxi data](../workloads-080/README.md#inputs) under `artifacts/extra080` and the [12 original Silesia files](../efficiency/README.md#reproduce) under `artifacts/silesia`. Use the [released 0.8.0 CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.8.0) as the reference. The harness generates 96 MiB of deterministic noise and a temporary copy of sqlite3.c.

```powershell
cargo build --locked --release -p quarkfold
python -B benchmarks/history-080/run.py --inputs artifacts/extra080 --silesia artifacts/silesia --release .\release080\quarkfold.exe --candidate target/release/quarkfold.exe --scratch artifacts > repeat.csv
```

For the second table, add `--baseline path/to/local-rebuild.exe` and use a separate CSV. Run `python -B benchmarks/history-080/report.py` to validate the committed data and regenerate both tables.

Each archive is created once with the published writer on Balanced and eight threads. Both readers process those exact bytes in alternating order. The harness checks input and archive identities before and after each series and compares every restored file path and byte outside the timer. Timestamps can change the directory hash when rebuilding a fixture. Measurements include process launch, disk reads and writes. Peak memory is the Windows process peak working set. The memory target controls workers and does not cap the whole process.
