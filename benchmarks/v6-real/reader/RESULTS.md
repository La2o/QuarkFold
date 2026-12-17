# Reader measurements

[Design, results and limitations](README.md)

## Mixed backup

[Three builds](mixed.csv), one warmup and three measured runs each. Original is 212c2e4, before is 5525e09 and after is the current reader.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mix | original | 5,274 | 6,149,435,944 | 7,063.78 | 1,448.16 | 188.64 | 9,548.85 | 1,071.28 | 83.06 |
| mix | before | 5,274 | 6,149,435,944 | 6,919.17 | ✅ 1,478.42 | 177.44 | 9,320.78 | 1,097.49 | 82.70 |
| mix | after | 5,274 | 6,149,435,944 | 6,929.70 | 1,476.18 | 178.94 | 9,207.78 | ✅ 1,110.96 | 82.85 |

## Same archive with both readers

Each session uses one fixed archive for both builds. Compare builds by median elapsed time. The paired column takes the median of the time changes within each round. Negative changes mean less time to restore. This summary includes all measured rounds, with every warmup excluded. The separate sessions follow below.

### Against 5525e09

| Input | Control ms | Current ms | Change | Paired change ms | Current wins |
| --- | ---: | ---: | ---: | ---: | ---: |
| Documents | 543.17 | 533.83 | -1.72% | -13.40 | 21/36 |
| Sources | 1,988.77 | 1,928.79 | -3.02% | -59.63 | 10/12 |

### Against 212c2e4

| Input | Control ms | Current ms | Change | Paired change ms | Current wins |
| --- | ---: | ---: | ---: | ---: | ---: |
| Documents | 681.89 | 517.30 | -24.14% | -129.90 | 5/6 |
| Sources | 1,954.57 | 1,945.97 | -0.44% | -30.68 | 10/18 |

## Individual restore sessions

[Trials](documents.csv) against 5525e09

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documents | 533.60 | 551.15 | 1,439.27 | 1,393.44 | +3.29% | +11.38 | 6/12 |

[Trials](sources.csv) against 5525e09

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Sources | 1,988.77 | 1,928.79 | 257.45 | 265.45 | -3.02% | -59.63 | 10/12 |

[Trials](original-documents.csv) against 212c2e4

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documents | 681.89 | 517.30 | 1,126.29 | 1,484.62 | -24.14% | -129.90 | 5/6 |

[Trials](original-sources.csv) against 212c2e4

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Sources | 1,850.53 | 1,861.31 | 276.68 | 275.08 | +0.58% | +6.44 | 2/6 |

[Trials](documents-repeat.csv) against 5525e09

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documents | 550.66 | 526.51 | 1,394.69 | 1,458.67 | -4.39% | -15.85 | 15/24 |

[Trials](sources-repeat.csv) against 212c2e4

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Sources | 2,004.44 | 1,998.19 | 255.43 | 256.23 | -0.31% | -40.74 | 8/12 |

## Additional controls

