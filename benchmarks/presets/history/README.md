# Balanced v6 · Repeated source and binary data

On the 934-file backup the updated writer saved **1,690,696 bytes on one worker** and **1,690,695 on eight**. The remaining gap to 7-Zip Normal was 2.42% and 1.88%. The price was 6.4% and 8.9% more creation time. Existing-archive extraction stayed within 5% of the previous median. These measurements cannot guarantee equal memory or speed on every input.

## Mixed backup against 7-Zip

[Full restores of existing archives](restore.csv), median of three rotations after warmup, including startup and output to RAM. Higher throughput is better. Positive size gaps favor 7-Zip. Peak memory is process RSS during extraction.

| Workers | Reader | Archive bytes | Gap | Restore ms | MiB/s | Peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | Previous | 607,535,392 | +2.70% | 671.18 | 1,477.4 | 44.21 |
| 1 | Updated | 605,844,696 | +2.42% | 647.49 | 1,531.5 | 44.34 |
| 1 | 7-Zip Normal | 591,545,739 | — | 8,209.23 | 120.8 | 41.21 |
| 8 | Previous | 608,344,733 | +2.16% | 446.39 | 2,221.4 | 69.61 |
| 8 | Updated | 606,654,038 | +1.88% | 447.38 | 2,216.5 | 69.68 |
| 8 | 7-Zip Normal | 595,464,124 | — | 2,689.05 | 368.8 | 1482.21 |

## What changed

- On smaller jobs, similar source files already shortlisted for comparison can use 4 KiB target sections. Contiguous runs combine into ordinary v6 references. Copies below the reader's 16 KiB minimum revert to literal data. A 32 MiB cumulative input cap and the existing index budget limit this pass.
- On large mixed jobs, the writer can reuse source fragments across up to eight frames after a previous binary run established enough history space. It limits source retention to 12 MiB and compares compressed patch costs. Independent source jobs avoid filling the rolling window. The queue leaves extra room for active history, and workers release discarded buffers earlier.
- Larger binary blocks can look ahead two positions before choosing a match. Short blocks keep the faster parser. The original trial on short blocks increased the one-worker binary restore median by 5.5%. A second trial saved only 21,347 bytes on that folder. A separate video trial slowed decoding and was dropped.

## Where the savings came from

[All size checks](sizes.csv). Positive values are bytes saved against the previous QFold writer. Compressing folders separately changes the history and frame boundaries. These values cannot be summed to reconstruct the backup.

| Input | One worker | Eight workers |
|---|---:|---:|
| Backup | 1,690,696 | 1,690,695 |
| Source | 1,141,948 | 1,192,322 |
| Binaries | 0 | 0 |
| Manuals | 20,220 | 30,474 |
| Silesia | 615,623 | 615,623 |
| Rust holdout | 52,459 | 27,034 |

The extra Rust input contains 1,542 files (36,451,898 bytes) from the source directories of linux-raw-sys 0.4.15 and 0.12.1, syn 2.0.119 and 3.0.10, and rustix 0.38.44 and 1.1.6. No size increase on the 34 input and worker combinations. Four of the 28 standalone folder comparisons improved. The other 24 tied.

## Creation and immediate extraction

[Alternating pairs](paired.csv), previous / updated. Medians exclude warmup. Time is in ms and memory in MiB. Extraction immediately after creation was noisier than extraction from existing files. In particular, eight-worker backup extraction took 5.1% longer here, and peak extraction memory rose by 1.76 MiB. On one worker, creation peak rose by 0.26 MiB. On eight it fell by 3.45 MiB.

| Input | Workers | Create ms | Create peak | Extract ms | Extract peak |
|---|---:|---:|---:|---:|---:|
| Backup | 1 | 2,972.14 / 3,161.47 | 72.18 / 72.44 | 1,001.02 / 1,023.62 | 44.40 / 44.25 |
| Source | 1 | 257.56 / 248.46 | 16.21 / 16.68 | 47.04 / 48.31 | 9.01 / 9.26 |
| Binaries | 1 | 240.73 / 239.92 | 20.06 / 20.15 | 73.67 / 74.74 | 10.47 / 10.52 |
| Silesia | 1 | 739.10 / 994.56 | 25.56 / 25.62 | 179.30 / 209.23 | 13.92 / 13.88 |
| Backup | 8 | 777.11 / 845.91 | 189.41 / 185.96 | 464.08 / 487.63 | 71.42 / 73.18 |
| Source | 8 | 43.77 / 47.29 | 52.49 / 52.05 | 35.91 / 38.12 | 29.20 / 28.94 |
| Binaries | 8 | 67.12 / 73.33 | 69.66 / 67.48 | 32.37 / 40.14 | 34.05 / 34.08 |
| Silesia | 8 | 155.16 / 212.88 | 94.78 / 96.15 | 87.60 / 87.51 | 46.02 / 45.88 |

## Standalone extraction repeat

[Eight alternating pairs](repeat.csv) after warmup. Negative time changes favor the updated build. The eight-worker backup repeat measured 416.92 vs 417.80 ms. Small RSS differences are still reported.

| Input | Workers | Previous ms | Updated ms | Time change | Previous / updated peak MiB |
|---|---:|---:|---:|---:|---:|
| Source | 1 | 47.45 | 45.80 | -3.5% | 9.11 / 9.14 |
| Binaries | 1 | 71.94 | 73.37 | +2.0% | 10.53 / 10.44 |
| Silesia | 1 | 175.89 | 176.61 | +0.4% | 13.99 / 13.84 |
| Backup | 8 | 417.80 | 416.92 | -0.2% | 69.55 / 69.60 |
| Source | 8 | 32.25 | 32.24 | 0.0% | 29.35 / 28.84 |
| Binaries | 8 | 31.10 | 31.00 | -0.3% | 33.97 / 34.01 |
| Silesia | 8 | 80.50 | 79.99 | -0.6% | 45.92 / 46.01 |

## Method and checks

- Ubuntu 24.04 under WSL, Ryzen 7 9800X3D. Private backup of 1,039,770,416 bytes, same sampling recipe as the [diagnosis](../diagnosis/README.md). Both writers used the same frozen copy. Recreating the sample can change metadata. Silesia and the Rust holdout were separate.
- Release builds against `5dc8abe`. [Paired runner](../../v6-real/run.py) on CPU 10 for one worker. [Existing archive runner](../../v6-serial/restore.py) on CPU 14. Eight workers used CPUs 0, 2, 4, 6, 8, 10, 12 and 14. Four measured creation pairs, six on the eight-worker backup. Treat differences below 5% as inconclusive. Round zero is warmup.
- 7-Zip 26.06 used `-t7z -mx=5 -m0=lzma2 -ms=on` with `-mmt=1` or `-mmt=8`. Reference creation overlapped other work, so its time and memory are excluded. Verification ran separately from extraction.
- Timing runs compared restored paths, types, lengths and bytes. After tightening selection for short blocks and numeric text, we compared output digests to the timed archives and remeasured changed workloads. Only the single-worker binary folder needed new timings. The earlier reader restored all 34 new archives and selectively restored the backup's source folder. The updated reader also restored the older backup, Silesia, source, binaries and Rust archives at both worker counts.
