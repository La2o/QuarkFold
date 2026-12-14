# Indexed hybrid measurements

[Method and conclusions](README.md) · [Paired CSV](paired.csv) · [Individual CSV](individual.csv) · [Binary CSV](binaries.csv) · [Earlier large-file check](large-check.csv)

✅ marks the smaller archive and the faster median for creation and extraction. Equal sizes and timing gaps under 1% of the slower median receive no check. Checks describe the sample and do not establish statistical significance. Hybrid means QFold v6.

Each table uses six measured passes. Negative changes indicate fewer bytes or less creation time. Small timing differences may reflect noise. Memory columns show peak process working set.

## Original paths against v5

| Input | v5 bytes | Hybrid bytes | Size change | v5 create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| calgary | 1,045,720 | 1,045,720 | Same | ✅ 15.50 | 15.66 | +1.1% |
| canterbury | 630,019 | 630,019 | Same | 13.00 | 12.88 | -0.9% |
| large | 3,111,675 | ✅ 2,888,853 | -7.161% | 23.82 | ✅ 21.83 | -8.3% |
| silesia | 63,591,101 | ✅ 62,961,387 | -0.990% | 125.84 | ✅ 116.23 | -7.6% |
| enwik9 | 314,934,246 | ✅ 314,557,439 | -0.120% | 432.94 | ✅ 426.70 | -1.4% |
| versions | 11,249,003 | ✅ 10,734,354 | -4.575% | ✅ 24.96 | 27.34 | +9.5% |
| shifted | 1,212,669 | ✅ 1,148,462 | -5.295% | 11.11 | 11.16 | +0.5% |
| duplicate_zips | 3,147,036 | 3,147,036 | Same | 13.13 | 13.00 | -1.0% |
| noise | 8,388,896 | 8,388,896 | Same | 10.84 | ✅ 10.72 | -1.1% |
| telemetry | 734,149 | ✅ 715,300 | -2.567% | 13.98 | ✅ 9.95 | -28.9% |

### Creation time ranges for original paths against v5

| Input | v5 min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| calgary | 14.74 to 15.91 | 15.00 to 16.44 | 1/6 |
| canterbury | 12.64 to 14.33 | 12.35 to 13.58 | 3/6 |
| large | 23.58 to 24.15 | 20.95 to 22.32 | 6/6 |
| silesia | 120.53 to 137.84 | 112.95 to 118.04 | 6/6 |
| enwik9 | 413.92 to 805.75 | 394.84 to 482.17 | 5/6 |
| versions | 24.06 to 32.30 | 22.66 to 44.07 | 4/6 |
| shifted | 10.96 to 11.43 | 10.78 to 11.61 | 4/6 |
| duplicate_zips | 12.97 to 13.23 | 12.79 to 13.78 | 3/6 |
| noise | 10.70 to 11.39 | 10.62 to 11.23 | 4/6 |
| telemetry | 13.11 to 14.71 | 9.84 to 10.59 | 6/6 |

### Restore and memory for original paths against v5

| Input | v5 restore ms | Hybrid restore ms | v5 create MiB | Hybrid create MiB | v5 restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| calgary | ✅ 13.88 | 14.11 | 31.1 | 31.3 | 10.2 | 10.2 |
| canterbury | 24.09 | ✅ 10.23 | 29.8 | 30.0 | 9.4 | 9.4 |
| large | 13.00 | ✅ 11.55 | 41.8 | 30.8 | 19.7 | 19.4 |
| silesia | ✅ 83.53 | 88.64 | 84.9 | 103.6 | 39.5 | 52.4 |
| enwik9 | ✅ 306.31 | 311.71 | 69.7 | 87.0 | 31.8 | 57.0 |
| versions | 28.10 | ✅ 23.83 | 42.0 | 63.1 | 21.0 | 32.1 |
| shifted | 14.03 | ✅ 13.66 | 14.4 | 11.3 | 8.9 | 7.7 |
| duplicate_zips | 16.40 | ✅ 16.23 | 17.3 | 17.1 | 8.8 | 8.8 |
| noise | 9.91 | 9.82 | 42.3 | 22.9 | 13.9 | 13.9 |
| telemetry | ✅ 9.51 | 9.78 | 38.0 | 15.3 | 13.5 | 14.2 |

## Staged TAR against v5

