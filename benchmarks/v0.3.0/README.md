# Archive trials · QuarkFold 0.3.0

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
| GNU tar + xz -9e | 851,820 | 26.20% | 647.08 | 29.62 | 25.93 | 110.9 | 20.7 |
| 7-Zip 7z -mx9 | 853,151 | 26.24% | 240.69 | 27.11 | 32.55 | 49.8 | 11.3 |
| GNU tar + xz -6 | 853,520 | 26.25% | 520.75 | 29.46 | 26.32 | 62.9 | 20.7 |
| QF CLI tar.lzma balanced | 855,712 | 26.32% | 540.64 | 30.58 | 37.30 | 49.8 | 9.3 |
| QF CLI tar.lz balanced | 855,725 | 26.32% | 534.60 | 35.31 | 41.99 | 49.9 | 9.3 |
| 7-Zip 7z -mx5 | 855,772 | 26.32% | 225.33 | 26.89 | 33.87 | 49.8 | 11.3 |
| QF CLI tar.xz balanced | 855,888 | 26.32% | 534.45 | 35.27 | 42.24 | 50.0 | 10.2 |
| QF CLI 7z balanced | 885,171 | 27.22% | 574.61 | 32.09 | 38.54 | 28.4 | 7.0 |
| QF CLI tar.bz2 balanced | 904,576 | 27.82% | 114.71 | 53.20 | 61.03 | 9.8 | 7.5 |
| RAR -m5 | 954,433 | 29.35% | 77.68 | 43.18 | 46.64 | 68.8 | 22.8 |
| QF CLI tar.zst small | 957,159 | 29.44% | 86.84 | 7.95 | 12.92 | 49.0 | 8.5 |
| RAR -m3 | 957,896 | 29.46% | 67.84 | 43.77 | 47.09 | 47.6 | 22.8 |
| 7-Zip 7z -mx1 | 963,852 | 29.64% | 45.64 | 16.62 | 21.40 | 21.6 | 11.9 |
| GNU tar + zstd -9 | 966,899 | 29.74% | 52.85 | 9.96 | 17.86 | 28.2 | 17.5 |
| QFold v5 small | 967,171 | 29.75% | 65.79 | 7.76 | 12.66 | 50.5 | 9.9 |
| GNU tar + xz -1 | 979,172 | 30.11% | 125.55 | 30.23 | 27.73 | 29.8 | 18.7 |
| QF CLI tar.br balanced | 990,114 | 30.45% | 77.05 | 10.66 | 15.23 | 19.7 | 8.7 |
| 7-Zip ZIP -mx5 | 1,029,221 | 31.65% | 83.97 | 18.68 | 25.57 | 48.3 | 7.7 |
| QFold v5 balanced | 1,045,720 | 32.16% | 14.21 | 6.79 | 11.58 | 31.2 | 10.2 |
| GNU tar + zstd -3 | 1,052,190 | 32.36% | 26.57 | 9.82 | 17.62 | 19.0 | 16.6 |
| QF CLI tar.zst balanced | 1,052,632 | 32.37% | 17.42 | 8.18 | 13.24 | 8.7 | 7.5 |
| bsdtar tar.zst | 1,052,656 | 32.37% | 18.48 | 11.30 | 12.13 | 9.3 | 8.0 |
| python zip | 1,068,892 | 32.87% | 148.16 | 56.46 | 58.64 | 14.3 | 15.6 |
| bsdtar zip | 1,069,343 | 32.89% | 91.60 | 13.90 | 13.38 | 6.2 | 6.2 |
| RAR -m1 | 1,074,560 | 33.05% | 50.58 | 42.30 | 45.61 | 43.0 | 23.3 |
| QF CLI tar.gz balanced | 1,075,169 | 33.07% | 38.34 | 10.09 | 15.04 | 5.9 | 5.5 |
| hatchzip zip | 1,076,394 | 33.10% | 46.06 | 10.27 | 30.91 | 8.5 | 10.2 |
| QF CLI zip balanced | 1,076,450 | 33.11% | 18.11 | 10.41 | 15.50 | 11.0 | 5.5 |
| QF CLI tar.zst fast | 1,171,014 | 36.01% | 13.64 | 7.54 | 12.32 | 6.5 | 6.1 |
| GNU tar + zstd -1 | 1,174,163 | 36.11% | 19.63 | 9.30 | 17.81 | 18.9 | 15.2 |
| QFold v5 fast | 1,184,751 | 36.44% | 10.62 | 6.70 | 11.69 | 13.2 | 10.5 |
| QF CLI tar.sz balanced | 1,688,365 | 51.93% | 12.55 | 7.84 | 12.82 | 5.5 | 5.4 |
| QF CLI tar.lz4 balanced | 1,698,675 | 52.24% | 12.67 | 6.75 | 11.87 | 5.9 | 5.6 |
| QF CLI tar balanced | 3,266,048 | 100.45% | 7.68 | 5.74 | 11.28 | 5.4 | 5.3 |

### Canterbury

