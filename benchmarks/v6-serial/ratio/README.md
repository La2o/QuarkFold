# Balanced v6 on mixed files and Silesia

**The gap to 7-Zip Ultra on this 939-file backup fell from 12.89% to 10.07%.** Balanced saved 16,096,293 bytes, closing 21.9% of the previous gap. The remaining difference is 57,446,849 bytes. The higher compression costs time when creating the archive.

## Single-thread extraction

“Previous” is the preceding development build, `5ffee1f`. The v0.12.0 release is a separate baseline. ✅ marks the smallest archive, fastest restore and lowest peak memory between the current candidate and Ultra. The throughput calculation uses the original input size.

### Mixed backup

| Method | Archive bytes | Full restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| 0.12.0 | 645,182,983 | 726.46 | 1,358.90 | 50.79 |
| Previous | 643,930,510 | 717.20 | 1,376.46 | 46.88 |
| Candidate | 627,834,217 | 711.27 | ✅ 1,387.92 | ✅ 47.10 |
| 7-Zip Ultra | ✅ 570,387,368 | 7,950.31 | 124.17 | 263.24 |

### Silesia

| Method | Archive bytes | Full restore ms | MiB/s | Peak MiB |
|---|---:|---:|---:|---:|
| 0.12.0 | 62,961,381 | 199.46 | 1,013.35 | 16.85 |
| Previous | 62,961,381 | 205.16 | 985.19 | 12.39 |
| Candidate | 61,630,514 | 187.68 | ✅ 1,076.96 | ✅ 12.73 |
| 7-Zip Ultra | ✅ 48,295,029 | 1,338.67 | 150.99 | 202.84 |

The previous build already had a substantial extraction speed advantage over Ultra. The candidate was 11.18× as fast as Ultra on the backup, and 7.13× as fast on Silesia.

Against the previous build on the backup, the median changed by less than 1%. In ten additional alternating pairs the candidate won seven, with medians of 739.43 vs 794.09 ms. Silesia also went seven for ten (189.16 vs 192.37 ms). Single-worker peak restore memory rose slightly on both inputs, by 0.22 and 0.34 MiB respectively. These runs support comparable fixed-archive extraction speed. They do not establish a universal speedup.

## Creation and extraction in the same run

The two builds alternated order. Each created an archive and immediately restored it to a new folder. These times have different cache conditions from the fixed-archive comparison above. The worker count applies to both creation and restore.

| Workers | Build | Archive bytes | Create ms | Create peak MiB | Restore ms | Restore peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | Previous | 643,930,510 | 2,804.24 | 92.71 | 858.05 | 46.96 |
| 1 | Candidate | 627,834,217 | 3,545.92 | 91.04 | 914.15 | 47.04 |
| 8 | Previous | 644,912,604 | 723.58 | 192.22 | 537.72 | 83.07 |
| 8 | Candidate | 629,128,146 | 961.60 | 183.22 | 553.00 | 81.12 |

Compression took 26.5% longer on one worker and 32.9% longer on eight. Peak creation memory fell 1.8% and 4.7% respectively. Immediately after creation, extraction was 6.5% slower with one worker and 2.8% slower with eight. Eight-worker peak restore memory fell 2.4%. In a [ten-pair recheck with existing archives](mix-eight.csv), the eight-worker median fell from 534.15 to 522.92 ms. The candidate won six pairs. That 2.1% difference is too small to call a consistent improvement.

The [earlier queue trial](queue.csv) increased eight-worker peak creation memory by 6.0% relative to its own control. Capping the number of large in-flight blocks at the worker count for six or more workers produced byte-identical output and brought peak creation memory below its control. The single-worker path was unaffected. Use the baseline within each run when comparing times.

## Individual folders

These fourteen archives were built separately from the same files as the mixed backup. Frame boundaries and opportunities to reuse content differ from the combined archive.

| Group | Savings vs previous | Balanced bytes | Ultra bytes | Previous ms | Balanced ms | Ultra ms |
|---|---:|---:|---:|---:|---:|---:|
| Archives | 808,630 | 80,994,509 | ✅ 68,237,601 | 48.09 | ✅ 40.57 | 200.31 |
| Binaries | 0 | 28,038,711 | ✅ 21,806,950 | 85.20 | ✅ 82.86 | 620.65 |
| CSV | 4,411,850 | 51,133,809 | ✅ 46,306,083 | 159.85 | ✅ 117.58 | 1254.93 |
| Images | 0 | 19,381,084 | ✅ 18,671,910 | 26.06 | ✅ 26.34 | 336.02 |
| Manuals | 41,897 | 1,677,650 | ✅ 1,169,623 | 14.71 | ✅ 12.41 | 46.45 |
| Notes | 1,219,266 | 17,880,617 | ✅ 9,619,880 | 55.00 | ✅ 54.16 | 463.85 |
| NumPy | 0 | 65,266,862 | ✅ 64,355,968 | 43.24 | ✅ 47.33 | 351.50 |
| Office | 1,806,734 | 49,795,620 | ✅ 47,201,792 | 58.73 | ✅ 54.03 | 462.18 |
| PDF | 262,758 | 80,416,161 | ✅ 75,379,395 | 68.15 | ✅ 59.74 | 855.78 |
| Packages | 258,337 | 47,291,958 | ✅ 46,887,244 | 35.97 | ✅ 35.79 | 255.43 |
| Parquet | 108,025 | 69,454,623 | ✅ 64,610,572 | 85.69 | ✅ 81.84 | 1086.55 |
| Python | 240,210 | 3,084,844 | ✅ 1,572,597 | 25.07 | ✅ 23.74 | 88.65 |
| Source | 853,341 | 7,993,515 | ✅ 3,898,372 | 53.14 | ✅ 49.63 | 181.92 |
| Video | 0 | 116,210,566 | ✅ 100,857,933 | 60.76 | ✅ 55.86 | 1966.96 |

