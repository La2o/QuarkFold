# Small extraction on Windows

[Method and findings](README.md) · [Generator](report.py)

✅ marks the lowest median at the displayed precision. Prior is the preceding v6 reader. Both versions use the same QFold archive. 7z uses level 9. Solid and non-solid 7z were measured in separate series. Times include process startup and I/O. MiB shows process peak working set. Small differences can be noise.

## Each Silesia member

[Raw rows](silesia.csv) · 6 rounds after warmup

QFold archive 46,085,463 bytes. Solid 7z archive 48,688,206 bytes.

| Input | Prior ms | New ms | 7z ms | Prior MiB | New MiB | 7z MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 607.16 | 261.98 | ✅ 59.83 | 30.02 | 65.50 | ✅ 19.74 |
| mozilla | 445.60 | ✅ 172.40 | 371.74 | ✅ 18.47 | 43.78 | 81.35 |
| mr | 226.48 | ✅ 182.11 | 426.67 | ✅ 25.97 | 39.05 | 93.61 |
| nci | 83.19 | ✅ 34.87 | 485.21 | ✅ 17.59 | 38.97 | 127.11 |
| ooffice | 69.60 | ✅ 52.35 | 533.77 | ✅ 14.66 | 19.35 | 135.48 |
| osdb | 548.90 | ✅ 246.32 | 587.96 | ✅ 30.04 | 65.39 | 147.60 |
| reymont | 232.50 | ✅ 147.10 | 612.60 | ✅ 27.85 | 44.77 | 155.42 |
| samba | 250.79 | ✅ 180.42 | 694.35 | ✅ 29.74 | 42.79 | 179.54 |
| sao | 123.27 | ✅ 75.55 | 771.32 | ✅ 16.85 | 23.65 | 190.71 |
| webster | 1,770.26 | ✅ 568.45 | 929.95 | ✅ 29.80 | 88.48 | 238.00 |
| x-ray | 115.06 | ✅ 62.23 | 1,027.45 | ✅ 19.00 | 25.36 | 250.59 |
| xml | 96.68 | ✅ 64.26 | 1,035.07 | ✅ 26.32 | 42.87 | 255.87 |

## Each Silesia member with non-solid 7z

[Raw rows](silesia-independent.csv) · 6 rounds after warmup

QFold archive 46,085,463 bytes. Non-solid 7z archive 48,757,665 bytes.

| Input | Prior ms | New ms | 7z ms | Prior MiB | New MiB | 7z MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 609.39 | 260.63 | ✅ 59.76 | 30.03 | 65.48 | ✅ 19.74 |
| mozilla | 443.42 | ✅ 170.75 | 322.09 | ✅ 18.46 | 43.71 | 68.87 |
| mr | 225.94 | 182.61 | ✅ 74.47 | 25.97 | 39.05 | ✅ 19.40 |
| nci | 82.46 | ✅ 34.86 | 69.75 | ✅ 17.58 | 38.91 | 40.95 |
| ooffice | 69.55 | ✅ 52.19 | 63.73 | ✅ 14.67 | 19.36 | 15.50 |
| osdb | 546.67 | 243.82 | ✅ 66.63 | 30.03 | 65.39 | ✅ 19.63 |
| reymont | 233.00 | 146.18 | ✅ 35.86 | 27.96 | 44.79 | ✅ 14.85 |
| samba | 248.02 | 180.64 | ✅ 93.38 | ✅ 29.70 | 42.86 | 31.49 |
| sao | 122.68 | ✅ 74.89 | 89.72 | ✅ 16.83 | 23.66 | 18.43 |
| webster | 1,768.97 | 567.36 | ✅ 171.32 | ✅ 29.81 | 88.47 | 54.82 |
| x-ray | 115.26 | ✅ 62.29 | 114.44 | ✅ 18.99 | 25.33 | 19.62 |
| xml | 96.72 | 64.47 | ✅ 21.59 | 26.33 | 42.87 | ✅ 12.83 |