2,810,784 input bytes. 54 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 7-Zip 7z -mx9 | 483,668 | 17.21% | 231.12 | 21.93 | 26.90 | 46.0 | 10.5 |
| QF CLI tar.lzma small | 484,967 | 17.25% | 522.22 | 22.80 | 28.98 | 62.0 | 9.3 |
| QF CLI tar.lz small | 484,980 | 17.25% | 517.82 | 27.09 | 32.44 | 62.0 | 9.3 |
| QF CLI tar.xz small | 485,084 | 17.26% | 514.94 | 27.01 | 31.03 | 62.2 | 10.2 |
| QF CLI 7z small | 485,367 | 17.27% | 513.57 | 22.48 | 28.25 | 46.2 | 10.3 |
| GNU tar + xz -6 | 485,576 | 17.28% | 473.74 | 26.28 | 23.52 | 58.3 | 19.5 |
| 7-Zip 7z -mx5 | 485,804 | 17.28% | 218.26 | 21.72 | 25.93 | 46.0 | 10.5 |
| GNU tar + xz -9e | 486,088 | 17.29% | 853.60 | 25.29 | 22.96 | 103.7 | 19.5 |
| QF CLI tar.lzma balanced | 486,910 | 17.32% | 469.07 | 22.69 | 31.67 | 46.2 | 9.7 |
| QF CLI tar.lz balanced | 486,923 | 17.32% | 478.26 | 27.38 | 32.92 | 46.1 | 9.3 |
| QF CLI tar.xz balanced | 487,028 | 17.33% | 470.97 | 27.54 | 33.44 | 46.2 | 9.8 |
| QF CLI 7z balanced | 493,167 | 17.55% | 513.77 | 23.06 | 29.51 | 30.7 | 7.1 |
| RAR -m5 | 510,782 | 18.17% | 69.56 | 42.33 | 44.37 | 69.0 | 22.7 |
| RAR -m3 | 514,484 | 18.30% | 63.84 | 41.46 | 42.93 | 48.1 | 22.7 |
| QF CLI tar.br small | 518,967 | 18.46% | 1,126.01 | 10.55 | 15.46 | 70.1 | 8.4 |
| QF CLI tar.bz2 balanced | 557,701 | 19.84% | 81.23 | 35.58 | 41.67 | 9.8 | 7.5 |
| 7-Zip 7z -mx1 | 563,949 | 20.06% | 39.63 | 14.92 | 17.70 | 18.3 | 11.0 |
| QF CLI tar.lzma fast | 568,342 | 20.22% | 69.63 | 21.22 | 24.66 | 13.5 | 6.7 |
| QF CLI tar.lz fast | 568,355 | 20.22% | 71.06 | 26.06 | 29.50 | 13.5 | 6.7 |
| QF CLI tar.bz2 small | 568,398 | 20.22% | 82.12 | 35.25 | 38.57 | 11.8 | 8.6 |
| QF CLI tar.xz fast | 568,468 | 20.22% | 70.43 | 25.77 | 28.63 | 13.6 | 7.2 |
| GNU tar + xz -1 | 568,504 | 20.23% | 88.68 | 25.30 | 23.69 | 25.9 | 17.8 |
| QF CLI tar.br balanced | 568,791 | 20.24% | 55.00 | 8.89 | 12.33 | 17.6 | 8.3 |
| QF CLI 7z fast | 570,121 | 20.28% | 75.29 | 22.39 | 25.78 | 12.6 | 7.1 |
| QF CLI tar.bz2 fast | 584,634 | 20.80% | 82.79 | 32.59 | 36.11 | 6.5 | 5.6 |
| QF CLI tar.zst small | 592,686 | 21.09% | 80.29 | 7.82 | 11.56 | 48.5 | 8.0 |
| GNU tar + zstd -9 | 593,750 | 21.12% | 45.46 | 9.88 | 17.07 | 27.2 | 16.6 |
| QFold v5 small | 598,098 | 21.28% | 67.28 | 7.87 | 11.17 | 39.6 | 9.1 |
| QFold legacy dedup | 629,736 | 22.40% | 11.88 | 7.53 | 11.29 | 29.4 | 5.9 |
| QFold legacy deep | 629,736 | 22.40% | 13.60 | 7.67 | 11.27 | 29.7 | 5.9 |
| QFold v5 balanced | 630,019 | 22.41% | 13.87 | 7.13 | 9.95 | 29.9 | 9.4 |
| GNU tar + zstd -3 | 632,120 | 22.49% | 23.72 | 9.50 | 16.85 | 18.0 | 16.1 |
| QF CLI tar.zst balanced | 632,879 | 22.52% | 14.88 | 7.78 | 11.57 | 8.7 | 7.4 |
| bsdtar tar.zst | 632,885 | 22.52% | 14.34 | 10.86 | 10.84 | 9.2 | 7.9 |
| QF CLI tar.br fast | 666,020 | 23.70% | 23.75 | 9.60 | 13.32 | 9.3 | 8.0 |
| RAR -m1 | 673,552 | 23.96% | 45.87 | 39.23 | 41.15 | 42.5 | 23.7 |
| 7-Zip ZIP -mx5 | 681,407 | 24.24% | 61.85 | 16.01 | 18.99 | 47.1 | 7.7 |
| GNU tar + zstd -1 | 690,668 | 24.57% | 19.82 | 9.55 | 18.74 | 17.9 | 14.8 |
| QF CLI tar.zst fast | 693,374 | 24.67% | 12.48 | 7.48 | 11.57 | 6.5 | 6.1 |
| QFold v5 fast | 694,875 | 24.72% | 10.43 | 6.82 | 9.80 | 12.0 | 9.5 |
| QF CLI zip small | 730,215 | 25.98% | 125.03 | 9.05 | 12.13 | 10.0 | 5.5 |
| python zip | 732,278 | 26.05% | 125.27 | 53.99 | 61.41 | 14.3 | 16.2 |
| QF CLI tar.gz small | 733,234 | 26.09% | 174.81 | 8.52 | 13.54 | 5.9 | 5.4 |
| bsdtar zip | 737,209 | 26.23% | 66.53 | 13.59 | 12.45 | 6.2 | 6.2 |
| hatchzip zip | 745,447 | 26.52% | 35.52 | 10.21 | 26.92 | 8.4 | 9.5 |
| QF CLI zip balanced | 745,585 | 26.53% | 15.18 | 8.62 | 13.00 | 10.0 | 5.5 |
| QF CLI tar.gz balanced | 746,541 | 26.56% | 29.26 | 8.71 | 11.57 | 5.9 | 5.4 |
| QF CLI tar.gz fast | 1,151,534 | 40.97% | 12.44 | 9.08 | 12.22 | 5.8 | 5.4 |
| QF CLI zip fast | 1,152,538 | 41.00% | 9.88 | 9.19 | 12.53 | 9.6 | 5.5 |
| QF CLI tar.lz4 balanced | 1,234,343 | 43.91% | 11.12 | 6.59 | 9.54 | 5.9 | 5.6 |
| QF CLI tar.lz4 small | 1,234,343 | 43.91% | 10.94 | 6.45 | 10.21 | 5.9 | 5.6 |
| QF CLI tar.lz4 fast | 1,234,343 | 43.91% | 10.89 | 6.46 | 9.90 | 5.9 | 5.6 |
| QF CLI tar.sz balanced | 1,279,943 | 45.54% | 10.40 | 7.26 | 10.92 | 5.5 | 5.4 |
| QF CLI tar balanced | 2,821,632 | 100.39% | 7.74 | 5.73 | 8.92 | 5.5 | 5.3 |

