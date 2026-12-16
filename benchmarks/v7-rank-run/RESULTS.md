# QLFC rank and run decoding on Windows

[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

## Full Silesia on one thread

Each time is the sum of per-file medians. The pooled row takes each median across all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. Wins count strictly faster rounds. For groups we sum times by round number across files measured separately. These counts describe this run on one PC.

| Run | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 1,411.36 | ✅ 1,398.60 | 1,401.15 | 1,406.60 | 5/8 | 3/8 |
| Repeat | 1,275.88 | 1,291.99 | ✅ 1,264.51 | 1,285.74 | 5/8 | 5/8 |
| Confirmation | ✅ 1,346.31 | 1,379.32 | 1,480.71 | 1,350.78 | 4/8 | 2/8 |
| Pooled | 1,354.79 | ✅ 1,353.54 | 1,365.05 | 1,361.24 | 14/24 | 10/24 |

Peak memory is the largest per-file median peak working set. The four files with QLFC-3 include other work such as checksums, inverse sorting and disk writes. The two subsets below split the same 12 files.

## Single-thread round wins

| Inputs | Previous vs 7-Zip | Early update vs AVX2 | Early update vs previous | Early update vs 7-Zip |
| --- | ---: | ---: | ---: | ---: |
| All files | 10/24 | 12/24 | 14/24 | 10/24 |
| Fast QLFC | 0/24 | 7/24 | 13/24 | 0/24 |
| Other | 24/24 | 16/24 | 16/24 | 24/24 |

## All 12 files, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 1,354.79 | 149.19 | 27.50 |
| AVX2 | ✅ 45,395,111 | 1,353.54 | ✅ 149.33 | 27.52 |
| Early update | ✅ 45,395,111 | 1,365.05 | 148.07 | 27.51 |
| 7-Zip | 48,758,631 | 1,361.24 | 148.48 | 57.43 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 122.48 | 121.79 | 124.04 | ✅ 70.67 | 14/24 | 0/24 |
| mozilla | 330.18 | 328.40 | ✅ 328.08 | 365.59 | 14/24 | 23/24 |
| mr | 30.77 | 31.04 | ✅ 30.66 | 83.99 | 14/24 | 24/24 |
| nci | ✅ 49.56 | 50.89 | 50.69 | 82.79 | 10/24 | 24/24 |
| ooffice | 64.32 | 65.04 | ✅ 63.87 | 72.42 | 12/24 | 24/24 |
| osdb | 119.00 | 117.96 | 119.23 | ✅ 73.80 | 11/24 | 0/24 |
| reymont | 67.60 | 66.62 | 68.52 | ✅ 43.07 | 11/24 | 0/24 |
| samba | 124.69 | 123.84 | 123.40 | ✅ 103.17 | 11/24 | 0/24 |
| sao | 17.71 | ✅ 16.87 | 16.99 | 95.49 | 12/24 | 24/24 |
| webster | 359.77 | 362.50 | 371.62 | ✅ 214.09 | 10/24 | 0/24 |
| x-ray | ✅ 23.96 | 24.06 | 23.99 | 130.02 | 13/24 | 24/24 |
| xml | 44.74 | 44.52 | 43.96 | ✅ 26.15 | 13/24 | 0/24 |

## Files using fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 13,081,251 | 668.85 | 97.48 | 27.50 |
| AVX2 | ✅ 13,081,251 | 668.87 | 97.47 | 27.52 |
| Early update | ✅ 13,081,251 | 683.41 | 95.40 | 27.51 |
| 7-Zip | 15,390,140 | 401.63 | ✅ 162.33 | 48.11 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 122.48 | 121.79 | 124.04 | ✅ 70.67 | 14/24 | 0/24 |
| osdb | 119.00 | 117.96 | 119.23 | ✅ 73.80 | 11/24 | 0/24 |
| reymont | 67.60 | 66.62 | 68.52 | ✅ 43.07 | 11/24 | 0/24 |
| webster | 359.77 | 362.50 | 371.62 | ✅ 214.09 | 10/24 | 0/24 |

## Files without fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 32,313,860 | 685.93 | 199.62 | 21.78 |
| AVX2 | ✅ 32,313,860 | 684.67 | 199.99 | 22.28 |
| Early update | ✅ 32,313,860 | 681.63 | ✅ 200.88 | 21.75 |
| 7-Zip | 33,368,491 | 959.61 | 142.69 | 57.43 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mozilla | 330.18 | 328.40 | ✅ 328.08 | 365.59 | 14/24 | 23/24 |
| mr | 30.77 | 31.04 | ✅ 30.66 | 83.99 | 14/24 | 24/24 |
| nci | ✅ 49.56 | 50.89 | 50.69 | 82.79 | 10/24 | 24/24 |
| ooffice | 64.32 | 65.04 | ✅ 63.87 | 72.42 | 12/24 | 24/24 |
| samba | 124.69 | 123.84 | 123.40 | ✅ 103.17 | 11/24 | 0/24 |
| sao | 17.71 | ✅ 16.87 | 16.99 | 95.49 | 12/24 | 24/24 |
| x-ray | ✅ 23.96 | 24.06 | 23.99 | 130.02 | 13/24 | 24/24 |
| xml | 44.74 | 44.52 | 43.96 | ✅ 26.15 | 13/24 | 0/24 |

## Compiler-only comparison

| Inputs | AVX2 wins vs previous | AVX2 wins vs 7-Zip |
| --- | ---: | ---: |
| All files | 12/24 | 15/24 |
| Fast QLFC | 12/24 | 0/24 |
| Other | 10/24 | 24/24 |

## Binary decisions in the 17 fast QLFC frames

Counts exclude stream headers and alphabet decoding. They measure how often each step runs. Elapsed time is measured separately without instrumentation.

| Input | Runs | Rank decisions | Run decisions | Rank share | Rank below 16 | Ranks ≥ 16 | One-byte runs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 4,428,340 | 15,866,254 | 8,224,692 | 65.9% | 96.9% | 139,260 | 72.5% |
| osdb | 2,706,989 | 20,964,052 | 3,511,823 | 85.7% | 47.6% | 1,417,529 | 90.1% |
| reymont | 1,986,408 | 7,227,316 | 3,665,030 | 66.4% | 95.2% | 95,825 | 72.3% |
| webster | 12,222,337 | 45,980,105 | 23,402,699 | 66.3% | 94.7% | 648,679 | 71.0% |
| Total | 21,344,074 | 90,037,727 | 38,804,244 | 69.9% | 89.2% | 2,301,293 | 73.8% |

## Native decoder only

Each time sums the median of 12 calls per frame. This excludes inverse sorting, other codecs, process startup and disk I/O.

| Input | Frames | Previous ms | AVX2 ms | Early update ms | Early update vs previous | Early update vs AVX2 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 3 | 66.13 | 66.15 | 67.40 | +1.9% | +1.9% |
| osdb | 2 | 58.59 | 58.34 | 59.64 | +1.8% | +2.2% |
| reymont | 2 | 30.22 | 30.04 | 30.51 | +1.0% | +1.6% |
| webster | 10 | 191.45 | 190.85 | 193.77 | +1.2% | +1.5% |
| Total | 17 | 346.40 | 345.38 | 351.32 | +1.4% | +1.7% |

## Parallel Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 541.24 | 373.44 | 47.69 |
| AVX2 | ✅ 45,395,111 | 539.67 | ✅ 374.52 | 47.65 |
| Early update | ✅ 45,395,111 | 540.03 | 374.28 | 47.71 |
| 7-Zip | 48,758,631 | 1,438.15 | 140.54 | 69.17 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 42.95 | 42.39 | ✅ 42.16 | 74.32 | 3/8 | 7/8 |
| mozilla | ✅ 79.97 | 80.24 | 80.59 | 373.17 | 3/8 | 8/8 |
| mr | ✅ 20.05 | 21.42 | 20.86 | 85.96 | 4/8 | 8/8 |
| nci | 34.09 | 33.57 | ✅ 33.53 | 90.08 | 5/8 | 8/8 |
| ooffice | ✅ 50.43 | 50.74 | 51.70 | 76.57 | 2/8 | 8/8 |
| osdb | 44.91 | 47.38 | ✅ 44.03 | 84.77 | 5/8 | 8/8 |
| reymont | 40.51 | ✅ 37.55 | 40.17 | 51.28 | 7/8 | 8/8 |
| samba | 43.36 | ✅ 43.18 | 43.50 | 112.07 | 4/8 | 8/8 |
| sao | 17.26 | 17.31 | ✅ 16.99 | 103.73 | 6/8 | 8/8 |
| webster | 105.58 | ✅ 104.20 | 105.25 | 227.61 | 5/8 | 8/8 |
| x-ray | 19.41 | 19.22 | ✅ 18.84 | 131.47 | 7/8 | 8/8 |
| xml | 42.71 | 42.46 | 42.38 | ✅ 27.12 | 5/8 | 0/8 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 17,244,757 | 642.55 | ✅ 105.76 | 26.48 |
| AVX2 | ✅ 17,244,757 | 660.58 | 102.88 | 26.49 |
| Early update | ✅ 17,244,757 | 647.93 | 104.88 | 26.47 |
| 7-Zip | 19,219,294 | 755.27 | 89.98 | 12.55 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 57.03 | 57.99 | 59.43 | ✅ 38.82 | 0/8 | 0/8 |
| mozilla | 13.84 | 14.04 | ✅ 13.27 | 64.30 | 6/8 | 8/8 |
| mr | 17.26 | ✅ 17.00 | 17.46 | 42.28 | 5/8 | 8/8 |
| nci | 14.84 | 15.04 | ✅ 14.18 | 23.36 | 5/8 | 7/8 |
| ooffice | 52.59 | ✅ 49.97 | 50.69 | 60.59 | 6/8 | 8/8 |
| osdb | 60.18 | 60.98 | 59.50 | ✅ 40.75 | 5/8 | 0/8 |
| reymont | 45.70 | 46.00 | 47.20 | ✅ 31.58 | 2/8 | 0/8 |
| samba | ✅ 15.98 | 16.76 | 16.23 | 29.67 | 4/8 | 7/8 |
| sao | 14.75 | 14.84 | ✅ 13.86 | 66.40 | 6/8 | 8/8 |
| webster | 54.34 | 70.18 | 51.02 | ✅ 34.58 | 5/8 | 0/8 |
| x-ray | ✅ 15.85 | 19.25 | 17.45 | 72.22 | 6/8 | 8/8 |
| xml | ✅ 13.58 | 13.82 | 13.98 | 23.03 | 5/8 | 8/8 |
| icu_normalizer-2.4.0 | ✅ 22.40 | 22.72 | 22.98 | 26.45 | 3/8 | 7/8 |
| ms-cabinet-0.1.5 | 13.06 | 12.00 | ✅ 11.69 | 24.48 | 8/8 | 8/8 |
| ms-compress-0.2.1 | 12.50 | ✅ 12.41 | 12.62 | 23.01 | 2/8 | 8/8 |
| objc2-0.6.5 | 51.26 | 52.53 | 50.96 | ✅ 18.35 | 5/8 | 0/8 |
| objc2-core-foundation-0.3.2 | 19.17 | 17.93 | 18.09 | ✅ 16.77 | 6/8 | 2/8 |
| objc2-foundation-0.2.2 | 22.97 | 22.67 | 23.30 | ✅ 19.86 | 3/8 | 1/8 |
| portable-atomic-1.15.0 | 9.83 | ✅ 9.64 | 10.15 | 16.92 | 3/8 | 8/8 |
| rustls-0.23.49 | 24.37 | 24.40 | 23.41 | ✅ 20.85 | 6/8 | 0/8 |
| syn-3.0.10 | 30.09 | 27.37 | 27.97 | ✅ 22.10 | 6/8 | 0/8 |
| wgpu-core-27.0.3 | 23.75 | 24.27 | 23.01 | ✅ 19.72 | 7/8 | 1/8 |
| zip-9.9.0 | 37.19 | 38.77 | 49.49 | ✅ 19.16 | 1/8 | 2/8 |

## Additional TAR files

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 5,352,186 | 224.66 | 71.72 | 17.29 |
| AVX2 | ✅ 5,352,186 | 223.20 | 72.19 | 17.28 |
| Early update | ✅ 5,352,186 | 224.14 | 71.89 | 17.28 |
| 7-Zip | 5,622,701 | 215.26 | ✅ 74.85 | 11.56 |

| Input | Previous ms | AVX2 ms | Early update ms | 7-Zip ms | Early update wins vs previous | Early update wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| canterbury | 23.93 | 23.04 | ✅ 22.95 | 27.18 | 6/8 | 8/8 |
| calgary | 59.59 | 59.35 | 60.20 | ✅ 33.99 | 2/8 | 0/8 |
| rar-reader-0.1.0 | 10.98 | 10.76 | ✅ 10.66 | 20.02 | 7/8 | 8/8 |
| lzma-turbo-0.12.2 | 41.16 | 41.46 | 41.09 | ✅ 24.22 | 6/8 | 0/8 |
| winit-0.30.13 | 31.76 | 30.66 | 31.22 | ✅ 23.53 | 3/8 | 0/8 |
| epaint_default_fonts-0.33.3 | ✅ 23.49 | 23.72 | 24.06 | 28.01 | 3/8 | 8/8 |
| rust-embed-8.14.0 | ✅ 24.29 | 24.60 | 24.59 | 27.96 | 3/8 | 8/8 |
| window-vibrancy-0.8.1 | 9.47 | 9.61 | ✅ 9.35 | 30.34 | 5/8 | 8/8 |
