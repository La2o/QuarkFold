# QFold v6 · Balanced on real files

**Balanced restored the mixed backup 10.4× as fast as 7-Zip Ultra and produced a 12.9% larger archive.** The previous Balanced build already had a substantial speed lead. This change saved 1,259,238 bytes (0.21%) and lowered median peak restore memory by 7.3% against 0.12.0.

## Full extraction on one logical CPU

### Mixed backup

| Reader | Archive bytes | Restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| 0.12.0 Balanced | 610,096,045 | 710.84 | 1,388.01 | 50.68 |
| Balanced | 608,836,807 | 658.64 | ✅ 1,498.02 | 46.97 |
| 0.12.0 Small | 579,871,306 | 22,019.34 | 44.81 | 48.27 |
| Small | 579,871,306 | 22,581.58 | 43.69 | ✅ 34.02 |
| 7-Zip Ultra | ✅ 539,071,114 | 6,837.32 | 144.30 | 263.18 |

Small used 29.5% less peak memory with identical archive size. It took 2.6% longer by median despite being faster in two of three pairs. There is no reliable Small speed win. To match Ultra on this backup, Balanced still needs to save 69,765,693 bytes and Small needs to save 40,800,192 bytes.

### Silesia

| Reader | Archive bytes | Restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| 0.12.0 Balanced | 62,961,381 | 186.78 | 1,082.11 | 16.80 |
| Balanced | 62,961,381 | 186.32 | ✅ 1,084.81 | ✅ 12.41 |
| 0.12.0 Small | 46,514,367 | 5,092.31 | 39.69 | 35.52 |
| Small | ✅ 46,514,367 | 4,997.09 | 40.45 | 25.21 |
| 7-Zip Ultra | 48,295,029 | 1,406.16 | 143.74 | 202.75 |

Small beat Ultra by 1,780,662 bytes (3.7%) and needed 3.55× as long to extract. Both QFold sizes matched 0.12.0. Peak memory fell 26.2% for Balanced and 29.0% for Small. The time changes against 0.12.0 were under 2%.

### Balanced creation and restore

Each build created and extracted a fresh archive every round. This separate run includes creation time and checks the archive hash across repeats of each build.

| Workers | Build | Archive bytes | Create ms | Create peak MiB | Restore ms | Restore peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | 0.12.0 | 610,096,045 | 2,781.99 | 87.93 | 1,241.37 | 50.74 |
| 1 | Candidate | 608,836,807 | 2,613.52 | 91.27 | 1,095.91 | 46.93 |
| 8 | 0.12.0 | 610,096,045 | 601.92 | 186.93 | 507.70 | 99.67 |
| 8 | Candidate | 609,831,901 | 616.62 | 185.77 | 493.62 | 83.02 |

On a separate ten-pair recheck of fixed Balanced archives, the mixed median fell from 703.63 to 684.25 ms (2.8% less time, seven wins). Silesia rose from 188.51 to 191.63 ms (1.7% longer, three wins). Neither clears a 5% threshold for a speed claim. Use the fixed-archive tests to compare extraction across formats. The fresh-create runs have different cache conditions and visibly different timings.

The final eight-worker path saves 264,144 bytes against 0.12.0. It trades some of the single-worker size gain for lower peak memory. It took 2.4% longer to create and 2.8% less time to restore. Peak restore memory fell 16.7%. One-worker peak creation memory increased by 3.34 MiB.

Two rejected eight-worker trials explain the difference. Running the full sparse search concurrently pushed median peak creation memory to 233.29 MiB against 190.80 MiB for its baseline. A shorter queue still needed 223.23 MiB against 193.53 MiB. Both took longer to create. See the [full-search runs](full-search.csv) and [shorter queue runs](short-queue.csv).

### The 14 groups separately

| Group | Balanced bytes | Bytes saved vs 0.12.0 | Ultra bytes | 0.12.0 ms | Balanced ms | Ultra ms |
|---|---:|---:|---:|---:|---:|---:|
| Archives | 81,803,139 | 117,312 | ✅ 68,237,601 | 43.93 | ✅ 42.92 | 198.54 |
| Binaries | 28,038,711 | 0 | ✅ 21,806,950 | 86.09 | ✅ 79.76 | 624.51 |
| CSV | 20,514,752 | 0 | ✅ 15,029,318 | 97.16 | ✅ 101.16 | 647.67 |
| Images | 19,381,084 | 0 | ✅ 18,671,910 | 29.87 | ✅ 23.90 | 326.28 |
| Manuals | 1,719,547 | 0 | ✅ 1,169,623 | 12.04 | ✅ 12.01 | 46.27 |
| Notes | 19,099,883 | 0 | ✅ 9,619,880 | 58.90 | ✅ 56.86 | 466.49 |
| NumPy | 65,266,862 | 0 | ✅ 64,355,968 | 47.79 | ✅ 42.10 | 359.21 |
| Office | 51,602,354 | 227,277 | ✅ 47,201,792 | 58.31 | ✅ 53.05 | 470.30 |
| PDF | 80,678,919 | 132,063 | ✅ 75,379,395 | 59.00 | ✅ 59.74 | 824.31 |
| Packages | 47,550,295 | 239,950 | ✅ 46,887,244 | 38.44 | ✅ 36.16 | 256.88 |
| Parquet | 69,562,648 | 22,827 | ✅ 64,610,572 | 99.48 | ✅ 88.21 | 1167.53 |
| Python | 3,261,892 | 0 | ✅ 1,536,653 | 27.75 | ✅ 30.65 | 92.18 |
| Source | 8,846,856 | 0 | ✅ 3,898,372 | 55.14 | ✅ 56.56 | 180.29 |
| Video | 116,210,566 | 0 | ✅ 100,857,933 | 73.71 | ✅ 60.42 | 2083.52 |

