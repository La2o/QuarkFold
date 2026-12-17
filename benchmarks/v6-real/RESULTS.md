# V6 paired measurements

[Method and conclusions](README.md) · [Mixed trials](mixed.csv) · [Individual groups](groups.csv) · [Silesia](silesia.csv) · [Four snapshots](versions.csv)

## Final build against 212c2e4

Median of four pairs for the full mix, two per group and eight for each public control. The first speed and memory columns refer to creation, the second to extraction. A check marks the faster measured median. All archives in each case matched byte for byte. Round zero is a warmup throughout.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 5,274 | 6,149,436,435 | 7,890.81 | 1,296.38 | 192.45 | 10,925.97 | 936.25 | 83.04 |
| mix | after | 5,274 | 6,149,436,435 | 7,712.27 | ✅ 1,326.39 | 182.57 | 9,875.30 | ✅ 1,035.86 | 82.86 |
| Applications | before | 1,057 | 413,587,502 | 1,171.63 | 1,310.99 | 139.92 | 1,632.68 | ✅ 940.79 | 62.79 |
| Applications | after | 1,057 | 413,587,502 | 1,147.78 | ✅ 1,338.24 | 139.22 | 1,692.39 | 907.59 | 62.68 |
| Archives | before | 87 | 1,025,825,309 | 2,018.40 | 1,014.66 | 179.17 | 1,052.07 | ✅ 1,946.63 | 76.52 |
| Archives | after | 87 | 1,025,825,309 | 1,968.99 | ✅ 1,040.13 | 158.26 | 1,085.82 | 1,886.12 | 76.52 |
| Documents | before | 812 | 402,396,522 | 684.32 | 1,122.28 | 187.69 | 856.80 | ✅ 896.36 | 79.64 |
| Documents | after | 812 | 402,396,522 | 665.31 | ✅ 1,154.35 | 176.82 | 862.70 | 890.22 | 75.30 |
| Media | before | 287 | 3,181,141,798 | 2,005.35 | 1,531.90 | 173.66 | 1,635.48 | ✅ 1,878.35 | 66.38 |
| Media | after | 287 | 3,181,141,798 | 1,869.00 | ✅ 1,643.66 | 171.67 | 1,800.49 | 1,706.21 | 66.36 |
| Packages | before | 115 | 627,278,016 | 559.76 | ✅ 1,353.21 | 171.85 | 600.75 | ✅ 1,260.88 | 77.10 |
| Packages | after | 115 | 627,278,016 | 561.39 | 1,349.27 | 158.51 | 732.08 | 1,034.68 | 77.04 |
| Sources | before | 2,403 | 48,920,955 | 438.47 | 1,167.71 | 89.76 | 1,991.86 | 257.05 | 38.77 |
| Sources | after | 2,403 | 48,920,955 | 410.00 | ✅ 1,248.78 | 84.67 | 1,951.01 | ✅ 262.43 | 38.27 |
| Tables | before | 513 | 449,803,925 | 1,314.08 | 1,168.88 | 149.24 | 704.28 | 2,180.96 | 55.89 |
| Tables | after | 513 | 449,803,925 | 1,306.47 | ✅ 1,175.68 | 141.42 | 651.01 | ✅ 2,359.40 | 55.82 |
| silesia | before | 12 | 62,961,387 | 134.03 | 1,507.97 | 84.80 | 78.64 | ✅ 2,570.13 | 47.62 |
| silesia | after | 12 | 62,961,387 | 133.47 | ✅ 1,514.34 | 80.75 | 78.69 | 2,568.65 | 47.43 |
| versions | before | 4 | 10,734,354 | 24.68 | 1,504.64 | 63.44 | 21.95 | 1,691.31 | 26.29 |
| versions | after | 4 | 10,734,354 | 24.03 | ✅ 1,545.02 | 63.80 | 21.66 | ✅ 1,714.54 | 26.03 |

## Extracting the same archive with both readers