## Each Silesia member at 64 MiB

[Raw rows](budget.csv) · 4 rounds after warmup

QFold archive 46,085,463 bytes.

| Input | Prior ms | New ms | Prior MiB | New MiB |
| --- | ---: | ---: | ---: | ---: |
| dickens | 610.46 | ✅ 370.20 | ✅ 30.04 | 47.29 |
| mozilla | 445.00 | ✅ 266.45 | ✅ 18.47 | 25.66 |
| mr | 227.05 | ✅ 196.44 | ✅ 25.98 | 35.42 |
| nci | 82.88 | ✅ 51.97 | ✅ 17.57 | 22.29 |
| ooffice | 69.89 | ✅ 52.16 | ✅ 14.66 | 19.37 |
| osdb | 547.05 | ✅ 338.55 | ✅ 30.04 | 47.28 |
| reymont | 231.37 | ✅ 148.63 | ✅ 27.97 | 44.80 |
| samba | 247.21 | ✅ 196.37 | ✅ 29.70 | 42.79 |
| sao | 122.23 | ✅ 75.50 | ✅ 16.84 | 23.65 |
| webster | 1,768.60 | ✅ 917.86 | ✅ 29.80 | 46.90 |
| x-ray | 115.16 | ✅ 63.24 | ✅ 19.01 | 25.13 |
| xml | 96.03 | ✅ 64.91 | ✅ 26.32 | 42.88 |

## Each package from the bundle

[Raw rows](bundle.csv) · 6 rounds after warmup

QFold archive 3,265,953 bytes. Solid 7z archive 3,286,876 bytes.

| Input | Prior ms | New ms | 7z ms | Prior MiB | New MiB | 7z MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| icu_normalizer-2.4.0.tar | 21.11 | 21.11 | ✅ 19.61 | 11.77 | 11.79 | ✅ 10.90 |
| ms-cabinet-0.1.5.tar | ✅ 19.96 | 19.99 | 28.48 | ✅ 8.12 | 8.13 | 12.63 |
| ms-compress-0.2.1.tar | 19.21 | ✅ 19.14 | 38.05 | ✅ 10.46 | ✅ 10.46 | 15.25 |
| naga-27.0.3.tar | 116.30 | 112.14 | ✅ 50.22 | 25.55 | 41.90 | ✅ 19.82 |
| objc2-0.6.5.tar | 47.50 | ✅ 47.35 | 53.53 | 22.42 | 22.43 | ✅ 21.28 |
| objc2-core-foundation-0.3.2.tar | 32.62 | ✅ 32.13 | 56.50 | ✅ 22.66 | 22.69 | 23.04 |
| objc2-foundation-0.2.2.tar | ✅ 42.97 | 43.25 | 60.98 | ✅ 23.41 | 23.43 | 25.26 |
| portable-atomic-1.15.0.tar | ✅ 10.47 | 10.49 | 63.70 | ✅ 7.92 | 7.94 | 26.79 |
| rustls-0.23.49.tar | 61.75 | ✅ 61.35 | 69.66 | ✅ 23.11 | 23.14 | 28.88 |
| syn-3.0.10.tar | 51.99 | ✅ 51.45 | 75.89 | ✅ 23.60 | 23.62 | 31.46 |
| wgpu-core-27.0.3.tar | ✅ 52.99 | 53.15 | 79.84 | ✅ 22.92 | 22.94 | 33.10 |
| zip-9.9.0.tar | 46.74 | ✅ 46.67 | 83.86 | ✅ 22.42 | 22.45 | 34.49 |

## Each package with non-solid 7z

[Raw rows](bundle-independent.csv) · 6 rounds after warmup

QFold archive 3,265,953 bytes. Non-solid 7z archive 3,440,981 bytes.

