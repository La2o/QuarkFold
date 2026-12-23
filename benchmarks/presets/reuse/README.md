# Balanced v6 on a mixed backup

**The archive shrank by 460,088 bytes (0.076%) at both worker limits.** Against 7-Zip Normal, the size gap went from 2.78% to 2.70% with one worker and from 2.24% to 2.16% with eight. The [earlier 2.86% result](../decimal/README.md) used different files. All comparisons here use the same 934-file snapshot.

Eight-worker peak creation memory on the backup fell **6.8%**. One-worker Notes creation took **11.2% less time**. Backup creation took 1.3% less time on one worker and 5.3% longer on eight. Immediate eight-worker extraction took 10.2% longer in the six-pair run. In a [ten-pair repeat](repeat-8.csv), eight-worker creation took 720.66 vs 689.19 ms and immediate extraction took 473.63 vs 452.29 ms. Peak memory fell from 207.13 to 189.30 MiB during creation and from 74.59 to 69.49 MiB during extraction. The comparison of existing archives below timed extraction separately.

The smaller CSV and Notes archives cost more to extract on one worker. Immediate extraction took 7.2% and 7.5% longer respectively. A discarded search for long decimal values saved 1,076,512 bytes on the full backup but cost roughly 12% in creation time in a short, exploratory run.

## What changed

- The writer keeps the first decimal encoding while checking the ordinary alternative in the same buffer. A specialized loop rearranges eight-byte records in a single pass.
- When a numeric table includes repeated text, its row data can be large until compressed. The writer now checks the fully compressed result against the previous choice including the length prefix. When a row stream initially loses, the writer only tries this additional pass if the stream is at least 25% smaller than the input or the proportion of digits varies substantially across samples. The reader reuses its output buffer.
- Short Balanced jobs keep fewer buffers ready when every worker uses the same level. Large jobs with eight workers keep eight slots instead of growing to ten and shrinking again. The v6 format and the eight-block reference window stay unchanged.

## Creation and immediate extraction

| Input | Workers | Balanced | Archive bytes | Create ms | Create MiB/s | Saved MiB/s | Create peak MiB | Extract ms | Extract MiB/s | Extract peak MiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 1 | Previous | 607,995,805 | 2,930.70 | 338.3 | 140.5 | 72.34 | 734.67 | 1,349.7 | 44.27 |
| Backup | 1 | Candidate | 607,535,717 | 2,891.79 | 342.9 | 142.5 | 72.28 | 741.13 | 1,338.0 | 44.26 |
| Backup | 8 | Previous | 608,805,148 | 685.18 | 1,447.2 | 599.8 | 199.24 | 455.04 | 2,179.1 | 74.65 |
| Backup | 8 | Candidate | 608,345,060 | 721.76 | 1,373.9 | 570.1 | 185.78 | 501.60 | 1,976.9 | 69.45 |
| Notes | 1 | Previous | 8,351,323 | 485.84 | 98.8 | 82.4 | 14.48 | 48.03 | 999.4 | 13.42 |
| Notes | 1 | Candidate | 8,111,104 | 431.36 | 111.3 | 93.3 | 14.98 | 51.62 | 929.9 | 10.64 |
| Notes | 8 | Previous | 8,427,568 | 65.24 | 735.8 | 612.6 | 99.98 | 26.21 | 1,831.2 | 42.09 |
| Notes | 8 | Candidate | 8,111,104 | 68.20 | 703.8 | 590.4 | 77.55 | 26.86 | 1,787.0 | 38.60 |
| CSV | 1 | Previous | 53,400,165 | 629.04 | 203.5 | 122.5 | 19.40 | 115.00 | 1,113.0 | 10.83 |
| CSV | 1 | Candidate | 53,032,972 | 633.26 | 202.1 | 122.3 | 20.41 | 123.28 | 1,038.3 | 13.08 |
| CSV | 8 | Previous | 53,400,165 | 149.45 | 856.4 | 515.7 | 102.65 | 58.91 | 2,172.7 | 40.80 |
| CSV | 8 | Candidate | 53,032,972 | 142.75 | 896.7 | 542.4 | 101.89 | 58.29 | 2,196.0 | 43.74 |
| Silesia | 1 | Previous | 61,598,670 | 761.47 | 265.4 | 188.3 | 25.51 | 180.50 | 1,119.8 | 13.98 |
| Silesia | 1 | Candidate | 61,598,670 | 756.02 | 267.3 | 189.6 | 25.42 | 179.54 | 1,125.7 | 13.95 |
| Silesia | 8 | Previous | 61,630,520 | 140.20 | 1,441.7 | 1,022.4 | 95.06 | 85.00 | 2,377.9 | 46.05 |
| Silesia | 8 | Candidate | 61,630,520 | 141.52 | 1,428.2 | 1,012.9 | 95.22 | 83.21 | 2,429.1 | 46.02 |