### Large Corpus

11,159,482 input bytes. 14 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 2,555,756 | 22.90% | 2,946.62 | 59.70 | 60.27 | 179.5 | 37.2 |
| GNU tar + xz -6 | 2,557,960 | 22.92% | 2,838.62 | 59.37 | 61.42 | 118.7 | 34.5 |
| QF CLI tar.zst small | 2,848,025 | 25.52% | 485.69 | 13.79 | 17.77 | 59.7 | 9.5 |
| QFold v5 small | 2,895,881 | 25.95% | 179.88 | 9.75 | 12.16 | 130.8 | 19.4 |
| GNU tar + zstd -9 | 2,927,085 | 26.23% | 197.00 | 15.91 | 25.08 | 37.6 | 18.8 |
| QFold v5 balanced | 3,111,675 | 27.88% | 31.10 | 9.42 | 12.53 | 42.1 | 19.6 |
| QFold legacy deep | 3,111,920 | 27.89% | 30.40 | 9.05 | 12.29 | 41.7 | 19.4 |
| QFold legacy dedup | 3,111,920 | 27.89% | 23.04 | 8.78 | 12.08 | 41.6 | 19.5 |
| GNU tar + xz -1 | 3,138,156 | 28.12% | 179.09 | 38.67 | 43.40 | 61.3 | 30.8 |
| GNU tar + zstd -3 | 3,220,272 | 28.86% | 53.62 | 15.51 | 23.75 | 30.1 | 16.8 |
| QF CLI tar.zst balanced | 3,221,116 | 28.86% | 33.66 | 13.78 | 16.89 | 21.7 | 7.5 |
| GNU tar + zstd -1 | 3,475,362 | 31.14% | 36.83 | 14.95 | 24.37 | 27.1 | 15.3 |
| QF CLI tar.zst fast | 3,477,012 | 31.16% | 16.22 | 13.05 | 16.30 | 21.9 | 6.1 |
| QFold v5 fast | 3,481,908 | 31.20% | 18.80 | 9.08 | 11.76 | 22.2 | 20.1 |

### Silesia

211,938,580 input bytes. 36 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 48,447,820 | 22.86% | 56,884.14 | 987.57 | 1,050.35 | 1091.6 | 332.9 |
| 7-Zip 7z -mx9 | 48,688,206 | 22.97% | 29,159.69 | 1,070.87 | 1,117.58 | 2089.0 | 255.9 |
| QF CLI 7z balanced | 49,207,168 | 23.22% | 46,602.59 | 1,392.48 | 1,472.89 | 98.4 | 14.4 |
| GNU tar + xz -6 | 49,502,096 | 23.36% | 8,424.36 | 193.30 | 511.51 | 998.4 | 313.4 |
| 7-Zip 7z -mx5 | 49,597,377 | 23.40% | 15,253.05 | 750.88 | 803.05 | 908.8 | 257.4 |
| QF CLI tar.xz balanced | 49,964,932 | 23.58% | 38,495.16 | 1,704.35 | 1,783.87 | 98.3 | 14.2 |
| QF CLI tar.lzma balanced | 49,968,659 | 23.58% | 38,073.63 | 1,384.52 | 1,432.83 | 98.2 | 14.2 |
| QF CLI tar.lz balanced | 49,968,672 | 23.58% | 39,000.15 | 1,706.75 | 1,797.33 | 98.2 | 14.2 |
| RAR -m5 | 53,136,998 | 25.07% | 3,372.26 | 349.46 | 371.37 | 584.7 | 56.4 |
| RAR -m3 | 54,211,743 | 25.58% | 2,231.37 | 357.82 | 396.16 | 309.6 | 56.4 |
| QF CLI tar.bz2 balanced | 55,375,713 | 26.13% | 8,433.87 | 3,094.00 | 3,219.27 | 10.3 | 7.5 |
| QFold v5 small | 57,830,052 | 27.29% | 1,625.74 | 32.95 | 85.55 | 204.7 | 39.1 |
| QF CLI tar.zst small | 58,052,026 | 27.39% | 1,353.32 | 135.72 | 187.00 | 551.5 | 9.6 |
| GNU tar + xz -1 | 58,801,640 | 27.74% | 1,323.20 | 141.66 | 421.44 | 126.7 | 135.8 |
| 7-Zip 7z -mx1 | 59,126,539 | 27.90% | 840.63 | 221.83 | 234.01 | 43.8 | 23.6 |
| GNU tar + zstd -9 | 59,184,813 | 27.93% | 670.07 | 132.75 | 236.11 | 318.0 | 18.9 |
| QFold legacy deep | 63,588,462 | 30.00% | 305.47 | 35.08 | 84.97 | 84.5 | 38.7 |
| QFold legacy dedup | 63,588,462 | 30.00% | 125.18 | 34.74 | 81.56 | 84.7 | 39.3 |
| QFold v5 balanced | 63,591,101 | 30.00% | 306.56 | 36.57 | 86.59 | 85.2 | 39.6 |
| 7-Zip ZIP -mx5 | 65,636,396 | 30.97% | 4,305.51 | 593.72 | 661.34 | 92.7 | 8.4 |
| QF CLI tar.zst balanced | 66,217,133 | 31.24% | 130.27 | 144.85 | 207.71 | 139.0 | 7.6 |
| GNU tar + zstd -3 | 66,217,181 | 31.24% | 440.39 | 134.04 | 245.56 | 118.4 | 16.9 |
| bsdtar tar.zst | 66,497,519 | 31.38% | 705.53 | 164.30 | 223.98 | 9.4 | 8.1 |
| RAR -m1 | 66,682,486 | 31.46% | 715.78 | 345.94 | 362.76 | 280.7 | 56.1 |
| bsdtar zip | 68,198,883 | 32.18% | 4,462.66 | 235.72 | 285.24 | 6.2 | 6.2 |
| python zip | 68,221,753 | 32.19% | 5,663.20 | 587.41 | 624.79 | 14.3 | 19.9 |
| QF CLI zip balanced | 68,896,184 | 32.51% | 1,862.38 | 272.39 | 334.86 | 16.3 | 5.5 |
| hatchzip zip | 68,896,369 | 32.51% | 1,996.60 | 90.04 | 149.40 | 9.2 | 10.1 |
| QF CLI tar.gz balanced | 68,915,321 | 32.52% | 1,945.70 | 267.43 | 327.55 | 5.9 | 5.5 |
| QFold v5 fast | 68,927,126 | 32.52% | 262.81 | 32.68 | 88.65 | 74.8 | 40.3 |
| QF CLI tar.br balanced | 69,433,357 | 32.76% | 3,687.51 | 353.49 | 415.47 | 48.2 | 10.7 |
| GNU tar + zstd -1 | 73,306,132 | 34.59% | 405.16 | 118.36 | 252.83 | 40.0 | 15.4 |
| QF CLI tar.zst fast | 73,306,178 | 34.59% | 81.81 | 127.57 | 194.06 | 49.1 | 6.2 |
| QF CLI tar.lz4 balanced | 101,809,576 | 48.04% | 341.12 | 82.45 | 140.28 | 5.9 | 5.6 |
| QF CLI tar.sz balanced | 103,114,145 | 48.65% | 309.06 | 132.53 | 189.60 | 5.5 | 5.5 |
| QF CLI tar balanced | 211,948,544 | 100.00% | 78.88 | 26.52 | 83.68 | 5.4 | 5.3 |

