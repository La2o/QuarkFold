# Compact extraction with two replacement decoders

[Method and limits](README.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

## Full Silesia on one thread

Each time is the sum of per-file medians. The pooled row takes each median across all 24 samples. ✅ marks the fastest time, highest throughput or smallest archive. Wins count strictly faster rounds. For groups we sum times by round number across files measured separately. These counts describe this run on one PC.

| Run | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | ✅ 1,278.58 | 1,385.50 | 1,381.47 | 1,314.84 | 2/8 | 4/8 |
| Repeat | 1,465.50 | 1,538.03 | 1,440.35 | ✅ 1,437.41 | 3/8 | 2/8 |
| Confirmation | 1,482.29 | 1,490.31 | ✅ 1,393.23 | 1,489.41 | 5/8 | 7/8 |
| Pooled | 1,359.75 | 1,431.55 | ✅ 1,352.42 | 1,359.71 | 10/24 | 13/24 |

Peak memory is the largest per-file median peak working set. The four files with QLFC-3 include other work such as checksums, inverse sorting and disk writes. The two subsets below split the same 12 files.

## All 12 files, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 1,359.75 | 148.64 | 26.71 |
| Bounded Rust | ✅ 45,395,111 | 1,431.55 | 141.19 | 26.87 |
| New native | ✅ 45,395,111 | 1,352.42 | ✅ 149.45 | 27.51 |
| 7-Zip | 48,758,631 | 1,359.71 | 148.65 | 57.42 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 119.87 | 133.04 | 117.19 | ✅ 70.92 | 13/24 | 0/24 |
| mozilla | 332.33 | ✅ 331.17 | 333.72 | 372.22 | 8/24 | 20/24 |
| mr | ✅ 30.95 | 31.69 | 31.37 | 83.99 | 12/24 | 24/24 |
| nci | 53.92 | 52.40 | ✅ 52.13 | 85.35 | 12/24 | 24/24 |
| ooffice | 63.31 | 63.20 | ✅ 63.02 | 70.99 | 13/24 | 20/24 |
| osdb | 121.28 | 130.77 | 121.71 | ✅ 72.66 | 12/24 | 0/24 |
| reymont | 65.25 | 72.09 | 64.39 | ✅ 41.94 | 16/24 | 0/24 |
| samba | 132.98 | 130.79 | 132.42 | ✅ 106.53 | 13/24 | 0/24 |
| sao | 18.89 | ✅ 18.58 | 19.33 | 99.27 | 9/24 | 24/24 |
| webster | 347.14 | 395.47 | 345.29 | ✅ 198.60 | 13/24 | 0/24 |
| x-ray | 24.99 | 24.91 | ✅ 24.90 | 131.12 | 11/24 | 24/24 |
| xml | 48.84 | 47.45 | 46.96 | ✅ 26.11 | 12/24 | 0/24 |

## Files using fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 13,081,251 | 653.54 | 99.76 | 26.71 |
| Bounded Rust | ✅ 13,081,251 | 731.36 | 89.15 | 26.87 |
| New native | ✅ 13,081,251 | 648.57 | 100.52 | 27.51 |
| 7-Zip | 15,390,140 | 384.13 | ✅ 169.73 | 48.11 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 119.87 | 133.04 | 117.19 | ✅ 70.92 | 13/24 | 0/24 |
| osdb | 121.28 | 130.77 | 121.71 | ✅ 72.66 | 12/24 | 0/24 |
| reymont | 65.25 | 72.09 | 64.39 | ✅ 41.94 | 16/24 | 0/24 |
| webster | 347.14 | 395.47 | 345.29 | ✅ 198.60 | 13/24 | 0/24 |

## Files without fast QLFC, pooled

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 32,313,860 | 706.21 | 193.88 | 22.03 |
| Bounded Rust | ✅ 32,313,860 | 700.19 | ✅ 195.55 | 21.79 |
| New native | ✅ 32,313,860 | 703.85 | 194.54 | 21.77 |
| 7-Zip | 33,368,491 | 975.59 | 140.35 | 57.42 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mozilla | 332.33 | ✅ 331.17 | 333.72 | 372.22 | 8/24 | 20/24 |
| mr | ✅ 30.95 | 31.69 | 31.37 | 83.99 | 12/24 | 24/24 |
| nci | 53.92 | 52.40 | ✅ 52.13 | 85.35 | 12/24 | 24/24 |
| ooffice | 63.31 | 63.20 | ✅ 63.02 | 70.99 | 13/24 | 20/24 |
| samba | 132.98 | 130.79 | 132.42 | ✅ 106.53 | 13/24 | 0/24 |
| sao | 18.89 | ✅ 18.58 | 19.33 | 99.27 | 9/24 | 24/24 |
| x-ray | 24.99 | 24.91 | ✅ 24.90 | 131.12 | 11/24 | 24/24 |
| xml | 48.84 | 47.45 | 46.96 | ✅ 26.11 | 12/24 | 0/24 |

## Native decoder only

Each time sums the median of 12 calls per frame. This excludes inverse sorting, other codecs, process startup and disk I/O.

| Input | Frames | Previous ms | New native ms | Time change |
| --- | ---: | ---: | ---: | ---: |
| dickens | 3 | 64.80 | 64.59 | -0.3% |
| osdb | 2 | 56.90 | 57.16 | +0.5% |
| reymont | 2 | 30.08 | 30.03 | -0.1% |
| webster | 10 | 196.14 | 194.35 | -0.9% |
| Total | 17 | 347.92 | 346.14 | -0.5% |

## Parallel Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 532.10 | ✅ 379.85 | 47.72 |
| Bounded Rust | ✅ 45,395,111 | 538.26 | 375.51 | 47.77 |
| New native | ✅ 45,395,111 | 538.99 | 375.00 | 47.74 |
| 7-Zip | 48,758,631 | 1,360.95 | 148.51 | 69.18 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 36.07 | 39.63 | ✅ 34.77 | 70.17 | 3/8 | 8/8 |
| mozilla | 119.79 | ✅ 113.79 | 127.17 | 422.10 | 5/8 | 8/8 |
| mr | 21.46 | 21.32 | ✅ 21.31 | 83.53 | 4/8 | 8/8 |
| nci | 32.88 | ✅ 32.39 | 32.95 | 79.60 | 4/8 | 8/8 |
| ooffice | 47.31 | 47.17 | ✅ 47.04 | 69.79 | 6/8 | 8/8 |
| osdb | 38.15 | 39.38 | ✅ 37.95 | 66.74 | 6/8 | 8/8 |
| reymont | 27.98 | 29.28 | ✅ 26.70 | 40.35 | 6/8 | 8/8 |
| samba | 38.87 | ✅ 37.76 | 37.93 | 93.95 | 6/8 | 8/8 |
| sao | 14.68 | ✅ 14.35 | 14.95 | 95.52 | 7/8 | 8/8 |
| webster | ✅ 93.34 | 100.47 | 94.56 | 179.67 | 4/8 | 8/8 |
| x-ray | 17.84 | 17.91 | ✅ 17.81 | 131.16 | 5/8 | 8/8 |
| xml | 43.73 | 44.82 | 45.87 | ✅ 28.37 | 2/8 | 1/8 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 17,244,757 | 525.39 | 129.35 | 26.49 |
| Bounded Rust | ✅ 17,244,757 | 547.00 | 124.23 | 26.48 |
| New native | ✅ 17,244,757 | 520.66 | ✅ 130.52 | 26.47 |
| 7-Zip | 19,219,294 | 647.80 | 104.90 | 12.55 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 45.80 | 52.37 | 45.67 | ✅ 31.92 | 5/8 | 0/8 |
| mozilla | 10.38 | 10.44 | ✅ 10.19 | 56.49 | 6/8 | 8/8 |
| mr | 16.99 | 17.16 | ✅ 16.35 | 40.74 | 4/8 | 8/8 |
| nci | 12.23 | 12.34 | ✅ 12.04 | 20.87 | 5/8 | 8/8 |
| ooffice | 46.30 | ✅ 45.62 | 48.20 | 53.13 | 2/8 | 8/8 |
| osdb | 54.29 | 53.94 | 47.74 | ✅ 39.10 | 7/8 | 0/8 |
| reymont | 42.64 | 48.21 | 43.09 | ✅ 29.21 | 5/8 | 0/8 |
| samba | 14.00 | 14.36 | ✅ 13.47 | 25.53 | 5/8 | 8/8 |
| sao | 12.04 | 11.78 | ✅ 11.55 | 56.98 | 5/8 | 8/8 |
| webster | 37.23 | 42.09 | 37.62 | ✅ 29.48 | 2/8 | 0/8 |
| x-ray | 13.11 | 12.79 | ✅ 12.77 | 61.53 | 6/8 | 8/8 |
| xml | ✅ 10.74 | 10.75 | 10.78 | 18.43 | 2/8 | 8/8 |
| icu_normalizer-2.4.0 | ✅ 18.39 | 18.51 | 18.52 | 20.71 | 4/8 | 7/8 |
| ms-cabinet-0.1.5 | ✅ 8.69 | 8.72 | 8.74 | 19.02 | 3/8 | 8/8 |
| ms-compress-0.2.1 | 10.51 | ✅ 10.40 | 10.42 | 20.46 | 4/8 | 8/8 |
| objc2-0.6.5 | 44.74 | 44.56 | 48.00 | ✅ 17.73 | 3/8 | 0/8 |
| objc2-core-foundation-0.3.2 | 14.29 | 15.06 | 13.89 | ✅ 13.81 | 3/8 | 3/8 |
| objc2-foundation-0.2.2 | 17.97 | 18.64 | 18.53 | ✅ 15.48 | 3/8 | 0/8 |
| portable-atomic-1.15.0 | 7.84 | ✅ 7.78 | 7.84 | 13.48 | 4/8 | 8/8 |
| rustls-0.23.49 | 18.24 | 19.19 | 17.98 | ✅ 15.93 | 6/8 | 0/8 |
| syn-3.0.10 | 17.37 | 18.24 | 17.26 | ✅ 15.37 | 6/8 | 0/8 |
| wgpu-core-27.0.3 | 16.92 | 17.69 | 16.83 | ✅ 14.97 | 4/8 | 0/8 |
| zip-9.9.0 | 34.69 | 36.34 | 33.18 | ✅ 17.43 | 6/8 | 0/8 |

## Additional TAR files

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 5,352,186 | 216.61 | 74.38 | 17.29 |
| Bounded Rust | ✅ 5,352,186 | 218.44 | 73.76 | 17.30 |
| New native | ✅ 5,352,186 | 216.59 | 74.39 | 17.29 |
| 7-Zip | 5,622,701 | 208.26 | ✅ 77.37 | 11.57 |

| Input | Previous ms | Bounded Rust ms | New native ms | 7-Zip ms | Native wins vs previous | Native wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| canterbury | 22.41 | 22.57 | ✅ 22.36 | 26.23 | 4/8 | 8/8 |
| calgary | 58.41 | 59.85 | 58.64 | ✅ 32.51 | 4/8 | 0/8 |
| rar-reader-0.1.0 | 10.24 | 10.72 | ✅ 9.76 | 18.90 | 7/8 | 8/8 |
| lzma-turbo-0.12.2 | 42.03 | 40.70 | 41.45 | ✅ 22.81 | 5/8 | 0/8 |
| winit-0.30.13 | 25.95 | 28.14 | 26.57 | ✅ 20.51 | 3/8 | 0/8 |
| epaint_default_fonts-0.33.3 | 21.61 | ✅ 20.98 | 22.07 | 26.20 | 4/8 | 8/8 |
| rust-embed-8.14.0 | 25.54 | 25.14 | ✅ 24.96 | 28.43 | 5/8 | 8/8 |
| window-vibrancy-0.8.1 | 10.42 | ✅ 10.35 | 10.79 | 32.68 | 3/8 | 8/8 |