Median of six alternating pairs after one warmup pair. MiB/s uses source size. Saved MiB/s uses source bytes minus archive bytes divided by creation time. Both use 1,048,576 bytes per MiB. Memory figures are medians of peak process RSS. [Paired measurements](paired.csv) · [Frame checks](frames.csv)

## Existing archives against 7-Zip Normal

| Input | Workers | QFold bytes | Normal bytes | QFold size gap | Previous ms | Candidate ms | Normal ms | Candidate MiB/s | Normal MiB/s | Peak MiB QFold / Normal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 1 | 607,535,717 | 591,545,816 | +2.70% | 646.38 | 649.25 | 7,555.64 | 1,527.3 | 131.2 | 44.19 / 41.07 |
| Backup | 8 | 608,345,060 | 595,464,200 | +2.16% | 448.89 | 423.11 | 2,587.75 | 2,343.6 | 383.2 | 69.59 / 1482.23 |
| Notes | 1 | 8,111,104 | 7,437,802 | +9.05% | 48.57 | 52.41 | 369.65 | 915.9 | 129.9 | 10.58 / 38.74 |
| Notes | 8 | 8,111,104 | 7,437,802 | +9.05% | 26.42 | 27.36 | 383.64 | 1,754.7 | 125.1 | 37.56 / 60.78 |
| Silesia | 1 | 61,598,670 | 49,235,395 | +25.11% | 178.91 | 176.50 | 1,217.96 | 1,145.2 | 166.0 | 13.82 / 38.47 |
| Silesia | 8 | 61,630,520 | 49,267,035 | +25.09% | 79.42 | 78.12 | 858.66 | 2,587.4 | 235.4 | 45.93 / 247.22 |

Positive size gaps favor 7-Zip. Each reader ran first, second and third once after warmup. The timings include CLI startup and all file writes to RAM. Separate integrity tests and byte comparisons are outside the timer. Treat differences below 5% as inconclusive on this machine. [Rotations](restore.csv) · [7-Zip creation observations](normal.csv)

## Inputs and checks

- The RAM-backed backup contained 1,039,770,416 bytes in 14 categories. The isolated [category tests](categories.csv) checked 800 frames across both worker limits. CSV saved 367,193 bytes at each limit. Notes saved 240,219 and 316,464 bytes. The other 12 categories tied. The folder results do not add up to the full backup because framing changes.
- On the full backup, three of 227 frames shrank at each worker count and none grew. The 12-file Silesia corpus stayed byte-identical. All [84 generated tests](stress.csv) with different [periods and record widths](../decimal/stress.py) tied on size.
- Both readers restored the other writer's archives, including individual CSV and Notes folders. Both rejected a corrupted row length on full and selected restores at both worker counts, leaving no partial directory. The installed 0.13.0 reader on Windows verified generated tables and fixed-width values in Balanced and Small at both limits.
- Runs used Linux release builds of `1d4f272` and this candidate on an AMD Ryzen 7 9800X3D under Ubuntu 24.04 in WSL. The [paired runner](../../v6-real/run.py) used CPU 10 for single-worker runs. The [extraction comparison](../../v6-serial/restore.py) used CPU 14. Both allowed CPUs 0, 2, 4, 6, 8, 10, 12 and 14 for eight workers. Tests checked paths, types, lengths and bytes after extraction.
- 7-Zip 26.06 used solid Normal LZMA2 with `-mx=5 -m0=lzma2 -ms=on` and `-mmt=1` or `-mmt=8`. The reference archives were created once. Some of those creations overlapped other work, so their times are excluded from speed comparisons. The backup and Silesia eight-thread reference creations used CPUs 0–7.
