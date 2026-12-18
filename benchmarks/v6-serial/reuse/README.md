# Balanced v6 · faster creation on a mixed backup

The new writer saved **2,197,680 bytes** on a 951-file backup. The archive was **10.18% larger than 7-Zip Ultra**, down from 10.57% for the previous build on the same files. There are still 57,372,865 bytes to close. The [previous study](../ratio/README.md) used 939 files. Comparing percentages across those two samples would misstate the change.

## Creation and immediate extraction

The original build (`5ffee1f`) predates the more expensive search. The previous build (`0669b2e`) added that search. The candidate reuses one index per binary block, chooses a single compression pass for likely text and decimal blocks, and reuses input buffers. The eight-worker writer can queue two extra blocks after a full window without binary sources.

| Workers | Build | Archive bytes | Create ms | MiB/s | Saved MiB/s | Create peak MiB | Restore ms | Restore peak MiB |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | Original | 637,455,649 | 2,833.35 | 348.14 | 133.58 | 96.05 | 826.94 | 52.59 |
| 1 | Previous | 623,320,451 | 3,691.68 | 267.20 | 106.17 | 91.72 | ✅ 769.48 | ✅ 47.08 |
| 1 | Candidate | ✅ 621,122,771 | 2,749.80 | ✅ 358.72 | ✅ 143.30 | ✅ 72.31 | 794.73 | 47.09 |
| 8 | Original | 638,768,475 | 695.63 | ✅ 1,418.00 | 542.28 | 182.61 | 579.99 | 86.81 |
| 8 | Previous | 624,933,362 | 868.72 | 1,135.47 | 449.42 | 184.25 | ✅ 543.21 | 78.47 |
| 8 | Candidate | ✅ 622,266,184 | 721.66 | 1,366.86 | ✅ 544.53 | ✅ 171.01 | 578.88 | ✅ 78.43 |

Creation took **25.5% less time on one worker and 16.9% less on eight** than the previous build. Peak creation memory fell 21.2% and 7.2%. Compared with the original build, time was down 2.9% on one worker and up 3.7% on eight. The candidate recovered about 85% of the eight-worker time penalty. Check marks show the best observed median in each worker count. Small timing differences can be noise.

Immediately after creation, restore time rose 3.3% on one worker and 6.6% on eight compared with the previous build. In a [separate eight-worker recheck](repeat-8.csv) with ten alternating pairs, the candidate created faster in all ten (892.30 vs 1,101.63 ms) and restored faster in six (645.40 vs 672.72 ms). The first slowdown did not repeat. Use the same creation command with only the previous and candidate builds, `--rounds 10` and no `--original` or `--all-orders`.

[One worker](create-1.csv) · [Eight workers](create-8.csv). MiB/s counts all input bytes. Saved MiB/s counts only the difference between input and archive bytes per second of creation time.

## Single-thread extraction of existing archives

| Input | Build | Archive bytes | Restore ms | MiB/s | Peak MiB |
|---|---|---:|---:|---:|---:|
| Backup | Previous | 623,320,451 | 1,359.08 | ✅ 725.79 | ✅ 47.05 |
| Backup | Candidate | 621,122,771 | 1,482.56 | 665.34 | 47.17 |
| Backup | 7-Zip Ultra | ✅ 563,749,906 | 13,280.21 | 74.28 | 263.18 |
| Silesia | Previous | 61,630,520 | 347.68 | 581.34 | ✅ 12.76 |
| Silesia | Candidate | 61,598,670 | 313.20 | ✅ 645.35 | 13.91 |
| Silesia | 7-Zip Ultra | ✅ 48,295,078 | 2,299.38 | 87.90 | 202.72 |

**Windows reached 100% CPU utilization during the extraction tests.** Other applications were active. The backup's median restore time increased 9.1% in the three-way trial. In ten alternating pairs it fell 2.2% (1,153.81 to 1,127.98 ms), with seven wins. At eight workers the candidate won eight of ten pairs (1,189.98 to 824.82 ms), but elapsed times varied too much to claim this speedup. A [six-pair CPU check](mix-cpu.csv) on one worker showed similar medians for both wall time (991.85 to 983.92 ms) and child CPU time (913.80 to 904.00 ms). The candidate won only two of six pairs. Repeat using `--pair balanced --compare-balanced --rounds 6 --cpu-time`. CPU time includes the measuring wrapper and excludes the byte comparison.

On Silesia the candidate used 1.15 MiB more peak memory than the previous writer's archive during extraction in the three-way trial. Across ten extra pairs it restored Silesia in 291.17 ms versus 314.90 ms, winning six pairs. The archive saved 31,850 bytes and still exceeded Ultra by 27.55%.

[Backup](mix.csv) · [Silesia](silesia.csv) · [Backup pairs](mix-pair.csv) · [Eight-worker pairs](mix-eight.csv) · [Silesia pairs](silesia-pair.csv)

## Individual folders

Each folder was archived separately. The resulting sizes need not sum to the combined archive size because block boundaries and available matches change.

