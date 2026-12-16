# Fixed-archive reader results

[Method and interpretation](README.md) · Checks mark the best value in each table, including ties.

## Windows 11

### Compact · one archive per Silesia file

[Raw trials](windows-compact.csv)

| Parallel | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 158.83 | ✅ 1,272.53 | ✅ 33.92 |
| Previous Compact | ✅ 45,395,111 | 485.91 | 415.97 | 47.63 |
| Compact | ✅ 45,395,111 | 480.85 | 420.34 | 47.71 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 1,204.38 | 167.82 | 68.93 |

| Serial | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 259.03 | ✅ 780.30 | ✅ 15.15 |
| Previous Compact | ✅ 45,395,111 | 1,266.83 | 159.55 | 27.02 |
| Compact | ✅ 45,395,111 | 1,258.82 | 160.56 | 27.00 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 1,200.18 | 168.41 | 57.18 |

| Parallel Compact | Previous ms | Current ms | Change in time | Previous MiB | Current MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 35.80 | 35.60 | -0.6% | 46.77 | 47.71 |
| mozilla | 80.26 | 77.71 | -3.2% | 40.21 | 41.97 |
| mr | 20.00 | 19.21 | -3.9% | 21.77 | 21.35 |
| nci | 31.72 | 31.93 | +0.7% | 22.42 | 22.54 |
| ooffice | 46.92 | 46.89 | -0.1% | 18.55 | 17.06 |
| osdb | 38.08 | 39.18 | +2.9% | 47.63 | 47.41 |
| reymont | 27.76 | 27.94 | +0.6% | 38.09 | 38.06 |
| samba | 39.37 | 38.90 | -1.2% | 30.27 | 30.78 |
| sao | 14.25 | 13.91 | -2.3% | 17.28 | 17.27 |
| webster | 97.20 | 95.72 | -1.5% | 47.33 | 47.40 |
| x-ray | 17.98 | 16.77 | -6.8% | 20.83 | 17.34 |
| xml | 36.55 | 37.07 | +1.4% | 11.30 | 11.30 |

## Hosted Ubuntu 24.04

### Compact · one archive per Silesia file

[Raw trials](linux-compact.csv)

| Parallel | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 175.36 | ✅ 1,152.59 | ✅ 35.21 |
| Previous Compact | ✅ 45,395,111 | 1,050.57 | 192.39 | 90.30 |
| Compact | ✅ 45,395,111 | 1,044.22 | 193.56 | 102.99 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 2,456.77 | 82.27 | 67.71 |

| Serial | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 242.07 | ✅ 834.97 | ✅ 16.25 |
| Previous Compact | ✅ 45,395,111 | 1,774.26 | 113.92 | 26.39 |
| Compact | ✅ 45,395,111 | 1,766.08 | 114.45 | 28.86 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 2,450.88 | 82.47 | 55.74 |

| Parallel Compact | Previous ms | Current ms | Change in time | Previous MiB | Current MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 95.42 | 96.65 | +1.3% | 47.52 | 47.76 |
| mozilla | 169.71 | 166.76 | -1.7% | 46.63 | 47.11 |
| mr | 20.41 | 19.81 | -2.9% | 21.47 | 19.72 |
| nci | 39.94 | 39.01 | -2.3% | 22.84 | 22.63 |
| ooffice | 62.38 | 61.20 | -1.9% | 18.59 | 16.75 |
| osdb | 111.77 | 111.44 | -0.3% | 47.46 | 47.53 |
| reymont | 63.44 | 67.94 | +7.1% | 38.98 | 38.94 |
| samba | 90.18 | 83.50 | -7.4% | 29.65 | 30.77 |
| sao | 13.99 | 13.28 | -5.1% | 17.00 | 17.37 |
| webster | 323.04 | 326.14 | +1.0% | 90.30 | 102.99 |
| x-ray | 17.49 | 15.86 | -9.3% | 21.09 | 17.60 |
| xml | 42.81 | 42.64 | -0.4% | 14.92 | 14.82 |

## Intel Mac · Silesia directory

[Raw trials](intel.csv) · CPU time sums work across threads. Ranges show wall time.

| Reader | Bytes packed | Test ms | Test CPU ms | Extract ms | Extract CPU ms | Extract range ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Legacy on v5 | 63,591,098 | 190.82 | 483.76 | 461.83 | 797.66 | 261–1583 |
| Revised on v5 | 63,591,098 | 219.97 | 473.19 | 399.48 | 951.80 | 255–1800 |
| Previous on v6 | 62,961,384 | 209.23 | 494.91 | 345.65 | 806.80 | 243–5179 |
| Revised on v6 | 62,961,384 | 192.32 | 468.77 | 363.08 | 780.19 | 244–1491 |

Negative paired changes mean the second reader took less time in the same round.

| Comparison | Test wins | Paired test ms | Extract wins | Paired extract ms |
| --- | ---: | ---: | ---: | ---: |
| Legacy on v5 → Revised on v6 | 7/16 | +6.65 | 11/16 | -14.76 |
| Legacy on v5 → Revised on v5 | 8/16 | +0.97 | 11/16 | -8.08 |
| Revised on v5 → Revised on v6 | 9/16 | -24.80 | 8/16 | -3.71 |
| Previous on v6 → Revised on v6 | 10/16 | -10.03 | 9/16 | -9.38 |