| Input | v5 bytes | Hybrid bytes | Size change | v5 create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| calgary | 1,044,574 | 1,044,574 | Same | ✅ 16.13 | 17.04 | +5.6% |
| canterbury | 629,824 | 629,824 | Same | 11.73 | ✅ 11.59 | -1.2% |
| large | 3,113,366 | ✅ 2,895,457 | -6.999% | 23.02 | ✅ 20.34 | -11.7% |
| silesia | 63,589,197 | ✅ 62,982,567 | -0.954% | 124.46 | ✅ 103.60 | -16.8% |
| enwik9 | 314,935,761 | ✅ 314,581,747 | -0.112% | ✅ 427.69 | 449.72 | +5.2% |
| versions | 37,887,301 | ✅ 10,737,028 | -71.661% | 42.47 | ✅ 29.10 | -31.5% |
| shifted | 8,004,546 | ✅ 1,083,557 | -86.463% | 10.71 | ✅ 9.48 | -11.5% |
| duplicate_zips | 12,593,750 | ✅ 3,150,228 | -74.986% | 12.62 | ✅ 11.30 | -10.5% |
| noise | 8,389,976 | 8,389,976 | Same | ✅ 11.49 | 14.43 | +25.5% |
| telemetry | 739,446 | ✅ 719,000 | -2.765% | 13.90 | ✅ 12.10 | -13.0% |

### Creation time ranges for staged tar against v5

| Input | v5 min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| calgary | 15.72 to 17.05 | 16.68 to 17.70 | 1/6 |
| canterbury | 11.41 to 12.04 | 11.32 to 12.25 | 4/6 |
| large | 22.52 to 23.19 | 19.79 to 20.48 | 6/6 |
| silesia | 121.98 to 129.29 | 102.26 to 106.95 | 6/6 |
| enwik9 | 404.21 to 449.67 | 409.07 to 499.95 | 2/6 |
| versions | 25.16 to 46.82 | 21.37 to 43.25 | 6/6 |
| shifted | 10.53 to 11.52 | 9.33 to 10.05 | 6/6 |
| duplicate_zips | 12.50 to 13.21 | 11.08 to 13.75 | 5/6 |
| noise | 10.88 to 35.29 | 10.80 to 36.19 | 2/6 |
| telemetry | 13.22 to 15.18 | 11.57 to 13.62 | 6/6 |

### Restore and memory for staged tar against v5

| Input | v5 restore ms | Hybrid restore ms | v5 create MiB | Hybrid create MiB | v5 restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| calgary | 8.75 | ✅ 8.56 | 30.7 | 31.0 | 10.2 | 10.2 |
| canterbury | 7.87 | ✅ 7.70 | 29.4 | 29.7 | 9.4 | 9.3 |
| large | 11.42 | ✅ 11.21 | 41.2 | 32.7 | 19.7 | 19.4 |
| silesia | ✅ 79.90 | 83.29 | 83.3 | 102.7 | 39.0 | 52.4 |
| enwik9 | 302.20 | 304.25 | 69.7 | 87.3 | 31.8 | 56.9 |
| versions | 24.35 | ✅ 22.63 | 104.8 | 67.1 | 41.5 | 32.1 |
| shifted | 10.25 | ✅ 9.46 | 42.5 | 25.6 | 21.0 | 13.9 |
| duplicate_zips | 11.71 | ✅ 11.09 | 50.3 | 35.4 | 19.0 | 17.8 |
| noise | 9.88 | ✅ 9.73 | 43.2 | 28.1 | 14.5 | 14.5 |
| telemetry | 9.50 | 9.44 | 38.2 | 18.0 | 13.6 | 14.3 |

## Staged TAR against the original v6 stream

| Input | Stream bytes | Hybrid bytes | Size change | Stream create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| calgary | 1,077,238 | ✅ 1,044,574 | -3.032% | ✅ 12.10 | 17.04 | +40.8% |
| canterbury | 640,896 | ✅ 629,824 | -1.728% | ✅ 10.38 | 11.59 | +11.6% |
| large | 3,300,372 | ✅ 2,895,457 | -12.269% | 31.10 | ✅ 20.34 | -34.6% |
| silesia | 65,336,220 | ✅ 62,982,567 | -3.602% | 436.02 | ✅ 103.60 | -76.2% |
| enwik9 | 320,689,701 | ✅ 314,581,747 | -1.905% | 2006.05 | ✅ 449.72 | -77.6% |
| versions | 15,983,218 | ✅ 10,737,028 | -32.823% | 51.38 | ✅ 29.10 | -43.4% |
| shifted | 5,276,855 | ✅ 1,083,557 | -79.466% | 13.13 | ✅ 9.48 | -27.8% |
| duplicate_zips | 6,914,162 | ✅ 3,150,228 | -54.438% | 16.23 | ✅ 11.30 | -30.4% |
| noise | ✅ 8,389,898 | 8,389,976 | +0.001% | 25.15 | ✅ 14.43 | -42.6% |
| telemetry | 1,101,477 | ✅ 719,000 | -34.724% | 14.16 | ✅ 12.10 | -14.5% |

### Creation time ranges for staged tar against the original v6 stream

