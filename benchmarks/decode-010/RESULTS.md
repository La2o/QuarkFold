# Fixed-archive extraction trials

[Method and limitations](README.md) · Paired columns show previous → current. Lower time, memory and size are better. Higher throughput is better.

## Windows 11

### Balanced · one directory archive per workload

| Input | Workers | Bytes packed | Verify ms | Extract ms | Extract MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [versions](windows.csv) | 1 | 10,734,354 | 10.47 → 10.26 | 20.37 → 20.04 | 1,822.55 → 1,852.98 | 24.65 → 24.63 |
| [versions](windows.csv) | 3 | 10,734,354 | 9.33 → 9.39 | 17.94 → 17.95 | 2,069.98 → 2,068.25 | 26.11 → 26.09 |
| [versions](windows.csv) | 8 | 10,734,354 | 9.45 → 9.41 | 18.11 → 17.97 | 2,050.26 → 2,066.50 | 26.25 → 26.24 |
| [shifted](windows.csv) | 3 | 1,148,462 | 5.08 → 5.09 | 13.33 → 13.46 | 602.31 → 596.90 | 7.48 → 7.46 |
| [noise](windows.csv) | 3 | 8,388,896 | 6.58 → 6.58 | 9.49 → 9.35 | 843.03 → 855.55 | 13.46 → 13.43 |
| [telemetry](windows.csv) | 3 | 715,300 | 9.46 → 9.24 | 10.94 → 10.99 | 540.50 → 537.88 | 11.64 → 11.59 |
| [duplicate_zips](windows.csv) | 3 | 3,147,036 | 5.60 → 5.53 | 16.32 → 16.39 | 735.53 → 732.60 | 8.54 → 8.53 |
| [silesia](windows.csv) | 3 | 62,961,387 | 53.22 → 51.47 | 69.92 → 68.27 | 2,890.59 → 2,960.71 | 31.50 → 31.36 |
| [silesia repeat](windows-repeat.csv) | 3 | 62,961,387 | 53.20 → 51.43 | 69.75 → 68.14 | 2,897.80 → 2,966.28 | 31.65 → 31.36 |
| [silesia vs original](windows-original.csv) | 3 | 62,961,387 | 52.20 → 51.46 | 70.15 → 68.79 | 2,881.31 → 2,938.16 | 31.41 → 31.36 |

### Compact · one archive per Silesia file

[Raw trials](windows-compact.csv)

| Parallel | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 149.41 | ✅ 1,352.81 | ✅ 33.80 |
| Previous Compact | ✅ 45,395,111 | 467.66 | 432.20 | 47.62 |
| Compact | ✅ 45,395,111 | 454.03 | 445.17 | 47.63 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 1,180.48 | 171.22 | 68.85 |

| Serial | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 251.41 | ✅ 803.95 | ✅ 15.06 |
| Previous Compact | ✅ 45,395,111 | 1,228.94 | 164.47 | 26.96 |
| Compact | ✅ 45,395,111 | 1,233.18 | 163.90 | 26.91 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 1,170.72 | 172.65 | 57.11 |

| Parallel Compact | Previous ms | Current ms | Change in time | Previous MiB | Current MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 36.65 | 32.63 | -11.0% | 47.62 | 47.63 |
| mozilla | 74.67 | 74.98 | +0.4% | 41.46 | 40.21 |
| mr | 18.12 | 18.02 | -0.5% | 21.56 | 21.01 |
| nci | 30.39 | 30.06 | -1.1% | 22.48 | 22.27 |
| ooffice | 44.21 | 44.15 | -0.2% | 18.54 | 18.76 |
| osdb | 39.75 | 35.66 | -10.3% | 47.52 | 47.07 |
| reymont | 27.17 | 26.73 | -1.6% | 37.48 | 37.99 |
| samba | 35.72 | 35.95 | +0.6% | 30.04 | 30.08 |
| sao | 13.84 | 13.72 | -0.8% | 17.20 | 17.21 |
| webster | 97.19 | 92.10 | -5.2% | 47.24 | 47.31 |
| x-ray | 16.52 | 16.45 | -0.5% | 20.73 | 20.76 |
| xml | 33.42 | 33.59 | +0.5% | 11.29 | 11.31 |

## Ubuntu 24.04 in WSL 2

### Balanced · one directory archive per workload