Balanced restored faster and Ultra compressed smaller in all 14 groups. Balanced shrank five archives compared with 0.12.0, led by Packages and Office. Its median restores were slower than 0.12.0 on CSV, PDF, Python and Source. The largest relative slowdown was Python at 10.5%, or 2.90 ms. Video and Archives accounted for the two largest size gaps against Ultra.

[Backup](mix.csv) · [Silesia](silesia.csv) · [Individual groups](groups.csv) · [One worker](balanced-1.csv) · [Eight workers](balanced-8.csv) · [Backup recheck](mix-pair.csv) · [Silesia recheck](silesia-pair.csv)

## What changed

Balanced now checks short repeated regions in binary blocks that missed its previous threshold. One worker compares the complete patch, including instructions and residual data, with the independent representation. Multiple workers skip the extra residual compression for these sparse matches. They use a literal patch only when its exact size beats a known independent choice. For numeric records with labels, it also tries compressing the row stream when that stream is already winning. On the mixed backup 17 of 224 frames shrank. The compressed index grew by 18 bytes.

For unencrypted v6 files the writer now sets the history flag only on actual copy or dictionary sources. It updates a byte per source in the staged file before publication. Encrypted streams retain the conservative flags. All readers in the candidate can recycle buffers sooner when later blocks can no longer address the old contents. The new reader still checks lengths, distances, frame checksums and the index.

An [independent frame check](frames.py) matched all required copy and dictionary references to the marked frames. The mixed archive dropped from 144 marked frames to 45 with Balanced and from 436 to 83 with Small. Silesia dropped from four and nine respectively to zero. No frame grew, and every Small payload stayed byte-identical. See [frame counts](frames.csv).

## Method and limits

- Ryzen 7 9800X3D, Ubuntu 24.04 under WSL 2, Rust 1.100.1 release builds. The baseline is the v0.12.0 tag. 7-Zip 26.06 used `-t7z -mx=9 -mmt=1 -ms=on`. This compares Ultra with two QFold presets. Other settings may give different results.
- The private mixed backup has 941 files in 14 groups, 1,034,583,293 bytes. Silesia has 12 files, 211,938,580 bytes. Both were frozen in RAM, including timestamps. All tools processed the same inputs. Previous reports used other samples, so compare only within this run.
- Each serial process ran on logical CPU 14. Full extraction includes process startup and file creation in a fresh RAM directory. Verification of the directory tree and every file byte followed each timed run. Both QFold generations also restored each other's archives outside the timer. Archive integrity tests ran separately. RAM storage isolates the engines from SSD speed and wear. Windows and physical disk results may differ.
- One warmup per method is round zero. Times and peak resident memory are medians of the remaining rounds. Rates use original MiB divided by elapsed seconds. Three measured rounds with rotated order cover each full comparison and each separate group. The creation checks use four alternating rounds for one worker and six for the final eight-worker run. The single-worker archives were prepared before the final parallel-only change. Recreating the mixed Balanced archive after that change confirmed identical bytes. Treat small timing changes and short folder runs as noisy.
- ✅ marks the best current result per column. The 0.12.0 rows provide context. File groups were compressed separately, so summing their archives does not predict the combined size.

## Reproduce

Follow [archive preparation](../README.md#reproduction) for each input. Set `source` to the frozen folder and `archives` to the folder holding both generations and the Ultra archive. Run both restore commands for each input, choosing fresh CSV names. The separate group and creation trials use the mixed input. Use neutral folder labels because the group CSV records them.

```bash
serial=(--source "$source" --work "$ram" --archives "$archives" --before "$old" --after "$new" --seven "$seven")
taskset -c 14 python3 -B benchmarks/v6-serial/restore.py "${serial[@]}" --compare-small --compare-balanced --rounds 3 --csv mix.csv
taskset -c 14 python3 -B benchmarks/v6-serial/restore.py "${serial[@]}" --pair balanced --compare-balanced --rounds 10 --csv mix-pair.csv
python3 -B benchmarks/v6-serial/balanced/frames.py "$archives" mix silesia

mkdir "$ram/groups"
groups=(--source "$source" --work "$ram/groups" --before "$old" --after "$new" --seven "$seven" --balanced)
taskset -c 0,2,4,6,8 python3 -B benchmarks/v6-serial/groups.py "${groups[@]}" --prepare
taskset -c 14 python3 -B benchmarks/v6-serial/groups.py "${groups[@]}" --csv groups.csv

export QFOLD_GNU_TIME=1
pair=(--source "$source" --work "$ram" --before "$old" --after "$new" --compare-writers)
taskset -c 14 python3 -B benchmarks/v6-real/run.py "${pair[@]}" --threads 1 --rounds 4 --csv balanced-1.csv
taskset -c 0,2,4,6,8,10,12,14 python3 -B benchmarks/v6-real/run.py "${pair[@]}" --threads 8 --rounds 6 --csv balanced-8.csv
```