| Input | Stream min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| calgary | 11.30 to 13.17 | 16.68 to 17.70 | 0/6 |
| canterbury | 10.36 to 11.01 | 11.32 to 12.25 | 0/6 |
| large | 29.10 to 31.68 | 19.79 to 20.48 | 6/6 |
| silesia | 428.95 to 445.75 | 102.26 to 106.95 | 6/6 |
| enwik9 | 1980.81 to 2434.32 | 409.07 to 499.95 | 6/6 |
| versions | 40.04 to 62.85 | 21.37 to 43.25 | 6/6 |
| shifted | 12.93 to 13.44 | 9.33 to 10.05 | 6/6 |
| duplicate_zips | 15.93 to 16.52 | 11.08 to 13.75 | 6/6 |
| noise | 13.69 to 38.44 | 10.80 to 36.19 | 6/6 |
| telemetry | 13.55 to 36.21 | 11.57 to 13.62 | 6/6 |

### Restore and memory for staged tar against the original v6 stream

| Input | Stream restore ms | Hybrid restore ms | Stream create MiB | Hybrid create MiB | Stream restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| calgary | 8.49 | 8.56 | 15.6 | 31.0 | 8.3 | 10.2 |
| canterbury | ✅ 7.46 | 7.70 | 13.6 | 29.7 | 7.8 | 9.3 |
| large | 12.56 | ✅ 11.21 | 24.5 | 32.7 | 16.1 | 19.4 |
| silesia | 142.40 | ✅ 83.29 | 87.8 | 102.7 | 78.9 | 52.4 |
| enwik9 | 539.03 | ✅ 304.25 | 91.5 | 87.3 | 79.4 | 56.9 |
| versions | ✅ 19.40 | 22.63 | 45.7 | 67.1 | 21.7 | 32.1 |
| shifted | ✅ 8.50 | 9.46 | 19.3 | 25.6 | 9.8 | 13.9 |
| duplicate_zips | ✅ 9.46 | 11.09 | 22.5 | 35.4 | 11.8 | 17.8 |
| noise | ✅ 9.04 | 9.73 | 22.0 | 28.1 | 12.8 | 14.5 |
| telemetry | ✅ 9.08 | 9.44 | 19.8 | 18.0 | 10.8 | 14.3 |

## Silesia files against v5

| Input | v5 bytes | Hybrid bytes | Size change | v5 create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| dickens | 3,605,505 | ✅ 3,521,873 | -2.320% | 20.79 | 20.62 | -0.8% |
| mozilla | 18,236,102 | 18,236,102 | Same | ✅ 38.26 | 39.79 | +4.0% |
| mr | 2,580,842 | 2,580,842 | Same | 25.51 | ✅ 15.68 | -38.5% |
| nci | 2,748,863 | 2,748,863 | Same | 19.32 | ✅ 19.09 | -1.2% |
| ooffice | 3,052,097 | ✅ 2,870,679 | -5.944% | 16.90 | ✅ 11.65 | -31.1% |
| osdb | 3,486,832 | 3,486,832 | Same | ✅ 34.18 | 34.55 | +1.1% |
| reymont | 1,909,014 | 1,909,014 | Same | ✅ 14.30 | 14.45 | +1.1% |
| samba | 4,943,867 | 4,943,867 | Same | ✅ 22.59 | 23.95 | +6.0% |
| sao | 4,786,472 | 4,786,472 | Same | 25.55 | ✅ 15.16 | -40.7% |
| webster | 12,082,793 | 12,082,793 | Same | 31.07 | ✅ 30.65 | -1.4% |
| x-ray | 3,780,665 | 3,780,665 | Same | 21.26 | ✅ 10.53 | -50.5% |
| xml | 603,365 | 603,365 | Same | ✅ 11.61 | 11.85 | +2.1% |

### Creation time ranges for silesia files against v5

| Input | v5 min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| dickens | 20.50 to 22.68 | 20.15 to 22.03 | 4/6 |
| mozilla | 36.95 to 40.38 | 35.94 to 43.14 | 2/6 |
| mr | 21.16 to 43.59 | 14.48 to 17.11 | 6/6 |
| nci | 18.55 to 20.19 | 18.47 to 19.63 | 4/6 |
| ooffice | 14.89 to 17.59 | 11.06 to 12.64 | 6/6 |
| osdb | 28.87 to 41.97 | 32.67 to 42.61 | 3/6 |
| reymont | 13.70 to 15.16 | 13.13 to 19.28 | 3/6 |
| samba | 21.94 to 22.69 | 23.02 to 26.54 | 0/6 |
| sao | 23.89 to 42.64 | 14.09 to 18.53 | 6/6 |
| webster | 29.73 to 33.46 | 30.21 to 32.79 | 3/6 |
| x-ray | 18.61 to 23.46 | 9.98 to 13.49 | 6/6 |
| xml | 11.34 to 12.15 | 11.38 to 12.80 | 2/6 |