[Six pairs per group](fixed.csv). The baseline created one archive for each group. Time change compares the two build medians. Paired change is the median of the time differences within each round, after minus before. Negative values indicate faster extraction.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | 1,828.78 | 1,828.60 | 839.90 | 839.99 | -0.01% | +28.20 | 2/6 |
| Archives | 1,085.59 | 1,066.49 | 1,886.52 | 1,920.31 | -1.76% | -15.89 | 4/6 |
| Documents | 617.41 | 726.15 | 1,243.91 | 1,057.63 | +17.61% | +109.52 | 3/6 |
| Media | 1,187.00 | 1,181.48 | 2,588.03 | 2,600.12 | -0.47% | -9.63 | 3/6 |
| Packages | 631.01 | 629.60 | 1,200.42 | 1,203.09 | -0.22% | +14.68 | 1/6 |
| Sources | 1,968.71 | 2,055.60 | 260.07 | 249.08 | +4.41% | +82.22 | 2/6 |
| Tables | 662.34 | 641.72 | 2,319.06 | 2,393.58 | -3.11% | -20.62 | 4/6 |

### Documents follow-up

[24 additional pairs](documents.csv) to check the largest slowdown from the six-pair run. The two runs are shown separately.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documents | 612.78 | 725.78 | 1,253.30 | 1,058.17 | +18.44% | +0.86 | 11/24 |

## First revision against 212c2e4

[Mixed trials](initial.csv) · [Groups](initial-groups.csv). This earlier build predates the directory creation and Windows timestamp changes. Four pairs for the full mix and two per group.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | before | 5,274 | 6,149,436,435 | 7,921.40 | 1,291.37 | 192.50 | 9,839.77 | ✅ 1,039.61 | 83.06 |
| mix | after | 5,274 | 6,149,436,435 | 7,819.39 | ✅ 1,308.22 | 183.33 | 9,935.29 | 1,029.61 | 82.75 |
| Applications | before | 1,057 | 413,587,502 | 1,227.34 | ✅ 1,251.49 | 142.73 | 1,708.71 | ✅ 898.92 | 62.78 |
| Applications | after | 1,057 | 413,587,502 | 1,244.74 | 1,233.99 | 140.37 | 1,762.49 | 871.50 | 62.66 |
| Archives | before | 87 | 1,025,825,309 | 2,003.82 | ✅ 1,022.05 | 181.66 | 1,037.82 | ✅ 1,973.37 | 76.52 |
| Archives | after | 87 | 1,025,825,309 | 2,008.94 | 1,019.44 | 160.16 | 1,078.33 | 1,899.24 | 76.51 |
| Documents | before | 812 | 402,396,522 | 650.56 | ✅ 1,180.52 | 189.58 | 626.64 | ✅ 1,225.59 | 79.86 |
| Documents | after | 812 | 402,396,522 | 653.63 | 1,174.97 | 177.07 | 929.55 | 826.21 | 75.29 |
| Media | before | 287 | 3,181,141,798 | 1,853.50 | ✅ 1,657.41 | 179.48 | 1,226.09 | ✅ 2,505.52 | 66.38 |
| Media | after | 287 | 3,181,141,798 | 1,857.46 | 1,653.87 | 178.12 | 1,325.38 | 2,317.82 | 66.33 |
| Packages | before | 115 | 627,278,016 | 552.96 | 1,369.85 | 170.39 | 599.08 | 1,264.40 | 77.11 |
| Packages | after | 115 | 627,278,016 | 546.29 | ✅ 1,386.59 | 158.47 | 595.49 | ✅ 1,272.02 | 77.04 |
| Sources | before | 2,403 | 48,920,955 | 432.63 | 1,183.46 | 89.37 | 1,957.87 | ✅ 261.51 | 38.76 |
| Sources | after | 2,403 | 48,920,955 | 421.59 | ✅ 1,214.46 | 85.29 | 1,988.92 | 257.43 | 38.34 |
| Tables | before | 513 | 449,803,925 | 1,271.70 | 1,207.84 | 150.78 | 732.28 | 2,097.56 | 55.85 |
| Tables | after | 513 | 449,803,925 | 1,271.46 | ✅ 1,208.06 | 144.45 | 675.76 | ✅ 2,272.99 | 55.87 |
