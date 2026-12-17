# Balanced v6 restore trials

[How to interpret and reproduce these measurements](README.md)

**Original** is 5525e09. **Before** is 0a06000. **After** is the current reader. Times include launch and exit unless labeled CLI. Negative changes mean less time to extract. Paired change is the median time difference within a round, after minus control. The percentage compares separate medians. A check indicates the highest observed throughput.

## Same saved archive

**Extracting a saved backup** took 11.76 s before and 11.72 s after (-0.34% in elapsed time). The older reader created a single archive. Each build extracted it once to warm up, then six times in alternating order, always into a new folder. Median peak working sets during extraction were 82.99 and 83.06 MiB respectively. We verified each restored tree and checked that the archive hash stayed constant.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | 11,757.96 | 11,717.99 | 870.00 | 872.97 | -0.34% | -112.07 | 4/6 |

## Extraction immediately after creation

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | before | 9,799.56 | 10,232.71 | +4.42% | +1010.30 | 1/4 | 9,764.5 → 10,196.0 |
| documents | original | 681.67 | 678.14 | -0.52% | -7.80 | 9/18 | 674.0 → 669.5 |
| documents | before | 764.37 | 678.14 | -11.28% | -39.21 | 13/18 | 756.0 → 669.5 |
| silesia | original | 70.57 | 69.36 | -1.71% | -0.78 | 14/24 | 64.0 → 63.0 |
| silesia | before | 69.61 | 69.36 | -0.36% | -1.22 | 16/24 | 63.5 → 63.0 |
| sources | before | 2,501.47 | 2,527.56 | +1.04% | -54.46 | 3/6 | 2,493.0 → 2,520.0 |
| versions | before | 24.51 | 23.74 | -3.14% | -0.52 | 7/8 | 17.0 → 17.0 |

## Archive sizes, time, throughput and memory

The first throughput and peak memory columns refer to creation, the second to extraction. Peak is the process peak working set.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | before | 5,274 | 6,149,435,741 | 9,351.16 | ✅ 1,093.93 | 183.55 | 9,799.56 | ✅ 1,043.87 | 82.93 |
| mixed | after | 5,274 | 6,149,435,741 | 9,542.56 | 1,071.98 | 184.73 | 10,232.71 | 999.68 | 82.88 |
| documents | original | 812 | 402,396,357 | 708.21 | 1,084.43 | 175.40 | 681.67 | 1,126.64 | 75.29 |
| documents | before | 812 | 402,396,357 | 701.39 | ✅ 1,094.98 | 175.14 | 764.37 | 1,004.75 | 75.40 |
| documents | after | 812 | 402,396,357 | 701.75 | 1,094.40 | 174.10 | 678.14 | ✅ 1,132.51 | 75.41 |
| silesia | original | 12 | 62,961,387 | 108.68 | 1,859.80 | 80.93 | 70.57 | 2,864.18 | 47.20 |
| silesia | before | 12 | 62,961,387 | 109.79 | 1,840.99 | 80.87 | 69.61 | 2,903.52 | 45.46 |
| silesia | after | 12 | 62,961,387 | 108.46 | ✅ 1,863.57 | 80.85 | 69.36 | ✅ 2,914.03 | 45.62 |
| sources | before | 2,403 | 48,920,459 | 485.76 | ✅ 1,054.03 | 84.24 | 2,501.47 | ✅ 204.68 | 38.61 |
| sources | after | 2,403 | 48,920,459 | 514.95 | 994.26 | 84.17 | 2,527.56 | 202.57 | 38.82 |
| versions | before | 4 | 10,734,354 | 27.15 | 1,367.57 | 63.60 | 24.51 | 1,514.84 | 26.03 |
| versions | after | 4 | 10,734,354 | 26.79 | ✅ 1,385.76 | 63.63 | 23.74 | ✅ 1,563.91 | 26.04 |

## Extraction by position

