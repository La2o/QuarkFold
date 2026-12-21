# Matched preset results

[Method and limitations](README.md) · [Raw runs](runs.csv)

✅ marks the best measured value within each preset. One creation per setting. Restore time and peak memory are medians of three runs after warmup. Close timing differences are inconclusive.

## 915-file backup

1,034,421,668 bytes · [Chart](mix.svg)

### Balanced

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 599,706,444 | 340.87 | ✅ 1,475.62 | ✅ 143.25 | 43.19 | 2,894.04 | ✅ 668.53 | 70.84 |
| 7-Zip Normal · 5 | ✅ 562,670,274 | 4.00 | 112.34 | 1.82 | 40.88 | 246,527.13 | 8,781.07 | 378.80 |
| TAR + Zstd · 3 | 720,552,131 | ✅ 462.05 | 1,274.31 | 140.20 | 8.89 | ✅ 2,135.07 | 774.14 | 10.87 |
| ZIP Balanced | 749,923,058 | 93.63 | 551.14 | 25.75 | ✅ 7.19 | 10,536.05 | 1,789.92 | ✅ 10.17 |

### Fast

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Fast | ✅ 646,182,233 | 545.56 | ✅ 1,642.13 | 204.76 | 26.99 | 1,808.23 | ✅ 600.74 | 40.30 |
| 7-Zip Fast · 3 | 678,577,330 | 12.29 | 124.77 | 4.23 | 13.50 | 80,253.01 | 7,906.53 | 40.73 |
| TAR + Zstd · 1 | 747,179,804 | ✅ 770.51 | 1,498.57 | ✅ 213.96 | 7.52 | ✅ 1,280.33 | 658.29 | 8.82 |
| ZIP Fast | 824,070,169 | 226.67 | 486.17 | 46.09 | ✅ 7.14 | 4,352.20 | 2,029.12 | ✅ 8.61 |

### Small

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Small | 604,845,446 | 4.58 | 39.72 | 1.90 | 34.32 | 215,189.52 | 24,837.16 | 69.58 |
| 7-Zip Ultra · 9 | ✅ 542,185,542 | 3.06 | 127.67 | 1.45 | 263.16 | 322,779.36 | 7,726.76 | 2,696.63 |
| TAR + Zstd · 12 | 690,717,680 | ✅ 68.94 | ✅ 1,221.54 | ✅ 22.91 | 11.07 | ✅ 14,310.05 | ✅ 807.59 | 52.08 |
| ZIP Small | 746,683,256 | 54.84 | 515.14 | 15.25 | ✅ 7.25 | 17,989.29 | 1,915.03 | ✅ 8.60 |

## Silesia corpus

211,938,580 bytes · [Chart](silesia.svg)

### Balanced

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 61,598,675 | ✅ 265.25 | ✅ 1,049.48 | ✅ 188.15 | 13.93 | ✅ 762.01 | ✅ 192.59 | 25.34 |
| 7-Zip Normal · 5 | ✅ 49,235,398 | 3.69 | 154.13 | 2.84 | 38.61 | 54,718.29 | 1,311.36 | 374.17 |
| TAR + Zstd · 3 | 66,497,520 | 262.96 | 967.97 | 180.45 | 8.52 | 768.63 | 208.81 | 9.64 |
| ZIP Balanced | 68,896,184 | 87.63 | 486.60 | 59.15 | ✅ 5.89 | 2,306.44 | 415.38 | ✅ 6.46 |

### Fast

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Fast | 68,927,131 | 460.42 | 975.22 | ✅ 310.68 | 11.78 | 439.00 | 207.26 | 17.14 |
| 7-Zip Fast · 3 | ✅ 55,881,399 | 26.05 | 144.61 | 19.18 | 11.82 | 7,759.68 | 1,397.74 | 38.35 |
| TAR + Zstd · 1 | 73,221,813 | ✅ 471.46 | ✅ 983.54 | 308.57 | 6.89 | ✅ 428.72 | ✅ 205.50 | 7.20 |
| ZIP Fast | 94,127,188 | 265.33 | 455.20 | 147.49 | ✅ 5.93 | 761.78 | 444.02 | ✅ 6.59 |

### Small

| Setting | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Restore MiB ↓ | Create ms ↓ | Extract ms ↓ | Create MiB ↓ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold Small | ✅ 46,514,376 | 3.47 | 39.68 | 2.70 | 25.16 | 58,327.19 | 5,094.07 | 49.79 |
| 7-Zip Ultra · 9 | 48,295,081 | 3.47 | 148.81 | 2.68 | 202.71 | 58,237.01 | 1,358.25 | 2,031.79 |
| TAR + Zstd · 12 | 58,081,937 | ✅ 40.91 | ✅ 1,036.26 | ✅ 29.70 | 10.37 | ✅ 4,940.52 | ✅ 195.05 | 50.99 |
| ZIP Small | 67,577,075 | 37.70 | 487.25 | 25.68 | ✅ 5.95 | 5,361.82 | 414.82 | ✅ 6.39 |
