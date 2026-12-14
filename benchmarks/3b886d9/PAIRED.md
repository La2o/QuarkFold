# Paired v5 results and v6 experiments

[Summary and methodology](RESULTS.md) · [All archive writers](README.md)

## Windows v5

Median creation times over five passes on the same machine with eight requested threads. The last column compares archive sizes. [All samples, including extraction and peak memory](paired.csv).

### Public data

| Input | 0.3.0 ms | Adaptive ms | Thorough ms | 64 MiB target ms | tar.zst ms | Adaptive bytes | Change vs 0.3.0 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Calgary | 15.56 | 15.09 | 16.10 | 14.03 | 20.42 | 1,045,720 | +0 B |
| Canterbury | 13.38 | 13.27 | 13.76 | 11.77 | 14.81 | 630,019 | +0 B |
| Large Corpus | 29.41 | 24.76 | 29.50 | 21.95 | 40.20 | 3,111,675 | +0 B |
| Silesia | 307.39 | 129.80 | 220.67 | 273.11 | 142.92 | 63,591,101 | +0 B |
| enwik9 | 420.31 | 432.32 | 419.26 | 975.14 | 893.85 | 314,934,246 | +0 B |

### Synthetic data

| Input | 0.3.0 ms | Adaptive ms | Thorough ms | 64 MiB target ms | tar.zst ms | Adaptive bytes | Change vs 0.3.0 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Project versions | 50.42 | 25.54 | 25.14 | 34.52 | 27.72 | 11,249,003 | +0 B |
| Shifted snapshots | 12.38 | 12.84 | 15.19 | 13.79 | 12.26 | 1,212,669 | +0 B |
| Duplicate ZIPs | 13.94 | 15.22 | 15.63 | 17.75 | 14.96 | 3,147,036 | +0 B |
| Random folder | 13.15 | 13.09 | 13.50 | 11.78 | 13.64 | 8,388,896 | +0 B |
| Telemetry | 18.02 | 17.94 | 17.63 | 19.89 | 23.16 | 734,149 | +0 B |

### Memory and extraction

Peak working set during creation in MiB. The worker target affects concurrency and can change compressed size. Extraction times are in milliseconds.

| Input | Adaptive peak | 64 MiB target peak | Target size change | 0.3.0 extract | Adaptive extract | tar.zst extract |
|---|---:|---:|---:|---:|---:|---:|
| Calgary | 31.0 | 15.2 | +32,164 B | 14.04 | 13.43 | 15.54 |
| Canterbury | 29.9 | 14.2 | +14,516 B | 10.41 | 10.52 | 11.66 |
| Large Corpus | 41.8 | 21.3 | +138,140 B | 13.46 | 13.48 | 22.96 |
| Silesia | 84.8 | 40.1 | +0 B | 85.99 | 88.31 | 227.96 |
| enwik9 | 69.8 | 31.7 | +0 B | 318.40 | 322.14 | 1,026.63 |
| Project versions | 42.3 | 34.3 | +50 B | 29.60 | 29.64 | 23.59 |
| Shifted snapshots | 14.4 | 10.6 | +593 B | 15.02 | 17.73 | 11.17 |
| Duplicate ZIPs | 17.3 | 13.6 | +0 B | 18.60 | 17.93 | 13.34 |
| Random folder | 42.2 | 23.1 | +0 B | 11.63 | 11.42 | 10.77 |
| Telemetry | 38.2 | 17.4 | +0 B | 11.17 | 11.60 | 15.33 |

## Windows v6 lab

Median of three runs per mode on identical staged TAR bytes, with one warmup excluded per mode. Negative size changes mean smaller streams. The control uses independent Zstandard level 3 blocks. [All samples](v6.csv) · [Lab design](../../QFOLD-V6.md)