Balanced saved space in 10 of 14 groups relative to the previous build and tied on four. CSV was the biggest improvement with 4,411,850 fewer bytes and a 26.4% shorter median restore. Ultra made smaller archives in every group. Balanced extracted faster than Ultra in all 14. Images and NumPy were slower than the previous build in the initial three rounds. In ten additional pairs each, the candidate won eight on [Images](Images.csv) (21.84 vs 22.55 ms) and eight on [NumPy](NumPy.csv) (39.79 vs 41.43 ms). Treat both as inconclusive.

## Where the savings came from

- The encoder looks for shorter runs of repeated bytes inside partially matched binary blocks. It restricts the finer search to already referenced sources. Nineteen improved patches saved 8,427,512 bytes in the mixed backup.
- On suitable text and decimal data, the encoder tries a second Zstd configuration in the unused tail of the existing buffer. It keeps the smaller complete payload. Sixty-two frames saved 7,668,778 bytes.
- The compressed index accounts for the remaining three bytes. None of the 224 mixed frames or 68 Silesia frames grew. The mixed backup still marks exactly 45 history sources. Silesia still marks zero.
- The decoder reuses patch input buffers, reads only the declared payload and releases references that parallel workers already own. It reduces read-ahead during chains of dependent blocks.

## Test conditions

- AMD Ryzen 7 9800X3D, Ubuntu 24.04 under WSL 2, release builds in a RAM filesystem. The mixed input was 1,035,142,499 bytes, Silesia was 211,938,580 bytes. The older report used 941 files. The sample changed, so all comparisons here use newly created archives of the exact same frozen files. No personal file paths or contents are published.
- 7-Zip 26.06 used `-t7z -mx=9 -mmt=1 -ms=on`. One logical CPU was pinned for serial runs. The results describe these settings and this machine. A disk-based restore or a different preset may change the ranking.
- Reported values are medians after one warmup per method. Four measured rounds rotate all four methods, ten additional pairs alternate the two development builds, three measured rounds rotate the individual group trials and six rounds alternate the creation tests. Round zero is the warmup. Peak memory is the process's maximum resident set.
- The timer covers a full restore, including file creation. Each output tree was checked byte for byte after timing. Separate integrity checks and cross-version restores are outside the timer. Differences below 5% need more evidence before making a speed claim.

[Mixed runs](mix.csv) · [Silesia runs](silesia.csv) · [Mixed pairs](mix-pair.csv) · [Silesia pairs](silesia-pair.csv) · [Groups](groups.csv) · [One worker](create-1.csv) · [Eight workers](create-8.csv) · [Frame checks](frames.csv)

## Repeat the tests

Use the [archive preparation instructions](../README.md#reproduction) with `old` set to `5ffee1f`, `new` set to the candidate and `release` set to the v0.12.0 CLI. Only Balanced is needed. Run the commands below for each input with its own output filenames. Use the [group and paired creation commands](../balanced/README.md#reproduce) on the mixed sample, choosing six rounds at each worker count. Add `--previous --repeat Images` or `--previous --repeat NumPy` to the Balanced group restore command for the folder rechecks. For the eight-worker recheck, create a separate archive directory with both development builds using `--threads 8` and rerun the paired restore command with `--threads 8`, CPUs `0,2,4,6,8,10,12,14` and a new CSV. Select neutral group names for shareable CSVs.

```bash
(cd "$parent" && "$release" create "$archives/$name-release.qfold" "$name" --threads 1 --preset balanced)
args=(--source "$source" --work "$ram" --archives "$archives" --before "$old" --after "$new" --seven "$seven")
taskset -c 14 python3 -B benchmarks/v6-serial/restore.py "${args[@]}" --release "$release" --rounds 4 --csv "$name.csv"
taskset -c 14 python3 -B benchmarks/v6-serial/restore.py "${args[@]}" --pair balanced --compare-balanced --rounds 10 --csv "$name-pair.csv"
python3 -B benchmarks/v6-serial/balanced/frames.py "$archives" "$name" --balanced-only
```
