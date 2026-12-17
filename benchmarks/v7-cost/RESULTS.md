# V7 creation and single-thread extraction

[Method](README.md) · [Compact](compact.csv) · [Planning](plan.csv) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv) · [Other groups](other.csv) · [Other confirmation](other-confirm.csv)

Creation estimates add one measured Compact pass and the median of three planning passes per file. Each time is the sum of individual elapsed times. Four files can overlap. Peak MiB is the maximum per-file median peak working set across stages. Extraction uses one logical CPU. Each archive contains one file. The extra TARs restore as single files.

## Full Silesia

The common initial compression pass took 292.593 s summed across files.

| Planner | Plan s | Estimated total s | Plan peak MiB | Overall peak MiB |
| --- | ---: | ---: | ---: | ---: |
| old | 84.826 | 377.419 | 415.29 | 415.29 |
| new | 39.809 | 332.403 | 303.20 | 303.20 |

| Reader | Archive bytes | Extraction ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| previous | ✅ 45,333,445 | 1,074.34 | 188.14 | 38.51 |
| new | ✅ 45,333,445 | 1,060.34 | ✅ 190.62 | 26.74 |
| 7z | 48,758,631 | 1,235.22 | 163.63 | 57.41 |

| Run | Previous ms | New ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: |
| 1 | 1085.23 | 1100.33 | 1295.47 | -1.37% |
| 2 | 1087.38 | 1062.55 | 1237.99 | +2.34% |
| 3 | 1075.25 | 1063.76 | 1236.19 | +1.08% |

| Input | Old plan ms | New plan ms | Old extract ms | New extract ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 6038.05 | 3267.66 | 99.73 | 102.26 | 62.46 | -2.47% |
| mozilla | 8636.77 | 552.24 | 292.76 | 291.46 | 330.34 | +0.45% |
| mr | 3526.47 | 1943.88 | 22.40 | 22.38 | 76.31 | +0.12% |
| nci | 21092.52 | 10467.36 | 39.16 | 26.53 | 73.16 | +47.60% |
| ooffice | 2772.35 | 1151.32 | 57.58 | 57.29 | 65.99 | +0.52% |
| osdb | 4635.77 | 2756.94 | 108.12 | 108.10 | 70.70 | +0.02% |
| reymont | 4369.41 | 2020.89 | 53.47 | 54.53 | 37.59 | -1.94% |
| samba | 16441.87 | 13224.89 | 33.41 | 28.91 | 98.62 | +15.56% |
| sao | 2162.51 | 1173.19 | 14.55 | 14.78 | 93.91 | -1.51% |
| webster | 10049.92 | 526.68 | 294.35 | 294.65 | 182.79 | -0.10% |
| x-ray | 2996.69 | 1675.20 | 19.62 | 19.69 | 118.80 | -0.34% |
| xml | 2103.74 | 1049.00 | 39.16 | 39.76 | 24.56 | -1.52% |

## Single-frame inputs

The common initial compression pass took 106.123 s summed across files.

| Planner | Plan s | Estimated total s | Plan peak MiB | Overall peak MiB |
| --- | ---: | ---: | ---: | ---: |
| old | 13.312 | 119.435 | 63.76 | 73.96 |
| new | 0.965 | 107.087 | 28.00 | 73.96 |

| Reader | Archive bytes | Extraction ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| previous | ✅ 17,244,757 | 496.18 | ✅ 136.96 | 26.46 |
| new | ✅ 17,244,757 | 501.97 | 135.38 | 26.50 |
| 7z | 19,219,294 | 648.86 | 104.73 | 12.52 |

| Run | Previous ms | New ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: |
| 1 | 733.45 | 730.52 | 893.42 | +0.40% |
| 2 | 477.20 | 483.05 | 630.35 | -1.21% |
| 3 | 494.15 | 499.28 | 645.32 | -1.03% |