Each row shows the median when that executable ran first, second or third. Documents have six runs per position, Silesia has eight.

| Input | Build | First ms | Second ms | Third ms |
| --- | --- | ---: | ---: | ---: |
| documents | original | 670.71 | 691.41 | 692.80 |
| documents | before | 740.70 | 764.37 | 781.01 |
| documents | after | 671.02 | 694.31 | 728.59 |
| silesia | original | 69.45 | 70.80 | 70.94 |
| silesia | before | 68.85 | 69.26 | 71.29 |
| silesia | after | 69.96 | 68.50 | 69.12 |

## Individual categories

Only two measured pairs per category. Treat these as additional diagnostics. The longer document and source studies above are separate.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,057 | 413,587,425 | 1,242.83 | ✅ 1,235.89 | 140.22 | 1,811.63 | 847.86 | 62.68 |
| Applications | after | 1,057 | 413,587,425 | 1,247.06 | 1,231.69 | 139.35 | 1,652.31 | ✅ 929.61 | 62.77 |
| Archives | before | 87 | 1,025,825,367 | 1,955.17 | ✅ 1,047.48 | 160.41 | 888.65 | ✅ 2,304.63 | 76.55 |
| Archives | after | 87 | 1,025,825,367 | 2,024.27 | 1,011.72 | 161.79 | 899.97 | 2,275.62 | 76.61 |
| Documents | before | 812 | 402,396,357 | 671.90 | ✅ 1,143.03 | 178.42 | 573.51 | ✅ 1,339.11 | 75.34 |
| Documents | after | 812 | 402,396,357 | 726.47 | 1,057.17 | 177.52 | 846.19 | 907.60 | 75.45 |
| Media | before | 287 | 3,181,141,800 | 2,086.08 | ✅ 1,472.62 | 168.39 | 1,991.07 | 1,542.89 | 66.42 |
| Media | after | 287 | 3,181,141,800 | 2,115.56 | 1,452.10 | 175.71 | 1,815.34 | ✅ 1,692.24 | 66.37 |
| Packages | before | 115 | 627,278,016 | 536.18 | ✅ 1,412.73 | 158.76 | 590.93 | ✅ 1,281.82 | 77.09 |
| Packages | after | 115 | 627,278,016 | 543.07 | 1,394.81 | 159.90 | 605.22 | 1,251.57 | 77.08 |
| Sources | before | 2,403 | 48,920,459 | 381.05 | ✅ 1,343.66 | 85.94 | 1,837.91 | 278.58 | 38.58 |
| Sources | after | 2,403 | 48,920,459 | 408.94 | 1,252.02 | 84.71 | 1,820.12 | ✅ 281.30 | 38.92 |
| Tables | before | 513 | 449,803,844 | 1,214.91 | 1,264.29 | 142.59 | 657.39 | ✅ 2,336.52 | 55.92 |
| Tables | after | 513 | 449,803,844 | 1,202.80 | ✅ 1,277.02 | 141.75 | 799.73 | 1,920.65 | 55.86 |

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,811.63 | 1,652.31 | -8.79% | -159.32 | 2/2 | 1,805.0 → 1,645.5 |
| Archives | before | 888.65 | 899.97 | +1.27% | +11.33 | 1/2 | 882.0 → 893.0 |
| Documents | before | 573.51 | 846.19 | +47.54% | +272.67 | 0/2 | 566.5 → 836.0 |
| Media | before | 1,991.07 | 1,815.34 | -8.83% | -175.73 | 2/2 | 1,984.5 → 1,809.0 |
| Packages | before | 590.93 | 605.22 | +2.42% | +14.28 | 0/2 | 584.5 → 598.5 |
| Sources | before | 1,837.91 | 1,820.12 | -0.97% | -17.79 | 1/2 | 1,831.5 → 1,813.5 |
| Tables | before | 657.39 | 799.73 | +21.65% | +142.34 | 0/2 | 651.0 → 793.0 |