| Folder | Bytes saved vs previous | Candidate bytes | Ultra bytes | Previous ms | Candidate ms | Ultra ms |
|---|---:|---:|---:|---:|---:|---:|
| Archives | 19,283 | 80,975,241 | ✅ 68,237,737 | ✅ 55.80 | 58.00 | 255.98 |
| Binaries | 0 | 28,038,715 | ✅ 21,807,236 | 169.46 | ✅ 117.95 | 1004.88 |
| CSV | 0 | 45,030,319 | ✅ 39,467,578 | ✅ 202.67 | 223.44 | 2311.60 |
| Images | 0 | 18,884,893 | ✅ 18,104,941 | 42.43 | ✅ 37.02 | 458.23 |
| Manuals | 0 | 1,677,740 | ✅ 1,170,339 | ✅ 17.66 | 35.92 | 64.96 |
| Notes | 0 | 18,428,301 | ✅ 10,583,134 | 85.60 | ✅ 80.08 | 870.95 |
| NumPy | 0 | 65,266,864 | ✅ 64,356,348 | ✅ 56.56 | 61.91 | 449.17 |
| Office | 891,844 | 48,903,775 | ✅ 47,202,138 | ✅ 82.64 | 105.58 | 790.90 |
| PDF | 323,399 | 80,092,825 | ✅ 75,379,935 | 138.42 | ✅ 100.45 | 1206.00 |
| Packages | 65,381 | 47,226,577 | ✅ 46,887,306 | 58.31 | ✅ 56.39 | 340.08 |
| Parquet | 7,956 | 69,446,667 | ✅ 64,610,800 | 135.92 | ✅ 121.38 | 1514.65 |
| Python | 0 | 3,070,565 | ✅ 1,576,977 | 37.43 | ✅ 37.02 | 117.27 |
| Source | 0 | 7,993,589 | ✅ 3,899,166 | 79.58 | ✅ 78.82 | 289.98 |
| Video | 0 | 116,210,571 | ✅ 100,858,002 | ✅ 76.82 | 81.53 | 3391.86 |

[All folder trials](groups.csv). The candidate saved space on five folders and tied on nine. Office files accounted for the largest standalone improvement at 891,844 bytes. The candidate restored all 14 folders faster than Ultra. Ultra compressed every folder more tightly.

### Rechecking slower folders

Five folders initially took over 5% longer to restore than the previous build. We repeated each in ten alternating pairs with `--previous --repeat GROUP`. Only Office had changed archive bytes among these five. None repeated a slowdown over 5%.

| Folder | Previous ms | Candidate ms | Time change | Candidate wins |
|---|---:|---:|---:|---:|
| [CSV](CSV.csv) | 149.56 | 139.10 | -6.99% | 7/10 |
| [Manuals](Manuals.csv) | 14.83 | 14.87 | +0.33% | 5/10 |
| [NumPy](NumPy.csv) | 47.91 | 47.09 | -1.72% | 6/10 |
| [Office](Office.csv) | 64.21 | 62.59 | -2.52% | 7/10 |
| [Video](Video.csv) | 66.87 | 66.45 | -0.63% | 6/10 |

## How to reproduce

- Ryzen 7 9800X3D, Ubuntu 24.04 in WSL 2, RAM storage, locked Rust release builds. The private mixed backup was 1,034,318,239 bytes. Silesia was 211,938,580 bytes. Sample each folder once, then freeze the copies. File contents, paths and hashes stay private.
- Follow [archive preparation](../README.md#reproduction) for Balanced only, using a separate directory for eight-worker QFold archives. Use 7-Zip 26.06 with `-t7z -mx=9 -mmt=1 -ms=on`. All methods see identical files within a trial. Keep archive preparation separate from extraction timing.
- Use the [paired creation and folder commands](../balanced/README.md#reproduce). For creation, add `--original "$original" --all-orders --rounds 6` using the three builds above. Use a fresh output path for each run. Pin one worker to CPU 14 and eight workers to CPUs 0,2,4,6,8,10,12,14. For fixed archives, run [restore.py](../restore.py) with `--balanced-only --rounds 3` for the three-way comparison. Use `--pair balanced --compare-balanced --rounds 10` for alternating pairs. Repeat the backup pairs with `--threads 8` on the eight-worker archives. For folder results, use [groups.py](../groups.py) with `--balanced`.
- Medians exclude round zero. Orders rotate, with every ordering used once for creation. Peak memory is maximum process resident memory. Restore time includes CLI startup and file output. Every restored file was compared byte for byte outside the timer. Existing archives were tested separately and cross-restored by each QFold reader. Timing differences below 5% are inconclusive here. Physical disks and other machines can change results.
- The frame audit checked input lengths, CRCs and actual references. No frame grew. Of 224 mixed frames, 38 shrank with [one worker](frames.csv) and 30 with [eight workers](frames-8.csv). The number of retained sources rose from 47 to 52 and from 33 to 39 respectively. The eight-worker writer copied 50,122,446 bytes from earlier blocks, up from 46,380,457. Its longest dependency chain rose from 12 to 13 links. A longer chain can limit parallel work. Inspect these with [frames.py](../balanced/frames.py) using `--balanced-only --dependencies`. The text selection is a heuristic, so size improvements on these files do not guarantee smaller output for every input.
