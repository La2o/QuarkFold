# V6 Windows measurements

[Overview and method](README.md) · [Development trials](TRIALS.md)

**Original** is 8f47021. **Before** is c512abf. **After** is the first candidate, which kept short batches on the reader thread. [See the retained reader](retained/RESULTS.md). All times include process launch and exit unless marked CLI. Lower elapsed times are better. Time change compares medians, and paired change is the median of differences within rounds. A check marks the highest observed throughput. Small differences can fall within timing noise.

## Restore immediately after creation

[Mixed](mixed.csv) · [Tables](tables.csv) · [Source code](sources.csv) · [Documents](documents.csv) · [Silesia](silesia.csv) · [Project snapshots](versions.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 10,889.11 | 10,894.16 | +0.05% | +167.40 | 0/3 | 10,881.0 → 10,886.0 |
| mixed | before | 10,116.27 | 10,894.16 | +7.69% | +814.43 | 0/3 | 10,108.0 → 10,886.0 |
| tables | original | 680.29 | 659.34 | -3.08% | -30.62 | 4/6 | 673.0 → 652.0 |
| tables | before | 660.90 | 659.34 | -0.24% | +16.28 | 2/6 | 653.0 → 652.0 |
| sources | original | 2,560.65 | 2,450.61 | -4.30% | -115.18 | 4/6 | 2,552.5 → 2,442.5 |
| sources | before | 2,554.68 | 2,450.61 | -4.07% | -84.16 | 4/6 | 2,547.5 → 2,442.5 |
| documents | original | 664.18 | 685.96 | +3.28% | -42.30 | 4/6 | 656.5 → 678.0 |
| documents | before | 826.74 | 685.96 | -17.03% | -42.16 | 3/6 | 818.5 → 678.0 |
| silesia | original | 81.79 | 80.29 | -1.83% | -2.36 | 5/6 | 74.0 → 73.5 |
| silesia | before | 83.15 | 80.29 | -3.44% | -4.97 | 4/6 | 75.5 → 73.5 |
| versions | original | 22.70 | 22.18 | -2.29% | -0.48 | 6/6 | 16.0 → 16.0 |
| versions | before | 22.45 | 22.18 | -1.18% | -0.14 | 4/6 | 16.0 → 16.0 |

## Restore one saved archive per workload

[Mixed](fixed.csv) · [Tables](fixed-tables.csv). The previous reader created each archive once. Both readers extracted the same file with alternating order. We checked that the archive hash was unchanged at the end. Each peak figure is the median of process peak working sets.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins | Peak MiB (before → after) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | 12,520.01 | 12,825.53 | 817.05 | 797.59 | +2.44% | +652.70 | 1/4 | 84.38 → 82.46 |
| Tables | 708.18 | 672.25 | 2,168.93 | 2,284.86 | -5.07% | -36.55 | 6/8 | 55.98 → 55.66 |

## Time, throughput, archive size and memory

The first MiB/s and peak working set columns describe creation. The second pair describes full extraction. Archive sizes are in bytes.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 5,274 | 6,149,436,678 | 8,522.60 | 1,200.28 | 182.20 | 10,889.11 | 939.42 | 82.46 |
| mixed | before | 5,274 | 6,149,436,678 | 8,455.61 | 1,209.78 | 179.15 | 10,116.27 | ✅ 1,011.19 | 84.02 |
| mixed | after | 5,274 | 6,149,436,678 | 8,453.06 | ✅ 1,210.15 | 190.55 | 10,894.16 | 938.99 | 81.73 |
| tables | original | 513 | 449,803,907 | 1,299.84 | 1,181.69 | 143.18 | 680.29 | 2,257.87 | 55.95 |
| tables | before | 513 | 449,803,907 | 1,275.69 | ✅ 1,204.05 | 143.31 | 660.90 | 2,324.10 | 55.94 |
| tables | after | 513 | 449,803,907 | 1,308.90 | 1,173.50 | 141.71 | 659.34 | ✅ 2,329.60 | 55.67 |
| sources | original | 2,403 | 48,920,849 | 456.30 | 1,122.07 | 84.30 | 2,560.65 | 199.95 | 38.82 |
| sources | before | 2,403 | 48,920,849 | 450.13 | 1,137.45 | 84.19 | 2,554.68 | 200.42 | 38.89 |
| sources | after | 2,403 | 48,920,849 | 447.13 | ✅ 1,145.08 | 84.75 | 2,450.61 | ✅ 208.93 | 37.69 |
| documents | original | 812 | 402,396,663 | 712.20 | 1,078.36 | 174.28 | 664.18 | ✅ 1,156.32 | 75.52 |
| documents | before | 812 | 402,396,663 | 710.50 | ✅ 1,080.92 | 174.31 | 826.74 | 928.95 | 75.51 |
| documents | after | 812 | 402,396,663 | 727.76 | 1,055.29 | 174.53 | 685.96 | 1,119.60 | 75.32 |
| silesia | original | 12 | 62,961,387 | 123.12 | ✅ 1,641.59 | 80.68 | 81.79 | 2,471.28 | 45.45 |
| silesia | before | 12 | 62,961,387 | 125.57 | 1,609.61 | 80.65 | 83.15 | 2,430.73 | 45.61 |
| silesia | after | 12 | 62,961,387 | 133.24 | 1,516.92 | 80.83 | 80.29 | ✅ 2,517.31 | 45.46 |
| versions | original | 4 | 10,734,360 | 24.65 | 1,506.45 | 63.71 | 22.70 | 1,635.48 | 26.11 |
| versions | before | 4 | 10,734,360 | 24.40 | ✅ 1,521.72 | 63.63 | 22.45 | 1,653.98 | 26.10 |
| versions | after | 4 | 10,734,360 | 24.82 | 1,496.07 | 63.58 | 22.18 | ✅ 1,673.81 | 25.82 |

## Separate categories

[Measurements](groups.csv). Each category has two measured pairs on a separately created archive. These comparisons are independent of the longer studies. Treat them as preliminary.

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 2,210.99 | 2,098.04 | -5.11% | -112.95 | 1/2 | 2,203.0 → 2,090.5 |
| Archives | before | 927.42 | 961.44 | +3.67% | +34.02 | 0/2 | 920.0 → 953.5 |
| Documents | before | 641.80 | 841.06 | +31.05% | +199.26 | 0/2 | 634.0 → 833.5 |
| Media | before | 1,918.61 | 1,774.73 | -7.50% | -143.88 | 1/2 | 1,911.5 → 1,767.5 |
| Packages | before | 685.40 | 733.89 | +7.08% | +48.50 | 1/2 | 678.0 → 727.0 |
| Sources | before | 2,344.02 | 2,330.14 | -0.59% | -13.88 | 1/2 | 2,337.5 → 2,323.5 |
| Tables | before | 814.83 | 720.33 | -11.60% | -94.50 | 2/2 | 808.5 → 713.0 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,057 | 413,587,666 | 1,346.78 | ✅ 1,140.50 | 140.22 | 2,210.99 | 694.71 | 62.97 |
| Applications | after | 1,057 | 413,587,666 | 1,360.70 | 1,128.83 | 140.71 | 2,098.04 | ✅ 732.11 | 62.56 |
| Archives | before | 87 | 1,025,825,346 | 2,186.05 | 936.85 | 159.86 | 927.42 | ✅ 2,208.27 | 76.66 |
| Archives | after | 87 | 1,025,825,346 | 2,117.86 | ✅ 967.01 | 159.72 | 961.44 | 2,130.13 | 76.27 |
| Documents | before | 812 | 402,396,663 | 718.14 | ✅ 1,069.43 | 172.78 | 641.80 | ✅ 1,196.63 | 75.44 |
| Documents | after | 812 | 402,396,663 | 738.07 | 1,040.55 | 173.03 | 841.06 | 913.13 | 75.17 |
| Media | before | 287 | 3,181,141,798 | 2,210.94 | 1,389.46 | 170.53 | 1,918.61 | 1,601.16 | 66.41 |
| Media | after | 287 | 3,181,141,798 | 2,166.00 | ✅ 1,418.28 | 174.28 | 1,774.73 | ✅ 1,730.97 | 66.18 |
| Packages | before | 115 | 627,278,016 | 745.71 | 1,015.78 | 158.51 | 685.40 | ✅ 1,105.16 | 77.13 |
| Packages | after | 115 | 627,278,016 | 576.28 | ✅ 1,314.42 | 157.92 | 733.89 | 1,032.13 | 76.87 |
| Sources | before | 2,403 | 48,920,849 | 459.22 | ✅ 1,114.93 | 84.95 | 2,344.02 | 218.43 | 38.79 |
| Sources | after | 2,403 | 48,920,849 | 462.68 | 1,106.59 | 84.35 | 2,330.14 | ✅ 219.73 | 37.84 |
| Tables | before | 513 | 449,803,907 | 1,515.11 | 1,013.79 | 143.81 | 814.83 | 1,885.06 | 55.98 |
| Tables | after | 513 | 449,803,907 | 1,363.04 | ✅ 1,126.90 | 142.93 | 720.33 | ✅ 2,132.36 | 55.71 |
