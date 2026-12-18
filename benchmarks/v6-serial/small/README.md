# QFold v6 Small against 7-Zip Ultra

**Small saved 28.89 MB on the mixed backup without changing the format.** It still needed 23.64 MB more than Ultra. Balanced restored the backup fastest. Current and previous builds used the same frozen files.

## Full extraction on one logical CPU

The checks mark the smallest archive and highest throughput among current methods. Previous rows show development performance before this change. Each time and memory figure is a median. MiB/s uses original bytes. Peak memory is the whole process’s maximum resident set.

### Mixed backup

| Reader | Archive bytes | Restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| Previous Balanced | 598,926,776 | 588.87 | 1,679.51 | 54.70 |
| Balanced | 598,926,776 | 590.81 | ✅ 1,674.00 | 54.66 |
| Previous Small | 587,272,711 | 20,671.43 | 47.84 | 28.95 |
| Small | 558,384,803 | 20,269.28 | 48.79 | 46.79 |
| 7-Zip Ultra | ✅ 534,746,582 | 6,558.35 | 150.80 | 263.40 |

Small reduced archive size by 4.9% relative to its own baseline. The previous writer also beat Balanced for size on this particular sample. Small won all three time comparisons against its baseline, but the 1.9% median change is below our 5% threshold. Peak memory grew by 17.84 MiB. Against Ultra, Small was 4.4% larger and took 3.09 times as long to extract. Balanced already had its speed advantage over Ultra before these changes.

### Silesia

| Reader | Archive bytes | Restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| Previous Balanced | 62,961,381 | 179.61 | 1,125.36 | 16.92 |
| Balanced | 62,961,381 | 175.00 | ✅ 1,155.00 | 16.76 |
| Previous Small | 46,514,367 | 4,783.87 | 42.25 | 25.20 |
| Small | ✅ 46,514,367 | 4,507.41 | 44.84 | 35.45 |
| 7-Zip Ultra | 48,295,029 | 1,289.05 | 156.80 | 202.85 |

Small was 3.7% smaller than Ultra and took 3.50 times as long to extract. Its median restore time fell 5.8% relative to baseline, but the median within-round reduction was only 1.5%. The same codecs and payloads won all 106 frames. Treat the timing as inconclusive. Nine frames now carry history flags and peak memory increased by 10.25 MiB.

## Where the difference came from

We checked the original size, CRC and compressed length of each corresponding frame. None of the 856 mixed frames or 106 Silesia frames grew. Both builds also extracted each other’s archives and we compared all restored files with their originals.

| Change on mixed input | Frames | Original bytes | Bytes saved |
|---|---:|---:|---:|
| Stored to cross-frame copy | 50 | 53,938,683 | 18,144,691 |
| LZMA to cross-frame copy | 25 | 20,259,631 | 10,472,120 |
| PPMd to cross-frame copy | 2 | 542,452 | 253,882 |
| LZMA to Zstd | 8 | 7,449,193 | 17,258 |
| Unchanged payload and codec | 771 | — | 0 |

The Small writer can now reuse verified sections from the preceding eight frames. It compares the complete copy instructions and compressed remainder with Small’s usual result. It also tries Zstd when LZMA saves at most 10% and tries the existing address filter on short executable blocks with many relative branches. Every additional candidate must fit within the previous payload size. The reader still checks every dependency. The history flags change some header bytes even when the payload stays the same. Keeping candidate sources in memory increases peak memory and limits restart-cache reuse on binary data.

On 16 eligible short Windows DLL samples, the address filter cut the combined payload from 693,422 to 665,017 bytes. The sum of per-file median creation times rose from 392 to 672 ms. One former PPMd block accounted for most of the extraction gain. No short address candidate won on the mixed backup. This separate targeted test does not represent all executables.

## Individual folders

Each folder was archived separately. The previous and new Small columns use their own archives. Values use decimal MB and elapsed milliseconds. Check marks are based on unrounded measurements. Small timing differences can be noise. The folder diagnostic overlapped background builds and a creation recheck on other cores. The full extraction comparisons above ran separately.

| Folder | Previous Small MB | Small MB | Balanced MB | Ultra MB | Previous Small ms | Small ms | Balanced ms | Ultra ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Archives | 69.08 | 62.93 | 63.44 | ✅ 59.76 | 56.58 | 43.76 | ✅ 42.97 | 164.33 |
| Binaries | 22.29 | 22.29 | 28.04 | ✅ 21.81 | 825.29 | 828.16 | ✅ 76.74 | 627.10 |
| CSV | 15.97 | ✅ 15.97 | 22.16 | 16.94 | 2,845.36 | 2,816.67 | ✅ 97.10 | 655.92 |
| Images | 20.63 | 20.63 | 20.70 | ✅ 19.95 | 435.69 | 424.97 | ✅ 29.85 | 341.78 |
| Manuals | 1.83 | 1.83 | 1.72 | ✅ 1.17 | 444.09 | 442.51 | ✅ 13.20 | 46.89 |
| Notes | 10.01 | ✅ 10.01 | 19.14 | 10.34 | 483.98 | 487.36 | ✅ 52.72 | 483.85 |
| NumPy | 64.60 | 64.60 | 65.27 | ✅ 64.36 | 308.00 | 328.33 | ✅ 48.82 | 344.00 |
| Office | 93.98 | 77.65 | 77.09 | ✅ 74.63 | 930.58 | 729.90 | ✅ 55.87 | 472.03 |
| PDF | 57.01 | 51.30 | 50.96 | ✅ 48.18 | 989.05 | 760.74 | ✅ 57.91 | 784.69 |
| Packages | 47.81 | 47.54 | 47.79 | ✅ 46.89 | 178.06 | 149.47 | ✅ 41.26 | 266.46 |
| Parquet | 66.19 | 65.76 | 69.59 | ✅ 64.61 | 2,511.00 | 2,450.17 | ✅ 92.79 | 1,110.77 |
| Python | 2.36 | 2.36 | 3.32 | ✅ 1.57 | 511.03 | 516.94 | ✅ 24.21 | 82.08 |
| Source | 5.72 | 5.72 | 8.85 | ✅ 3.90 | 1,254.13 | 1,265.96 | ✅ 51.50 | 175.22 |
| Video | 109.79 | 109.79 | 116.21 | ✅ 100.86 | 10,948.13 | 11,047.33 | ✅ 68.68 | 1,909.87 |

