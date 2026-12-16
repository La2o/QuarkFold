# Compact symbol-list comparison on Windows

[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

## Full Silesia on one thread

Each time is the sum of per-file medians. The pooled row takes each median across all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. Wins count strictly faster rounds. For groups we sum times by round number across files measured separately. These counts describe this run on one PC.

| Run | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 1,239.56 | ✅ 1,234.85 | 1,247.69 | 1,286.40 | 5/8 | 8/8 |
| Repeat | ✅ 1,238.46 | 1,241.55 | 1,263.88 | 1,291.31 | 2/8 | 6/8 |
| Confirmation | 1,355.28 | 1,344.87 | 1,363.93 | ✅ 1,334.61 | 6/8 | 3/8 |
| Pooled | 1,242.38 | ✅ 1,239.87 | 1,252.56 | 1,273.76 | 13/24 | 17/24 |

Peak memory is the largest per-file median peak working set. The four files with QLFC-3 include other work such as checksums, inverse sorting and disk writes. The two subsets below split the same 12 files.

## OSDB on one thread

Time includes two fast QLFC frames and a third frame with a different entropy coder. All three Compact builds use the same archive.

| Run | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 108.82 | 111.32 | 107.38 | ✅ 70.25 | 6/8 | 0/8 |
| Repeat | 112.25 | 109.81 | 109.00 | ✅ 68.39 | 5/8 | 0/8 |
| Confirmation | 176.31 | 162.54 | 165.92 | ✅ 120.15 | 5/8 | 0/8 |
| Pooled | 125.99 | 119.07 | 120.01 | ✅ 73.60 | 16/24 | 0/24 |

## Changes from the previous reader

Changes compare sums of per-file medians. Negative values mean less time. Round wins use the same samples and aggregation as the full comparison.

| Inputs | Front | Adaptive | Front wins vs previous | Adaptive wins vs previous | Adaptive wins vs Front | Front wins vs 7-Zip | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| OSDB | -5.49% | -4.75% | 16/24 | 16/24 | 12/24 | 0/24 | 0/24 |
| Three text files | +0.02% | +2.08% | 13/24 | 7/24 | 2/24 | 0/24 | 0/24 |
| All 12 files | -0.20% | +0.82% | 16/24 | 13/24 | 7/24 | 16/24 | 17/24 |

## Single-thread round wins

| Inputs | Previous vs 7-Zip | Adaptive vs Front | Adaptive vs previous | Adaptive vs 7-Zip |
| --- | ---: | ---: | ---: | ---: |
| All files | 14/24 | 7/24 | 13/24 | 17/24 |
| Fast QLFC | 0/24 | 5/24 | 11/24 | 0/24 |
| Other | 24/24 | 7/24 | 10/24 | 24/24 |

## All 12 files, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 1,242.38 | 162.69 | 27.53 |
| Front | ✅ 45,395,111 | 1,239.87 | ✅ 163.02 | 26.69 |
| Adaptive | ✅ 45,395,111 | 1,252.56 | 161.37 | 27.11 |
| 7-Zip | 48,758,631 | 1,273.76 | 158.68 | 57.42 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 116.41 | 114.03 | 116.52 | ✅ 66.17 | 9/24 | 0/24 |
| mozilla | ✅ 323.29 | 323.54 | 329.95 | 357.21 | 11/24 | 24/24 |
| mr | ✅ 25.13 | 25.76 | 25.25 | 81.50 | 12/24 | 24/24 |
| nci | 48.67 | 48.30 | ✅ 47.95 | 78.89 | 15/24 | 24/24 |
| ooffice | ✅ 63.29 | 65.72 | 66.21 | 74.39 | 9/24 | 21/24 |
| osdb | 125.99 | 119.07 | 120.01 | ✅ 73.60 | 16/24 | 0/24 |
| reymont | 55.16 | 55.42 | 56.34 | ✅ 37.25 | 5/24 | 0/24 |
| samba | 113.81 | 114.19 | 112.38 | ✅ 94.73 | 17/24 | 0/24 |
| sao | ✅ 15.99 | 17.17 | 16.63 | 94.93 | 9/24 | 24/24 |
| webster | 293.48 | 295.68 | 301.83 | ✅ 175.39 | 4/24 | 0/24 |
| x-ray | ✅ 20.54 | 20.65 | 20.58 | 116.06 | 13/24 | 24/24 |
| xml | 40.62 | 40.33 | 38.90 | ✅ 23.63 | 14/24 | 0/24 |

## Files using fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 13,081,251 | 591.04 | 110.31 | 27.53 |
| Front | ✅ 13,081,251 | 584.20 | 111.60 | 26.69 |
| Adaptive | ✅ 13,081,251 | 594.71 | 109.63 | 27.11 |
| 7-Zip | 15,390,140 | 352.41 | ✅ 185.00 | 48.11 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 116.41 | 114.03 | 116.52 | ✅ 66.17 | 9/24 | 0/24 |
| osdb | 125.99 | 119.07 | 120.01 | ✅ 73.60 | 16/24 | 0/24 |
| reymont | 55.16 | 55.42 | 56.34 | ✅ 37.25 | 5/24 | 0/24 |
| webster | 293.48 | 295.68 | 301.83 | ✅ 175.39 | 4/24 | 0/24 |

## Files without fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 32,313,860 | 651.34 | ✅ 210.22 | 21.78 |
| Front | ✅ 32,313,860 | 655.66 | 208.83 | 22.27 |
| Adaptive | ✅ 32,313,860 | 657.85 | 208.14 | 21.79 |
| 7-Zip | 33,368,491 | 921.35 | 148.61 | 57.42 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mozilla | ✅ 323.29 | 323.54 | 329.95 | 357.21 | 11/24 | 24/24 |
| mr | ✅ 25.13 | 25.76 | 25.25 | 81.50 | 12/24 | 24/24 |
| nci | 48.67 | 48.30 | ✅ 47.95 | 78.89 | 15/24 | 24/24 |
| ooffice | ✅ 63.29 | 65.72 | 66.21 | 74.39 | 9/24 | 21/24 |
| samba | 113.81 | 114.19 | 112.38 | ✅ 94.73 | 17/24 | 0/24 |
| sao | ✅ 15.99 | 17.17 | 16.63 | 94.93 | 9/24 | 24/24 |
| x-ray | ✅ 20.54 | 20.65 | 20.58 | 116.06 | 13/24 | 24/24 |
| xml | 40.62 | 40.33 | 38.90 | ✅ 23.63 | 14/24 | 0/24 |

## Native decoder only

Each time sums the median of 12 calls per frame. This excludes inverse sorting, other codecs, process startup and disk I/O.

| Input | Frames | Previous ms | Front ms | Adaptive ms | Adaptive vs previous | Adaptive vs Front |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 3 | 65.47 | 65.90 | 68.82 | +5.1% | +4.4% |
| osdb | 2 | 58.17 | 57.86 | 59.88 | +2.9% | +3.5% |
| reymont | 2 | 30.39 | 30.59 | 32.43 | +6.7% | +6.0% |
| webster | 10 | 194.21 | 195.28 | 203.41 | +4.7% | +4.2% |
| Total | 17 | 348.24 | 349.63 | 364.54 | +4.7% | +4.3% |

## Parallel Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 472.84 | 427.46 | 47.71 |
| Front | ✅ 45,395,111 | 466.19 | ✅ 433.55 | 47.63 |
| Adaptive | ✅ 45,395,111 | 471.91 | 428.31 | 47.72 |
| 7-Zip | 48,758,631 | 1,236.30 | 163.49 | 69.17 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 35.04 | ✅ 34.07 | 36.06 | 63.02 | 3/8 | 8/8 |
| mozilla | 77.83 | 78.17 | ✅ 77.70 | 330.86 | 4/8 | 8/8 |
| mr | ✅ 20.07 | 20.38 | 20.22 | 83.98 | 3/8 | 8/8 |
| nci | 31.11 | 31.27 | ✅ 30.94 | 80.47 | 3/8 | 8/8 |
| ooffice | ✅ 44.80 | 44.97 | 45.37 | 66.67 | 3/8 | 8/8 |
| osdb | 37.93 | ✅ 37.45 | 37.50 | 67.87 | 3/8 | 8/8 |
| reymont | 25.92 | ✅ 25.08 | 26.34 | 37.31 | 4/8 | 8/8 |
| samba | 38.70 | 37.90 | ✅ 37.81 | 95.40 | 6/8 | 8/8 |
| sao | 13.69 | 13.84 | ✅ 13.34 | 90.99 | 6/8 | 8/8 |
| webster | 94.05 | ✅ 90.82 | 93.10 | 176.50 | 5/8 | 8/8 |
| x-ray | 17.03 | 16.93 | ✅ 16.78 | 120.41 | 6/8 | 8/8 |
| xml | 36.66 | 35.30 | 36.74 | ✅ 22.81 | 2/8 | 0/8 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 17,244,757 | 825.84 | ✅ 82.29 | 26.48 |
| Front | ✅ 17,244,757 | 891.52 | 76.23 | 26.48 |
| Adaptive | ✅ 17,244,757 | 939.54 | 72.33 | 26.48 |
| 7-Zip | 19,219,294 | 1,082.65 | 62.77 | 12.54 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 55.79 | 57.43 | 57.89 | ✅ 37.55 | 2/8 | 0/8 |
| mozilla | 13.14 | 12.97 | ✅ 12.73 | 62.43 | 6/8 | 8/8 |
| mr | 17.12 | ✅ 16.86 | 17.10 | 42.32 | 3/8 | 8/8 |
| nci | 13.01 | ✅ 12.71 | 12.86 | 21.65 | 4/8 | 8/8 |
| ooffice | 48.43 | ✅ 47.89 | 48.28 | 56.95 | 4/8 | 8/8 |
| osdb | 54.97 | 54.46 | 55.21 | ✅ 39.16 | 4/8 | 0/8 |
| reymont | 44.77 | 44.69 | 45.72 | ✅ 32.34 | 1/8 | 0/8 |
| samba | 15.81 | ✅ 15.61 | 15.69 | 28.65 | 6/8 | 8/8 |
| sao | 14.42 | 14.34 | ✅ 14.08 | 63.30 | 4/8 | 8/8 |
| webster | 49.76 | 48.41 | 50.18 | ✅ 35.66 | 3/8 | 0/8 |
| x-ray | ✅ 46.90 | 70.90 | 88.44 | 149.84 | 1/8 | 8/8 |
| xml | ✅ 93.10 | 111.88 | 118.08 | 132.30 | 3/8 | 4/8 |
| icu_normalizer-2.4.0 | ✅ 49.23 | 77.75 | 59.11 | 75.90 | 3/8 | 4/8 |
| ms-cabinet-0.1.5 | ✅ 16.81 | 17.47 | 19.15 | 32.70 | 4/8 | 7/8 |
| ms-compress-0.2.1 | ✅ 12.12 | 12.80 | 12.63 | 23.67 | 2/8 | 8/8 |
| objc2-0.6.5 | 48.61 | 49.67 | 48.74 | ✅ 17.94 | 4/8 | 0/8 |
| objc2-core-foundation-0.3.2 | 92.64 | ✅ 81.66 | 118.68 | 110.20 | 3/8 | 5/8 |
| objc2-foundation-0.2.2 | ✅ 24.18 | 27.69 | 28.49 | 24.84 | 3/8 | 2/8 |
| portable-atomic-1.15.0 | 11.96 | ✅ 11.60 | 12.64 | 18.09 | 3/8 | 8/8 |
| rustls-0.23.49 | 23.39 | 23.24 | 23.95 | ✅ 20.84 | 1/8 | 0/8 |
| syn-3.0.10 | 23.97 | 24.28 | 23.47 | ✅ 19.60 | 4/8 | 1/8 |
| wgpu-core-27.0.3 | 21.84 | 22.37 | 22.27 | ✅ 19.18 | 3/8 | 0/8 |
| zip-9.9.0 | 33.87 | 34.84 | 34.16 | ✅ 17.55 | 2/8 | 0/8 |

## Additional TAR files

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 5,352,186 | 193.60 | 83.22 | 17.27 |
| Front | ✅ 5,352,186 | 193.29 | 83.36 | 17.29 |
| Adaptive | ✅ 5,352,186 | 194.38 | 82.89 | 17.29 |
| 7-Zip | 5,622,701 | 189.48 | ✅ 85.03 | 11.55 |

| Input | Previous ms | Front ms | Adaptive ms | 7-Zip ms | Adaptive wins vs previous | Adaptive wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| canterbury | ✅ 19.82 | 20.73 | 20.39 | 22.94 | 2/8 | 8/8 |
| calgary | 49.77 | 50.77 | 49.55 | ✅ 29.27 | 4/8 | 0/8 |
| rar-reader-0.1.0 | 9.77 | ✅ 9.10 | 9.48 | 17.66 | 5/8 | 8/8 |
| lzma-turbo-0.12.2 | 32.15 | 32.23 | 31.92 | ✅ 19.04 | 7/8 | 0/8 |
| winit-0.30.13 | 25.17 | 25.44 | 25.73 | ✅ 19.35 | 2/8 | 0/8 |
| epaint_default_fonts-0.33.3 | ✅ 21.02 | 21.12 | 21.47 | 24.71 | 3/8 | 8/8 |
| rust-embed-8.14.0 | 25.86 | ✅ 24.65 | 25.73 | 25.92 | 5/8 | 5/8 |
| window-vibrancy-0.8.1 | 10.05 | ✅ 9.24 | 10.10 | 30.60 | 3/8 | 8/8 |
