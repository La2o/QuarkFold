# Creation settings on Windows

[Methods and conclusions](README.md) · [Default settings](native.csv) · [CPU scaling](cpu.csv) · [ZIP and 7Z changes](defaults.csv)

## Program defaults

Three runs per program and format. Each side used its own default compression and thread settings. All times are medians in milliseconds. Smaller byte counts and lower times are better. Percent changes compare QuarkFold with the external program. Negative means QuarkFold was smaller or faster.

### Calgary

| Format | QuarkFold B | External B | Size change | QuarkFold create | External create | Time change | QuarkFold extract | External extract |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| ZIP | 1,076,450 | 1,029,221 | +4.59% | 19.98 | 98.01 | -79.61% | 16.94 | 26.41 |
| 7Z | 852,877 | 855,772 | -0.34% | 616.22 | 278.64 | +121.16% | 40.48 | 35.08 |
| TAR + Zstd | 1,052,634 | 1,052,192 | +0.04% | 18.88 | 30.86 | -38.80% | 14.38 | 20.74 |
| TAR + Gzip | 1,075,168 | 1,068,997 | +0.58% | 40.11 | 113.93 | -64.79% | 16.12 | 33.46 |
| TAR + Bzip2 | 903,427 | 890,788 | +1.42% | 121.22 | 146.61 | -17.31% | 61.11 | 79.72 |
| TAR + Brotli | 990,140 | 862,301 | +14.83% | 83.65 | 2,999.21 | -97.21% | 20.36 | 22.72 |
| TAR + XZ | 856,184 | 853,448 | +0.32% | 550.78 | 568.35 | -3.09% | 43.03 | 27.25 |
| TAR + LZMA | 856,009 | 853,268 | +0.32% | 593.07 | 554.22 | +7.01% | 37.52 | 39.29 |
| TAR | 3,266,048 | 3,266,560 | -0.02% | 8.98 | 16.40 | -45.27% | 11.92 | 16.84 |

### Canterbury

| Format | QuarkFold B | External B | Size change | QuarkFold create | External create | Time change | QuarkFold extract | External extract |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| ZIP | 745,585 | 681,407 | +9.42% | 16.59 | 71.56 | -76.82% | 12.73 | 18.36 |
| 7Z | 485,366 | 485,804 | -0.09% | 542.64 | 259.68 | +108.97% | 27.95 | 26.33 |
| TAR + Zstd | 632,879 | 632,120 | +0.12% | 14.74 | 23.83 | -38.16% | 12.86 | 16.99 |
| TAR + Gzip | 746,541 | 738,999 | +1.02% | 31.42 | 91.88 | -65.80% | 13.24 | 29.16 |
| TAR + Bzip2 | 557,701 | 568,639 | -1.92% | 83.08 | 96.79 | -14.16% | 40.19 | 52.55 |
| TAR + Brotli | 568,791 | 495,672 | +14.75% | 57.98 | 2,652.21 | -97.81% | 13.07 | 20.68 |
| TAR + XZ | 487,028 | 485,576 | +0.30% | 499.10 | 464.59 | +7.43% | 33.38 | 23.61 |
| TAR + LZMA | 486,910 | 485,451 | +0.30% | 476.65 | 470.54 | +1.30% | 31.20 | 35.51 |
| TAR | 2,821,632 | 2,826,240 | -0.16% | 8.01 | 15.02 | -46.69% | 9.98 | 15.65 |

### Large Corpus

| Format | QuarkFold B | External B | Size change | QuarkFold create | External create | Time change | QuarkFold extract | External extract |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| ZIP | 3,226,431 | 3,050,988 | +5.75% | 212.61 | 696.80 | -69.49% | 28.30 | 40.62 |
| 7Z | 2,555,473 | 2,571,827 | -0.64% | 3,110.60 | 1,548.12 | +100.93% | 74.97 | 58.68 |
| TAR + Zstd | 3,221,116 | 3,220,272 | +0.03% | 33.71 | 48.38 | -30.33% | 18.81 | 24.10 |
| TAR + Gzip | 3,227,613 | 3,259,173 | -0.97% | 281.79 | 784.11 | -64.06% | 22.95 | 62.22 |
| TAR + Bzip2 | 2,647,016 | 2,602,755 | +1.70% | 498.26 | 535.25 | -6.91% | 217.28 | 253.66 |
| TAR + Brotli | 3,329,346 | 2,573,725 | +29.36% | 363.26 | 12,456.96 | -97.08% | 26.26 | 39.36 |
| TAR + XZ | 2,571,420 | 2,557,960 | +0.53% | 3,242.37 | 2,762.65 | +17.36% | 96.65 | 54.39 |
| TAR + LZMA | 2,570,996 | 2,557,511 | +0.53% | 2,917.46 | 2,995.98 | -2.62% | 71.32 | 85.17 |
| TAR | 11,163,136 | 11,171,840 | -0.08% | 10.54 | 20.38 | -48.27% | 10.80 | 19.59 |

## Max CPU

Four rotated trials on Silesia per setting. The normal request is eight threads and Max CPU requests 16 on this PC. Worker utilization varies. Peak working set is in MiB.

| Format | Preset | Normal ms | Max ms | Normal MiB | Max MiB | Normal B | Max B |
|---|---|---:|---:|---:|---:|---:|---:|
| qfold | balanced | 104.37 | 85.77 | 83.3 | 145.1 | 63,591,101 | 63,591,101 |
| qfold | fast | 72.35 | 66.19 | 75.4 | 124.2 | 68,927,126 | 68,927,126 |
| tar.zst | balanced | 140.09 | 106.38 | 139.0 | 224.8 | 66,217,133 | 66,217,133 |
| tar.zst | fast | 82.18 | 71.78 | 49.6 | 81.5 | 73,306,178 | 73,306,178 |
| zip | balanced | 1,798.10 | 1,814.16 | 16.2 | 16.4 | 68,896,184 | 68,896,184 |
| zip | fast | 535.95 | 550.59 | 21.9 | 22.0 | 94,127,188 | 94,127,188 |

## New creation defaults

Three rotated trials per setting, eight requested threads. Previous is the development build before the default changes. Fast is an explicit override on the new build. Both .bin files are synthetic. The text file is a 64 MiB prefix of enwik9.

| Input | Format | Previous ms | New ms | Fast ms | Previous B | New B | Fast B |
|---|---|---:|---:|---:|---:|---:|---:|
| sparse.bin | zip | 128.95 | 127.76 | 71.37 | 14,054,342 | 14,056,484 | 15,065,354 |
| dense.bin | zip | 29.35 | 40.06 | 30.64 | 67,108,980 | 67,108,980 | 67,108,980 |
| text-prefix | zip | 717.99 | 726.00 | 214.87 | 24,764,855 | 24,764,855 | 35,391,148 |
| Calgary | 7z | 569.60 | 573.37 | 117.04 | 885,175 | 852,875 | 990,330 |
| Canterbury | 7z | 517.03 | 511.48 | 76.39 | 493,169 | 485,364 | 570,121 |
