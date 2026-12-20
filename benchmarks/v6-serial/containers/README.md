# Balanced v6 on ZIP collections and MPEG-4 video

On the **915-file mixed backup**, Balanced saved 2,401,819 bytes on one worker and 2,467,166 on eight. On one worker the gap to 7-Zip Ultra fell from 11.51% to 11.06%. Ultra still saved another 59,990,819 bytes. All results compare the same input files to the [previous build](../reuse/README.md) at `bd2d2f8`. The previous report used a different sample.

## Where the bytes went

- **ZIP collections.** Separate archives contained long, identical compressed regions about 21–28 MB apart. With the earlier 2 MiB blocks, eight blocks covered only 16 MiB. The writer can now choose 4 MiB blocks for a folder dominated by large ZIP containers. This brought the 19-file archive folder from 76.77 MB to 47.44 MB, within 1.18% of Ultra. The mixed backup already used 4 MiB blocks. The folder savings cannot be added to the mixed savings.
- **MPEG-4 Part 2.** The two large AVI files had frequent short matches. The writer checks for repeated video start codes in four regions before trying a five-byte minimum match with a larger Zstd hash table. A four-byte trial produced smaller files but slowed extraction. No video is transcoded. All restored bytes must match.
- **Compatibility.** Both changes use existing v6 blocks. The maximum distance remains eight blocks. The writer skips the wider layout with an explicit memory budget below 64 MiB. These are heuristics. Files containing unrelated data or different video codecs can behave differently.

## Creation and immediate extraction

This is a development candidate. **The no-slowdown goal is still open.** Mixed creation took 1.6% less time on one worker and 2.1% more on eight. Immediate extraction took 6.3% and 7.3% longer respectively. Peak memory during eight-worker creation grew 8.6%. The ZIP collection shrank 38.2% but peak restore memory rose from 14 to 41 MiB. Video took 28.6% longer to create and 8.0% longer to extract in these runs.

A separate trial required 16 start codes in each sample instead of two. [Video creation](sparse-video.csv) took 296 vs 305 ms and restore took 59.73 vs 61.88 ms. The [mixed backup](sparse-pair.csv) saved only 987,354 bytes and median restore took 671 vs 676 ms. Both comparisons used six measured pairs on one worker. We kept the two-marker candidate for further testing because the stricter filter lost most of the savings and did not establish a speed win.

| Input | Build | Archive bytes | Create ms | Create MiB/s | Create peak MiB | Restore ms | Restore peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|
| Video | Previous | 116,210,571 | 295.24 | 379.35 | 39.11 | 62.16 | 11.88 |
| Video | Candidate | 114,726,191 | 379.57 | 295.07 | 41.87 | 67.12 | 11.88 |
| ZIP collection | Previous | 76,766,428 | 74.04 | 1,080.49 | 30.83 | 41.35 | 14.04 |
| ZIP collection | Candidate | 47,442,545 | 75.85 | 1,054.67 | 53.51 | 49.72 | 41.09 |
| Backup ×1 | Previous | 604,578,145 | 3,162.97 | 311.89 | 71.16 | 1,185.98 | 43.21 |
| Backup ×1 | Candidate | 602,176,326 | 3,113.62 | 316.83 | 70.88 | 1,260.79 | 43.27 |
| Backup ×8 | Previous | 606,122,652 | 731.36 | 1,348.85 | 177.76 | 462.78 | 86.93 |
| Backup ×8 | Candidate | 603,655,486 | 746.50 | 1,321.49 | 193.11 | 496.49 | 90.94 |

[Archive collection](Archives.csv) · [Video](Video.csv) · [Mixed, one worker](create-1.csv) · [Mixed, eight workers](create-8.csv)

## Full extraction of existing archives

The three-way comparison put Balanced within 0.3% of the previous reader on the backup and about 12 times as fast as Ultra. In six additional pairs, restoring the candidate archive took 2.0% longer on one worker and 1.6% less time on eight. These results cover existing archives, separate from the immediate restores above.

The candidate requests zeroed storage when allocating a fresh input buffer. Silesia showed a 20.8% slowdown in the first run, even though its archives were byte-identical. [Ten alternating pairs](silesia-pair.csv) gave 214.11 vs 215.35 ms elapsed and 196.91 vs 196.92 ms CPU time. The initial slowdown did not repeat. Recheck on an idle, independent host before making speed claims.

