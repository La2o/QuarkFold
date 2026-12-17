# Selecting the Windows reader

[Main comparison](README.md) · [Confirmatory results](RESULTS.md)

These are development trials on the same PC, before choosing the final settings. The three build labels are local to each test. All builds use v6 Balanced with eight requested workers. Each run includes creation and full extraction. We exclude one warmup per build from the medians. All 106 restored trees including warmups passed byte comparison and all archive hashes agreed within each workload.

- **Baseline** is 8f47021.
- **Prepare** creates directories first with up to four workers grouped by depth. It partitions short runs of files into evenly sized groups.
- **Reuse** adds reuse of initialized Zstandard input storage to Prepare.
- **Batch** also enables concurrent writes for directory-heavy trees after making the folders.
- **Overlap** assigns one worker to create folders as files are restored, keeping the file partition and buffer changes. This trial used a minimum of 256 folders and a directory share of at least 25%.

## Silesia · Before Prepare, After Reuse

[Trials](zcheck.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 73.93 | 74.89 | +1.29% | +0.65 | 4/12 | 67.0 → 68.5 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 12 | 62,961,387 | 123.21 | ✅ 1,640.49 | 80.88 | 73.93 | ✅ 2,733.93 | 45.47 |
| mix | after | 12 | 62,961,387 | 124.28 | 1,626.32 | 80.82 | 74.89 | 2,698.98 | 45.14 |

## Sources · Original Baseline, Before Prepare, After Reuse

[Trials](scheck.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | original | 1,704.52 | 1,710.67 | +0.36% | +14.43 | 2/6 | 1,698.0 → 1,698.5 |
| mix | before | 1,807.97 | 1,710.67 | -5.38% | -64.94 | 6/6 | 1,795.5 → 1,698.5 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | original | 2,403 | 48,920,324 | 359.88 | ✅ 1,422.68 | 84.61 | 1,704.52 | ✅ 300.38 | 38.73 |
| mix | before | 2,403 | 48,920,324 | 366.19 | 1,398.17 | 84.88 | 1,807.97 | 283.19 | 38.78 |
| mix | after | 2,403 | 48,920,324 | 361.10 | 1,417.87 | 84.63 | 1,710.67 | 299.30 | 38.84 |

## Documents · Original Baseline, Before Prepare, After Reuse

[Trials](dcheck.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | original | 684.19 | 506.14 | -26.02% | -180.37 | 4/6 | 678.0 → 500.0 |
| mix | before | 509.32 | 506.14 | -0.62% | +4.00 | 2/6 | 503.0 → 500.0 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | original | 812 | 402,396,489 | 568.46 | 1,351.03 | 173.23 | 684.19 | 1,122.50 | 75.42 |
| mix | before | 812 | 402,396,489 | 562.39 | ✅ 1,365.59 | 172.77 | 509.32 | 1,507.90 | 75.54 |
| mix | after | 812 | 402,396,489 | 565.95 | 1,357.01 | 171.30 | 506.14 | ✅ 1,517.38 | 75.56 |

## Sources · Before Reuse, After Batch

[Trials](batchcheck.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 1,834.08 | 1,937.99 | +5.67% | +112.42 | 1/6 | 1,812.0 → 1,931.5 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 2,403 | 48,920,324 | 350.98 | ✅ 1,458.78 | 84.63 | 1,834.08 | ✅ 279.16 | 38.73 |
| mix | after | 2,403 | 48,920,324 | 355.79 | 1,439.07 | 84.57 | 1,937.99 | 264.19 | 38.83 |

## Sources · Before Baseline, After Overlap

[Trials](overlap.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 1,860.23 | 1,670.14 | -10.22% | -200.83 | 6/6 | 1,853.5 → 1,650.0 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 2,403 | 48,920,324 | 361.04 | ✅ 1,418.14 | 84.47 | 1,860.23 | 275.23 | 38.76 |
| mix | after | 2,403 | 48,920,324 | 362.94 | 1,410.72 | 84.75 | 1,670.14 | ✅ 306.56 | 38.90 |

## Documents · Before Baseline, After Overlap

[Trials](ovdoc.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 503.78 | 691.19 | +37.20% | +184.94 | 2/4 | 497.5 → 685.0 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 812 | 402,396,489 | 564.27 | 1,361.04 | 173.17 | 503.78 | ✅ 1,524.47 | 75.46 |
| mix | after | 812 | 402,396,489 | 563.99 | ✅ 1,361.72 | 172.98 | 691.19 | 1,111.13 | 75.49 |

## Decision

Up-front directory creation by itself took longer on source code. Reuse beat Prepare in all six source rounds but lost eight of twelve Silesia rounds. Batch lost five of six source rounds, so the final reader keeps the streaming path on trees with more folders than files.

Overlap beat Baseline in six of six source rounds. On documents the last two runs rose to 972 and 888 ms from about 494 ms for the first two. The final policy reserves a directory worker only for trees with at least 1,024 directories and at least a quarter of entries being folders. That choice reflects a tradeoff on this machine. It has not been tuned on other drives. The main study uses fresh trials and keeps the two earlier builds as controls.
