# QuarkFold 0.14.0 benchmark results

[Method and limitations](README.md) · [Raw runs](runs.csv) · QFold v6 · 7-Zip 26.06 solid LZMA2 with type sorting on

✅ marks the best measured value within one preset, dataset and thread count. Exact ties share a check. Small timing differences and single runs are inconclusive.

Speeds use input bytes divided by elapsed time. Saved MiB/s measures space saved per second of creation. Peak memory uses process RSS. Round zero is excluded. Times and peak memory are medians when more than one run is available. Each full extraction was checked byte for byte outside the timer.

7-Zip used Fast 3, Normal 5 and Ultra 9 for the corresponding QFold presets. Thread counts are limits. Programs can use fewer threads. Graphics compare the two Balanced settings. Tables rank all tested formats under each preset.

## Mixed backup

1,039,770,416 bytes · 934 files · 1,495 folders

![Balanced comparison on Mixed backup](mix.svg)

### 1 thread

| Setting | Runs | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Peak MiB ↓<br>Create / extract |
|---|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 1 | 590,106,377 | 42.75<br>23.195 s | 1,069.53<br>0.927 s | 18.49 | 72.52 / 42.73 |
| 7-Zip Normal | 1 | ✅ 571,907,574 | 3.87<br>256.479 s | 128.54<br>7.714 s | 1.74 | 378.20 / 40.20 |
| TAR + Zstd 3 | 1 | 724,113,142 | ✅ 379.41<br>2.614 s | ✅ 1,107.86<br>0.895 s | ✅ 115.18 | 11.19 / 8.97 |
| ZIP Balanced | 1 | 752,620,988 | 91.72<br>10.811 s | 479.44<br>2.068 s | 25.33 | ✅ 10.29 / ✅ 7.33 |

### 8 threads

| Setting | Runs | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Peak MiB ↓<br>Create / extract |
|---|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 2 | 590,915,720 | 217.57<br>4.558 s | ✅ 1,962.51<br>0.505 s | 93.92 | 197.71 / 70.06 |
| 7-Zip Normal | 2 | ✅ 572,868,839 | 15.10<br>65.658 s | 280.12<br>3.540 s | 6.78 | 2,163.70 / 1,460.03 |
| TAR + Zstd 3 | 2 | 722,508,270 | ✅ 1,708.44<br>0.580 s | 996.48<br>0.995 s | ✅ 521.29 | 231.75 / 8.98 |
| ZIP Balanced | 2 | 752,620,988 | 119.05<br>8.330 s | 494.51<br>2.005 s | 32.88 | ✅ 127.81 / ✅ 7.31 |

## Silesia corpus

211,938,580 bytes · 12 files · 1 folders

![Balanced comparison on Silesia corpus](silesia.svg)

### 1 thread

| Setting | Runs | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Peak MiB ↓<br>Create / extract |
|---|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 2 | 56,379,577 | 8.85<br>22.847 s | ✅ 718.99<br>0.281 s | 6.49 | 31.15 / 14.84 |
| 7-Zip Normal | 2 | ✅ 49,569,566 | 3.00<br>67.406 s | 108.81<br>1.858 s | 2.30 | 374.11 / 38.46 |
| TAR + Zstd 3 | 2 | 66,497,511 | ✅ 170.60<br>1.185 s | 632.95<br>0.319 s | ✅ 117.07 | 10.27 / 9.20 |
| ZIP Balanced | 2 | 68,896,184 | 60.39<br>3.347 s | 347.34<br>0.582 s | 40.76 | ✅ 7.01 / ✅ 6.68 |
| QFold Fast | 2 | 68,927,122 | ✅ 310.79<br>0.650 s | ✅ 741.21<br>0.273 s | ✅ 209.72 | 17.94 / 12.47 |
| 7-Zip Fast | 2 | ✅ 56,223,219 | 15.83<br>12.771 s | 108.22<br>1.868 s | 11.63 | 36.06 / 10.54 |
| TAR + Zstd 1 | 2 | 73,221,825 | 300.44<br>0.673 s | 689.18<br>0.293 s | 196.64 | 8.10 / 7.76 |
| ZIP Fast | 2 | 94,127,188 | 195.58<br>1.033 s | 313.50<br>0.645 s | 108.72 | ✅ 7.24 / ✅ 6.71 |
| QFold Small | 2 | ✅ 46,514,379 | 2.18<br>92.601 s | 29.77<br>6.790 s | 1.70 | 45.06 / 26.16 |
| 7-Zip Ultra | 2 | 48,686,805 | 2.53<br>79.908 s | 119.15<br>1.696 s | 1.95 | 2,085.94 / 208.62 |
| TAR + Zstd 12 | 2 | 58,081,928 | 31.69<br>6.377 s | ✅ 879.82<br>0.230 s | ✅ 23.01 | 51.67 / 11.35 |
| ZIP Small | 2 | 67,577,075 | ✅ 32.42<br>6.234 s | 401.43<br>0.503 s | 22.08 | ✅ 7.21 / ✅ 6.67 |

## Canterbury corpus

2,810,784 bytes · 11 files · 1 folders

![Balanced comparison on Canterbury corpus](canterbury.svg)

### 1 thread

| Setting | Runs | Archive bytes ↓ | Create MiB/s ↑ | Extract MiB/s ↑ | Saved MiB/s ↑ | Peak MiB ↓<br>Create / extract |
|---|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 2 | 582,175 | 11.12<br>0.241 s | ✅ 368.52<br>0.007 s | 8.82 | 15.47 / 7.78 |
| 7-Zip Normal | 2 | ✅ 483,899 | 4.41<br>0.608 s | 101.32<br>0.026 s | 3.65 | 39.91 / 8.80 |
| TAR + Zstd 3 | 2 | 632,879 | ✅ 150.14<br>0.018 s | 340.53<br>0.008 s | ✅ 116.34 | 10.36 / 9.11 |
| ZIP Balanced | 2 | 745,585 | 60.95<br>0.044 s | 272.30<br>0.010 s | 44.78 | ✅ 7.26 / ✅ 6.73 |
| QFold Fast | 2 | 694,875 | 203.10<br>0.013 s | ✅ 436.16<br>0.006 s | 152.89 | 8.52 / 7.73 |
| 7-Zip Fast | 2 | ✅ 554,871 | 24.22<br>0.111 s | 102.14<br>0.026 s | 19.44 | 28.74 / 8.75 |
| TAR + Zstd 1 | 2 | 693,440 | ✅ 209.58<br>0.013 s | 404.79<br>0.007 s | ✅ 157.88 | 7.98 / 7.80 |
| ZIP Fast | 2 | 1,152,538 | 174.59<br>0.015 s | 249.89<br>0.011 s | 103.00 | ✅ 7.19 / ✅ 6.80 |
| QFold Small | 2 | ✅ 416,848 | 2.38<br>1.128 s | 22.20<br>0.121 s | 2.02 | 24.55 / 17.79 |
| 7-Zip Ultra | 2 | 482,708 | 4.11<br>0.652 s | 103.17<br>0.026 s | 3.40 | 39.75 / 8.72 |
| TAR + Zstd 12 | 2 | 592,699 | ✅ 21.91<br>0.122 s | ✅ 321.78<br>0.008 s | ✅ 17.29 | 50.08 / 9.66 |
| ZIP Small | 2 | 730,215 | 9.59<br>0.279 s | 270.74<br>0.010 s | 7.10 | ✅ 7.21 / ✅ 6.82 |
