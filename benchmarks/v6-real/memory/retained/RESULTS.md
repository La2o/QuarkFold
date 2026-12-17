# Final v6 Windows measurements

[Overview and method](../README.md) · [Development trials](../TRIALS.md)

**Before** is c512abf. **After** is the retained reader with short parallel writes on wide trees. These are fresh tests after selecting the policy. All times include process launch and exit unless marked CLI. Lower elapsed times are better. Time change compares medians, and paired change is the median of differences within rounds. A check marks the highest observed throughput. Small differences can fall within timing noise.

## Restore immediately after creation

[Mixed](mixed.csv) · [Tables](tables.csv) · [Source code](sources.csv) · [Documents](documents.csv) · [Silesia](silesia.csv) · [Project snapshots](versions.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | before | 10,024.30 | 9,173.19 | -8.49% | -851.11 | 2/2 | 10,017.5 → 9,165.0 |
| tables | before | 634.07 | 668.97 | +5.50% | +37.74 | 4/8 | 627.0 → 661.5 |
| sources | before | 1,877.14 | 1,864.45 | -0.68% | -12.69 | 3/4 | 1,870.0 → 1,857.0 |
| documents | before | 677.24 | 698.80 | +3.18% | +21.55 | 2/4 | 670.5 → 691.0 |
| silesia | before | 75.45 | 75.96 | +0.68% | +0.02 | 3/6 | 69.0 → 69.0 |
| versions | before | 23.05 | 23.21 | +0.71% | -0.12 | 4/6 | 16.5 → 16.5 |

## Restore one saved archive per workload

[Mixed](fixed.csv) · [Tables](fixed-tables.csv). The previous reader created each archive once. Both readers extracted the same file with alternating order. We checked that the archive hash was unchanged at the end. Each peak figure is the median of process peak working sets.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins | Peak MiB (before → after) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | 9,138.79 | 8,396.33 | 1,119.35 | 1,218.33 | -8.12% | -742.46 | 2/2 | 84.31 → 82.50 |
| Tables | 645.49 | 684.71 | 2,379.58 | 2,243.28 | +6.08% | +41.22 | 2/6 | 56.00 → 55.68 |

## Time, throughput, archive size and memory

The first MiB/s and peak working set columns describe creation. The second pair describes full extraction. Archive sizes are in bytes.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | before | 5,274 | 6,149,436,678 | 7,831.10 | ✅ 1,306.26 | 186.55 | 10,024.30 | 1,020.47 | 84.29 |
| mixed | after | 5,274 | 6,149,436,678 | 7,983.87 | 1,281.27 | 183.32 | 9,173.19 | ✅ 1,115.15 | 82.45 |
| tables | before | 513 | 449,803,907 | 1,269.62 | 1,209.81 | 144.03 | 634.07 | ✅ 2,422.44 | 55.96 |
| tables | after | 513 | 449,803,907 | 1,266.50 | ✅ 1,212.79 | 142.57 | 668.97 | 2,296.08 | 55.73 |
| sources | before | 2,403 | 48,920,849 | 430.58 | 1,189.10 | 84.93 | 1,877.14 | 272.76 | 38.89 |
| sources | after | 2,403 | 48,920,849 | 417.72 | ✅ 1,225.69 | 84.80 | 1,864.45 | ✅ 274.61 | 37.68 |
| documents | before | 812 | 402,396,663 | 715.70 | 1,073.08 | 180.92 | 677.24 | ✅ 1,134.01 | 75.56 |
| documents | after | 812 | 402,396,663 | 707.71 | ✅ 1,085.19 | 177.59 | 698.80 | 1,099.03 | 75.21 |
| silesia | before | 12 | 62,961,387 | 134.18 | ✅ 1,506.37 | 80.94 | 75.45 | ✅ 2,678.81 | 45.63 |
| silesia | after | 12 | 62,961,387 | 139.12 | 1,452.90 | 79.99 | 75.96 | 2,660.75 | 45.35 |
| versions | before | 4 | 10,734,360 | 25.58 | ✅ 1,451.76 | 63.56 | 23.05 | ✅ 1,611.11 | 26.09 |
| versions | after | 4 | 10,734,360 | 25.67 | 1,446.40 | 63.54 | 23.21 | 1,599.75 | 25.84 |

## Separate categories

[Measurements](groups.csv). Each category has two measured pairs on a separately created archive. These comparisons are independent of the longer studies. Treat them as preliminary.

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,877.51 | 1,898.55 | +1.12% | +21.04 | 1/2 | 1,870.5 → 1,891.5 |
| Archives | before | 946.35 | 939.40 | -0.73% | -6.95 | 1/2 | 940.0 → 932.0 |
| Documents | before | 575.71 | 743.44 | +29.13% | +167.73 | 0/2 | 569.0 → 736.5 |
| Media | before | 1,474.16 | 1,641.06 | +11.32% | +166.90 | 1/2 | 1,467.0 → 1,634.0 |
| Packages | before | 615.48 | 620.14 | +0.76% | +4.66 | 0/2 | 607.5 → 613.0 |
| Sources | before | 1,912.43 | 1,944.88 | +1.70% | +32.45 | 1/2 | 1,905.5 → 1,937.5 |
| Tables | before | 640.89 | 803.67 | +25.40% | +162.78 | 0/2 | 634.0 → 796.5 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,057 | 413,587,666 | 1,280.28 | ✅ 1,199.74 | 140.61 | 1,877.51 | ✅ 818.11 | 62.83 |
| Applications | after | 1,057 | 413,587,666 | 1,296.27 | 1,184.94 | 140.77 | 1,898.55 | 809.04 | 62.54 |
| Archives | before | 87 | 1,025,825,346 | 2,080.31 | 984.47 | 160.58 | 946.35 | 2,164.10 | 76.63 |
| Archives | after | 87 | 1,025,825,346 | 2,055.74 | ✅ 996.23 | 159.66 | 939.40 | ✅ 2,180.11 | 76.23 |
| Documents | before | 812 | 402,396,663 | 699.58 | ✅ 1,097.80 | 176.75 | 575.71 | ✅ 1,334.00 | 75.52 |
| Documents | after | 812 | 402,396,663 | 719.09 | 1,068.02 | 177.97 | 743.44 | 1,033.03 | 75.15 |
| Media | before | 287 | 3,181,141,798 | 2,020.29 | 1,520.57 | 171.32 | 1,474.16 | ✅ 2,083.89 | 66.45 |
| Media | after | 287 | 3,181,141,798 | 1,858.44 | ✅ 1,653.00 | 172.98 | 1,641.06 | 1,871.96 | 66.11 |
| Packages | before | 115 | 627,278,016 | 559.31 | 1,354.29 | 159.67 | 615.48 | ✅ 1,230.70 | 77.18 |
| Packages | after | 115 | 627,278,016 | 559.08 | ✅ 1,354.85 | 159.61 | 620.14 | 1,221.45 | 76.83 |
| Sources | before | 2,403 | 48,920,849 | 411.74 | ✅ 1,243.51 | 85.17 | 1,912.43 | ✅ 267.72 | 38.90 |
| Sources | after | 2,403 | 48,920,849 | 421.51 | 1,214.69 | 84.66 | 1,944.88 | 263.26 | 37.68 |
| Tables | before | 513 | 449,803,907 | 1,297.01 | ✅ 1,184.27 | 143.59 | 640.89 | ✅ 2,396.68 | 55.98 |
| Tables | after | 513 | 449,803,907 | 1,305.91 | 1,176.19 | 142.24 | 803.67 | 1,911.24 | 55.67 |