### enwik9

1,000,000,000 input bytes. 12 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -9e | 214,153,760 | 21.42% | 126,055.44 | 1,380.59 | 2,887.53 | 4537.5 | 1439.4 |
| GNU tar + xz -6 | 233,402,544 | 23.34% | 48,762.50 | 532.52 | 2,080.98 | 1045.6 | 933.7 |
| QF CLI tar.zst small | 266,009,619 | 26.60% | 6,698.30 | 665.60 | 959.06 | 552.5 | 9.5 |
| GNU tar + zstd -9 | 272,227,886 | 27.22% | 2,604.17 | 650.86 | 1,110.82 | 315.2 | 18.7 |
| QFold v5 small | 281,050,055 | 28.11% | 7,750.27 | 114.61 | 345.55 | 192.7 | 31.0 |
| GNU tar + xz -1 | 292,654,960 | 29.27% | 5,915.07 | 485.86 | 2,040.59 | 119.0 | 132.4 |
| GNU tar + zstd -3 | 312,103,264 | 31.21% | 2,039.97 | 649.28 | 1,258.78 | 115.9 | 16.7 |
| QF CLI tar.zst balanced | 312,103,265 | 31.21% | 551.29 | 671.89 | 956.59 | 130.8 | 7.5 |
| QFold v5 balanced | 314,934,246 | 31.49% | 511.42 | 123.48 | 383.44 | 70.0 | 31.8 |
| GNU tar + zstd -1 | 356,912,232 | 35.69% | 1,936.19 | 536.94 | 1,249.00 | 38.0 | 15.2 |
| QF CLI tar.zst fast | 356,912,240 | 35.69% | 377.67 | 596.63 | 855.58 | 39.7 | 6.1 |
| QFold v5 fast | 357,527,483 | 35.75% | 344.19 | 109.99 | 380.28 | 59.7 | 33.1 |

## Supplementary folders

### rust-source

135,629 input bytes. 6 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 33,215 | 24.49% | 13.17 | 5.77 | 8.77 | 9.9 | 5.7 |
| QF CLI tar.zst small | 34,362 | 25.34% | 13.13 | 5.49 | 8.89 | 45.5 | 5.4 |
| QFold v5 balanced | 34,989 | 25.80% | 7.45 | 5.70 | 8.62 | 7.2 | 5.7 |
| QF CLI tar.zst balanced | 38,006 | 28.02% | 6.91 | 5.45 | 16.00 | 6.3 | 5.4 |
| QFold v5 fast | 39,904 | 29.42% | 7.48 | 5.79 | 8.75 | 6.0 | 5.7 |
| QF CLI tar.zst fast | 41,036 | 30.26% | 6.70 | 5.45 | 8.69 | 5.6 | 5.4 |

### extra-checks

70,704,505 input bytes. 6 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QF CLI tar.zst small | 67,659,916 | 95.69% | 144.48 | 19.78 | 38.15 | 339.2 | 9.6 |
| QFold v5 small | 67,675,625 | 95.72% | 149.60 | 18.13 | 39.97 | 199.9 | 42.1 |
| QFold v5 balanced | 67,798,672 | 95.89% | 97.33 | 17.46 | 37.06 | 86.0 | 42.1 |
| QF CLI tar.zst balanced | 67,805,631 | 95.90% | 45.41 | 19.49 | 38.98 | 142.0 | 7.6 |
| QFold v5 fast | 68,034,125 | 96.22% | 99.27 | 17.60 | 36.71 | 74.5 | 42.1 |
| QF CLI tar.zst fast | 68,034,970 | 96.22% | 36.58 | 19.26 | 38.03 | 61.4 | 6.2 |

## Individual files

Both columns use the same QuarkFold CLI on Balanced. Each file was archived separately. See [individual.csv](individual.csv) for memory and integrity-test measurements.