### Restore and memory for silesia files against v5

| Input | v5 restore ms | Hybrid restore ms | v5 create MiB | Hybrid create MiB | v5 restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| dickens | 10.81 | 10.77 | 41.1 | 40.2 | 19.2 | 19.1 |
| mozilla | 23.39 | 23.34 | 93.8 | 92.9 | 33.2 | 36.6 |
| mr | 10.78 | 10.73 | 52.3 | 48.9 | 24.2 | 24.3 |
| nci | 16.65 | ✅ 16.30 | 63.4 | 60.3 | 26.6 | 26.6 |
| ooffice | 9.06 | 9.09 | 36.6 | 20.5 | 14.9 | 14.8 |
| osdb | 10.06 | 10.15 | 40.2 | 40.0 | 19.1 | 19.1 |
| reymont | 8.85 | 8.79 | 35.7 | 36.7 | 14.2 | 14.2 |
| samba | ✅ 13.47 | 13.71 | 55.0 | 57.0 | 28.3 | 30.3 |
| sao | 11.10 | ✅ 10.50 | 48.7 | 49.2 | 20.5 | 21.5 |
| webster | 19.91 | 19.85 | 76.2 | 77.2 | 30.1 | 30.0 |
| x-ray | 10.43 | ✅ 10.13 | 47.8 | 40.7 | 22.2 | 22.1 |
| xml | 8.26 | 8.27 | 32.4 | 32.3 | 11.7 | 11.7 |

## Large Windows libraries against v5

| Input | v5 bytes | Hybrid bytes | Size change | v5 create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| rustc_driver-d24bea50b893912f.dll | 67,758,959 | ✅ 64,809,305 | -4.353% | 94.73 | ✅ 89.53 | -5.5% |
| chrome.dll | 138,457,193 | ✅ 134,157,750 | -3.105% | 152.52 | ✅ 142.45 | -6.6% |

### Creation time ranges for large windows libraries against v5

| Input | v5 min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| rustc_driver-d24bea50b893912f.dll | 87.67 to 109.22 | 85.11 to 91.06 | 4/6 |
| chrome.dll | 146.57 to 155.66 | 139.30 to 165.07 | 5/6 |

### Restore and memory for large windows libraries against v5

| Input | v5 restore ms | Hybrid restore ms | v5 create MiB | Hybrid create MiB | v5 restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| rustc_driver-d24bea50b893912f.dll | ✅ 67.59 | 68.68 | 79.3 | 98.3 | 35.3 | 48.3 |
| chrome.dll | ✅ 101.67 | 103.33 | 75.1 | 101.2 | 37.9 | 74.4 |

## Earlier large-file check against v5

| Input | v5 bytes | Hybrid bytes | Size change | v5 create ms | Hybrid create ms | Time change |
|---|---:|---:|---:|---:|---:|---:|
| silesia | 63,591,101 | ✅ 62,961,387 | -0.990% | 127.48 | ✅ 115.96 | -9.0% |
| rustc_driver-d24bea50b893912f.dll | 67,758,959 | ✅ 64,809,305 | -4.353% | 117.28 | ✅ 102.25 | -12.8% |
| chrome.dll | 138,457,193 | ✅ 134,157,750 | -3.105% | 185.36 | ✅ 172.36 | -7.0% |
| enwik9 | 314,934,246 | ✅ 314,557,439 | -0.120% | 504.09 | 502.05 | -0.4% |

### Creation time ranges for earlier large-file check against v5

| Input | v5 min to max (ms) | Hybrid min to max (ms) | Hybrid faster in paired passes |
|---|---:|---:|---:|
| silesia | 123.43 to 128.93 | 109.20 to 119.06 | 6/6 |
| rustc_driver-d24bea50b893912f.dll | 90.00 to 125.85 | 96.94 to 111.45 | 5/6 |
| chrome.dll | 182.26 to 200.78 | 163.60 to 181.23 | 6/6 |
| enwik9 | 490.76 to 505.86 | 493.73 to 946.32 | 4/6 |

### Restore and memory for earlier large-file check against v5

| Input | v5 restore ms | Hybrid restore ms | v5 create MiB | Hybrid create MiB | v5 restore MiB | Hybrid restore MiB |
|---|---:|---:|---:|---:|---:|---:|
| silesia | ✅ 85.07 | 90.01 | 85.2 | 103.2 | 39.3 | 52.4 |
| rustc_driver-d24bea50b893912f.dll | ✅ 80.09 | 82.13 | 78.8 | 98.3 | 35.2 | 48.3 |
| chrome.dll | ✅ 120.13 | 126.51 | 75.0 | 101.1 | 38.2 | 75.1 |
| enwik9 | ✅ 363.60 | 378.92 | 69.7 | 87.0 | 31.8 | 57.0 |
