# Balanced v6 and 7-Zip with type sorting

**QFold restored the backup 11.34× as fast with one worker and 8.15× as fast with eight. Type-sorted 7-Zip still made smaller archives.** The updated writer saved 11,513,984 bytes with both worker limits. The size gap to type-sorted 7-Zip fell from 5.94% to 3.93% on one worker and from 5.90% to 3.89% on eight. Both QFold builds wrote v6 archives. Every run used the same frozen backup.

## Full extraction from existing archives

[One worker](restore-1.csv) · [Eight workers](restore-8.csv)

| Workers | Reader | Archive bytes | Gap to 7-Zip | Full restore ms | MiB/s | Peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | Before | 605,844,888 | +5.94% | 653.53 | 1,517.29 | 44.20 |
| 1 | Updated | 594,330,904 | +3.93% | 660.95 | 1,500.27 | 42.69 |
| 1 | 7-Zip type sort | 571,856,542 | — | 7,495.11 | 132.30 | 41.20 |
| 8 | Before | 606,654,230 | +5.90% | 474.44 | 2,090.07 | 69.55 |
| 8 | Updated | 595,140,246 | +3.89% | 427.92 | 2,317.25 | 69.75 |
| 8 | 7-Zip type sort | 572,876,829 | — | 3,486.83 | 284.39 | 1,461.21 |

## Create and immediately extract

[One worker](mix-1.csv) · [Eight workers](mix-8.csv)

| Workers | Writer | Create ms | Create peak MiB | Restore ms | Restore peak MiB |
|---:|---|---:|---:|---:|---:|
| 1 | Before | 3,092.63 | 71.56 | 978.93 | 44.32 |
| 1 | Updated | 3,101.67 | 72.39 | 999.80 | 42.69 |
| 8 | Before | 775.11 | 190.94 | 433.54 | 69.65 |
| 8 | Updated | 779.06 | 186.05 | 444.58 | 69.69 |

The no-regression goal is still open. Immediate extraction took 2.1% longer with one worker and 2.5% longer with eight. On existing archives the updated reader took 1.1% longer with one worker and 9.8% less time with eight. With just three rotations and a different result after creation, the eight-worker gain needs confirmation.

Single-worker creation used 0.83 MiB more peak memory while immediate extraction used 1.63 MiB less. On eight workers, creation used 4.89 MiB less. Peak extraction RSS rose by 0.04 MiB immediately after creation and by 0.20 MiB in the existing archive test. QFold used slightly more memory than 7-Zip on single-worker restores and much less on eight-worker restores.

## Standalone checks

[All 34 comparisons](screen.csv). Eight archives shrank. The other 26 were byte-identical to the previous writer's output, including Silesia. These are standalone comparisons and cannot be added to reconstruct the backup.

| Bytes saved vs previous Balanced | One worker | Eight workers |
|---|---:|---:|
| Archives | 11,513,967 | 11,513,967 |
| Python | 174,082 | 191,652 |
| Rust dependencies | 972,310 | 1,042,009 |
| QuarkFold snapshots | 209,923 | 194,797 |

The source-only checks used two versions each of linux-raw-sys, rustix and syn, plus a separate set of four QuarkFold snapshots from v0.10.0 through v0.13.0. The earlier reader restored each new archive byte for byte. Both readers selectively restored the Archives and Source folders of the new backup with no unrelated files. The ZIP regression test also checks a shifted 18 MiB member out of reach in both orders.

## What changed

- Balanced looks for recurring source paths across versions. It groups files by reversed path only if at least 90% of the input bytes look like source by extension and repeated basename and parent pairs cover at least a third of the files and two thirds of the bytes. The sort is capped at 65,536 entries.
- For large ZIP-based inputs, including Office and APK files, the writer inspects at most 64 tails of 64 KiB and considers at most 256 distinct hints per file. It estimates how far shared members would move in each direction, then picks at most one pair. If neither order reliably brings enough shared data within reach, two files up to 64 MiB each can go through the existing section matcher in their original positions.
- Metadata only influences order and which files are scanned. Matching CRCs never authorize a copy. The existing frame matcher and SHA-256 section checks decide what can be shared. Edits, explicit thorough scans, other presets and older formats keep their existing planning paths.
- The reader can reuse a history buffer once no queued patch or worker needs it. Large parallel patches can read raw literals into the final output buffer. The reader checks their length, reference ranges and CRC before returning any decoded data. Large, lightly compressed inputs get less read-ahead. Serial reads keep the normal input path.
- When a large Balanced job has at least eight workers and substantial retained history or an active source search, the writer keeps two fewer slots in flight. No new archive records or reader version are required.

## Method

Ubuntu 24.04 on WSL, Ryzen 7 9800X3D. Release builds against `e751491`. The frozen private sample was 1,039,770,416 bytes, 934 files and 1,495 folders. The input, archives and extraction targets were on RAM storage. Disk performance, antivirus scanning and cold-cache reads will change the result. The sample helped guide development. The results describe this local workload.

7-Zip 26.06 used `7zz a -t7z -mx=5 -m0=lzma2 -ms=on -mqs=on -mmt=N` with N set to 1 or 8. Type sorting is explicit. Reference creation overlapped other work, so its timing and peak memory are excluded. Both QFold builds used `--preset balanced --threads N`.

- [Paired runner](../../v6-real/run.py) with `--compare-writers`, alternating execution order. Four measured pairs on CPU 10 and six on CPUs 0, 2, 4, 6, 8, 10, 12 and 14. Each writer had to produce repeatable SHA-256 digests.
- [Fixed archive runner](../../v6-serial/restore.py) with `--balanced-only --compare-balanced --seven-preset normal-type --cpu-time`. Three measured rotations on CPU 14 or the same eight CPUs. Integrity tests and cross-generation reads ran outside the timed section.
- Medians exclude warmup round zero. Peak memory is the median of process maximum RSS reported by GNU time. Each restore was checked against the original paths, types, lengths and bytes. Treat small timing differences as inconclusive on this one machine.
