# First trial with SHA-256 on one logical CPU

[Method and limits](../README.md) · [Plans](plans.csv) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

Each time sums per-file median extraction times. The pooled row uses all 24 samples per file. Round wins compare the sums for corresponding round numbers. Throughput uses the original bytes. A positive change means faster extraction. Peak memory is the largest per-file median peak working set. ✅ marks the highest throughput and smallest archive in each summary.

## Full Silesia, repeatability

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 1,196.58 | 1,205.04 | 1,138.15 | 1,213.98 | +5.13% | 7/8 | 7/8 |
| Repeat | 1,177.95 | 1,192.91 | 1,124.90 | 1,210.20 | +4.72% | 8/8 | 8/8 |
| Confirmation | 1,186.65 | 1,202.22 | 1,132.82 | 1,219.18 | +4.75% | 8/8 | 8/8 |
| Pooled | 1,183.22 | 1,192.75 | 1,123.52 | 1,210.14 | +5.31% | 23/24 | 23/24 |

Pooled throughput changed by +5.31%. Pooled elapsed time changed by -5.05%. All 43 planned archives met the individual size cap.

## Full Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | 45,395,111 | 1,183.22 | 170.82 | 26.66 |
| New reader, old archives | 45,395,111 | 1,192.75 | 169.46 | 27.51 |
| Planned | ✅ 45,333,445 | 1,123.52 | ✅ 179.90 | 38.48 |
| 7-Zip | 48,758,631 | 1,210.14 | 167.02 | 57.39 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 100.36 | 103.27 | 102.56 | 61.41 | -2.14% | 3/24 | 0/24 |
| mozilla | 303.41 | 303.67 | 304.41 | 324.20 | -0.33% | 9/24 | 24/24 |
| mr | 25.20 | 25.35 | 25.63 | 75.16 | -1.67% | 9/24 | 24/24 |
| nci | 46.00 | 45.38 | 49.55 | 72.38 | -7.17% | 2/24 | 24/24 |
| ooffice | 59.05 | 59.17 | 58.67 | 65.14 | +0.66% | 14/24 | 24/24 |
| osdb | 107.22 | 109.18 | 108.77 | 68.40 | -1.42% | 7/24 | 0/24 |
| reymont | 54.39 | 56.04 | 55.19 | 37.07 | -1.45% | 5/24 | 0/24 |
| samba | 113.31 | 114.24 | 40.19 | 95.56 | +181.91% | 24/24 | 24/24 |
| sao | 16.28 | 16.27 | 16.26 | 91.26 | +0.17% | 11/24 | 24/24 |
| webster | 297.56 | 299.71 | 301.80 | 178.73 | -1.40% | 6/24 | 0/24 |
| x-ray | 21.47 | 21.18 | 21.34 | 117.73 | +0.59% | 14/24 | 24/24 |
| xml | 38.96 | 39.30 | 39.14 | 23.10 | -0.48% | 9/24 | 0/24 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | ✅ 17,244,757 | 515.29 | ✅ 131.88 | 26.45 |
| New reader, old archives | ✅ 17,244,757 | 520.24 | 130.63 | 26.45 |
| Planned | ✅ 17,244,757 | 519.94 | 130.70 | 26.46 |
| 7-Zip | 19,219,294 | 643.84 | 105.55 | 12.52 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 46.81 | 48.54 | 47.44 | 32.73 | -1.34% | 2/8 | 0/8 |
| icu_normalizer-2.4.0 | 18.29 | 18.15 | 18.16 | 20.30 | +0.68% | 5/8 | 8/8 |
| mozilla | 10.62 | 10.38 | 10.31 | 57.22 | +3.01% | 8/8 | 8/8 |
| mr | 13.98 | 13.89 | 13.79 | 36.76 | +1.39% | 8/8 | 8/8 |
| ms-cabinet-0.1.5 | 8.59 | 8.60 | 8.52 | 18.70 | +0.82% | 6/8 | 8/8 |
| ms-compress-0.2.1 | 9.86 | 9.77 | 9.68 | 19.46 | +1.85% | 7/8 | 8/8 |
| nci | 12.40 | 12.12 | 12.54 | 21.97 | -1.09% | 3/8 | 8/8 |
| objc2-0.6.5 | 39.78 | 39.99 | 39.62 | 14.22 | +0.42% | 7/8 | 0/8 |
| objc2-core-foundation-0.3.2 | 13.16 | 13.11 | 13.17 | 12.90 | -0.06% | 5/8 | 1/8 |
| objc2-foundation-0.2.2 | 16.08 | 16.26 | 16.37 | 14.70 | -1.77% | 2/8 | 0/8 |
| ooffice | 50.76 | 47.68 | 50.92 | 56.25 | -0.31% | 5/8 | 7/8 |
| osdb | 50.41 | 54.59 | 54.81 | 37.76 | -8.02% | 3/8 | 0/8 |
| portable-atomic-1.15.0 | 7.86 | 7.60 | 7.57 | 13.10 | +3.83% | 8/8 | 8/8 |
| reymont | 37.68 | 38.69 | 37.82 | 27.34 | -0.35% | 5/8 | 0/8 |
| rustls-0.23.49 | 18.72 | 19.06 | 19.24 | 16.50 | -2.73% | 2/8 | 0/8 |
| samba | 12.52 | 13.07 | 12.82 | 24.49 | -2.32% | 5/8 | 8/8 |
| sao | 11.97 | 11.81 | 11.20 | 56.31 | +6.94% | 7/8 | 8/8 |
| syn-3.0.10 | 22.55 | 23.05 | 21.59 | 19.39 | +4.44% | 5/8 | 0/8 |
| webster | 38.24 | 38.92 | 38.50 | 29.17 | -0.69% | 3/8 | 0/8 |
| wgpu-core-27.0.3 | 19.46 | 19.62 | 19.04 | 17.14 | +2.22% | 4/8 | 0/8 |
| x-ray | 12.51 | 12.48 | 12.35 | 61.72 | +1.29% | 7/8 | 8/8 |
| xml | 10.59 | 10.65 | 11.58 | 19.36 | -8.52% | 2/8 | 8/8 |
| zip-9.9.0 | 32.44 | 32.24 | 32.91 | 16.33 | -1.42% | 4/8 | 0/8 |