| Input | Workers | Bytes packed | Verify ms | Extract ms | Extract MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [silesia repeat](wsl-repeat.csv) | 3 | 62,961,387 | 44.02 → 41.65 | 56.27 → 52.40 | 3,591.81 → 3,857.33 | 34.97 → 33.90 |
| [silesia vs original](wsl-original.csv) | 3 | 62,961,387 | 44.09 → 41.71 | 54.57 → 51.81 | 3,704.00 → 3,900.86 | 36.13 → 33.90 |

## Hosted Ubuntu 24.04

### Balanced · one directory archive per workload

| Input | Workers | Bytes packed | Verify ms | Extract ms | Extract MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [versions](linux.csv) | 1 | 10,734,354 | 16.36 → 16.50 | 24.70 → 24.88 | 1,503.33 → 1,492.15 | 26.48 → 26.33 |
| [versions](linux.csv) | 3 | 10,734,354 | 12.56 → 12.68 | 18.12 → 18.06 | 2,049.58 → 2,056.48 | 27.71 → 27.43 |
| [versions](linux.csv) | 8 | 10,734,354 | 13.15 → 13.07 | 19.14 → 19.00 | 1,940.02 → 1,954.72 | 28.03 → 27.69 |
| [shifted](linux.csv) | 3 | 1,148,462 | 3.17 → 3.13 | 5.73 → 5.78 | 1,401.91 → 1,389.18 | 9.50 → 9.26 |
| [noise](linux.csv) | 3 | 8,388,896 | 6.52 → 6.57 | 8.11 → 7.93 | 986.61 → 1,008.25 | 15.14 → 14.97 |
| [telemetry](linux.csv) | 3 | 715,300 | 9.35 → 9.28 | 9.97 → 10.00 | 593.07 → 591.54 | 13.96 → 13.64 |
| [duplicate_zips](linux.csv) | 3 | 3,147,036 | 3.85 → 3.82 | 6.76 → 6.81 | 1,775.12 → 1,763.47 | 10.32 → 10.09 |
| [silesia](linux.csv) | 3 | 62,961,392 | 86.29 → 82.32 | 101.86 → 98.86 | 1,984.39 → 2,044.61 | 37.27 → 35.58 |
| [silesia repeat](linux-repeat.csv) | 3 | 62,961,392 | 86.11 → 81.77 | 101.37 → 97.76 | 1,993.93 → 2,067.58 | 37.28 → 35.35 |

### Compact · one archive per Silesia file

[Raw trials](linux-compact.csv)

| Parallel | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 164.95 | ✅ 1,225.35 | ✅ 35.11 |
| Previous Compact | ✅ 45,395,111 | 1,162.81 | 173.82 | 101.05 |
| Compact | ✅ 45,395,111 | 1,007.06 | 200.70 | 91.13 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 2,393.50 | 84.45 | 67.79 |

| Serial | Bytes packed | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 232.45 | ✅ 869.52 | ✅ 16.15 |
| Previous Compact | ✅ 45,395,111 | 1,734.89 | 116.50 | 26.29 |
| Compact | ✅ 45,395,111 | 1,723.21 | 117.29 | 26.23 |
| 7-Zip LZMA2 level 9 | 48,757,480 | 2,394.26 | 84.42 | 55.77 |

| Parallel Compact | Previous ms | Current ms | Change in time | Previous MiB | Current MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 115.31 | 91.98 | -20.2% | 47.68 | 47.50 |
| mozilla | 168.64 | 165.80 | -1.7% | 46.84 | 45.01 |
| mr | 21.25 | 18.85 | -11.3% | 21.50 | 21.62 |
| nci | 36.43 | 35.82 | -1.7% | 22.79 | 22.65 |
| ooffice | 60.12 | 59.75 | -0.6% | 18.46 | 18.31 |
| osdb | 130.40 | 105.45 | -19.1% | 47.44 | 47.41 |
| reymont | 74.56 | 64.34 | -13.7% | 39.17 | 38.98 |
| samba | 89.54 | 88.81 | -0.8% | 28.87 | 27.92 |
| sao | 13.49 | 12.81 | -5.1% | 17.11 | 17.05 |
| webster | 395.35 | 305.93 | -22.6% | 101.05 | 91.13 |
| x-ray | 16.54 | 16.03 | -3.1% | 21.45 | 21.17 |
| xml | 41.19 | 41.49 | +0.7% | 15.05 | 14.91 |