| Input | Old plan ms | New plan ms | Old extract ms | New extract ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 1447.59 | 257.72 | 48.20 | 48.94 | 33.28 | -1.51% |
| icu_normalizer-2.4.0 | 469.39 | 25.13 | 18.42 | 18.48 | 21.85 | -0.29% |
| mozilla | 29.60 | 21.09 | 9.53 | 9.50 | 56.86 | +0.39% |
| mr | 1093.69 | 69.40 | 12.77 | 12.78 | 37.01 | -0.07% |
| ms-cabinet-0.1.5 | 153.48 | 15.81 | 10.05 | 9.19 | 21.35 | +9.37% |
| ms-compress-0.2.1 | 370.55 | 18.42 | 9.74 | 10.17 | 20.90 | -4.22% |
| nci | 1170.12 | 18.89 | 9.60 | 9.80 | 18.71 | -2.10% |
| objc2-0.6.5 | 250.93 | 45.70 | 41.88 | 42.04 | 15.40 | -0.38% |
| objc2-core-foundation-0.3.2 | 322.01 | 17.38 | 13.46 | 13.65 | 13.86 | -1.41% |
| objc2-foundation-0.2.2 | 450.94 | 20.13 | 18.01 | 19.24 | 16.57 | -6.43% |
| ooffice | 724.99 | 62.48 | 42.15 | 42.03 | 50.58 | +0.27% |
| osdb | 757.20 | 67.79 | 46.78 | 47.46 | 35.30 | -1.44% |
| portable-atomic-1.15.0 | 241.55 | 11.84 | 9.85 | 9.78 | 16.90 | +0.72% |
| reymont | 989.98 | 50.68 | 37.47 | 38.24 | 28.06 | -2.02% |
| rustls-0.23.49 | 328.67 | 23.66 | 21.02 | 21.46 | 19.98 | -2.07% |
| samba | 750.44 | 21.48 | 11.47 | 11.71 | 25.16 | -2.10% |
| sao | 559.04 | 30.31 | 10.91 | 11.19 | 57.30 | -2.49% |
| syn-3.0.10 | 540.50 | 26.31 | 18.46 | 18.37 | 16.78 | +0.48% |
| webster | 876.35 | 57.24 | 38.45 | 39.21 | 29.82 | -1.95% |
| wgpu-core-27.0.3 | 310.76 | 22.11 | 17.14 | 17.19 | 15.76 | -0.29% |
| x-ray | 488.15 | 32.03 | 11.86 | 12.05 | 63.44 | -1.64% |
| xml | 750.55 | 16.23 | 9.55 | 9.88 | 18.83 | -3.33% |
| zip-9.9.0 | 235.60 | 33.00 | 29.42 | 29.60 | 15.14 | -0.59% |

## Additional TARs

The common initial compression pass took 25.322 s summed across files.

| Planner | Plan s | Estimated total s | Plan peak MiB | Overall peak MiB |
| --- | ---: | ---: | ---: | ---: |
| old | 2.385 | 27.707 | 61.15 | 75.18 |
| new | 0.327 | 25.649 | 41.02 | 75.18 |

| Reader | Archive bytes | Extraction ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| previous | ✅ 5,352,186 | 185.21 | 86.99 | 17.29 |
| new | ✅ 5,352,186 | 185.07 | ✅ 87.06 | 17.30 |
| 7z | 5,622,701 | 187.82 | 85.79 | 11.53 |

| Run | Previous ms | New ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: |
| 1 | 302.21 | 297.34 | 244.69 | +1.64% |
| 2 | 184.71 | 185.60 | 186.45 | -0.48% |
| 3 | 184.42 | 184.37 | 188.01 | +0.03% |

| Input | Old plan ms | New plan ms | Old extract ms | New extract ms | 7-Zip ms | Throughput change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 567.48 | 57.45 | 48.35 | 48.27 | 29.93 | +0.16% |
| canterbury | 532.70 | 31.66 | 19.38 | 19.31 | 23.05 | +0.35% |
| epaint_default_fonts-0.33.3 | 174.49 | 26.22 | 21.32 | 20.88 | 24.97 | +2.10% |
| lzma-turbo-0.12.2 | 443.32 | 47.26 | 33.17 | 33.24 | 20.20 | -0.19% |
| rar-reader-0.1.0 | 103.17 | 94.78 | 8.51 | 8.61 | 17.04 | -1.26% |
| rust-embed-8.14.0 | 95.40 | 25.50 | 21.43 | 21.47 | 25.09 | -0.21% |
| window-vibrancy-0.8.1 | 13.84 | 11.45 | 7.74 | 7.91 | 27.39 | -2.06% |
| winit-0.30.13 | 454.17 | 33.14 | 25.31 | 25.38 | 20.16 | -0.25% |
