# Compact extraction with interleaved streams

[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

## Full Silesia on one thread

Each time is the sum of per-file medians. The pooled row takes each median across all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. Wins count strictly faster rounds. For groups we sum times by round number across files measured separately. These counts describe this run on one PC.

| Run | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | ✅ 1,234.94 | 1,277.44 | 1,256.56 | 1,275.58 | 1/8 | 6/8 |
| Repeat | ✅ 1,217.00 | 1,227.45 | 1,228.38 | 1,226.77 | 2/8 | 4/8 |
| Confirmation | ✅ 1,159.43 | 1,178.06 | 1,183.27 | 1,187.28 | 1/8 | 4/8 |
| Pooled | ✅ 1,202.71 | 1,215.83 | 1,220.59 | 1,222.81 | 4/24 | 14/24 |

Peak memory is the largest per-file median peak working set. The four files with QLFC-3 include other work such as checksums, inverse sorting and disk writes. The two subsets below split the same 12 files.

## Single-thread round wins

| Inputs | Previous vs 7-Zip | Paired vs control | Paired vs previous | Paired vs 7-Zip |
| --- | ---: | ---: | ---: | ---: |
| All files | 21/24 | 8/24 | 4/24 | 14/24 |
| Fast QLFC | 0/24 | 8/24 | 3/24 | 0/24 |
| Other | 24/24 | 12/24 | 13/24 | 24/24 |

## All 12 files, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 1,202.71 | ✅ 168.05 | 27.11 |
| Control | ✅ 45,395,111 | 1,215.83 | 166.24 | 27.51 |
| Paired | ✅ 45,395,111 | 1,220.59 | 165.59 | 27.52 |
| 7-Zip | 48,758,631 | 1,222.81 | 165.29 | 57.42 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 102.69 | 120.03 | 116.02 | ✅ 63.11 | 1/24 | 0/24 |
| mozilla | 338.49 | ✅ 318.50 | 324.39 | 353.01 | 13/24 | 24/24 |
| mr | ✅ 24.91 | 25.11 | 25.08 | 75.49 | 12/24 | 24/24 |
| nci | ✅ 44.50 | 45.24 | 44.83 | 71.06 | 9/24 | 24/24 |
| ooffice | 58.36 | 58.31 | ✅ 57.69 | 64.61 | 15/24 | 24/24 |
| osdb | 104.61 | 107.33 | 108.62 | ✅ 67.01 | 3/24 | 0/24 |
| reymont | 53.07 | 54.84 | 55.10 | ✅ 36.47 | 2/24 | 0/24 |
| samba | 111.52 | 111.68 | 111.45 | ✅ 94.20 | 10/24 | 0/24 |
| sao | ✅ 15.45 | 15.78 | 15.50 | 89.33 | 10/24 | 24/24 |
| webster | 290.63 | 299.97 | 303.33 | ✅ 171.84 | 2/24 | 0/24 |
| x-ray | ✅ 20.60 | 20.85 | 20.63 | 114.36 | 14/24 | 24/24 |
| xml | 37.88 | 38.21 | 37.95 | ✅ 22.31 | 11/24 | 0/24 |

## Files using fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 13,081,251 | 550.99 | 118.33 | 27.11 |
| Control | ✅ 13,081,251 | 582.17 | 111.99 | 27.51 |
| Paired | ✅ 13,081,251 | 583.06 | 111.82 | 27.52 |
| 7-Zip | 15,390,140 | 338.43 | ✅ 192.65 | 48.12 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 102.69 | 120.03 | 116.02 | ✅ 63.11 | 1/24 | 0/24 |
| osdb | 104.61 | 107.33 | 108.62 | ✅ 67.01 | 3/24 | 0/24 |
| reymont | 53.07 | 54.84 | 55.10 | ✅ 36.47 | 2/24 | 0/24 |
| webster | 290.63 | 299.97 | 303.33 | ✅ 171.84 | 2/24 | 0/24 |

## Files without fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 32,313,860 | 651.72 | 210.09 | 21.77 |
| Control | ✅ 32,313,860 | 633.67 | ✅ 216.08 | 22.04 |
| Paired | ✅ 32,313,860 | 637.53 | 214.77 | 22.28 |
| 7-Zip | 33,368,491 | 884.38 | 154.82 | 57.42 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mozilla | 338.49 | ✅ 318.50 | 324.39 | 353.01 | 13/24 | 24/24 |
| mr | ✅ 24.91 | 25.11 | 25.08 | 75.49 | 12/24 | 24/24 |
| nci | ✅ 44.50 | 45.24 | 44.83 | 71.06 | 9/24 | 24/24 |
| ooffice | 58.36 | 58.31 | ✅ 57.69 | 64.61 | 15/24 | 24/24 |
| samba | 111.52 | 111.68 | 111.45 | ✅ 94.20 | 10/24 | 0/24 |
| sao | ✅ 15.45 | 15.78 | 15.50 | 89.33 | 10/24 | 24/24 |
| x-ray | ✅ 20.60 | 20.85 | 20.63 | 114.36 | 14/24 | 24/24 |
| xml | 37.88 | 38.21 | 37.95 | ✅ 22.31 | 11/24 | 0/24 |

## Native decoder only

Each time sums the median of 12 calls per frame. This excludes inverse sorting, other codecs, process startup and disk I/O.

| Input | Frames | Previous ms | Control ms | Paired ms | Paired vs previous | Paired vs control |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 3 | 69.04 | 74.09 | 80.13 | +16.1% | +8.2% |
| osdb | 2 | 63.60 | 66.74 | 71.01 | +11.7% | +6.4% |
| reymont | 2 | 37.66 | 40.78 | 44.95 | +19.4% | +10.2% |
| webster | 10 | 216.50 | 237.51 | 248.04 | +14.6% | +4.4% |
| Total | 17 | 386.80 | 419.12 | 444.14 | +14.8% | +6.0% |

## Parallel Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 483.46 | ✅ 418.07 | 47.69 |
| Control | ✅ 45,395,111 | 488.19 | 414.02 | 47.73 |
| Paired | ✅ 45,395,111 | 483.96 | 417.64 | 47.76 |
| 7-Zip | 48,758,631 | 1,310.22 | 154.26 | 69.18 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | ✅ 33.67 | 35.84 | 34.51 | 66.28 | 2/8 | 8/8 |
| mozilla | ✅ 77.74 | 78.83 | 77.86 | 369.21 | 3/8 | 8/8 |
| mr | 21.46 | 21.55 | ✅ 21.09 | 85.25 | 6/8 | 8/8 |
| nci | 31.78 | 31.80 | ✅ 31.48 | 78.51 | 3/8 | 8/8 |
| ooffice | 49.62 | 49.67 | ✅ 49.25 | 73.75 | 5/8 | 8/8 |
| osdb | ✅ 39.12 | 39.40 | 39.17 | 67.47 | 3/8 | 8/8 |
| reymont | ✅ 26.74 | 27.11 | 27.29 | 36.82 | 2/8 | 8/8 |
| samba | ✅ 38.43 | 39.54 | 38.85 | 94.89 | 3/8 | 8/8 |
| sao | 13.81 | 13.77 | ✅ 13.46 | 89.87 | 7/8 | 8/8 |
| webster | 98.93 | ✅ 98.32 | 98.60 | 207.53 | 4/8 | 8/8 |
| x-ray | 18.00 | ✅ 17.82 | 17.90 | 118.24 | 4/8 | 8/8 |
| xml | 34.14 | 34.55 | 34.49 | ✅ 22.39 | 1/8 | 0/8 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 17,244,757 | 507.83 | ✅ 133.82 | 26.48 |
| Control | ✅ 17,244,757 | 519.11 | 130.91 | 26.47 |
| Paired | ✅ 17,244,757 | 519.79 | 130.74 | 26.48 |
| 7-Zip | 19,219,294 | 637.45 | 106.61 | 12.55 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 57.76 | 60.16 | 61.51 | ✅ 39.51 | 2/8 | 0/8 |
| mozilla | 12.02 | 12.30 | ✅ 11.45 | 58.72 | 6/8 | 8/8 |
| mr | ✅ 14.06 | 14.22 | 14.22 | 36.69 | 3/8 | 8/8 |
| nci | 11.25 | 11.41 | ✅ 10.97 | 19.37 | 6/8 | 8/8 |
| ooffice | ✅ 43.01 | 43.04 | 43.05 | 50.31 | 4/8 | 8/8 |
| osdb | 50.77 | 48.89 | 52.64 | ✅ 36.80 | 0/8 | 0/8 |
| reymont | 39.71 | 43.63 | 41.53 | ✅ 30.07 | 1/8 | 0/8 |
| samba | 12.57 | 12.63 | ✅ 12.37 | 24.22 | 6/8 | 8/8 |
| sao | 11.99 | 11.83 | ✅ 11.23 | 56.07 | 6/8 | 8/8 |
| webster | 37.12 | 38.12 | 38.75 | ✅ 29.10 | 0/8 | 0/8 |
| x-ray | 12.60 | 12.62 | ✅ 12.45 | 60.72 | 7/8 | 8/8 |
| xml | 10.49 | 10.75 | ✅ 10.40 | 18.11 | 5/8 | 8/8 |
| icu_normalizer-2.4.0 | 18.11 | 18.35 | ✅ 18.10 | 20.29 | 4/8 | 7/8 |
| ms-cabinet-0.1.5 | 8.65 | 8.80 | ✅ 8.53 | 19.01 | 7/8 | 8/8 |
| ms-compress-0.2.1 | ✅ 9.75 | 10.02 | 9.81 | 19.53 | 3/8 | 8/8 |
| objc2-0.6.5 | 39.57 | 40.27 | 41.03 | ✅ 15.10 | 3/8 | 0/8 |
| objc2-core-foundation-0.3.2 | ✅ 14.13 | 15.51 | 15.68 | 14.79 | 1/8 | 2/8 |
| objc2-foundation-0.2.2 | 16.00 | 16.40 | 16.24 | ✅ 14.84 | 1/8 | 0/8 |
| portable-atomic-1.15.0 | ✅ 7.60 | 7.71 | 7.72 | 12.84 | 1/8 | 8/8 |
| rustls-0.23.49 | 18.11 | 18.61 | 18.59 | ✅ 16.07 | 0/8 | 0/8 |
| syn-3.0.10 | 17.53 | 18.07 | 18.00 | ✅ 15.82 | 1/8 | 0/8 |
| wgpu-core-27.0.3 | 16.69 | 17.20 | 17.21 | ✅ 15.24 | 1/8 | 0/8 |
| zip-9.9.0 | 28.36 | 28.57 | 28.31 | ✅ 14.23 | 4/8 | 0/8 |

## Additional TAR files

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 5,352,186 | 210.79 | 76.44 | 17.29 |
| Control | ✅ 5,352,186 | 216.31 | 74.49 | 17.29 |
| Paired | ✅ 5,352,186 | 215.77 | 74.67 | 17.28 |
| 7-Zip | 5,622,701 | 204.30 | ✅ 78.87 | 11.59 |

| Input | Previous ms | Control ms | Paired ms | 7-Zip ms | Paired wins vs previous | Paired wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| canterbury | 19.17 | 19.27 | ✅ 19.14 | 22.10 | 4/8 | 8/8 |
| calgary | 52.59 | 56.85 | 58.08 | ✅ 32.13 | 4/8 | 0/8 |
| rar-reader-0.1.0 | 10.07 | 10.13 | ✅ 9.88 | 19.00 | 5/8 | 8/8 |
| lzma-turbo-0.12.2 | 40.34 | 39.66 | 39.20 | ✅ 23.34 | 5/8 | 0/8 |
| winit-0.30.13 | 29.19 | 30.63 | 30.57 | ✅ 20.93 | 2/8 | 0/8 |
| epaint_default_fonts-0.33.3 | 24.01 | ✅ 23.92 | 24.21 | 28.14 | 5/8 | 8/8 |
| rust-embed-8.14.0 | ✅ 25.12 | 25.61 | 25.12 | 27.13 | 4/8 | 6/8 |
| window-vibrancy-0.8.1 | 10.30 | 10.23 | ✅ 9.57 | 31.53 | 7/8 | 8/8 |