| Input | Prior ms | New ms | 7z ms | Prior MiB | New MiB | 7z MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| icu_normalizer-2.4.0.tar | 21.12 | 21.29 | ✅ 19.59 | 11.77 | 11.80 | ✅ 10.67 |
| ms-cabinet-0.1.5.tar | 19.81 | 19.97 | ✅ 18.22 | ✅ 8.11 | 8.13 | 8.95 |
| ms-compress-0.2.1.tar | 19.13 | 19.22 | ✅ 18.85 | 10.46 | 10.47 | ✅ 10.12 |
| naga-27.0.3.tar | 116.02 | 112.12 | ✅ 21.83 | 25.53 | 41.88 | ✅ 11.85 |
| objc2-0.6.5.tar | 47.53 | 47.56 | ✅ 13.60 | 22.40 | 22.44 | ✅ 8.69 |
| objc2-core-foundation-0.3.2.tar | 32.38 | 32.43 | ✅ 12.36 | 22.69 | 22.69 | ✅ 8.93 |
| objc2-foundation-0.2.2.tar | 43.27 | 43.31 | ✅ 14.05 | 23.41 | 23.44 | ✅ 9.71 |
| portable-atomic-1.15.0.tar | ✅ 10.33 | ✅ 10.33 | 12.19 | ✅ 7.94 | ✅ 7.94 | 8.72 |
| rustls-0.23.49.tar | 61.31 | 61.58 | ✅ 15.41 | 23.12 | 23.14 | ✅ 9.35 |
| syn-3.0.10.tar | 50.88 | 50.65 | ✅ 15.08 | 23.59 | 23.62 | ✅ 9.82 |
| wgpu-core-27.0.3.tar | 52.63 | 53.08 | ✅ 14.56 | 22.93 | 22.92 | ✅ 9.13 |
| zip-9.9.0.tar | 46.64 | 46.67 | ✅ 13.50 | 22.41 | 22.44 | ✅ 8.69 |

## Full extraction of separate packages

[Raw rows](single.csv) · 12 rounds after warmup

| Input | Prior ms | New ms | 7z ms | Prior MiB | New MiB | 7z MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| icu_normalizer-2.4.0 | 21.14 | 21.20 | ✅ 19.71 | 12.07 | 12.08 | ✅ 10.67 |
| ms-cabinet-0.1.5 | 19.99 | 20.03 | ✅ 18.20 | 8.40 | ✅ 8.38 | 8.95 |
| ms-compress-0.2.1 | 19.24 | 19.12 | ✅ 19.02 | 10.73 | 10.73 | ✅ 10.12 |
| naga-27.0.3 | 112.10 | 112.91 | ✅ 21.87 | 42.13 | 42.12 | ✅ 11.85 |
| objc2-0.6.5 | 47.51 | 47.55 | ✅ 13.68 | 22.66 | 22.67 | ✅ 8.69 |
| objc2-core-foundation-0.3.2 | 32.50 | 32.29 | ✅ 12.47 | 22.83 | 22.81 | ✅ 8.93 |
| objc2-foundation-0.2.2 | 43.20 | 43.15 | ✅ 14.08 | 23.66 | 23.66 | ✅ 9.71 |
| portable-atomic-1.15.0 | ✅ 10.36 | 10.41 | 12.22 | ✅ 8.11 | ✅ 8.11 | 8.72 |
| rustls-0.23.49 | 61.60 | 61.75 | ✅ 15.50 | 23.39 | 23.39 | ✅ 9.36 |
| syn-3.0.10 | 50.66 | 50.75 | ✅ 15.13 | 23.86 | 23.87 | ✅ 9.82 |
| wgpu-core-27.0.3 | 53.01 | 53.07 | ✅ 14.61 | 23.17 | 23.18 | ✅ 9.12 |
| zip-9.9.0 | 46.52 | 46.48 | ✅ 13.72 | 22.67 | 22.65 | ✅ 8.70 |