| Input | Reader | Archive bytes | Restore ms | Restore MiB/s | CPU ms | Peak MiB |
|---|---|---:|---:|---:|---:|---:|
| Backup pairs ×1 | Previous | 604,578,145 | 604.87 | 1,630.93 | 557.56 | 43.00 |
| Backup pairs ×1 | Candidate | 602,176,326 | 616.97 | 1,598.95 | 568.80 | 43.17 |
| Backup pairs ×8 | Previous | 606,122,652 | 486.15 | 2,029.21 | 733.89 | 90.83 |
| Backup pairs ×8 | Candidate | 603,655,486 | 478.46 | 2,061.82 | 728.53 | 91.18 |
| Backup ×1 | Previous | 604,578,145 | 639.30 | 1,543.10 | 589.05 | 43.25 |
| Backup ×1 | Candidate | 602,176,326 | 641.17 | 1,538.58 | 591.15 | 43.12 |
| Backup ×1 | 7-Zip Ultra | 542,185,507 | 7,734.54 | 127.54 | 7,107.35 | 263.23 |
| Silesia ×1 | Previous | 61,598,670 | 183.31 | 1,102.62 | 168.54 | 13.98 |
| Silesia ×1 | Candidate | 61,598,670 | 221.38 | 912.98 | 203.63 | 13.89 |
| Silesia ×1 | 7-Zip Ultra | 48,295,078 | 1,463.70 | 138.09 | 1,344.30 | 202.85 |

[Mixed](mix.csv) · [Silesia](silesia.csv) · [Mixed pairs, one worker](mix-pair.csv) · [Mixed pairs, eight workers](mix-eight.csv)

## Individual folders

Each group was packed separately with one worker. Three groups shrank, eleven were unchanged, and Ultra produced the smallest archive in all fourteen. The candidate extracted faster than Ultra across all fourteen. The ZIP collection consistently restored more slowly than the previous build. The direction of the video timing changed between the immediate and standalone tests.

| Folder | Bytes saved vs previous | Candidate bytes | Ultra bytes | Previous ms | Candidate ms | Ultra ms |
|---|---:|---:|---:|---:|---:|---:|
| Archives | 29,323,883 | 47,442,545 | ✅ 46,890,346 | ✅ 39.37 | 48.31 | 165.54 |
| Binaries | 0 | 28,038,732 | ✅ 21,807,247 | ✅ 70.81 | 71.46 | 606.02 |
| CSV | 0 | 23,314,356 | ✅ 18,673,192 | 91.76 | ✅ 90.37 | 633.47 |
| Images | 0 | 19,011,254 | ✅ 18,249,030 | 20.65 | ✅ 19.95 | 303.26 |
| Manuals | 0 | 1,677,739 | ✅ 1,170,497 | 11.65 | ✅ 11.62 | 44.13 |
| Notes | 0 | 18,015,885 | ✅ 10,634,666 | ✅ 54.90 | 55.48 | 472.04 |
| NumPy | 0 | 65,266,862 | ✅ 64,356,365 | 38.81 | ✅ 38.66 | 315.77 |
| Office | 177,875 | 76,339,404 | ✅ 67,174,760 | ✅ 64.91 | 65.76 | 910.13 |
| PDF | 0 | 80,068,908 | ✅ 75,537,767 | 57.99 | ✅ 56.12 | 841.86 |
| Packages | 0 | 47,226,591 | ✅ 46,887,337 | 35.89 | ✅ 35.68 | 251.12 |
| Parquet | 0 | 69,446,709 | ✅ 64,610,820 | 82.85 | ✅ 82.13 | 1056.96 |
| Python | 0 | 3,122,678 | ✅ 1,597,745 | 23.77 | ✅ 23.48 | 83.65 |
| Source | 0 | 7,993,557 | ✅ 3,899,335 | 48.48 | ✅ 48.37 | 170.79 |
| Video | 1,484,380 | 114,726,191 | ✅ 100,857,999 | 64.10 | ✅ 59.10 | 1922.93 |

[All group runs](groups.csv). Check marks identify the lowest measured size and time in each group. Differences below 5% in elapsed time are inconclusive on this machine.

## Reproduction

- Linux release builds on a Ryzen 7 9800X3D running Ubuntu 24.04 under WSL 2. The working files stayed in RAM. These timings include CLI startup and file output. They exclude verification and are not estimates for physical drives. Peak memory is maximum process resident memory.
- Freeze the input before testing. This mixed backup contained 1,034,421,668 bytes across 14 categories. The files and their paths remain private. Silesia is the public 12-file corpus of 211,938,580 bytes.
- Follow [archive preparation](../README.md#reproduction) for Balanced with both revisions. Use 7-Zip 26.06 with `-t7z -mx=9 -mmt=1 -ms=on`. Keep eight-worker QFold output in a separate folder. Follow the [paired and folder commands](../balanced/README.md#reproduce) with four creation rounds for the backup at each worker count and six for the ZIP and video folders on one worker. Use the standalone folder names shown in the table.
- For [restore.py](../restore.py), use `--balanced-only --cpu-time --rounds 3` on each corpus, then `--pair balanced --compare-balanced --cpu-time --rounds 6` on the mixed backup with one and eight workers. Pin CPU 14 for one worker and 0,2,4,6,8,10,12,14 for eight. CPU time sums child user and system time. Check both generations can read each other's archives. Report medians after a separate warmup, alternating pairs or rotating three methods. Compare every restored tree byte for byte.
- Run [frames.py](../balanced/frames.py) with `--balanced-only --dependencies`. For the mixed backup 26 of 228 frames shrank on [one worker](frames.csv) and 28 on [eight workers](frames-8.csv). No frame grew, the longest chains stayed at eight and five links respectively, and the Silesia payloads were unchanged.
