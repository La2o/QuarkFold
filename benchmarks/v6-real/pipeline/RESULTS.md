# V6 Windows extraction measurements

[Overview and method](README.md) · [Design trials](TRIALS.md)

**Original** is 0a06000. **Before** is 8f47021. **After** is the new reader. All times include process launch and exit unless marked CLI. Lower elapsed times are better. Time change compares medians, and paired change is the median of the differences within rounds. A check marks the highest observed throughput, including small differences within normal timing noise.

## Restore immediately after creation

[Mixed](mixed.csv) · [Source code](sources.csv) · [Documents](documents.csv) · [Silesia](silesia.csv) · [Project snapshots](versions.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 8,661.04 | 8,370.22 | -3.36% | -204.62 | 3/3 | 8,655.0 → 8,364.0 |
| mixed | before | 8,545.60 | 8,370.22 | -2.05% | -270.81 | 3/3 | 8,539.0 → 8,364.0 |
| sources | original | 1,888.71 | 1,752.33 | -7.22% | -106.18 | 5/6 | 1,859.0 → 1,746.0 |
| sources | before | 1,809.80 | 1,752.33 | -3.18% | -85.54 | 4/6 | 1,796.5 → 1,746.0 |
| documents | original | 516.60 | 505.16 | -2.21% | -2.08 | 3/6 | 510.0 → 498.5 |
| documents | before | 621.01 | 505.16 | -18.66% | -61.03 | 5/6 | 615.0 → 498.5 |
| silesia | original | 66.38 | 65.12 | -1.90% | -1.54 | 5/6 | 60.0 → 59.0 |
| silesia | before | 65.24 | 65.12 | -0.19% | +0.07 | 3/6 | 59.0 → 59.0 |
| versions | original | 20.04 | 19.99 | -0.24% | -0.01 | 4/6 | 14.0 → 14.0 |
| versions | before | 19.78 | 19.99 | +1.03% | +0.18 | 1/6 | 14.0 → 14.0 |

## Restore from one saved backup

[Measurements](fixed.csv). The previous reader created the archive once. Both readers extracted that same file with alternating order. We checked that the archive hash was unchanged at the end. Median peak extraction memory went from 83.05 to 84.29 MiB.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | 11,209.27 | 11,022.93 | 912.59 | 928.02 | -1.66% | -199.92 | 4/4 |

## Time, throughput, archive size and memory

The first MiB/s and peak working set columns describe creation. The second pair describes full extraction. The compressed size is in bytes.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 5,274 | 6,149,436,112 | 7,047.52 | ✅ 1,451.50 | 177.75 | 8,661.04 | 1,181.09 | 83.18 |
| mixed | before | 5,274 | 6,149,436,112 | 7,089.04 | 1,443.00 | 177.46 | 8,545.60 | 1,197.04 | 83.02 |
| mixed | after | 5,274 | 6,149,436,112 | 7,081.57 | 1,444.52 | 178.69 | 8,370.22 | ✅ 1,222.13 | 84.34 |
| sources | original | 2,403 | 48,920,324 | 357.83 | 1,430.84 | 84.40 | 1,888.71 | 271.08 | 38.65 |
| sources | before | 2,403 | 48,920,324 | 361.77 | 1,415.26 | 84.90 | 1,809.80 | 282.90 | 38.82 |
| sources | after | 2,403 | 48,920,324 | 355.58 | ✅ 1,439.91 | 85.07 | 1,752.33 | ✅ 292.18 | 38.78 |
| documents | original | 812 | 402,396,489 | 556.68 | ✅ 1,379.61 | 172.27 | 516.60 | 1,486.66 | 75.40 |
| documents | before | 812 | 402,396,489 | 566.21 | 1,356.39 | 173.34 | 621.01 | 1,236.69 | 75.43 |
| documents | after | 812 | 402,396,489 | 562.64 | 1,364.99 | 172.96 | 505.16 | ✅ 1,520.32 | 75.47 |
| silesia | original | 12 | 62,961,387 | 99.22 | 2,037.07 | 80.80 | 66.38 | 3,044.92 | 45.27 |
| silesia | before | 12 | 62,961,387 | 99.18 | 2,037.92 | 80.34 | 65.24 | 3,098.01 | 45.69 |
| silesia | after | 12 | 62,961,387 | 98.88 | ✅ 2,044.14 | 80.77 | 65.12 | ✅ 3,103.93 | 45.50 |
| versions | original | 4 | 10,734,360 | 21.69 | ✅ 1,711.73 | 63.59 | 20.04 | 1,853.21 | 26.05 |
| versions | before | 4 | 10,734,360 | 21.78 | 1,704.42 | 63.62 | 19.78 | ✅ 1,876.85 | 26.04 |
| versions | after | 4 | 10,734,360 | 21.71 | 1,710.14 | 63.54 | 19.99 | 1,857.72 | 26.06 |

## Separate categories

[Measurements](groups.csv). Each category has two measured pairs on a separately created archive. These short comparisons are exploratory. They are independent of the longer source and document studies.

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,641.30 | 1,599.50 | -2.55% | -41.80 | 2/2 | 1,635.0 → 1,592.5 |
| Archives | before | 872.65 | 851.14 | -2.46% | -21.51 | 1/2 | 866.0 → 844.5 |
| Documents | before | 667.14 | 509.48 | -23.63% | -157.66 | 2/2 | 660.5 → 502.5 |
| Media | before | 1,963.01 | 1,832.87 | -6.63% | -130.14 | 1/2 | 1,956.5 → 1,826.5 |
| Packages | before | 524.95 | 523.88 | -0.20% | -1.07 | 1/2 | 518.5 → 516.5 |
| Sources | before | 1,794.17 | 1,676.54 | -6.56% | -117.63 | 2/2 | 1,788.0 → 1,670.5 |
| Tables | before | 567.02 | 596.98 | +5.28% | +29.96 | 0/2 | 560.5 → 590.5 |

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,057 | 413,587,763 | 1,122.48 | ✅ 1,368.40 | 139.93 | 1,641.30 | 935.84 | 62.79 |
| Applications | after | 1,057 | 413,587,763 | 1,141.52 | 1,345.58 | 137.73 | 1,599.50 | ✅ 960.30 | 62.72 |
| Archives | before | 87 | 1,025,825,365 | 1,890.73 | ✅ 1,083.18 | 158.11 | 872.65 | 2,346.88 | 76.55 |
| Archives | after | 87 | 1,025,825,365 | 1,915.36 | 1,069.25 | 158.32 | 851.14 | ✅ 2,406.18 | 76.64 |
| Documents | before | 812 | 402,396,489 | 556.23 | ✅ 1,380.73 | 171.62 | 667.14 | 1,151.19 | 75.53 |
| Documents | after | 812 | 402,396,489 | 566.15 | 1,356.53 | 173.18 | 509.48 | ✅ 1,507.43 | 75.49 |
| Media | before | 287 | 3,181,141,800 | 1,743.65 | ✅ 1,761.82 | 166.36 | 1,963.01 | 1,564.94 | 66.38 |
| Media | after | 287 | 3,181,141,800 | 1,862.96 | 1,648.99 | 169.61 | 1,832.87 | ✅ 1,676.06 | 66.42 |
| Packages | before | 115 | 627,278,048 | 492.89 | 1,536.80 | 159.32 | 524.95 | 1,442.95 | 77.03 |
| Packages | after | 115 | 627,278,048 | 486.54 | ✅ 1,556.87 | 159.32 | 523.88 | ✅ 1,445.90 | 77.08 |
| Sources | before | 2,403 | 48,920,324 | 352.20 | ✅ 1,453.74 | 84.46 | 1,794.17 | 285.37 | 38.81 |
| Sources | after | 2,403 | 48,920,324 | 358.77 | 1,427.10 | 85.05 | 1,676.54 | ✅ 305.39 | 38.80 |
| Tables | before | 513 | 449,803,843 | 1,041.32 | 1,475.05 | 145.42 | 567.02 | ✅ 2,708.88 | 55.90 |
| Tables | after | 513 | 449,803,843 | 1,032.32 | ✅ 1,487.91 | 145.36 | 596.98 | 2,572.95 | 55.99 |