| File | QFold v5 bytes | tar.zst bytes | QFold create ms | tar.zst create ms | QFold extract ms | tar.zst extract ms |
|---|---:|---:|---:|---:|---:|---:|
| canterbury/alice29.txt | 53,515 | 55,926 | 7.40 | 6.44 | 6.33 | 5.93 |
| canterbury/asyoulik.txt | 49,919 | 50,133 | 7.40 | 6.38 | 6.31 | 5.93 |
| canterbury/cp.html | 8,039 | 8,556 | 6.60 | 5.81 | 6.29 | 5.76 |
| canterbury/fields.c | 3,232 | 3,492 | 6.35 | 5.77 | 6.03 | 5.75 |
| canterbury/grammar.lsp | 1,377 | 1,392 | 5.91 | 5.76 | 6.12 | 5.67 |
| canterbury/kennedy.xls | 111,145 | 111,424 | 7.24 | 7.56 | 6.70 | 6.87 |
| canterbury/lcet10.txt | 141,122 | 141,136 | 8.01 | 7.45 | 6.75 | 6.33 |
| canterbury/plrabn12.txt | 189,496 | 191,807 | 8.83 | 7.78 | 6.85 | 6.49 |
| canterbury/ptt5 | 53,653 | 54,517 | 6.82 | 6.43 | 6.45 | 6.21 |
| canterbury/sum | 13,038 | 13,472 | 6.18 | 5.82 | 6.21 | 5.84 |
| canterbury/xargs.1 | 1,880 | 1,927 | 5.97 | 5.72 | 6.05 | 5.68 |
| silesia/dickens | 3,605,505 | 3,664,350 | 20.43 | 36.29 | 10.23 | 15.98 |
| silesia/mozilla | 18,236,102 | 18,278,237 | 39.59 | 40.30 | 22.95 | 52.95 |
| silesia/mr | 2,580,842 | 3,547,989 | 25.64 | 30.83 | 10.51 | 15.20 |
| silesia/nci | 2,748,863 | 2,835,761 | 18.62 | 22.10 | 15.88 | 26.53 |
| silesia/ooffice | 3,052,097 | 3,136,448 | 16.23 | 28.61 | 8.68 | 12.51 |
| silesia/osdb | 3,486,832 | 3,501,624 | 18.95 | 28.29 | 9.87 | 14.31 |
| silesia/reymont | 1,909,014 | 1,946,774 | 17.18 | 27.03 | 9.21 | 12.67 |
| silesia/samba | 4,943,867 | 4,959,294 | 22.32 | 25.91 | 13.10 | 21.08 |
| silesia/sao | 4,786,472 | 5,544,253 | 23.65 | 38.73 | 9.59 | 14.25 |
| silesia/webster | 12,082,793 | 12,108,481 | 32.42 | 41.58 | 20.02 | 43.29 |
| silesia/x-ray | 3,780,665 | 6,085,582 | 23.97 | 43.35 | 10.11 | 16.16 |
| silesia/xml | 603,365 | 635,743 | 11.85 | 13.71 | 8.24 | 9.62 |
| rust-source/crates-app-src-drives.rs | 938 | 900 | 5.84 | 5.77 | 6.09 | 5.70 |
| rust-source/crates-app-src-icons.rs | 1,513 | 1,582 | 6.04 | 5.65 | 6.09 | 5.65 |
| rust-source/crates-app-src-main.rs | 3,290 | 3,516 | 6.28 | 5.82 | 6.02 | 5.87 |
| rust-source/crates-app-src-tasks.rs | 1,053 | 1,044 | 5.98 | 6.28 | 6.14 | 6.65 |
| rust-source/crates-app-src-theme.rs | 1,633 | 1,644 | 6.00 | 5.72 | 6.09 | 5.70 |
| rust-source/crates-app-src-view.rs | 6,687 | 7,454 | 6.66 | 5.92 | 6.18 | 5.74 |
| rust-source/crates-cli-src-main.rs | 1,737 | 1,745 | 6.10 | 5.81 | 6.05 | 5.66 |
| rust-source/crates-engine-src-lib.rs | 3,020 | 3,122 | 6.30 | 5.88 | 6.26 | 5.80 |
| rust-source/crates-engine-src-pack-auto.rs | 2,019 | 2,078 | 6.18 | 6.12 | 6.13 | 5.96 |
| rust-source/crates-engine-src-pack.rs | 4,623 | 4,923 | 6.65 | 5.92 | 6.30 | 5.87 |
| rust-source/crates-engine-src-qf-delta.rs | 892 | 854 | 5.99 | 5.83 | 5.94 | 5.85 |
| rust-source/crates-engine-src-qf-encoder.rs | 2,445 | 2,562 | 6.50 | 6.26 | 6.03 | 5.68 |
| rust-source/crates-engine-src-qf-rows.rs | 4,316 | 4,629 | 6.46 | 5.74 | 6.13 | 5.74 |
| rust-source/crates-engine-src-qf-shuffle.rs | 858 | 813 | 5.91 | 5.72 | 6.22 | 5.73 |
| rust-source/crates-engine-src-qf.rs | 2,791 | 2,927 | 6.22 | 5.67 | 6.01 | 5.68 |
| rust-source/crates-engine-src-read.rs | 3,071 | 3,250 | 6.24 | 5.76 | 6.13 | 5.75 |
| rust-source/crates-engine-tests-workflows.rs | 2,569 | 2,678 | 6.20 | 5.75 | 6.12 | 5.72 |
| extra-checks/code.7z | 23,089 | 22,992 | 6.27 | 5.86 | 6.15 | 5.75 |
| extra-checks/code.tar | 20,547 | 21,763 | 6.66 | 6.05 | 6.18 | 5.85 |
| extra-checks/QuarkFold-6bd4e9d.exe | 2,077,577 | 2,221,127 | 15.67 | 20.78 | 8.15 | 11.01 |
| extra-checks/QuarkFold-qfold.png | 96,974 | 103,023 | 6.97 | 6.28 | 6.37 | 6.06 |
| extra-checks/silesia.zip | 65,451,608 | 65,452,420 | 34.18 | 39.60 | 32.47 | 31.02 |

## Synthetic inputs