Balanced had the fastest median on all 14 folders. Ultra made the smallest archive on 12. Small won size on CSV and Notes. Against the previous Small build, six folders shrank and eight kept the same size. Office shrank 17.4% and took 21.6% less time to restore. PDF shrank 10.0% and took 23.1% less time to restore. Archives shrank 8.9% and took 22.7% less time to restore. Balanced still made smaller archives on Office, PDF and Manuals.

We repeated two comparisons after the other jobs finished, alternating order for ten pairs after one warmup. Notes was close. Small had a lower median (479.57 vs 486.52 ms), but beat Ultra in only two pairs. We count this as a tie. NumPy initially took 6.6% longer with revised Small. On repeat that narrowed to 1.5% (289.57 vs 285.23 ms), with the revised build slower in nine pairs. Keep this possible regression under review.

## Remaining work

PPMd still handles 245,327,736 bytes in 347 mixed frames. Video, CSV and source files together accounted for about 199 MB of PPMd input when packed separately. Eight decoder variants were screened on Windows. The strongest candidate ran all 44 Silesia PPMd frames in 3,625.87 ms versus 3,626.87 ms previously, winning three of six pairs. All 966 frame checks passed. We kept the existing decoder. An independent Zstd level 19 trial failed to match the size of any of those 44 frames.

## Reproduction and limits

- Ryzen 7 9800X3D, WSL 2 Ubuntu 24.04, Linux release builds. All datasets and scratch archives used RAM storage. These are warm-cache restores including process startup, staging, actual file writes and publication. The independent byte comparison runs outside the timer.
- We froze 920 files in 14 categories totaling 1,037,061,944 bytes. Selection changed since the [earlier 940-file run](../README.md). The earlier result cannot serve as the baseline for this sample. The private files, paths and hashes stay local. The 374 logged restores include warmups. Four additional full cross-version restores also passed. Silesia contains 12 files totaling 211,938,580 bytes.
- Both presets use stable v6, one requested worker, zero extra restore allowance and the default section sampling. Previous build `bfacf94`. Revised build `c1e7fe1`. The timed trial used the revised decoder and a writer built before the follow-up correction to the optional nonzero allowance. The final writer reproduced the mixed archive byte for byte. In one simultaneous creation pair on separate cores the CLI reported 180.13 seconds before and 180.06 after. GNU time reported 168.18 and 168.11 seconds. The timers disagreed on absolute duration under WSL. Both showed a tie, and peak memory rose from 52.51 to 66.30 MiB. The restore tables use Python’s monotonic performance counter.
- 7-Zip 26.06 Linux x64 with `-t7z -mx=9 -mmt=1 -ms=on` and default filters. Extraction used `7zz x -mmt=1`. This is one 7-Zip configuration.
- Each method has one excluded warmup. Rotate the five-reader order by two positions each round. There are three measured rounds per method on the mixed sample and five on Silesia. Folder trials use four measured rounds and rotate by one. Treat changes below 5% as inconclusive. Each run must pass a byte comparison of every file and checks for missing or extra paths.
- A separate test with finer section matching produced copies below the existing minimum length. The reader rejected that archive. The change was discarded, and its results are excluded.

[Mixed raw runs](mix.csv) · [Silesia raw runs](silesia.csv) · [Folder raw runs](group.csv) · [Frame input bytes](frames.csv) · [NumPy recheck](numpy.csv) · [Notes recheck](notes.csv) · [Creation recheck](create-check.csv) · [Generate tables](summary.py)

Follow the [archive preparation steps](../README.md#reproduction) on a RAM filesystem. Run the following from the checkout. Set `source` to the sample directory and use a fresh output CSV each time. For Silesia change the round count to five. The folder tool records top-level category names, so choose neutral group labels.

```bash
taskset -c 14 python3 -B benchmarks/v6-serial/restore.py \
  --source "$source" --work "$ram" --archives "$archives" --before "$old" \
  --after "$new" --seven "$seven" --threads 1 --compare-small --rounds 3 --csv mix.csv

mkdir "$ram/groups"
args=(--source "$source" --work "$ram/groups" --before "$old" --after "$new" --seven "$seven")
taskset -c 0,2,4,6,8 python3 -B benchmarks/v6-serial/groups.py "${args[@]}" --prepare
taskset -c 14 python3 -B benchmarks/v6-serial/groups.py "${args[@]}" --csv group.csv
taskset -c 14 python3 -B benchmarks/v6-serial/groups.py "${args[@]}" --repeat Notes --csv notes.csv
taskset -c 14 python3 -B benchmarks/v6-serial/groups.py "${args[@]}" --repeat NumPy --previous --csv numpy.csv
```
