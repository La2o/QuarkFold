# Full extraction and the Small restore budget

[Method, limitations and raw data](README.md) · ✅ marks the lowest value including ties before rounding.
Each extraction cell shows the median of six measured runs. MiB shows peak process working set.
The +25% option caps additional frame payload. Actual archive size varies.

## One frame · one requested thread

### Repeat

- Small beat 7-Zip on time for 10/23, on size for 21/23 and on both for 8/23.
- Small +25% beat 7-Zip on time for 22/23, on size for 9/23 and on both for 8/23.

| Input | Small ms | +25% ms | 7-Zip ms | Small MiB | +25% MiB | 7-Zip MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 263.76 | ✅ 11.41 | 32.34 | 26.41 | ✅ 10.58 | 12.30 |
| mozilla | 56.43 | ✅ 10.07 | 57.41 | 16.48 | 12.52 | ✅ 12.30 |
| mr | 169.91 | ✅ 34.30 | 36.87 | 26.43 | 14.43 | ✅ 12.30 |
| nci | 15.38 | ✅ 9.09 | 18.27 | 13.65 | ✅ 9.69 | 11.55 |
| ooffice | 43.41 | ✅ 13.09 | 50.92 | 14.87 | ✅ 11.27 | 12.30 |
| osdb | 206.18 | ✅ 32.76 | 36.41 | 26.43 | 14.55 | ✅ 12.30 |
| reymont | 153.55 | 156.62 | ✅ 28.39 | 26.05 | 26.08 | ✅ 12.12 |
| samba | 22.15 | ✅ 11.38 | 24.95 | 14.08 | ✅ 10.14 | 11.99 |
| sao | 56.01 | ✅ 13.41 | 58.85 | 15.87 | ✅ 12.23 | 12.30 |
| webster | 205.26 | ✅ 27.46 | 30.74 | 26.22 | 14.33 | ✅ 12.24 |
| x-ray | 43.42 | ✅ 43.03 | 62.70 | 15.18 | 15.18 | ✅ 12.30 |
| xml | 70.89 | ✅ 9.73 | 19.18 | 18.91 | ✅ 9.76 | 11.62 |
| icu_normalizer-2.4.0 | ✅ 18.65 | 18.70 | 20.68 | 12.02 | 11.99 | ✅ 10.80 |
| ms-cabinet-0.1.5 | 16.49 | ✅ 7.54 | 19.20 | 8.33 | ✅ 7.19 | 9.06 |
| ms-compress-0.2.1 | 17.18 | ✅ 8.47 | 20.25 | 10.68 | ✅ 8.33 | 10.22 |
| objc2-0.6.5 | 50.82 | ✅ 7.56 | 14.14 | 15.80 | ✅ 6.89 | 8.79 |
| objc2-core-foundation-0.3.2 | 33.16 | ✅ 7.45 | 12.81 | 12.34 | ✅ 7.09 | 9.01 |
| objc2-foundation-0.2.2 | 45.72 | ✅ 8.29 | 14.58 | 15.20 | ✅ 7.83 | 9.76 |
| portable-atomic-1.15.0 | 10.16 | ✅ 7.46 | 13.08 | 8.09 | ✅ 6.85 | 8.82 |
| rustls-0.23.49 | 65.48 | ✅ 8.02 | 15.80 | 18.85 | ✅ 7.59 | 9.49 |
| syn-3.0.10 | 55.46 | ✅ 8.43 | 15.96 | 16.51 | ✅ 8.04 | 9.92 |
| wgpu-core-27.0.3 | 57.66 | ✅ 7.85 | 14.93 | 16.76 | ✅ 7.33 | 9.24 |
| zip-9.9.0 | 49.51 | ✅ 7.59 | 14.12 | 15.46 | ✅ 6.90 | 8.79 |

### First run

- Small beat 7-Zip on time for 10/23, on size for 21/23 and on both for 8/23.
- Small +25% beat 7-Zip on time for 22/23, on size for 9/23 and on both for 8/23.