These are controlled stress tests. Shared content, structured numbers and noise each exercise different behavior. Keep these results separate from natural data.

### Project versions

38,934,150 input bytes. 28 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 7-Zip 7z -mx9 | 10,249,305 | 26.32% | 1,441.54 | 33.86 | 42.16 | 412.1 | 54.3 |
| GNU tar + xz -9e | 10,255,120 | 26.34% | 3,920.53 | 33.99 | 71.97 | 460.2 | 97.4 |
| 7-Zip 7z -mx5 | 10,259,270 | 26.35% | 1,229.84 | 33.93 | 41.71 | 371.0 | 54.3 |
| QFold v5 small | 11,234,335 | 28.85% | 55.01 | 8.74 | 27.47 | 152.4 | 21.0 |
| QFold v5 balanced | 11,249,003 | 28.89% | 48.46 | 9.08 | 27.76 | 41.8 | 21.0 |
| QFold legacy deep | 11,390,426 | 29.26% | 51.35 | 8.71 | 28.15 | 50.8 | 21.0 |
| QFold v5 fast | 11,712,337 | 30.08% | 50.16 | 9.37 | 28.51 | 31.5 | 21.4 |
| GNU tar + xz -1 | 37,800,852 | 97.09% | 685.62 | 28.51 | 83.56 | 138.9 | 24.5 |
| QF CLI tar.br balanced | 37,813,626 | 97.12% | 150.83 | 28.76 | 39.30 | 19.1 | 9.2 |
| QF CLI 7z balanced | 37,818,381 | 97.13% | 3,894.38 | 24.91 | 34.51 | 95.3 | 14.3 |
| QF CLI tar.xz balanced | 37,820,928 | 97.14% | 5,072.50 | 83.00 | 92.50 | 98.3 | 14.2 |
| GNU tar + xz -6 | 37,824,136 | 97.15% | 4,133.09 | 30.59 | 82.75 | 273.8 | 79.2 |
| QF CLI tar.zst small | 37,837,665 | 97.18% | 49.81 | 12.52 | 22.46 | 200.1 | 9.6 |
| GNU tar + zstd -9 | 37,837,739 | 97.18% | 80.03 | 13.20 | 48.64 | 103.6 | 18.9 |
| GNU tar + zstd -1 | 37,863,768 | 97.25% | 72.69 | 12.16 | 46.98 | 40.6 | 15.4 |
| QF CLI tar.zst fast | 37,863,784 | 97.25% | 24.27 | 11.80 | 21.84 | 57.3 | 6.1 |
| QFold legacy dedup | 37,887,108 | 97.31% | 26.00 | 14.05 | 24.80 | 104.8 | 41.3 |
| GNU tar + zstd -3 | 37,891,327 | 97.32% | 75.68 | 12.53 | 48.59 | 68.6 | 16.8 |
| QF CLI tar.zst balanced | 37,891,329 | 97.32% | 26.07 | 11.98 | 21.99 | 83.4 | 7.6 |
| RAR -m5 | 37,909,942 | 97.37% | 430.88 | 84.37 | 75.63 | 344.1 | 30.4 |
| QF CLI zip balanced | 37,935,833 | 97.44% | 136.66 | 11.21 | 21.09 | 50.4 | 5.5 |
| QF CLI tar.gz balanced | 37,943,894 | 97.46% | 442.64 | 13.04 | 22.77 | 5.8 | 5.4 |
| QF CLI tar.lz4 balanced | 38,061,392 | 97.76% | 28.48 | 12.17 | 22.18 | 5.9 | 5.6 |
| QF CLI tar.bz2 balanced | 38,074,986 | 97.79% | 2,021.23 | 1,052.27 | 1,078.06 | 9.8 | 7.5 |
| QF CLI tar.sz balanced | 38,086,260 | 97.82% | 23.07 | 12.46 | 22.32 | 5.5 | 5.4 |
| QF CLI tar.lzma balanced | 38,328,574 | 98.44% | 5,613.02 | 842.71 | 846.79 | 98.2 | 14.2 |
| QF CLI tar.lz balanced | 38,328,587 | 98.44% | 5,183.36 | 896.78 | 907.84 | 98.2 | 14.2 |
| QF CLI tar balanced | 38,938,112 | 100.01% | 18.23 | 8.94 | 19.17 | 5.3 | 5.3 |

### Shifted snapshots

8,421,376 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 1,081,895 | 12.85% | 13.39 | 6.28 | 13.97 | 29.0 | 8.7 |
| GNU tar + xz -6 | 1,084,368 | 12.88% | 234.58 | 16.71 | 28.21 | 111.9 | 30.5 |
| QF CLI tar.zst small | 1,178,714 | 14.00% | 16.16 | 6.75 | 10.41 | 55.4 | 9.5 |
| QFold v5 balanced | 1,212,669 | 14.40% | 11.30 | 6.43 | 14.30 | 14.5 | 8.9 |
| QFold v5 fast | 1,273,742 | 15.13% | 10.94 | 6.31 | 14.09 | 9.6 | 7.8 |
| QFold legacy deep | 1,607,742 | 19.09% | 11.51 | 6.36 | 13.95 | 21.0 | 8.1 |
| QF CLI tar.zst balanced | 3,221,441 | 38.25% | 11.30 | 6.43 | 11.10 | 18.9 | 7.4 |
| GNU tar + zstd -3 | 3,221,462 | 38.25% | 27.92 | 8.92 | 21.05 | 27.1 | 16.6 |
| QFold legacy dedup | 8,003,869 | 95.04% | 11.52 | 8.00 | 11.94 | 42.3 | 20.8 |
| QF CLI tar.zst fast | 8,426,204 | 100.06% | 10.76 | 6.94 | 11.19 | 22.7 | 6.0 |

### Duplicate ZIPs

