# V7 planner on one logical CPU

[Method and limits](README.md) · [Plans](plans.csv) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

Each time sums per-file median extraction times. The pooled row uses all 24 samples per file. Round wins compare the sums for corresponding round numbers. Throughput uses the original bytes. A positive change means faster extraction. Peak memory is the largest per-file median peak working set. ✅ marks the highest throughput and smallest archive in each summary.

## Full Silesia, repeatability

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 1,176.66 | 1,179.53 | 1,042.05 | 1,207.77 | +12.92% | 8/8 | 8/8 |
| Repeat | 1,183.31 | 1,184.55 | 1,045.95 | 1,208.70 | +13.13% | 8/8 | 8/8 |
| Confirmation | 1,186.42 | 1,191.08 | 1,047.17 | 1,212.40 | +13.30% | 8/8 | 8/8 |
| Pooled | 1,180.50 | 1,182.52 | 1,044.68 | 1,207.86 | +13.00% | 24/24 | 24/24 |

Pooled throughput changed by +13.00%. Pooled elapsed time changed by -11.50%. All 43 planned archives met the individual size cap.

## Full Silesia

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | 45,395,111 | 1,180.50 | 171.22 | 26.66 |
| New reader, old archives | 45,395,111 | 1,182.52 | 170.92 | 26.69 |
| Planned | ✅ 45,333,445 | 1,044.68 | ✅ 193.48 | 38.51 |
| 7-Zip | 48,758,631 | 1,207.86 | 167.34 | 57.39 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 100.80 | 100.49 | 97.52 | 62.03 | +3.36% | 22/24 | 0/24 |
| mozilla | 304.98 | 306.00 | 289.78 | 325.32 | +5.24% | 24/24 | 24/24 |
| mr | 25.32 | 25.31 | 22.26 | 75.77 | +13.72% | 24/24 | 24/24 |
| nci | 45.52 | 45.68 | 37.40 | 72.18 | +21.68% | 23/24 | 24/24 |
| ooffice | 58.80 | 58.75 | 57.03 | 65.82 | +3.11% | 22/24 | 24/24 |
| osdb | 106.57 | 106.51 | 103.27 | 68.16 | +3.20% | 22/24 | 0/24 |
| reymont | 54.31 | 54.23 | 52.29 | 37.04 | +3.86% | 24/24 | 0/24 |
| samba | 113.37 | 114.25 | 32.95 | 95.70 | +244.08% | 24/24 | 24/24 |
| sao | 16.02 | 15.92 | 13.76 | 90.91 | +16.41% | 24/24 | 24/24 |
| webster | 294.91 | 295.22 | 282.58 | 176.04 | +4.37% | 23/24 | 0/24 |
| x-ray | 20.99 | 21.06 | 18.44 | 116.11 | +13.81% | 24/24 | 24/24 |
| xml | 38.91 | 39.11 | 37.40 | 22.78 | +4.06% | 24/24 | 0/24 |