| Input | Small ms | +25% ms | 7-Zip ms | Small MiB | +25% MiB | 7-Zip MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 251.38 | ✅ 11.30 | 31.41 | 26.42 | ✅ 10.58 | 12.30 |
| mozilla | 55.05 | ✅ 9.56 | 56.02 | 16.49 | 12.52 | ✅ 12.31 |
| mr | 163.61 | ✅ 33.79 | 37.24 | 26.41 | 14.43 | ✅ 12.31 |
| nci | 15.75 | ✅ 9.04 | 18.41 | 13.62 | ✅ 9.68 | 11.55 |
| ooffice | 42.44 | ✅ 12.99 | 48.86 | 14.87 | ✅ 11.28 | 12.30 |
| osdb | 207.42 | ✅ 31.81 | 35.07 | 26.42 | 14.55 | ✅ 12.30 |
| reymont | 150.72 | 152.13 | ✅ 27.70 | 26.08 | 26.06 | ✅ 12.12 |
| samba | 21.66 | ✅ 10.34 | 24.51 | 14.08 | ✅ 10.13 | 11.99 |
| sao | 54.42 | ✅ 12.54 | 57.13 | 15.84 | ✅ 12.24 | 12.30 |
| webster | 191.63 | ✅ 26.82 | 29.97 | 26.22 | 14.33 | ✅ 12.24 |
| x-ray | 43.13 | ✅ 43.04 | 62.95 | 15.16 | 15.16 | ✅ 12.30 |
| xml | 66.27 | ✅ 9.78 | 18.98 | 18.88 | ✅ 9.75 | 11.62 |
| icu_normalizer-2.4.0 | ✅ 18.64 | 18.65 | 20.46 | 11.98 | 12.00 | ✅ 10.79 |
| ms-cabinet-0.1.5 | 16.29 | ✅ 8.13 | 19.23 | 8.33 | ✅ 7.15 | 9.05 |
| ms-compress-0.2.1 | 17.34 | ✅ 9.15 | 19.81 | 10.65 | ✅ 8.32 | 10.22 |
| objc2-0.6.5 | 48.40 | ✅ 7.72 | 13.98 | 15.82 | ✅ 6.86 | 8.80 |
| objc2-core-foundation-0.3.2 | 32.57 | ✅ 7.87 | 13.18 | 12.30 | ✅ 7.01 | 9.03 |
| objc2-foundation-0.2.2 | 44.24 | ✅ 8.16 | 14.62 | 15.19 | ✅ 7.78 | 9.76 |
| portable-atomic-1.15.0 | 10.15 | ✅ 7.59 | 12.71 | 8.05 | ✅ 6.78 | 8.82 |
| rustls-0.23.49 | 63.73 | ✅ 8.29 | 16.66 | 18.85 | ✅ 7.57 | 9.49 |
| syn-3.0.10 | 52.15 | ✅ 8.55 | 15.63 | 16.49 | ✅ 8.02 | 9.92 |
| wgpu-core-27.0.3 | 55.10 | ✅ 8.10 | 15.32 | 16.74 | ✅ 7.36 | 9.24 |
| zip-9.9.0 | 48.69 | ✅ 8.42 | 14.64 | 15.48 | ✅ 6.88 | 8.75 |

### Archive sizes and creation cost