12,587,240 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 3,147,036 | 25.00% | 17.49 | 7.17 | 17.53 | 52.3 | 8.7 |
| QFold v5 fast | 3,147,036 | 25.00% | 12.71 | 6.60 | 17.00 | 17.0 | 8.8 |
| QFold v5 balanced | 3,147,036 | 25.00% | 13.69 | 6.36 | 16.87 | 17.4 | 8.8 |
| QFold legacy dedup | 3,148,652 | 25.01% | 11.60 | 7.08 | 16.94 | 30.4 | 9.0 |
| QFold legacy deep | 3,148,652 | 25.01% | 15.51 | 6.75 | 16.71 | 30.8 | 9.0 |
| QF CLI tar.zst small | 3,149,322 | 25.02% | 18.84 | 7.06 | 11.33 | 61.1 | 9.5 |
| GNU tar + xz -6 | 3,150,232 | 25.03% | 572.52 | 17.63 | 32.00 | 121.8 | 36.4 |
| QF CLI tar.zst fast | 12,593,523 | 100.05% | 13.20 | 7.58 | 11.57 | 28.4 | 5.9 |
| GNU tar + zstd -3 | 12,593,560 | 100.05% | 33.47 | 9.46 | 25.81 | 39.7 | 16.6 |
| QF CLI tar.zst balanced | 12,593,563 | 100.05% | 12.74 | 7.48 | 11.92 | 32.0 | 7.4 |

### Random folder

8,388,608 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 8,388,822 | 100.00% | 15.26 | 7.85 | 9.75 | 101.6 | 13.8 |
| QFold v5 balanced | 8,388,896 | 100.00% | 11.00 | 7.57 | 9.86 | 42.8 | 13.9 |
| QFold v5 fast | 8,388,896 | 100.00% | 10.30 | 7.54 | 9.65 | 23.7 | 13.9 |
| QFold legacy dedup | 8,389,789 | 100.01% | 13.34 | 7.71 | 10.02 | 43.3 | 13.7 |
| QFold legacy deep | 8,389,789 | 100.01% | 11.30 | 7.57 | 9.79 | 42.6 | 13.7 |
| QF CLI tar.zst fast | 8,389,850 | 100.01% | 10.63 | 6.68 | 9.02 | 22.5 | 5.9 |
| QF CLI tar.zst small | 8,389,850 | 100.01% | 18.33 | 7.55 | 9.86 | 62.1 | 9.5 |
| GNU tar + zstd -3 | 8,389,852 | 100.01% | 27.61 | 8.88 | 18.71 | 32.4 | 16.6 |
| QF CLI tar.zst balanced | 8,389,854 | 100.01% | 10.92 | 7.07 | 9.09 | 23.6 | 7.4 |
| GNU tar + xz -6 | 8,390,428 | 100.02% | 1,020.02 | 16.68 | 27.82 | 118.7 | 37.3 |

### Telemetry

6,200,000 input bytes. 10 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| GNU tar + xz -6 | 595,484 | 9.60% | 1,415.56 | 32.88 | 29.28 | 76.3 | 26.0 |
| QFold v5 small | 727,955 | 11.74% | 80.85 | 10.85 | 12.08 | 75.1 | 12.8 |
| QFold v5 fast | 734,149 | 11.84% | 12.14 | 8.10 | 9.33 | 18.7 | 13.8 |
| QFold v5 balanced | 734,149 | 11.84% | 15.42 | 8.33 | 9.25 | 38.7 | 13.8 |
| QFold legacy deep | 736,197 | 11.87% | 16.29 | 15.13 | 16.57 | 38.2 | 7.0 |
| QFold legacy dedup | 736,197 | 11.87% | 15.15 | 15.13 | 16.65 | 37.3 | 7.0 |
| GNU tar + zstd -3 | 1,001,479 | 16.15% | 30.12 | 12.02 | 17.05 | 21.6 | 16.4 |
| QF CLI tar.zst balanced | 1,038,953 | 16.76% | 18.41 | 10.76 | 12.55 | 8.6 | 7.5 |
| QF CLI tar.zst fast | 1,069,218 | 17.25% | 17.46 | 10.68 | 12.52 | 6.5 | 6.0 |
| QF CLI tar.zst small | 1,110,985 | 17.92% | 217.36 | 10.77 | 12.29 | 49.9 | 9.5 |

### sensor.csv

9,027,777 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 1,291,628 | 14.31% | 98.78 | 11.02 | 12.74 | 110.1 | 16.3 |
| QFold v5 balanced | 1,293,921 | 14.33% | 21.24 | 9.60 | 11.50 | 43.8 | 16.8 |
| QFold v5 fast | 1,293,921 | 14.33% | 14.90 | 9.49 | 11.44 | 22.7 | 16.8 |
| GNU tar + xz -6 | 1,662,560 | 18.42% | 1,982.76 | 82.46 | 79.60 | 99.4 | 31.5 |
| QF CLI tar.zst fast | 2,977,261 | 32.98% | 12.95 | 11.36 | 13.38 | 18.9 | 6.1 |
| QF CLI tar.zst small | 3,295,631 | 36.51% | 393.64 | 15.80 | 18.13 | 57.9 | 9.5 |
| QF CLI tar.zst balanced | 3,563,344 | 39.47% | 40.15 | 15.03 | 17.29 | 19.9 | 7.5 |
| GNU tar + zstd -3 | 3,563,348 | 39.47% | 55.50 | 16.89 | 20.27 | 28.0 | 16.7 |

### events.log

7,987,465 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 330,193 | 4.13% | 50.81 | 8.31 | 10.04 | 95.6 | 14.2 |
| QFold v5 fast | 330,907 | 4.14% | 11.05 | 7.22 | 9.18 | 18.1 | 14.4 |
| QFold v5 balanced | 330,907 | 4.14% | 14.30 | 7.37 | 9.36 | 37.5 | 14.4 |
| GNU tar + xz -6 | 571,560 | 7.16% | 1,753.08 | 36.39 | 34.35 | 93.9 | 29.3 |
| QF CLI tar.zst small | 864,327 | 10.82% | 168.07 | 9.55 | 11.36 | 49.7 | 9.5 |
| QF CLI tar.zst fast | 909,742 | 11.39% | 14.29 | 8.75 | 10.86 | 6.2 | 6.0 |
| GNU tar + zstd -3 | 1,002,471 | 12.55% | 32.91 | 11.09 | 18.92 | 23.0 | 16.4 |
| QF CLI tar.zst balanced | 1,013,243 | 12.69% | 17.17 | 8.87 | 11.16 | 8.4 | 7.5 |