## Additional TARs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | ✅ 5,352,186 | 180.79 | 89.12 | 17.27 |
| New reader, old archives | ✅ 5,352,186 | 180.74 | ✅ 89.15 | 17.29 |
| Planned | ✅ 5,352,186 | 181.25 | 88.90 | 17.29 |
| 7-Zip | 5,622,701 | 182.34 | 88.37 | 11.53 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 47.21 | 47.05 | 47.69 | 29.15 | -1.00% | 1/8 | 0/8 |
| canterbury | 19.58 | 19.60 | 19.50 | 22.83 | +0.39% | 7/8 | 8/8 |
| epaint_default_fonts-0.33.3 | 20.46 | 20.40 | 20.46 | 24.06 | -0.00% | 4/8 | 8/8 |
| lzma-turbo-0.12.2 | 31.66 | 31.76 | 31.69 | 19.51 | -0.09% | 4/8 | 0/8 |
| rar-reader-0.1.0 | 8.68 | 8.57 | 8.57 | 16.57 | +1.27% | 7/8 | 8/8 |
| rust-embed-8.14.0 | 20.66 | 20.76 | 20.57 | 23.84 | +0.42% | 6/8 | 8/8 |
| window-vibrancy-0.8.1 | 7.86 | 7.86 | 7.82 | 26.52 | +0.58% | 6/8 | 8/8 |
| winit-0.30.13 | 24.68 | 24.75 | 24.95 | 19.86 | -1.08% | 0/8 | 0/8 |
