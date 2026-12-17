# Choosing a v6 reader

[Main comparison](README.md) · [Final results](RESULTS.md)

The [previous screen](../pipeline/RESULTS.md#separate-categories) measured 5.28% longer extraction on tables with only two pairs. We repeated the comparison eight times after creation and six times from one saved archive. The measured changes dropped to +1.72% and +0.44%. The findings depend on workload and cache state. All builds produced identical compressed bytes within each creation trial.

The table sample had 335 Zstandard frames and 26 raw frames. No specialized row or shuffle decoder ran on this input. We examined file scheduling and memory use before changing the decoder.

## Development runs

Each link opens the aggregate CSV. The time and memory columns compare the control and candidate medians. A win means the candidate took less time to extract in that round. Memory is the process peak working set during extraction. The same CSV can supply two comparisons where three builds were tested.

| Workload | Control | Trial | Extraction ms | Time change | Wins | Peak MiB |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| [Tables after creation](old-tables.csv) | 8f47021 | c512abf | 547.93 → 557.34 | +1.72% | 2/8 | 55.89 → 55.88 |
| [Saved tables](old-fixed-tables.csv) | 8f47021 | c512abf | 560.31 → 562.78 | +0.44% | 3/6 | 55.93 → 55.92 |
| [Tables after creation](adaptive.csv) | c512abf | Adaptive | 675.13 → 627.17 | -7.10% | 4/6 | 55.89 → 55.87 |
| [Saved backup](adaptive-fixed.csv) | c512abf | Adaptive | 8,250.16 → 8,588.95 | +4.11% | 1/2 | 84.39 → 82.61 |
| [Tables after creation](four-tables.csv) | c512abf | Four | 547.17 → 565.07 | +3.27% | 0/6 | 55.95 → 51.89 |
| [Tables after creation](four-tables.csv) | 8f47021 | Four | 546.45 → 565.07 | +3.41% | 1/6 | 55.93 → 51.89 |
| [Saved tables](four-fixed-tables.csv) | c512abf | Four | 653.14 → 607.81 | -6.94% | 4/8 | 55.93 → 52.02 |
| [Silesia](four-silesia.csv) | c512abf | Four | 64.75 → 64.79 | +0.05% | 2/6 | 45.56 → 45.50 |
| [Silesia](four-silesia.csv) | 8f47021 | Four | 64.10 → 64.79 | +1.07% | 1/6 | 45.84 → 45.50 |
| [Saved backup](four-fixed.csv) | c512abf | Four | 8,055.52 → 8,434.61 | +4.71% | 0/4 | 84.34 → 71.89 |
| [Tables after creation](repeat-tables.csv) | c512abf | Four repeat | 607.71 → 620.96 | +2.18% | 1/6 | 55.94 → 51.93 |
| [Saved backup](repeat-fixed.csv) | c512abf | Four repeat | 11,607.43 → 11,130.25 | -4.11% | 2/2 | 84.34 → 71.90 |
| [Tables after creation](five-tables.csv) | c512abf | Five | 626.10 → 626.37 | +0.04% | 3/6 | 55.91 → 54.73 |
| [Saved backup](five-fixed.csv) | c512abf | Five | 12,329.78 → 12,754.66 | +3.45% | 0/2 | 84.44 → 75.43 |

## What we kept

The candidates reused the index for recipe sources and large-tree timestamps. They also avoided sending very short file batches to worker threads. The numbered variants refer to the maximum number of ordinary 4 MiB frames in flight with eight requested workers.

- **Adaptive** deferred large Zstandard and raw frames when the next two packed sizes were at least 3 MiB and four suitable frames were pending. This helped tables in that run, but the saved mixed backup gave conflicting results.
- **Four** lowered peak mixed memory by about 12 MiB. It lost all four saved-backup pairs in the first run. A second run won both pairs at lower overall throughput. The second run was an unplanned repeat identified by matching executable hashes. It is counted separately. Tables after creation lost eleven of twelve pairs against c512abf across these runs.
- **Five** also reduced the extra input buffer for large payloads. It saved about 9 MiB on the mixed backup but took longer in both measured pairs.
- **Final** kept the existing six-frame limit. It uses the smaller input buffer for large packed frames and extends concurrent folder creation to large outputs with enough directories to benefit. This choice favors extraction speed. The discarded caps are absent from the final reader.

All 162 restores in these development trials, including warmups, passed byte comparison. These trials informed implementation choices and are separate from the final measurements. For the two older builds, the executable labeled before in the old-table trials is 8f47021 and after is c512abf. The other trials use c512abf as before, the candidate as after and 8f47021 as original where applicable.