[Groups](groups.csv) use two pairs, [Silesia](silesia.csv) and [snapshots](versions.csv) use six pairs each. Each pair includes both creation and extraction. Small differences can come from timing variation. A check marks the quicker observed median.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Applications | before | 1,057 | 413,587,410 | 1,256.10 | 1,222.83 | 140.69 | 1,713.14 | ✅ 896.60 | 62.78 |
| Applications | after | 1,057 | 413,587,410 | 1,251.32 | ✅ 1,227.51 | 139.77 | 1,908.68 | 804.75 | 62.75 |
| Archives | before | 87 | 1,025,825,346 | 1,991.32 | 1,028.46 | 160.47 | 1,033.91 | 1,980.83 | 76.46 |
| Archives | after | 87 | 1,025,825,346 | 1,972.49 | ✅ 1,038.28 | 158.86 | 876.74 | ✅ 2,335.93 | 76.60 |
| Documents | before | 812 | 402,396,357 | 633.33 | ✅ 1,212.64 | 177.83 | 754.70 | ✅ 1,017.62 | 75.36 |
| Documents | after | 812 | 402,396,357 | 634.93 | 1,209.57 | 172.92 | 933.12 | 823.05 | 75.42 |
| Media | before | 287 | 3,181,141,794 | 2,124.84 | 1,445.76 | 170.55 | 1,505.00 | 2,041.19 | 66.35 |
| Media | after | 287 | 3,181,141,794 | 1,790.32 | ✅ 1,715.90 | 175.25 | 1,254.57 | ✅ 2,448.65 | 66.40 |
| Packages | before | 115 | 627,278,016 | 563.15 | 1,345.07 | 159.58 | 660.40 | 1,146.99 | 77.08 |
| Packages | after | 115 | 627,278,016 | 560.37 | ✅ 1,351.73 | 158.57 | 658.38 | ✅ 1,150.50 | 77.07 |
| Sources | before | 2,403 | 48,920,867 | 425.18 | ✅ 1,204.21 | 85.19 | 2,271.80 | 225.37 | 38.38 |
| Sources | after | 2,403 | 48,920,867 | 454.81 | 1,125.75 | 84.69 | 2,074.73 | ✅ 246.78 | 38.68 |
| Tables | before | 513 | 449,803,843 | 1,305.50 | 1,176.56 | 142.61 | 667.94 | 2,299.62 | 55.97 |
| Tables | after | 513 | 449,803,843 | 1,291.67 | ✅ 1,189.16 | 141.97 | 643.63 | ✅ 2,386.46 | 55.93 |
| silesia | before | 12 | 62,961,387 | 104.31 | 1,937.66 | 80.70 | 69.58 | ✅ 2,904.92 | 47.29 |
| silesia | after | 12 | 62,961,387 | 101.87 | ✅ 1,984.16 | 80.62 | 70.53 | 2,865.59 | 45.39 |
| versions | before | 4 | 10,734,354 | 23.74 | ✅ 1,564.35 | 63.56 | 21.79 | ✅ 1,703.91 | 25.98 |
| versions | after | 4 | 10,734,354 | 24.12 | 1,539.54 | 63.52 | 22.00 | 1,687.62 | 26.04 |

## Restore immediately after creation

The two-pair group trial above showed a possible slowdown on documents. We ran eight further pairs on each of these two inputs. The tables here show only these follow-ups. The next table pools all ten create-and-restore pairs per category, keeping the fixed-archive sessions separate.

[Documents trials](new-documents.csv)

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documents | before | 812 | 402,396,357 | 689.56 | 1,113.76 | 177.04 | 627.82 | ✅ 1,223.28 | 75.25 |
| Documents | after | 812 | 402,396,357 | 686.42 | ✅ 1,118.84 | 174.93 | 710.00 | 1,081.69 | 75.38 |

[Sources trials](new-sources.csv)

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Sources | before | 2,403 | 48,920,867 | 453.92 | 1,127.95 | 84.40 | 2,243.32 | 228.23 | 38.37 |
| Sources | after | 2,403 | 48,920,867 | 448.33 | ✅ 1,142.02 | 84.69 | 2,235.64 | ✅ 229.02 | 38.61 |

| Input | Before ms | After ms | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: |
| Documents | 627.82 | 799.56 | +27.36% | +73.43 | 5/10 |
| Sources | 2,243.32 | 2,207.63 | -1.59% | -11.88 | 5/10 |

## Duplicate-file trial

[Three builds restoring documents immediately after creation](duplicate-trial.csv). The CSV labels here are original for 5525e09, before for the retained reader and after for the discarded duplicate-file trial. All three used 402,396,357 bytes. Each had a warmup and nine measured rounds.

| Reader | Create ms | Extract ms | Extract MiB/s | Extract peak MiB |
| --- | ---: | ---: | ---: | ---: |
| 5525e09 | 589.15 | 550.21 | 1,395.83 | 75.30 |
| Retained | 580.51 | 534.27 | 1,437.48 | 75.38 |
| Discarded | 583.27 | 556.69 | 1,379.59 | 75.42 |

Pooling the ten document pairs above with these nine additional pairs, the retained reader won 10 of 19. Its median time was 771.35 ms, against 627.00 ms for 5525e09 (+23.02%). The median within-pair time change was −6.41 ms. This is an unresolved slowdown by the first measure.

## Equal-size match experiment

[Paired trials](matches.csv). Both archives use the same reader. The before column is the usual writer output. The after column uses equal-size references to reduce the maximum depth of the copy chain.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Synthetic revisions | 33.27 | 32.86 | 2,885.46 | 2,921.35 | -1.23% | -0.48 | 10/12 |
