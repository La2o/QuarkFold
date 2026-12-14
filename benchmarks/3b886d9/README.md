# Archive trials · QuarkFold dev 3b886d9

[Method and reproduction](../../BENCHMARKS.md) · [Individual files](#individual-files) · [Synthetic inputs](#synthetic-inputs)

[Calgary](#calgary) · [Canterbury](#canterbury) · [Large Corpus](#large-corpus) · [Silesia](#silesia) · [enwik9](#enwik9)

All 1,122 measured extractions matched the source files byte for byte. The tables show medians for 374 input and setting pairs. Each trial starts new processes. The CSVs include run order, input hashes, test memory and individual sample values.

[public.csv](public.csv) · [apps.csv](apps.csv) · [levels.csv](levels.csv) · [enwik.csv](enwik.csv) · [individual.csv](individual.csv) · [synthetic.csv](synthetic.csv)

Lower values mean fewer bytes, less time or less memory. Values above 100% mean expansion. Pack and unpack memory show peak working sets. GNU tar pipelines sum the two processes’ separate peaks, an upper bound. Test commands differ in coverage. Compare extraction times for a complete restore. QF CLI means a standard format made with QuarkFold. Bare tar is an uncompressed reference.

## Public corpora

### Calgary

3,251,493 input bytes. 34 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 851,640 | 26.19% | 684.73 | 30.39 | 28.64 | 110.9 | 20.7 |
| GNU tar + xz -6 | 853,108 | 26.24% | 541.62 | 30.46 | 29.28 | 62.9 | 20.6 |
| 7-Zip 7z -mx9 | 853,151 | 26.24% | 293.67 | 27.64 | 34.69 | 49.8 | 11.3 |
| QF CLI tar.lzma balanced | 855,746 | 26.32% | 552.05 | 30.72 | 38.31 | 49.8 | 9.2 |
| QF CLI tar.lz balanced | 855,759 | 26.32% | 556.57 | 36.68 | 44.44 | 49.9 | 10.2 |
| 7-Zip 7z -mx5 | 855,772 | 26.32% | 276.06 | 27.96 | 35.66 | 49.8 | 11.3 |
| QF CLI tar.xz balanced | 855,920 | 26.32% | 554.64 | 35.63 | 42.44 | 50.0 | 9.4 |
| QF CLI 7z balanced | 885,161 | 27.22% | 590.29 | 32.94 | 40.51 | 28.4 | 7.0 |
| QF CLI tar.bz2 balanced | 904,299 | 27.81% | 117.44 | 53.97 | 62.47 | 9.8 | 7.5 |
| RAR -m5 | 954,433 | 29.35% | 82.72 | 45.85 | 47.55 | 68.8 | 22.8 |
| QF CLI tar.zst small | 957,161 | 29.44% | 89.79 | 9.18 | 13.94 | 49.0 | 8.5 |
| RAR -m3 | 957,896 | 29.46% | 72.66 | 46.31 | 48.61 | 47.8 | 22.8 |
| 7-Zip 7z -mx1 | 963,851 | 29.64% | 55.20 | 18.79 | 24.25 | 21.6 | 11.9 |
| GNU tar + zstd -9 | 966,899 | 29.74% | 54.72 | 10.53 | 18.68 | 28.1 | 17.4 |
| QFold v5 small | 967,171 | 29.75% | 71.68 | 8.61 | 14.66 | 50.5 | 9.9 |
| GNU tar + xz -1 | 979,172 | 30.11% | 130.30 | 31.18 | 30.37 | 29.7 | 18.6 |
| QF CLI tar.br balanced | 990,128 | 30.45% | 80.28 | 10.93 | 16.22 | 19.7 | 8.7 |
| 7-Zip ZIP -mx5 | 1,029,221 | 31.65% | 89.04 | 19.16 | 26.50 | 48.3 | 7.7 |
| QFold v5 balanced | 1,045,720 | 32.16% | 14.63 | 7.74 | 13.01 | 31.1 | 10.2 |
| GNU tar + zstd -3 | 1,052,192 | 32.36% | 28.69 | 10.62 | 19.19 | 18.9 | 16.5 |
| QF CLI tar.zst balanced | 1,052,634 | 32.37% | 18.04 | 8.43 | 13.48 | 8.8 | 7.5 |
| bsdtar tar.zst | 1,052,655 | 32.37% | 20.76 | 12.37 | 12.81 | 9.3 | 8.0 |
| python zip | 1,068,892 | 32.87% | 153.74 | 59.74 | 61.17 | 14.0 | 15.9 |
| bsdtar zip | 1,069,343 | 32.89% | 95.92 | 14.46 | 14.15 | 6.2 | 6.2 |
| RAR -m1 | 1,074,560 | 33.05% | 52.10 | 45.80 | 49.05 | 43.0 | 23.3 |
| QF CLI tar.gz balanced | 1,075,169 | 33.07% | 40.63 | 10.68 | 16.42 | 5.9 | 5.5 |
| hatchzip zip | 1,076,394 | 33.10% | 51.16 | 12.10 | 32.48 | 8.5 | 10.3 |
| QF CLI zip balanced | 1,076,450 | 33.11% | 20.80 | 11.02 | 16.36 | 10.8 | 5.5 |
| QF CLI tar.zst fast | 1,171,014 | 36.01% | 15.49 | 8.21 | 14.27 | 6.5 | 6.1 |
| GNU tar + zstd -1 | 1,174,162 | 36.11% | 20.79 | 9.95 | 18.35 | 18.8 | 15.2 |
| QFold v5 fast | 1,184,751 | 36.44% | 10.94 | 7.57 | 12.43 | 12.5 | 10.5 |
| QF CLI tar.sz balanced | 1,688,366 | 51.93% | 13.32 | 8.08 | 13.04 | 5.5 | 5.5 |
| QF CLI tar.lz4 balanced | 1,698,677 | 52.24% | 13.65 | 7.07 | 12.58 | 5.9 | 5.6 |
| QF CLI tar balanced | 3,266,048 | 100.45% | 8.19 | 5.78 | 11.26 | 5.4 | 5.4 |

### Canterbury

2,810,784 input bytes. 54 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 7-Zip 7z -mx9 | 483,668 | 17.21% | 225.47 | 21.69 | 25.47 | 46.0 | 10.5 |
| QF CLI tar.lzma small | 484,967 | 17.25% | 544.73 | 23.21 | 28.13 | 62.0 | 10.0 |
| QF CLI tar.lz small | 484,980 | 17.25% | 535.95 | 27.40 | 33.22 | 62.2 | 10.0 |
| QF CLI tar.xz small | 485,084 | 17.26% | 538.56 | 27.59 | 33.38 | 62.3 | 9.4 |
| QF CLI 7z small | 485,361 | 17.27% | 540.71 | 23.08 | 28.96 | 46.2 | 10.1 |
| GNU tar + xz -6 | 485,576 | 17.28% | 476.50 | 24.57 | 23.39 | 58.4 | 19.5 |
| 7-Zip 7z -mx5 | 485,804 | 17.28% | 215.90 | 21.62 | 27.62 | 46.0 | 10.5 |
| GNU tar + xz -9e | 486,088 | 17.29% | 844.01 | 25.63 | 24.14 | 103.8 | 19.5 |
| QF CLI tar.lzma balanced | 486,910 | 17.32% | 499.22 | 24.15 | 30.28 | 46.2 | 10.0 |
| QF CLI tar.lz balanced | 486,923 | 17.32% | 509.55 | 27.90 | 32.79 | 46.2 | 10.1 |
| QF CLI tar.xz balanced | 487,028 | 17.33% | 527.74 | 27.71 | 36.34 | 46.3 | 9.3 |
| QF CLI 7z balanced | 493,161 | 17.55% | 515.80 | 26.12 | 27.59 | 30.7 | 7.1 |
| RAR -m5 | 510,782 | 18.17% | 67.49 | 40.88 | 41.35 | 69.0 | 22.7 |
| RAR -m3 | 514,484 | 18.30% | 58.42 | 39.85 | 41.52 | 48.0 | 22.7 |
| QF CLI tar.br small | 518,967 | 18.46% | 1,167.76 | 11.16 | 16.14 | 70.1 | 8.4 |
| QF CLI tar.bz2 balanced | 557,701 | 19.84% | 84.64 | 35.56 | 38.72 | 9.8 | 7.5 |
| 7-Zip 7z -mx1 | 563,949 | 20.06% | 44.11 | 16.41 | 18.68 | 18.3 | 11.0 |
| QF CLI tar.lzma fast | 568,342 | 20.22% | 72.43 | 21.98 | 25.28 | 13.5 | 7.1 |
| QF CLI tar.lz fast | 568,355 | 20.22% | 74.53 | 27.18 | 30.54 | 13.5 | 7.1 |
| QF CLI tar.bz2 small | 568,398 | 20.22% | 84.92 | 35.98 | 43.56 | 11.8 | 8.6 |
| QF CLI tar.xz fast | 568,468 | 20.22% | 72.42 | 26.67 | 30.64 | 13.6 | 6.8 |
| GNU tar + xz -1 | 568,504 | 20.23% | 94.07 | 24.80 | 25.15 | 26.0 | 17.8 |
| QF CLI tar.br balanced | 568,791 | 20.24% | 55.78 | 8.99 | 11.89 | 17.6 | 8.3 |
| QF CLI 7z fast | 570,116 | 20.28% | 78.69 | 23.13 | 27.75 | 12.6 | 7.1 |
| QF CLI tar.bz2 fast | 584,634 | 20.80% | 84.18 | 33.31 | 39.16 | 6.5 | 5.6 |
| QF CLI tar.zst small | 592,686 | 21.09% | 81.32 | 8.59 | 11.60 | 48.4 | 8.0 |
| GNU tar + zstd -9 | 593,750 | 21.12% | 49.88 | 10.51 | 19.49 | 27.3 | 16.7 |
| QFold v5 small | 598,098 | 21.28% | 65.09 | 8.98 | 12.67 | 39.6 | 9.1 |
| QFold legacy dedup | 629,736 | 22.40% | 12.64 | 8.32 | 12.47 | 29.5 | 5.9 |
| QFold legacy deep | 629,736 | 22.40% | 14.51 | 9.33 | 11.18 | 29.9 | 5.9 |
| QFold v5 balanced | 630,019 | 22.41% | 12.60 | 7.80 | 10.60 | 29.9 | 9.4 |
| GNU tar + zstd -3 | 632,120 | 22.49% | 26.16 | 9.99 | 18.65 | 18.0 | 16.1 |
| QF CLI tar.zst balanced | 632,879 | 22.52% | 16.01 | 8.53 | 11.74 | 8.7 | 7.5 |
| bsdtar tar.zst | 632,885 | 22.52% | 15.13 | 11.23 | 10.91 | 9.3 | 7.9 |
| QF CLI tar.br fast | 666,020 | 23.70% | 25.50 | 9.99 | 13.98 | 9.3 | 8.0 |
| RAR -m1 | 673,552 | 23.96% | 51.59 | 43.26 | 43.67 | 42.5 | 23.8 |
| 7-Zip ZIP -mx5 | 681,407 | 24.24% | 61.53 | 15.16 | 17.55 | 47.2 | 7.7 |
| GNU tar + zstd -1 | 690,668 | 24.57% | 21.41 | 9.89 | 18.69 | 17.9 | 14.8 |
| QF CLI tar.zst fast | 693,374 | 24.67% | 12.81 | 8.32 | 11.65 | 6.5 | 6.1 |
| QFold v5 fast | 694,875 | 24.72% | 10.75 | 7.71 | 11.62 | 11.5 | 9.6 |
| QF CLI zip small | 730,215 | 25.98% | 127.72 | 9.27 | 12.76 | 9.9 | 5.5 |
| python zip | 732,278 | 26.05% | 129.01 | 55.12 | 52.47 | 14.3 | 16.2 |
| QF CLI tar.gz small | 733,234 | 26.09% | 177.98 | 8.80 | 14.53 | 5.8 | 5.5 |
| bsdtar zip | 737,209 | 26.23% | 71.26 | 13.14 | 12.36 | 6.2 | 6.2 |
| hatchzip zip | 745,447 | 26.52% | 35.75 | 9.49 | 29.21 | 8.4 | 9.5 |
| QF CLI zip balanced | 745,585 | 26.53% | 16.88 | 9.20 | 13.06 | 9.9 | 5.5 |
| QF CLI tar.gz balanced | 746,541 | 26.56% | 29.87 | 8.93 | 12.01 | 5.8 | 5.5 |
| QF CLI tar.gz fast | 1,151,534 | 40.97% | 12.87 | 9.63 | 13.16 | 5.8 | 5.5 |
| QF CLI zip fast | 1,152,538 | 41.00% | 10.92 | 11.90 | 13.46 | 9.8 | 5.5 |
| QF CLI tar.lz4 balanced | 1,234,343 | 43.91% | 11.39 | 6.58 | 10.02 | 5.9 | 5.6 |
| QF CLI tar.lz4 small | 1,234,343 | 43.91% | 11.92 | 6.81 | 10.17 | 5.9 | 5.6 |
| QF CLI tar.lz4 fast | 1,234,343 | 43.91% | 11.48 | 6.64 | 10.23 | 5.9 | 5.6 |
| QF CLI tar.sz balanced | 1,279,943 | 45.54% | 11.07 | 7.89 | 10.99 | 5.5 | 5.5 |
| QF CLI tar balanced | 2,821,632 | 100.39% | 7.91 | 5.94 | 9.03 | 5.5 | 5.3 |

### Large Corpus

11,159,482 input bytes. 14 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 2,555,756 | 22.90% | 2,956.10 | 59.36 | 62.06 | 179.4 | 37.2 |
| GNU tar + xz -6 | 2,557,960 | 22.92% | 2,928.95 | 59.23 | 60.92 | 118.7 | 34.5 |
| QF CLI tar.zst small | 2,848,025 | 25.52% | 476.26 | 16.96 | 20.91 | 59.5 | 9.5 |
| QFold v5 small | 2,895,881 | 25.95% | 143.95 | 10.02 | 13.37 | 130.7 | 19.4 |
| GNU tar + zstd -9 | 2,927,085 | 26.23% | 193.67 | 16.75 | 27.34 | 37.6 | 18.8 |
| QFold v5 balanced | 3,111,675 | 27.88% | 26.27 | 9.94 | 13.26 | 41.8 | 19.7 |
| QFold legacy deep | 3,111,920 | 27.89% | 29.21 | 9.75 | 13.23 | 41.8 | 19.5 |
| QFold legacy dedup | 3,111,920 | 27.89% | 23.59 | 10.16 | 13.27 | 41.5 | 19.5 |
| GNU tar + xz -1 | 3,138,156 | 28.12% | 184.28 | 39.51 | 47.57 | 61.4 | 30.8 |
| GNU tar + zstd -3 | 3,220,272 | 28.86% | 56.61 | 15.56 | 25.49 | 30.0 | 16.8 |
| QF CLI tar.zst balanced | 3,221,116 | 28.86% | 36.72 | 16.92 | 20.64 | 21.7 | 7.5 |
| GNU tar + zstd -1 | 3,475,362 | 31.14% | 37.26 | 15.87 | 25.90 | 27.0 | 15.3 |
| QF CLI tar.zst fast | 3,477,012 | 31.16% | 17.22 | 14.72 | 17.58 | 21.9 | 6.1 |
| QFold v5 fast | 3,481,908 | 31.20% | 14.64 | 9.43 | 12.46 | 21.7 | 20.1 |

### Silesia

211,938,580 input bytes. 36 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 48,447,820 | 22.86% | 55,481.08 | 937.97 | 1,062.24 | 1091.6 | 332.9 |
| 7-Zip 7z -mx9 | 48,688,206 | 22.97% | 28,934.71 | 1,056.60 | 1,096.66 | 2088.9 | 255.9 |
| QF CLI 7z balanced | 49,207,166 | 23.22% | 45,307.72 | 1,407.77 | 1,500.71 | 98.4 | 14.3 |
| GNU tar + xz -6 | 49,502,096 | 23.36% | 7,791.66 | 199.30 | 490.90 | 998.4 | 316.0 |
| 7-Zip 7z -mx5 | 49,597,377 | 23.40% | 15,152.15 | 740.20 | 796.06 | 908.8 | 257.4 |
| QF CLI tar.xz balanced | 49,964,932 | 23.58% | 38,665.57 | 1,738.40 | 1,776.22 | 98.3 | 14.3 |
| QF CLI tar.lzma balanced | 49,968,659 | 23.58% | 39,319.86 | 1,435.72 | 1,457.01 | 98.2 | 14.2 |
| QF CLI tar.lz balanced | 49,968,672 | 23.58% | 39,302.29 | 1,768.20 | 1,774.98 | 98.2 | 14.2 |
| RAR -m5 | 53,136,998 | 25.07% | 3,401.54 | 336.75 | 367.06 | 584.7 | 56.4 |
| RAR -m3 | 54,211,743 | 25.58% | 2,048.38 | 341.80 | 382.10 | 309.6 | 56.4 |
| QF CLI tar.bz2 balanced | 55,375,713 | 26.13% | 8,067.72 | 3,049.35 | 3,104.20 | 10.3 | 7.5 |
| QFold v5 small | 57,830,052 | 27.29% | 1,175.23 | 32.46 | 88.97 | 204.3 | 38.0 |
| QF CLI tar.zst small | 58,052,026 | 27.39% | 1,349.49 | 146.76 | 208.06 | 551.4 | 9.6 |
| GNU tar + xz -1 | 58,801,640 | 27.74% | 1,129.41 | 136.18 | 362.41 | 126.3 | 134.3 |
| 7-Zip 7z -mx1 | 59,126,539 | 27.90% | 720.97 | 207.86 | 224.22 | 43.8 | 23.6 |
| GNU tar + zstd -9 | 59,184,813 | 27.93% | 552.94 | 123.21 | 213.90 | 304.2 | 18.9 |
| QFold legacy deep | 63,588,462 | 30.00% | 183.84 | 32.09 | 111.88 | 84.5 | 38.8 |
| QFold legacy dedup | 63,588,462 | 30.00% | 102.71 | 30.49 | 74.81 | 81.6 | 38.7 |
| QFold v5 balanced | 63,591,101 | 30.00% | 103.57 | 32.36 | 75.41 | 81.8 | 38.3 |
| 7-Zip ZIP -mx5 | 65,636,396 | 30.97% | 4,345.74 | 601.49 | 643.63 | 92.7 | 8.4 |
| QF CLI tar.zst balanced | 66,217,133 | 31.24% | 103.62 | 153.90 | 214.83 | 139.1 | 7.6 |
| GNU tar + zstd -3 | 66,217,181 | 31.24% | 375.85 | 126.97 | 218.93 | 119.1 | 16.9 |
| bsdtar tar.zst | 66,497,519 | 31.38% | 689.83 | 164.12 | 219.57 | 9.4 | 8.1 |
| RAR -m1 | 66,682,486 | 31.46% | 670.11 | 333.44 | 354.30 | 280.7 | 56.0 |
| bsdtar zip | 68,198,883 | 32.18% | 4,520.36 | 232.68 | 290.59 | 6.2 | 6.2 |
| python zip | 68,221,753 | 32.19% | 5,597.06 | 575.35 | 609.53 | 14.4 | 19.7 |
| QF CLI zip balanced | 68,896,184 | 32.51% | 1,819.93 | 267.34 | 330.86 | 17.0 | 5.5 |
| hatchzip zip | 68,896,369 | 32.51% | 1,976.67 | 88.72 | 145.11 | 9.2 | 10.1 |
| QF CLI tar.gz balanced | 68,915,321 | 32.52% | 1,928.42 | 268.83 | 335.62 | 5.8 | 5.5 |
| QFold v5 fast | 68,927,126 | 32.52% | 72.56 | 29.27 | 73.19 | 72.5 | 39.5 |
| QF CLI tar.br balanced | 69,433,357 | 32.76% | 3,674.19 | 360.08 | 406.23 | 48.1 | 10.7 |
| GNU tar + zstd -1 | 73,306,132 | 34.59% | 371.79 | 112.39 | 214.44 | 40.2 | 15.4 |
| QF CLI tar.zst fast | 73,306,178 | 34.59% | 71.57 | 138.08 | 197.15 | 49.2 | 6.2 |
| QF CLI tar.lz4 balanced | 101,809,576 | 48.04% | 340.02 | 82.88 | 143.05 | 6.0 | 5.6 |
| QF CLI tar.sz balanced | 103,114,145 | 48.65% | 305.64 | 126.10 | 196.12 | 5.5 | 5.5 |
| QF CLI tar balanced | 211,948,544 | 100.00% | 89.60 | 28.39 | 88.54 | 5.4 | 5.3 |

### enwik9

1,000,000,000 input bytes. 12 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 214,153,760 | 21.42% | 117,711.12 | 1,198.54 | 2,472.38 | 4537.6 | 1442.6 |
| GNU tar + xz -6 | 233,402,544 | 23.34% | 45,795.21 | 488.88 | 1,840.76 | 1044.3 | 935.7 |
| QF CLI tar.zst small | 266,009,619 | 26.60% | 5,634.14 | 754.46 | 1,034.87 | 552.5 | 9.5 |
| GNU tar + zstd -9 | 272,227,886 | 27.22% | 2,525.76 | 653.22 | 1,187.86 | 315.3 | 18.7 |
| QFold v5 small | 281,050,055 | 28.11% | 6,165.79 | 123.35 | 356.63 | 192.6 | 31.0 |
| GNU tar + xz -1 | 292,654,960 | 29.27% | 5,396.77 | 470.98 | 1,767.16 | 117.9 | 132.5 |
| GNU tar + zstd -3 | 312,103,264 | 31.21% | 2,031.62 | 770.79 | 1,142.79 | 114.2 | 16.8 |
| QF CLI tar.zst balanced | 312,103,265 | 31.21% | 563.27 | 768.38 | 1,121.93 | 130.8 | 7.5 |
| QFold v5 balanced | 314,934,246 | 31.49% | 419.84 | 110.72 | 321.09 | 69.7 | 31.8 |
| GNU tar + zstd -1 | 356,912,232 | 35.69% | 1,661.90 | 499.83 | 1,165.05 | 38.3 | 15.3 |
| QF CLI tar.zst fast | 356,912,240 | 35.69% | 333.33 | 700.07 | 933.90 | 40.4 | 6.1 |
| QFold v5 fast | 357,527,483 | 35.75% | 330.99 | 100.92 | 308.55 | 59.6 | 33.2 |

## Supplementary folders

### rust-source

135,629 input bytes. 6 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 33,215 | 24.49% | 13.58 | 6.01 | 9.26 | 9.8 | 5.8 |
| QF CLI tar.zst small | 34,362 | 25.34% | 13.44 | 5.75 | 8.60 | 45.6 | 5.4 |
| QFold v5 balanced | 34,989 | 25.80% | 7.90 | 6.16 | 9.32 | 7.2 | 5.7 |
| QF CLI tar.zst balanced | 38,006 | 28.02% | 7.20 | 5.86 | 8.64 | 6.3 | 5.4 |
| QFold v5 fast | 39,904 | 29.42% | 7.34 | 6.10 | 8.97 | 6.0 | 5.8 |
| QF CLI tar.zst fast | 41,036 | 30.26% | 7.23 | 5.83 | 8.79 | 5.6 | 5.5 |

### extra-checks

70,704,505 input bytes. 6 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QF CLI tar.zst small | 67,659,916 | 95.69% | 153.36 | 21.31 | 43.47 | 339.3 | 9.6 |
| QFold v5 small | 67,675,625 | 95.72% | 87.83 | 19.65 | 39.13 | 199.9 | 42.1 |
| QFold v5 balanced | 67,798,672 | 95.89% | 40.63 | 19.19 | 37.77 | 85.8 | 42.1 |
| QF CLI tar.zst balanced | 67,805,631 | 95.90% | 51.06 | 20.75 | 37.37 | 141.1 | 7.6 |
| QFold v5 fast | 68,034,125 | 96.22% | 40.54 | 19.48 | 37.26 | 74.3 | 42.2 |
| QF CLI tar.zst fast | 68,034,970 | 96.22% | 41.08 | 21.89 | 37.57 | 61.4 | 6.2 |

## Individual files

Both columns use the same QuarkFold CLI on Balanced. Each file was archived separately. See [individual.csv](individual.csv) for memory and integrity-test measurements.

| File | QFold v5 bytes | tar.zst bytes | QFold create ms | tar.zst create ms | QFold extract ms | tar.zst extract ms |
|---|---:|---:|---:|---:|---:|---:|
| canterbury/alice29.txt | 53,515 | 55,926 | 7.44 | 6.74 | 6.59 | 6.35 |
| canterbury/asyoulik.txt | 49,919 | 50,133 | 7.06 | 6.70 | 6.60 | 6.14 |
| canterbury/cp.html | 8,039 | 8,556 | 6.82 | 6.08 | 6.46 | 5.99 |
| canterbury/fields.c | 3,232 | 3,492 | 6.50 | 6.06 | 6.36 | 5.91 |
| canterbury/grammar.lsp | 1,377 | 1,392 | 6.20 | 6.05 | 6.34 | 5.96 |
| canterbury/kennedy.xls | 111,145 | 111,424 | 7.63 | 7.81 | 7.11 | 7.16 |
| canterbury/lcet10.txt | 141,122 | 141,136 | 7.88 | 7.46 | 6.92 | 6.59 |
| canterbury/plrabn12.txt | 189,496 | 191,807 | 8.57 | 8.15 | 7.34 | 6.87 |
| canterbury/ptt5 | 53,653 | 54,517 | 7.13 | 6.76 | 6.76 | 6.45 |
| canterbury/sum | 13,038 | 13,472 | 6.44 | 6.11 | 6.44 | 6.10 |
| canterbury/xargs.1 | 1,880 | 1,927 | 6.22 | 6.16 | 6.61 | 5.98 |
| silesia/dickens | 3,605,505 | 3,664,350 | 21.33 | 40.75 | 11.20 | 18.40 |
| silesia/mozilla | 18,236,102 | 18,278,237 | 43.20 | 52.03 | 25.52 | 61.20 |
| silesia/mr | 2,580,842 | 3,547,989 | 28.70 | 36.86 | 12.09 | 17.97 |
| silesia/nci | 2,748,863 | 2,835,761 | 21.98 | 27.32 | 20.32 | 32.88 |
| silesia/ooffice | 3,052,097 | 3,136,448 | 21.66 | 33.62 | 10.19 | 15.51 |
| silesia/osdb | 3,486,832 | 3,501,624 | 20.77 | 31.88 | 10.91 | 17.20 |
| silesia/reymont | 1,909,014 | 1,946,774 | 16.16 | 27.95 | 9.60 | 13.61 |
| silesia/samba | 4,943,867 | 4,959,294 | 27.54 | 32.11 | 17.39 | 27.84 |
| silesia/sao | 4,786,472 | 5,544,253 | 26.69 | 41.78 | 11.16 | 16.06 |
| silesia/webster | 12,082,793 | 12,108,481 | 36.95 | 51.05 | 22.97 | 53.40 |
| silesia/x-ray | 3,780,665 | 6,085,582 | 26.19 | 44.73 | 11.01 | 17.57 |
| silesia/xml | 603,365 | 635,743 | 13.46 | 15.29 | 9.13 | 10.21 |
| rust-source/crates-app-src-drives.rs | 938 | 900 | 6.41 | 6.19 | 6.29 | 6.14 |
| rust-source/crates-app-src-icons.rs | 1,513 | 1,582 | 6.36 | 5.91 | 6.38 | 5.99 |
| rust-source/crates-app-src-main.rs | 3,290 | 3,516 | 6.72 | 6.57 | 6.67 | 6.64 |
| rust-source/crates-app-src-tasks.rs | 1,053 | 1,044 | 6.30 | 6.26 | 6.44 | 5.96 |
| rust-source/crates-app-src-theme.rs | 1,633 | 1,644 | 6.55 | 6.27 | 6.61 | 6.38 |
| rust-source/crates-app-src-view.rs | 6,687 | 7,454 | 7.14 | 6.34 | 6.74 | 6.22 |
| rust-source/crates-cli-src-main.rs | 1,737 | 1,745 | 6.33 | 5.86 | 6.41 | 6.12 |
| rust-source/crates-engine-src-lib.rs | 3,020 | 3,122 | 6.37 | 6.09 | 6.46 | 5.86 |
| rust-source/crates-engine-src-pack-auto.rs | 2,019 | 2,078 | 6.18 | 5.90 | 6.28 | 5.87 |
| rust-source/crates-engine-src-pack.rs | 4,623 | 4,923 | 6.50 | 5.94 | 6.23 | 5.86 |
| rust-source/crates-engine-src-qf-delta.rs | 892 | 854 | 5.98 | 5.87 | 6.31 | 5.88 |
| rust-source/crates-engine-src-qf-encoder.rs | 2,445 | 2,562 | 6.68 | 6.15 | 6.27 | 5.83 |
| rust-source/crates-engine-src-qf-rows.rs | 4,316 | 4,629 | 6.67 | 5.94 | 6.35 | 5.93 |
| rust-source/crates-engine-src-qf-shuffle.rs | 858 | 813 | 24.40 | 5.98 | 6.04 | 5.85 |
| rust-source/crates-engine-src-qf.rs | 2,791 | 2,927 | 6.16 | 5.76 | 6.15 | 5.77 |
| rust-source/crates-engine-src-read.rs | 3,071 | 3,250 | 6.30 | 5.72 | 6.41 | 5.79 |
| rust-source/crates-engine-tests-workflows.rs | 2,569 | 2,678 | 6.73 | 6.14 | 6.20 | 5.99 |
| extra-checks/code.7z | 23,089 | 22,992 | 6.28 | 5.91 | 6.23 | 5.87 |
| extra-checks/code.tar | 20,547 | 21,763 | 6.55 | 6.22 | 6.31 | 6.15 |
| extra-checks/QuarkFold-6bd4e9d.exe | 2,077,577 | 2,221,127 | 16.37 | 22.07 | 9.95 | 11.87 |
| extra-checks/QuarkFold-qfold.png | 96,974 | 103,023 | 8.48 | 7.82 | 7.57 | 7.40 |
| extra-checks/silesia.zip | 65,451,608 | 65,452,420 | 39.27 | 43.06 | 34.45 | 32.35 |

## Synthetic inputs

These are controlled stress tests. Shared content, structured numbers and noise each exercise different behavior. Keep these results separate from natural data.

### Project versions

38,934,150 input bytes. 28 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 7-Zip 7z -mx9 | 10,249,305 | 26.32% | 1,856.86 | 35.16 | 44.69 | 412.1 | 54.3 |
| GNU tar + xz -9e | 10,255,120 | 26.34% | 4,274.75 | 33.76 | 83.48 | 460.1 | 97.5 |
| 7-Zip 7z -mx5 | 10,259,270 | 26.35% | 1,496.27 | 34.88 | 43.12 | 371.0 | 54.3 |
| QFold v5 small | 11,234,335 | 28.85% | 36.55 | 9.83 | 30.38 | 152.4 | 21.0 |
| QFold v5 balanced | 11,249,003 | 28.89% | 27.66 | 9.81 | 31.10 | 41.4 | 21.0 |
| QFold legacy deep | 11,390,426 | 29.26% | 33.42 | 9.82 | 31.64 | 50.9 | 21.0 |
| QFold v5 fast | 11,712,337 | 30.08% | 30.29 | 9.75 | 30.05 | 31.4 | 21.4 |
| GNU tar + xz -1 | 37,800,852 | 97.09% | 788.04 | 33.02 | 98.51 | 137.7 | 24.5 |
| QF CLI tar.br balanced | 37,813,626 | 97.12% | 162.15 | 30.66 | 42.15 | 19.1 | 9.2 |
| QF CLI 7z balanced | 37,818,381 | 97.13% | 4,114.07 | 26.25 | 37.42 | 95.3 | 14.4 |
| QF CLI tar.xz balanced | 37,820,928 | 97.14% | 5,854.96 | 85.13 | 95.37 | 98.3 | 14.3 |
| GNU tar + xz -6 | 37,824,136 | 97.15% | 4,735.81 | 34.10 | 110.83 | 273.7 | 79.2 |
| QF CLI tar.zst small | 37,837,665 | 97.18% | 57.48 | 13.51 | 24.65 | 200.0 | 9.6 |
| GNU tar + zstd -9 | 37,837,739 | 97.18% | 93.91 | 14.23 | 51.88 | 103.6 | 18.8 |
| GNU tar + zstd -1 | 37,863,768 | 97.25% | 85.00 | 14.12 | 49.84 | 40.6 | 15.4 |
| QF CLI tar.zst fast | 37,863,784 | 97.25% | 27.74 | 12.68 | 23.19 | 57.2 | 6.2 |
| QFold legacy dedup | 37,887,108 | 97.31% | 28.86 | 15.78 | 27.68 | 104.8 | 41.3 |
| GNU tar + zstd -3 | 37,891,327 | 97.32% | 89.64 | 14.00 | 51.14 | 68.6 | 16.8 |
| QF CLI tar.zst balanced | 37,891,329 | 97.32% | 29.65 | 12.91 | 23.49 | 82.4 | 7.6 |
| RAR -m5 | 37,909,942 | 97.37% | 455.57 | 87.80 | 77.01 | 344.1 | 30.4 |
| QF CLI zip balanced | 37,935,833 | 97.44% | 175.33 | 13.19 | 23.07 | 56.6 | 5.5 |
| QF CLI tar.gz balanced | 37,943,894 | 97.46% | 476.42 | 14.50 | 24.14 | 5.8 | 5.5 |
| QF CLI tar.lz4 balanced | 38,061,392 | 97.76% | 29.73 | 12.90 | 24.12 | 5.9 | 5.6 |
| QF CLI tar.bz2 balanced | 38,074,986 | 97.79% | 2,168.41 | 1,115.47 | 1,123.64 | 9.8 | 7.5 |
| QF CLI tar.sz balanced | 38,086,260 | 97.82% | 24.98 | 13.09 | 23.27 | 5.5 | 5.5 |
| QF CLI tar.lzma balanced | 38,328,574 | 98.44% | 6,415.27 | 863.15 | 876.73 | 98.2 | 14.2 |
| QF CLI tar.lz balanced | 38,328,587 | 98.44% | 5,681.41 | 924.15 | 934.33 | 98.2 | 14.2 |
| QF CLI tar balanced | 38,938,112 | 100.01% | 20.17 | 9.92 | 20.06 | 5.4 | 5.3 |

### Shifted snapshots

8,421,376 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 1,081,895 | 12.85% | 14.74 | 6.63 | 14.64 | 28.9 | 8.7 |
| GNU tar + xz -6 | 1,084,368 | 12.88% | 253.19 | 16.83 | 30.05 | 111.9 | 30.5 |
| QF CLI tar.zst small | 1,178,714 | 14.00% | 16.93 | 7.24 | 11.26 | 55.4 | 9.5 |
| QFold v5 balanced | 1,212,669 | 14.40% | 12.34 | 6.66 | 14.36 | 14.5 | 8.9 |
| QFold v5 fast | 1,273,742 | 15.13% | 11.89 | 6.55 | 14.57 | 9.5 | 7.9 |
| QFold legacy deep | 1,607,742 | 19.09% | 13.07 | 6.89 | 14.62 | 21.0 | 8.1 |
| QF CLI tar.zst balanced | 3,221,441 | 38.25% | 12.26 | 6.87 | 10.79 | 18.9 | 7.4 |
| GNU tar + zstd -3 | 3,221,462 | 38.25% | 30.31 | 9.12 | 21.82 | 27.1 | 16.7 |
| QFold legacy dedup | 8,003,869 | 95.04% | 12.39 | 8.55 | 12.89 | 42.5 | 20.8 |
| QF CLI tar.zst fast | 8,426,204 | 100.06% | 11.91 | 7.18 | 11.14 | 22.6 | 6.0 |

### Duplicate ZIPs

12,587,240 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 3,147,036 | 25.00% | 21.45 | 7.25 | 17.59 | 52.2 | 8.8 |
| QFold v5 fast | 3,147,036 | 25.00% | 15.21 | 6.97 | 17.62 | 17.1 | 8.7 |
| QFold v5 balanced | 3,147,036 | 25.00% | 15.76 | 7.05 | 17.82 | 17.3 | 8.8 |
| QFold legacy dedup | 3,148,652 | 25.01% | 12.10 | 7.17 | 16.79 | 30.1 | 9.0 |
| QFold legacy deep | 3,148,652 | 25.01% | 18.32 | 7.76 | 17.84 | 31.0 | 9.0 |
| QF CLI tar.zst small | 3,149,322 | 25.02% | 20.32 | 7.66 | 12.14 | 61.2 | 9.4 |
| GNU tar + xz -6 | 3,150,232 | 25.03% | 600.14 | 18.18 | 36.50 | 121.9 | 36.4 |
| QF CLI tar.zst fast | 12,593,523 | 100.05% | 14.71 | 8.17 | 12.44 | 28.5 | 6.0 |
| GNU tar + zstd -3 | 12,593,560 | 100.05% | 37.84 | 10.76 | 25.24 | 39.7 | 16.6 |
| QF CLI tar.zst balanced | 12,593,563 | 100.05% | 14.49 | 8.14 | 13.05 | 31.9 | 7.4 |

### Random folder

8,388,608 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 8,388,822 | 100.00% | 15.59 | 8.13 | 10.24 | 100.7 | 13.8 |
| QFold v5 balanced | 8,388,896 | 100.00% | 14.74 | 8.06 | 10.45 | 42.4 | 13.9 |
| QFold v5 fast | 8,388,896 | 100.00% | 11.20 | 8.02 | 10.36 | 23.5 | 13.8 |
| QFold legacy dedup | 8,389,789 | 100.01% | 14.59 | 8.12 | 10.23 | 43.3 | 13.7 |
| QFold legacy deep | 8,389,789 | 100.01% | 12.23 | 8.01 | 10.20 | 42.8 | 13.7 |
| QF CLI tar.zst fast | 8,389,850 | 100.01% | 11.07 | 6.91 | 9.17 | 22.5 | 6.0 |
| QF CLI tar.zst small | 8,389,850 | 100.01% | 19.18 | 7.93 | 9.94 | 62.1 | 9.4 |
| GNU tar + zstd -3 | 8,389,852 | 100.01% | 30.26 | 9.51 | 20.44 | 32.3 | 16.6 |
| QF CLI tar.zst balanced | 8,389,854 | 100.01% | 11.60 | 7.11 | 9.50 | 23.6 | 7.4 |
| GNU tar + xz -6 | 8,390,428 | 100.02% | 1,094.52 | 17.28 | 31.10 | 118.8 | 37.4 |

### Telemetry

6,200,000 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -6 | 595,484 | 9.60% | 1,482.30 | 33.47 | 31.02 | 76.4 | 26.1 |
| QFold v5 small | 727,955 | 11.74% | 83.09 | 12.53 | 13.74 | 74.9 | 12.7 |
| QFold v5 fast | 734,149 | 11.84% | 13.33 | 8.96 | 10.21 | 18.3 | 13.7 |
| QFold v5 balanced | 734,149 | 11.84% | 16.89 | 9.04 | 10.44 | 38.3 | 14.1 |
| QFold legacy deep | 736,197 | 11.87% | 17.29 | 15.42 | 17.69 | 37.9 | 7.0 |
| QFold legacy dedup | 736,197 | 11.87% | 16.30 | 15.88 | 17.11 | 36.7 | 7.0 |
| GNU tar + zstd -3 | 1,001,479 | 16.15% | 33.72 | 12.76 | 18.24 | 21.6 | 16.5 |
| QF CLI tar.zst balanced | 1,038,953 | 16.76% | 19.18 | 11.41 | 13.16 | 8.7 | 7.5 |
| QF CLI tar.zst fast | 1,069,218 | 17.25% | 18.04 | 11.75 | 13.44 | 6.5 | 6.0 |
| QF CLI tar.zst small | 1,110,985 | 17.92% | 215.86 | 11.65 | 13.49 | 49.9 | 9.5 |

### sensor.csv

9,027,777 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 1,291,628 | 14.31% | 106.38 | 12.57 | 14.37 | 110.4 | 16.1 |
| QFold v5 balanced | 1,293,921 | 14.33% | 24.41 | 10.92 | 12.59 | 43.1 | 17.0 |
| QFold v5 fast | 1,293,921 | 14.33% | 16.91 | 10.07 | 12.38 | 23.4 | 17.1 |
| GNU tar + xz -6 | 1,592,444 | 17.64% | 2,004.24 | 80.12 | 81.94 | 99.4 | 31.5 |
| QF CLI tar.zst fast | 2,977,261 | 32.98% | 14.40 | 11.38 | 14.35 | 18.9 | 6.1 |
| QF CLI tar.zst small | 3,295,631 | 36.51% | 406.52 | 17.54 | 19.85 | 57.9 | 9.5 |
| QF CLI tar.zst balanced | 3,563,341 | 39.47% | 43.14 | 16.05 | 18.57 | 20.0 | 7.5 |
| GNU tar + zstd -3 | 3,563,343 | 39.47% | 63.74 | 17.80 | 22.16 | 28.0 | 16.7 |

### events.log

7,987,465 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 330,193 | 4.13% | 59.27 | 9.09 | 10.96 | 95.5 | 14.0 |
| QFold v5 fast | 330,907 | 4.14% | 11.92 | 7.94 | 9.96 | 17.9 | 14.5 |
| QFold v5 balanced | 330,907 | 4.14% | 16.29 | 7.98 | 9.88 | 37.4 | 14.6 |
| GNU tar + xz -6 | 571,456 | 7.15% | 1,853.38 | 36.85 | 35.36 | 94.0 | 29.4 |
| QF CLI tar.zst small | 864,327 | 10.82% | 172.21 | 10.15 | 12.66 | 49.7 | 9.5 |
| QF CLI tar.zst fast | 909,742 | 11.39% | 15.20 | 9.26 | 11.55 | 6.2 | 6.0 |
| GNU tar + zstd -3 | 1,002,469 | 12.55% | 36.32 | 11.93 | 19.53 | 23.1 | 16.5 |
| QF CLI tar.zst balanced | 1,013,239 | 12.69% | 17.92 | 9.79 | 12.14 | 8.5 | 7.5 |

### repeated.txt

8,400,000 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QF CLI tar.zst small | 818 | 0.01% | 15.78 | 7.94 | 10.48 | 53.7 | 9.4 |
| QF CLI tar.zst fast | 883 | 0.01% | 8.98 | 7.80 | 10.25 | 13.8 | 6.0 |
| GNU tar + zstd -3 | 885 | 0.01% | 27.39 | 8.09 | 22.07 | 23.0 | 14.5 |
| QF CLI tar.zst balanced | 890 | 0.01% | 9.97 | 7.80 | 10.17 | 15.2 | 7.4 |
| QFold v5 small | 1,081 | 0.01% | 12.38 | 7.15 | 9.35 | 89.8 | 13.6 |
| QFold v5 balanced | 1,310 | 0.02% | 9.56 | 6.58 | 8.99 | 31.1 | 13.7 |
| QFold v5 fast | 1,310 | 0.02% | 8.80 | 6.70 | 9.50 | 14.4 | 13.7 |
| GNU tar + xz -6 | 1,460 | 0.02% | 76.83 | 14.43 | 28.02 | 94.9 | 29.6 |

### noise.bin

8,388,608 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 8,388,804 | 100.00% | 19.21 | 8.58 | 10.68 | 102.2 | 13.8 |
| QFold v5 balanced | 8,388,879 | 100.00% | 15.39 | 8.45 | 10.77 | 43.2 | 13.8 |
| QFold v5 fast | 8,388,879 | 100.00% | 10.94 | 8.32 | 10.30 | 23.5 | 13.8 |
| GNU tar + zstd -3 | 8,389,338 | 100.01% | 31.36 | 9.90 | 21.20 | 32.3 | 16.6 |
| QF CLI tar.zst fast | 8,389,338 | 100.01% | 11.38 | 7.36 | 10.18 | 22.4 | 5.9 |
| QF CLI tar.zst small | 8,389,338 | 100.01% | 19.55 | 7.84 | 9.98 | 62.1 | 9.4 |
| QF CLI tar.zst balanced | 8,389,340 | 100.01% | 12.08 | 7.40 | 9.47 | 23.5 | 7.4 |
| GNU tar + xz -6 | 8,390,000 | 100.02% | 1,196.46 | 16.71 | 31.00 | 118.7 | 37.4 |

### equal-size

41,943,040 input bytes. 11 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 fast | 33,555,394 | 80.00% | 45.25 | 15.01 | 115.87 | 74.1 | 38.0 |
| QFold v5 small | 33,555,394 | 80.00% | 49.34 | 15.29 | 114.10 | 199.6 | 38.0 |
| QFold v5 balanced | 33,555,394 | 80.00% | 44.18 | 14.83 | 119.98 | 105.5 | 38.0 |
| 7-Zip 7z -mx5 | 33,559,681 | 80.01% | 2,340.94 | 34.21 | 128.24 | 374.1 | 79.4 |
| QFold legacy deep | 33,686,787 | 80.32% | 59.26 | 19.80 | 117.89 | 105.3 | 37.9 |
| QFold legacy dedup | 33,686,787 | 80.32% | 47.36 | 14.91 | 111.79 | 105.3 | 37.9 |
| QF CLI 7z small | 41,947,333 | 100.01% | 5,994.01 | 18.56 | 111.52 | 98.5 | 13.5 |
| QF CLI tar.zst small | 42,108,383 | 100.39% | 75.00 | 14.26 | 134.68 | 207.0 | 9.5 |
| QF CLI tar.zst balanced | 42,108,404 | 100.39% | 51.37 | 13.14 | 103.96 | 80.3 | 7.5 |
| QF CLI tar.zst fast | 42,108,411 | 100.39% | 51.45 | 13.44 | 106.20 | 58.7 | 6.0 |
| GNU tar + xz -6 | 42,109,968 | 100.40% | 5,250.67 | 36.52 | 174.07 | 280.5 | 85.8 |

### Edited binaries

1,622,016 input bytes. 11 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 180,683 | 11.14% | 9.22 | 6.17 | 12.52 | 11.7 | 6.4 |
| QF CLI 7z small | 181,596 | 11.20% | 94.47 | 8.01 | 10.37 | 35.9 | 8.1 |
| QF CLI tar.zst small | 181,667 | 11.20% | 12.84 | 5.89 | 8.97 | 47.3 | 6.7 |
| QF CLI tar.zst balanced | 181,781 | 11.21% | 8.38 | 6.08 | 8.92 | 8.0 | 6.7 |
| QFold legacy deep | 181,783 | 11.21% | 8.43 | 6.21 | 12.48 | 8.6 | 5.9 |
| QF CLI tar.zst fast | 181,802 | 11.21% | 7.33 | 5.85 | 9.22 | 6.4 | 6.0 |
| 7-Zip 7z -mx5 | 182,009 | 11.22% | 23.53 | 10.61 | 13.15 | 31.8 | 9.1 |
| GNU tar + xz -6 | 182,472 | 11.25% | 58.23 | 13.75 | 17.88 | 46.6 | 16.9 |
| QFold v5 balanced | 210,723 | 12.99% | 8.62 | 6.10 | 12.51 | 9.5 | 6.5 |
| QFold v5 fast | 210,761 | 12.99% | 8.52 | 6.06 | 12.21 | 6.9 | 6.5 |
| QFold legacy dedup | 891,332 | 54.95% | 8.97 | 5.77 | 9.17 | 16.1 | 5.8 |