### repeated.txt

8,400,000 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QF CLI tar.zst small | 818 | 0.01% | 16.60 | 8.66 | 11.90 | 53.6 | 9.4 |
| QF CLI tar.zst fast | 881 | 0.01% | 8.62 | 7.96 | 11.44 | 13.9 | 6.0 |
| GNU tar + zstd -3 | 885 | 0.01% | 36.28 | 9.40 | 23.23 | 22.9 | 14.4 |
| QF CLI tar.zst balanced | 889 | 0.01% | 11.26 | 7.88 | 10.93 | 15.2 | 7.4 |
| QFold v5 small | 1,081 | 0.01% | 13.11 | 7.50 | 9.42 | 82.1 | 13.6 |
| QFold v5 balanced | 1,310 | 0.02% | 10.51 | 8.11 | 9.98 | 31.3 | 13.7 |
| QFold v5 fast | 1,310 | 0.02% | 8.36 | 6.86 | 9.10 | 14.5 | 13.7 |
| GNU tar + xz -6 | 1,460 | 0.02% | 74.83 | 17.42 | 26.52 | 94.8 | 29.5 |

### noise.bin

8,388,608 input bytes. 8 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 8,388,804 | 100.00% | 20.10 | 8.21 | 10.28 | 102.4 | 13.8 |
| QFold v5 balanced | 8,388,879 | 100.00% | 15.58 | 8.48 | 10.68 | 43.4 | 13.8 |
| QFold v5 fast | 8,388,879 | 100.00% | 10.42 | 7.67 | 10.22 | 23.7 | 13.8 |
| GNU tar + zstd -3 | 8,389,338 | 100.01% | 29.92 | 9.94 | 21.33 | 32.3 | 16.6 |
| QF CLI tar.zst fast | 8,389,338 | 100.01% | 10.89 | 6.83 | 9.33 | 22.4 | 5.9 |
| QF CLI tar.zst small | 8,389,338 | 100.01% | 17.87 | 7.24 | 9.38 | 62.0 | 9.4 |
| QF CLI tar.zst balanced | 8,389,340 | 100.01% | 11.53 | 7.39 | 9.43 | 23.6 | 7.4 |
| GNU tar + xz -6 | 8,390,000 | 100.02% | 1,098.27 | 17.46 | 30.74 | 118.7 | 37.4 |

### equal-size

41,943,040 input bytes. 11 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 fast | 33,555,394 | 80.00% | 48.74 | 13.92 | 119.46 | 74.3 | 38.0 |
| QFold v5 small | 33,555,394 | 80.00% | 55.66 | 14.84 | 142.04 | 199.9 | 38.0 |
| QFold v5 balanced | 33,555,394 | 80.00% | 52.23 | 14.24 | 238.88 | 105.8 | 38.0 |
| 7-Zip 7z -mx5 | 33,559,701 | 80.01% | 2,428.21 | 34.30 | 134.64 | 374.0 | 79.4 |
| QFold legacy deep | 33,686,785 | 80.32% | 50.12 | 13.85 | 112.95 | 105.4 | 37.9 |
| QFold legacy dedup | 33,686,785 | 80.32% | 49.38 | 14.79 | 120.18 | 105.2 | 37.9 |
| QF CLI 7z small | 41,947,384 | 100.01% | 6,611.33 | 19.79 | 122.22 | 98.4 | 13.4 |
| QF CLI tar.zst small | 42,108,383 | 100.39% | 68.94 | 14.59 | 119.38 | 207.0 | 9.5 |
| QF CLI tar.zst balanced | 42,108,404 | 100.39% | 40.36 | 13.06 | 123.41 | 80.4 | 7.5 |
| QF CLI tar.zst fast | 42,108,411 | 100.39% | 49.46 | 12.83 | 111.29 | 58.7 | 6.0 |
| GNU tar + xz -6 | 42,109,968 | 100.40% | 5,374.70 | 35.16 | 182.97 | 280.5 | 85.8 |

### Edited binaries

1,622,016 input bytes. 11 configurations, sorted by median archive size.

| Tool and setting | Bytes | % of input | Create ms | Test ms | Extract ms | Pack MiB | Unpack MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold v5 small | 180,683 | 11.14% | 8.59 | 5.84 | 11.77 | 11.8 | 6.4 |
| QF CLI 7z small | 181,588 | 11.20% | 89.64 | 7.50 | 10.72 | 35.9 | 8.1 |
| QF CLI tar.zst small | 181,667 | 11.20% | 11.87 | 5.69 | 8.85 | 47.3 | 6.7 |
| QF CLI tar.zst balanced | 181,781 | 11.21% | 7.37 | 5.72 | 8.98 | 8.0 | 6.7 |
| QFold legacy deep | 181,783 | 11.21% | 8.08 | 5.67 | 11.93 | 8.5 | 5.9 |
| QF CLI tar.zst fast | 181,802 | 11.21% | 6.94 | 5.58 | 8.67 | 6.4 | 5.9 |
| 7-Zip 7z -mx5 | 182,008 | 11.22% | 20.43 | 10.25 | 13.02 | 31.8 | 9.1 |
| GNU tar + xz -6 | 182,464 | 11.25% | 53.75 | 13.18 | 16.63 | 46.6 | 16.9 |
| QFold v5 balanced | 210,723 | 12.99% | 8.19 | 5.76 | 12.12 | 9.7 | 6.5 |
| QFold v5 fast | 210,761 | 12.99% | 7.90 | 5.93 | 12.00 | 7.1 | 6.5 |
| QFold legacy dedup | 891,332 | 54.95% | 8.52 | 5.67 | 8.69 | 15.8 | 6.1 |