| Input | Small bytes | +25% bytes | 7z bytes | Small → +25% |
| --- | ---: | ---: | ---: | --- |
| dickens | ✅ 1,013,748 | 1,212,411 | 1,199,923 | PPMd → Zstd |
| mozilla | 3,243,272 | ✅ 3,235,743 | 3,243,645 | LZMA → Zstd |
| mr | ✅ 940,559 | 1,092,064 | 1,091,120 | PPMd → LZMA |
| nci | ✅ 239,036 | 251,918 | 256,243 | LZMA → Zstd |
| ooffice | ✅ 1,557,755 | 1,920,633 | 1,812,668 | Branch → Zstd |
| osdb | ✅ 1,030,248 | 1,202,072 | 1,206,387 | PPMd → LZMA |
| reymont | ✅ 669,843 | ✅ 669,843 | 842,575 | PPMd → PPMd |
| samba | ✅ 656,012 | 671,570 | 659,025 | LZMA → Zstd |
| sao | 2,562,110 | 2,893,883 | ✅ 2,561,796 | LZMA → Zstd |
| webster | ✅ 745,475 | 931,455 | 932,811 | PPMd → LZMA |
| x-ray | ✅ 1,850,567 | ✅ 1,850,567 | 2,219,521 | Delta → Delta |
| xml | ✅ 279,766 | 289,426 | 295,229 | PPMd → Zstd |
| icu_normalizer-2.4.0 | 273,558 | 273,558 | ✅ 271,834 | LZMA → LZMA |
| ms-cabinet-0.1.5 | ✅ 490,490 | 495,515 | 492,682 | LZMA → Zstd |
| ms-compress-0.2.1 | ✅ 489,344 | 495,921 | 490,482 | LZMA → Zstd |
| objc2-0.6.5 | ✅ 182,482 | 216,768 | 213,113 | PPMd → Zstd |
| objc2-core-foundation-0.3.2 | ✅ 123,847 | 134,438 | 134,171 | PPMd → Zstd |
| objc2-foundation-0.2.2 | ✅ 177,634 | 189,498 | 190,935 | PPMd → Zstd |
| portable-atomic-1.15.0 | ✅ 137,691 | 141,958 | 138,997 | LZMA → Zstd |
| rustls-0.23.49 | ✅ 257,462 | 284,132 | 279,824 | PPMd → Zstd |
| syn-3.0.10 | ✅ 218,191 | 239,280 | 239,576 | PPMd → Zstd |
| wgpu-core-27.0.3 | ✅ 219,617 | 245,339 | 241,952 | PPMd → Zstd |
| zip-9.9.0 | ✅ 184,234 | 210,540 | 205,646 | PPMd → Zstd |
| **Total** | ✅ 17,542,941 | 19,148,532 | 19,220,155 | |

Creation was measured once in fixed order to prepare the archives. These figures are indicative.

| Method | Total creation s | Highest creation peak MiB |
| --- | ---: | ---: |
| Small | 22.46 | 62.08 |
| Small +25% | 31.92 | 64.21 |
| 7-Zip | 6.75 | 57.87 |

## Calgary and Canterbury · eight requested threads

### Repeat

- Small beat 7-Zip on time for 0/2, on size for 2/2 and on both for 0/2.
- Small +25% beat 7-Zip on time for 2/2, on size for 0/2 and on both for 0/2.

| Input | Small ms | +25% ms | 7-Zip ms | Small MiB | +25% MiB | 7-Zip MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 72.50 | ✅ 19.58 | 33.98 | 27.08 | 12.76 | ✅ 11.30 |
| canterbury | 45.28 | ✅ 12.80 | 25.25 | 19.21 | 11.29 | ✅ 10.50 |

### First run

- Small beat 7-Zip on time for 0/2, on size for 2/2 and on both for 0/2.
- Small +25% beat 7-Zip on time for 2/2, on size for 0/2 and on both for 0/2.

| Input | Small ms | +25% ms | 7-Zip ms | Small MiB | +25% MiB | 7-Zip MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 70.28 | ✅ 19.65 | 34.17 | 27.24 | 12.72 | ✅ 11.30 |
| canterbury | 43.96 | ✅ 13.24 | 25.66 | 19.33 | 11.29 | ✅ 10.49 |

### Archive sizes and creation cost

| Input | Small bytes | +25% bytes | 7z bytes | Small → +25% |
| --- | ---: | ---: | ---: | --- |
| calgary | ✅ 758,125 | 894,164 | 853,151 | 11 PPMd → 1 PPMd |
| canterbury | ✅ 416,851 | 496,807 | 483,673 | 5 PPMd → 0 PPMd |
| **Total** | ✅ 1,174,976 | 1,390,971 | 1,336,824 | |

Creation was measured once in fixed order to prepare the archives. These figures are indicative.

| Method | Total creation s | Highest creation peak MiB |
| --- | ---: | ---: |
| Small | 1.01 | 26.48 |
| Small +25% | 1.72 | 43.18 |
| 7-Zip | 0.54 | 49.79 |
