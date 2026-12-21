# Small vs 7-Zip Ultra

**Small now beats Balanced on both samples.** It saved another 39.04 MB on the backup, turning a 5.14 MB deficit into a 33.90 MB lead. Ultra still wins on backup size and default extraction speed. Small makes the Silesia archive 3.69% smaller than Ultra.

![Size, full extraction speed and peak restore memory by workload](small.svg)

## 915-file backup

1,034,421,668 input bytes in 14 categories, including documents, source code, tables, application packages, video and existing archives.

| Setting | Archive bytes | Create s | Create MiB peak | Extract ms | Extract MiB/s | Extract MiB peak |
|---|---:|---:|---:|---:|---:|---:|
| Previous Small | 604,846,031 | 313.82 | 70.29 | 24,178.83 | 40.80 | 34.24 |
| Small | 565,804,253 | 382.41 | 124.91 | 21,146.55 | 46.65 | 50.34 |
| 7-Zip Ultra | 542,185,829 | 419.76 | 2,696.48 | 8,025.61 | 122.92 | 263.27 |
| Balanced reference | 599,707,021 | 4.25 | 70.99 | 714.12 | 1,381.43 | 43.13 |

Small shrank 6.45% and took 12.54% less time to extract than its predecessor in this run. Creation took longer and used 54.62 MiB more peak memory. Restore memory grew by 16.10 MiB. The archive remains 4.36% larger than Ultra.

### Faster restores on the same backup

A separate alternating run used the existing `--preset small --restore-overhead 8` option. This permits a faster encoding within an 8% allowance per frame. The actual archive grew by 6,981,920 bytes (1.23%) over default Small. It was 5.64% larger than Ultra and **extracted 2.61× as fast**. The default remains size-first.

| Setting | Archive bytes | Create s | Create MiB peak | Extract ms | Extract MiB/s | Extract MiB peak |
|---|---:|---:|---:|---:|---:|---:|
| Small with 8% allowance | 572,786,173 | 502.76 | 128.05 | 2,955.83 | 333.75 | 43.12 |
| 7-Zip Ultra | 542,185,829 | 419.76 | 2,696.48 | 7,716.44 | 127.84 | 263.27 |

Ultra used the same archive as the first comparison. Its extraction was measured again alongside the optional mode.

## Silesia

12 public files, 211,938,580 input bytes. Small's old and new archives were byte-identical. Timing differences between these two rows show how much the machine's load can affect a run.

| Setting | Archive bytes | Create s | Create MiB peak | Extract ms | Extract MiB/s | Extract MiB peak |
|---|---:|---:|---:|---:|---:|---:|
| Previous Small | 46,514,383 | 95.52 | 49.61 | 7,088.21 | 28.52 | 25.16 |
| Small | 46,514,383 | 83.67 | 44.45 | 6,722.16 | 30.07 | 25.23 |
| 7-Zip Ultra | 48,295,085 | 73.61 | 2,031.77 | 1,790.07 | 112.91 | 202.74 |
| Balanced reference | 61,598,679 | 0.85 | 25.59 | 231.69 | 872.37 | 13.88 |

## What changed

Small compares its dense models and binary patches with a level-3 Balanced search on the same frame. It keeps the shorter payload and favors the Balanced candidate on ties. An exact older frame can now win over a more recent partial match. Large jobs can keep up to eight consecutive 4 MiB frames across file boundaries. Explicit memory targets below 96 MiB retain the earlier framing policy. Old Small checkpoints are skipped. Readers and the v6 file format are unchanged.

A frame comparison does not guarantee a smaller archive on every dataset. Presets can choose different frame boundaries, file references and compression levels. Balanced remains the default.

## How to repeat

[Creation](create.csv) · [Backup](mix.csv) · [Silesia](silesia.csv) · [Optional mode](opt.csv) · [Chart generator](report.py) · [Restore runner](../../v6-serial/restore.py)

- Ryzen 7 9800X3D, Ubuntu 24.04 under WSL 2. The frozen samples, archives and restored files lived in RAM. Each process had one logical CPU and one requested thread. The private backup is described in the [preset sweep](../README.md). Its metadata differs between sweeps. No private file paths or contents are published.
- The baseline was `583e2b3`. The main trial used the new dual search and wider history. A repeat with `3392290` after the exact-match and low-memory changes reproduced both default Small archives byte for byte. The optional archive was built with the trial writer and timed with the final reader. Balanced output was unchanged.
- Each creation time is one GNU time observation. Some builds and tests overlapped on other CPUs. The repeat creation times were 332.23 s on the backup and 174.56 s on Silesia. The CSV includes both runs. Treat creation times and small timing differences as approximate.
- Round zero warms up each reader. The next three rounds rotate the order on the same logical CPU. Tables show medians for full extraction into new directories, including process startup and output writes. Peak memory is resident memory. Integrity tests and byte-for-byte comparisons run outside the timer. Both QFold generations restored each other's default Small archives. The previous reader also restored the 8% variant.
- Build both release CLIs. Use `create ARCHIVE FOLDER --threads 1 --preset small` or `--preset balanced`. Name the files `FOLDER-small.qfold` and `FOLDER-small-new.qfold`, likewise for Balanced. For the optional run add `--restore-overhead 8` and name it `FOLDER-small-8pct.qfold`. Use 7-Zip 26.06 with `7zz a -t7z -m0=lzma2 -mx=9 -mmt=1 -ms=on FOLDER.7z FOLDER`.
- From the repository root run the following, substituting local paths. For the optional comparison replace `--compare-small` with `--small-budget 8` and use a separate CSV.

```sh
taskset -c 2 python3 -B benchmarks/v6-serial/restore.py \
  --work WORK --source FOLDER --archives ARCHIVES --before OLD --after NEW \
  --seven SEVEN --threads 1 --rounds 3 --cpu-time --compare-small --csv results.csv
```