| Input | Control bytes | Adaptive bytes | Change | Control encode ms | Adaptive encode ms | Control decode ms | Adaptive decode ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Calgary | 1,061,179 | 1,077,238 | +1.51% | 9.80 | 9.72 | 6.81 | 6.64 |
| Canterbury | 635,759 | 640,896 | +0.81% | 9.03 | 9.42 | 6.99 | 6.49 |
| Large Corpus | 3,268,587 | 3,300,372 | +0.97% | 15.15 | 27.49 | 11.23 | 11.62 |
| Silesia | 67,358,694 | 65,336,220 | -3.00% | 165.01 | 385.97 | 104.51 | 132.45 |
| enwik9 | 317,986,117 | 320,689,701 | +0.85% | 937.01 | 2,463.66 | 525.40 | 608.40 |
| Project versions | 37,885,713 | 15,983,218 | -57.81% | 30.13 | 42.04 | 26.17 | 21.02 |
| Shifted snapshots | 8,426,257 | 5,276,855 | -37.38% | 11.86 | 13.93 | 10.15 | 8.53 |
| Random folder | 8,389,799 | 8,389,898 | +0.00% | 11.97 | 15.45 | 9.96 | 9.84 |

## Hosted runners

Three requested threads. Compare within one runner only. Silesia is the public corpus. The remaining cases are synthetic. Each platform has its own release build, filesystem and cache behavior. No working-set readings were collected here.

### Linux x64

[Paired v5 archive trials](hosted/linux/paired.csv) · [v6 lab streams](hosted/linux/lab.csv)

| Input | 0.3.0 ms | Adaptive ms | Thorough ms | 64 MiB target ms | tar.zst ms | Adaptive bytes | Change vs 0.3.0 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Silesia | 514.88 | 342.53 | 422.50 | 350.01 | 325.39 | 63,591,096 | +0 B |
| Project versions | 46.88 | 30.98 | 30.38 | 30.12 | 35.89 | 11,249,053 | +0 B |
| Shifted snapshots | 10.80 | 10.71 | 10.49 | 11.21 | 10.74 | 1,213,262 | +0 B |
| Duplicate ZIPs | 16.95 | 16.63 | 16.11 | 16.47 | 15.05 | 3,147,036 | +0 B |
| Random folder | 8.70 | 8.68 | 8.35 | 8.29 | 11.94 | 8,388,896 | +0 B |
| Telemetry | 17.31 | 17.57 | 17.19 | 17.66 | 17.66 | 734,149 | +0 B |

| Input | Control bytes | Adaptive bytes | Change | Control encode ms | Adaptive encode ms | Control decode ms | Adaptive decode ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Silesia | 67,358,694 | 65,336,220 | -3.00% | 445.76 | 786.31 | 151.02 | 163.46 |
| snapshots | 37,885,715 | 15,983,229 | -57.81% | 40.59 | 52.36 | 30.11 | 19.78 |

### macOS Intel

[Paired v5 archive trials](hosted/macos/paired.csv) · [v6 lab streams](hosted/macos/lab.csv)

| Input | 0.3.0 ms | Adaptive ms | Thorough ms | 64 MiB target ms | tar.zst ms | Adaptive bytes | Change vs 0.3.0 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Silesia | 2,085.46 | 964.64 | 1,460.56 | 713.83 | 729.71 | 63,591,108 | +0 B |
| Project versions | 337.51 | 187.56 | 204.76 | 204.66 | 115.77 | 11,249,053 | +0 B |
| Shifted snapshots | 61.71 | 73.61 | 56.67 | 75.01 | 34.50 | 1,213,262 | +0 B |
| Duplicate ZIPs | 112.82 | 113.04 | 123.53 | 123.57 | 46.66 | 3,147,036 | +0 B |
| Random folder | 27.52 | 27.59 | 25.54 | 27.13 | 36.71 | 8,388,896 | +0 B |
| Telemetry | 47.60 | 69.40 | 53.22 | 50.09 | 51.02 | 734,149 | +0 B |

| Input | Control bytes | Adaptive bytes | Change | Control encode ms | Adaptive encode ms | Control decode ms | Adaptive decode ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Silesia | 67,358,694 | 65,336,220 | -3.00% | 639.15 | 1,564.46 | 309.05 | 405.04 |
| snapshots | 37,885,715 | 15,983,229 | -57.81% | 64.59 | 97.57 | 65.56 | 48.05 |
