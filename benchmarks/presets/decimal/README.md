# Balanced v6 on fixed-width decimal data

**The mixed backup shrank by 3.16 MB at both worker limits.** The one-worker gap to 7-Zip Normal went from 3.40% to 2.86% on this snapshot. Normal still produced the smaller backup. Most of the benefit came from files containing columns of numbers with decimal points at regular intervals.

This is a local development comparison against [0.13.0](https://github.com/La2o/QuarkFold/releases/tag/v0.13.0). The [earlier preset sweep](../README.md) used a different snapshot. Its gap of 6.58% cannot be used as the baseline here.

## What changed

The writer samples four parts of each eligible block. When three agree on the distance between decimal points, it groups bytes in the same position before compression. For example, a column of decimal points compresses easily. The writer keeps the old result unless the complete new payload, including the byte describing the spacing, is smaller. Existing v6 readers already support this layout.

An early shortcut compared only one possible encoding and lost on repeated sequences. The final code compares against the actual winner. The cost of keeping that result is most visible when several workers process numbers at once.

## Creation and immediate full extraction

| Input | Workers | Balanced | Archive bytes | Create ms | Create MiB/s | Saved MiB/s | Create peak MiB | Extract ms | Extract MiB/s | Extract peak MiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 1 | 0.13.0 | 611,788,561 | 2,903.70 | 341.4 | 140.5 | 72.83 | 851.29 | 1,164.6 | 44.34 |
| Backup | 1 | Candidate | 608,623,590 | 2,913.74 | 340.3 | 141.1 | 72.86 | 836.51 | 1,185.2 | 44.29 |
| Backup | 8 | 0.13.0 | 612,420,522 | 706.71 | 1,402.9 | 576.5 | 201.17 | 448.73 | 2,209.5 | 71.68 |
| Backup | 8 | Candidate | 609,255,550 | 718.14 | 1,380.6 | 571.5 | 204.03 | 458.39 | 2,162.9 | 74.48 |
| Notes | 1 | 0.13.0 | 11,551,910 | 462.97 | 103.7 | 79.9 | 14.29 | 60.93 | 787.8 | 11.94 |
| Notes | 1 | Candidate | 8,351,333 | 488.54 | 98.3 | 81.9 | 14.47 | 49.89 | 962.2 | 13.35 |
| Notes | 8 | 0.13.0 | 16,459,467 | 63.20 | 759.5 | 511.1 | 73.11 | 28.05 | 1,711.2 | 35.51 |
| Notes | 8 | Candidate | 8,427,574 | 72.34 | 663.5 | 552.4 | 99.21 | 27.74 | 1,730.4 | 42.02 |
| Silesia | 1 | 0.13.0 | 61,598,673 | 746.07 | 270.9 | 192.2 | 25.71 | 178.91 | 1,129.7 | 14.01 |
| Silesia | 1 | Candidate | 61,598,673 | 747.09 | 270.5 | 191.9 | 25.58 | 179.61 | 1,125.3 | 13.95 |
| Silesia | 8 | 0.13.0 | 61,630,523 | 138.58 | 1,458.6 | 1,034.4 | 98.06 | 83.97 | 2,407.1 | 46.03 |
| Silesia | 8 | Candidate | 61,630,523 | 139.64 | 1,447.4 | 1,026.5 | 96.12 | 82.38 | 2,453.4 | 46.03 |

- **Backup** — Nine of 227 frames shrank at each worker limit. No frame grew. Creation and extraction medians changed by less than 3%. Eight-worker peak creation memory rose 2.86 MiB.
- **Notes** — A 79-file, 50,331,647-byte subset of the backup. Eighteen of 24 frames shrank. The one-worker archive shrank 27.7% and took 18.1% less time to extract. Creation took 5.5% longer. At eight workers the archive shrank 48.8%, creation took 14.5% longer and peak creation memory rose 26.1 MiB. The folder and full backup use different frame sizes, so the savings do not add together.
- **Silesia** — All 68 frames were byte-identical at each worker count. This is a public control corpus of 12 files totaling 211,938,580 bytes.

[Six alternating pairs per case](paired.csv) · [Frame comparisons](frames.csv)

## Full extraction of existing archives

| Input | Workers | QFold bytes | Normal bytes | QFold size gap | 0.13.0 ms | Candidate ms | Normal ms | Candidate MiB/s | Normal MiB/s | Peak MiB QFold / Normal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 1 | 608,623,590 | 591,687,944 | +2.86% | 662.57 | 676.04 | 7,606.49 | 1,466.6 | 130.3 | 44.38 / 41.13 |
| Backup | 8 | 609,255,550 | 595,612,829 | +2.29% | 426.71 | 439.79 | 2,696.34 | 2,254.4 | 367.7 | 74.67 / 1482.52 |
| Notes | 1 | 8,351,333 | 7,437,813 | +12.28% | 59.08 | 48.76 | 369.69 | 984.5 | 129.8 | 13.49 / 38.75 |
| Notes | 8 | 8,427,574 | 7,437,813 | +13.31% | 26.23 | 28.51 | 387.18 | 1,683.7 | 124.0 | 43.55 / 60.62 |
| Silesia | 1 | 61,598,673 | 49,235,397 | +25.11% | 176.51 | 176.32 | 1,201.42 | 1,146.3 | 168.2 | 14.02 / 38.58 |
| Silesia | 8 | 61,630,523 | 49,267,037 | +25.09% | 81.32 | 79.54 | 863.30 | 2,541.0 | 234.1 | 45.84 / 247.21 |

On the backup with one worker, QFold extracted at 11.25× the throughput of Normal. Its 676 ms median was close to the 663 ms of 0.13.0. At eight workers the new median was 439.79 ms vs 426.71 ms for 0.13.0. For Notes alone, eight-worker extraction rose from 26.23 to 28.51 ms. Positive gaps mean QFold used more space. Timings include starting the CLI and writing the extracted files to RAM. Each reader ran first, second and third once after warmup. The separate archive integrity tests are excluded.

[Rotated extraction runs](restore.csv) · [7-Zip creation observations](normal.csv)

## Method and limits

- AMD Ryzen 7 9800X3D, Ubuntu 24.04 under WSL, RAM-backed storage. The private snapshot held 934 files, 1,484 directories and 1,039,613,339 file bytes in 14 categories. The benchmark logs contain only aggregate results.
- Release builds of the 0.13.0 and candidate CLIs with Balanced. 7-Zip 26.06 used solid LZMA2 Normal with `-mx=5 -m0=lzma2 -ms=on` and matching `-mmt=1` or `-mmt=8`. Worker counts are limits. The same host cores were allowed for each method within a comparison.
- [Paired creation and extraction](../../v6-real/run.py) used one warmup pair and six measured pairs per input and worker limit. [Fixed archive extraction](../../v6-serial/restore.py) used a warmup and three measured rotations. Single-worker pairs used CPU 10 and rotations used CPU 14. Eight-worker runs used CPUs 0, 2, 4, 6, 8, 10, 12 and 14. Treat differences below 5% as inconclusive. Some reference creations overlapped compilation, so those single observations are excluded from speed rankings.
- Tables show median wall times and median process peak RSS. MiB/s uses input bytes divided by elapsed time. Saved MiB/s uses the difference between input and archive bytes divided by creation time. Both rates divide bytes by 1,048,576. The runners verify names, types, lengths and bytes outside the timer.
- The previous and new readers restored each other's archives. Both selectively restored Notes from each backup. Four attempts to restore an invalid shuffle width failed without leaving an output directory. The installed Windows 0.13.0 reader also verified and selectively extracted generated Balanced and Small archives at both worker limits.

## Repeatable stress test

The [generator](stress.py) checks 42 combinations of record width and repeat distance at each worker count. It [audits each frame](../../v6-serial/balanced/frames.py), checks total archive size and compares the previous reader's output byte for byte. Across [84 trials](stress.csv), 33 archives shrank, 51 tied and none grew. These generated inputs are separate from the real backup.

```sh
for workers in 1 8
do
    python3 -B benchmarks/presets/decimal/stress.py \
        --before ./quarkfold-0.13.0 --after ./quarkfold-candidate \
        --threads "$workers" --work /dev/shm > "stress-$workers.csv"
done
```