## Single-frame inputs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | ✅ 17,244,757 | 490.43 | 138.56 | 26.45 |
| New reader, old archives | ✅ 17,244,757 | 490.17 | 138.64 | 26.46 |
| Planned | ✅ 17,244,757 | 468.51 | ✅ 145.05 | 26.47 |
| 7-Zip | 19,219,294 | 629.74 | 107.91 | 12.52 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 46.46 | 46.74 | 45.37 | 32.58 | +2.40% | 8/8 | 0/8 |
| icu_normalizer-2.4.0 | 18.33 | 18.33 | 17.23 | 20.44 | +6.41% | 8/8 | 8/8 |
| mozilla | 10.61 | 10.43 | 9.15 | 57.18 | +15.90% | 7/8 | 8/8 |
| mr | 13.75 | 13.71 | 12.39 | 36.80 | +10.97% | 8/8 | 8/8 |
| ms-cabinet-0.1.5 | 8.63 | 8.55 | 8.24 | 19.09 | +4.78% | 7/8 | 8/8 |
| ms-compress-0.2.1 | 9.91 | 9.86 | 9.04 | 19.67 | +9.71% | 8/8 | 8/8 |
| nci | 10.76 | 10.70 | 9.31 | 18.71 | +15.54% | 8/8 | 8/8 |
| objc2-0.6.5 | 40.23 | 40.50 | 40.09 | 14.59 | +0.35% | 4/8 | 0/8 |
| objc2-core-foundation-0.3.2 | 13.72 | 13.36 | 13.00 | 13.67 | +5.54% | 6/8 | 6/8 |
| objc2-foundation-0.2.2 | 17.18 | 17.12 | 17.00 | 16.85 | +1.05% | 5/8 | 2/8 |
| ooffice | 43.01 | 43.30 | 42.03 | 50.13 | +2.32% | 8/8 | 8/8 |
| osdb | 46.19 | 46.00 | 44.70 | 35.06 | +3.33% | 8/8 | 0/8 |
| portable-atomic-1.15.0 | 8.01 | 7.99 | 7.45 | 13.53 | +7.50% | 8/8 | 8/8 |
| reymont | 36.26 | 36.27 | 35.09 | 27.64 | +3.32% | 8/8 | 0/8 |
| rustls-0.23.49 | 18.51 | 18.42 | 17.86 | 16.31 | +3.67% | 7/8 | 0/8 |
| samba | 12.99 | 13.02 | 11.94 | 25.26 | +8.78% | 7/8 | 8/8 |
| sao | 11.76 | 11.63 | 10.25 | 56.97 | +14.76% | 8/8 | 8/8 |
| syn-3.0.10 | 17.73 | 17.64 | 16.81 | 16.00 | +5.46% | 8/8 | 1/8 |
| webster | 37.58 | 37.79 | 36.41 | 29.28 | +3.21% | 8/8 | 0/8 |
| wgpu-core-27.0.3 | 16.80 | 16.82 | 16.31 | 15.38 | +3.04% | 7/8 | 0/8 |
| x-ray | 12.71 | 12.84 | 11.39 | 61.58 | +11.63% | 8/8 | 8/8 |
| xml | 10.82 | 10.69 | 9.33 | 18.36 | +15.95% | 8/8 | 8/8 |
| zip-9.9.0 | 28.48 | 28.47 | 28.12 | 14.67 | +1.27% | 8/8 | 0/8 |

## Additional TARs

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact | ✅ 5,352,186 | 182.80 | 88.14 | 17.27 |
| New reader, old archives | ✅ 5,352,186 | 183.40 | 87.85 | 17.29 |
| Planned | ✅ 5,352,186 | 176.95 | ✅ 91.05 | 17.29 |
| 7-Zip | 5,622,701 | 182.40 | 88.33 | 11.52 |

| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 48.70 | 49.35 | 47.24 | 29.38 | +3.11% | 6/8 | 0/8 |
| canterbury | 19.63 | 19.47 | 18.72 | 22.53 | +4.89% | 8/8 | 8/8 |
| epaint_default_fonts-0.33.3 | 20.70 | 20.69 | 20.21 | 24.06 | +2.42% | 7/8 | 8/8 |
| lzma-turbo-0.12.2 | 31.96 | 32.02 | 31.26 | 19.57 | +2.24% | 8/8 | 0/8 |
| rar-reader-0.1.0 | 8.65 | 8.60 | 8.17 | 16.55 | +5.90% | 8/8 | 8/8 |
| rust-embed-8.14.0 | 20.85 | 20.89 | 20.50 | 23.89 | +1.69% | 8/8 | 8/8 |
| window-vibrancy-0.8.1 | 7.89 | 7.80 | 7.23 | 26.57 | +9.13% | 8/8 | 8/8 |
| winit-0.30.13 | 24.42 | 24.58 | 23.63 | 19.85 | +3.33% | 8/8 | 0/8 |
