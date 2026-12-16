# Full Silesia files · Windows follow-up

[Raw trials](silesia.csv) · [Earlier single-frame results](https://github.com/La2o/QuarkFold/tree/5bbfba9/benchmarks/v7-small)

Each of the 12 files was compressed separately. V6 and 7z store file metadata and restore into a new directory. The two v7 lab modes store only file contents and restore to an explicit filename. V7 Small uses the same 4 MiB boundaries as v6 Small in these trials. ✅ marks the minimum, with ties.

| Method | Faster than 7-Zip | Total archive bytes | Sum of restore medians, ms | Creation, s | Highest pack MiB | Highest median restore MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| v6 Small | 4/12 | 46,086,615 | 4,069.2 | 23.38 | 157.63 | 26.35 |
| v6 +25% | 10/12 | 51,547,334 | 1,173.5 | 36.31 | 159.50 | 26.33 |
| v7 pack | 12/12 | 64,841,067 | 401.2 | 1.05 | 8.09 | 5.85 |
| v7 Small | 4/12 | 46,011,672 | 4,098.2 | 253.71 | 89.22 | 26.50 |
| 7-Zip | — | 48,758,631 | 1,169.8 | 23.23 | 517.51 | 57.16 |

## Archive bytes

| Input | v6 Small | v6 +25% | v7 pack | v7 Small | 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 2,460,072 | 2,970,169 | 3,829,982 | ✅ 2,459,976 | 2,831,111 |
| mozilla | 13,867,611 | 15,512,488 | 19,017,729 | 13,859,893 | ✅ 13,344,686 |
| mr | 2,391,975 | 2,543,480 | 2,569,609 | ✅ 2,391,884 | 2,748,257 |
| nci | 1,750,656 | 1,839,382 | 2,955,393 | ✅ 1,714,929 | 1,741,410 |
| ooffice | 2,125,746 | 2,624,885 | 2,822,982 | ✅ 2,125,663 | 2,425,568 |
| osdb | 2,480,760 | 2,902,786 | 3,605,954 | ✅ 2,480,668 | 2,851,796 |
| reymont | 1,097,161 | 1,187,775 | 2,003,460 | ✅ 1,097,075 | 1,318,394 |
| samba | 3,907,755 | 4,092,921 | 5,331,319 | 3,881,080 | ✅ 3,759,770 |
| sao | 4,441,917 | 5,010,346 | 5,577,378 | 4,441,835 | ✅ 4,413,926 |
| webster | 7,397,517 | 8,672,620 | 12,641,044 | ✅ 7,397,355 | 8,388,839 |
| x-ray | 3,734,984 | 3,734,984 | 3,791,857 | ✅ 3,734,890 | 4,479,871 |
| xml | 430,461 | 455,498 | 694,360 | ✅ 426,424 | 455,003 |

## Median restore time in ms

| Input | v6 Small | v6 +25% | v7 pack | v7 Small | 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 579.86 | ✅ 16.70 | 21.19 | 599.01 | 59.48 |
| mozilla | 330.74 | ✅ 61.35 | 78.23 | 311.72 | 318.85 |
| mr | 194.04 | 65.91 | ✅ 45.76 | 197.63 | 73.42 |
| nci | 67.72 | ✅ 23.43 | 38.93 | 48.75 | 69.07 |
| ooffice | 55.29 | ✅ 15.37 | 16.26 | 57.93 | 63.18 |
| osdb | 455.91 | 64.89 | ✅ 19.01 | 471.78 | 66.06 |
| reymont | 228.06 | 154.56 | ✅ 15.06 | 231.72 | 35.45 |
| samba | 220.77 | ✅ 23.09 | 32.22 | 204.22 | 91.97 |
| sao | 85.51 | ✅ 15.39 | 16.42 | 89.01 | 88.40 |
| webster | 1679.85 | 645.69 | ✅ 66.07 | 1761.31 | 168.82 |
| x-ray | 77.07 | 77.16 | ✅ 40.34 | 81.15 | 113.37 |
| xml | 94.41 | ✅ 9.97 | 11.69 | 43.97 | 21.76 |

## Creation peak MiB

| Input | v6 Small | v6 +25% | v7 pack | v7 Small | 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 106.91 | 125.37 | ✅ 7.31 | 68.87 | 133.39 |
| mozilla | 143.18 | 137.27 | ✅ 8.00 | 89.22 | 517.51 |
| mr | 104.04 | 129.85 | ✅ 8.09 | 66.44 | 131.48 |
| nci | 152.69 | 152.59 | ✅ 7.10 | 68.64 | 365.85 |
| ooffice | 80.27 | 91.07 | ✅ 7.87 | 72.31 | 82.66 |
| osdb | 106.61 | 122.22 | ✅ 7.17 | 64.72 | 132.43 |
| reymont | 71.38 | 90.52 | ✅ 7.30 | 70.38 | 86.78 |
| samba | 143.17 | 143.53 | ✅ 7.56 | 64.84 | 263.32 |
| sao | 84.77 | 88.04 | ✅ 7.35 | 68.91 | 92.12 |
| webster | 157.63 | 159.50 | ✅ 7.13 | 67.92 | 433.72 |
| x-ray | 114.03 | 122.27 | ✅ 8.09 | 73.16 | 118.65 |
| xml | 55.75 | 70.66 | ✅ 7.09 | 62.60 | 75.75 |

## Median restore peak MiB

| Input | v6 Small | v6 +25% | v7 pack | v7 Small | 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 26.35 | 10.46 | ✅ 5.27 | 26.27 | 18.03 |
| mozilla | 16.37 | 12.41 | ✅ 5.54 | 16.34 | 57.16 |
| mr | 26.31 | 14.30 | ✅ 5.72 | 26.13 | 17.85 |
| nci | 13.52 | 9.55 | ✅ 4.84 | 12.64 | 40.29 |
| ooffice | 14.77 | 11.17 | ✅ 5.33 | 15.23 | 14.21 |
| osdb | 26.35 | 14.46 | ✅ 5.27 | 26.31 | 17.95 |
| reymont | 25.95 | 25.94 | ✅ 5.17 | 25.52 | 14.63 |
| samba | 25.97 | 11.61 | ✅ 5.28 | 25.69 | 28.95 |
| sao | 15.73 | 12.14 | ✅ 5.85 | 17.14 | 15.23 |
| webster | 26.12 | 26.33 | ✅ 5.23 | 26.50 | 47.86 |
| x-ray | 15.10 | 15.07 | ✅ 5.63 | 15.82 | 16.40 |
| xml | 18.71 | 9.64 | ✅ 5.28 | 13.68 | 12.87 |

## Creation time in ms

| Input | v6 Small | v6 +25% | v7 pack | v7 Small | 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: |
| dickens | 1321.05 | 2012.88 | ✅ 125.36 | 13598.00 | 1772.71 |
| mozilla | 4091.67 | 6147.01 | ✅ 219.27 | 56957.03 | 4997.62 |
| mr | 1339.92 | 1698.64 | ✅ 94.06 | 12947.99 | 753.80 |
| nci | 3072.63 | 5716.88 | ✅ 83.64 | 47487.27 | 3399.36 |
| ooffice | 1799.71 | 2230.41 | ✅ 53.70 | 7824.07 | 475.52 |
| osdb | 1000.80 | 1563.68 | ✅ 40.62 | 10455.02 | 807.25 |
| reymont | 1241.93 | 2049.24 | ✅ 33.35 | 8683.04 | 865.21 |
| samba | 1626.73 | 2803.28 | ✅ 75.38 | 21886.70 | 1481.66 |
| sao | 1530.63 | 1935.49 | ✅ 41.55 | 7633.89 | 429.92 |
| webster | 4321.87 | 7027.03 | ✅ 176.36 | 50641.46 | 7364.51 |
| x-ray | 1284.37 | 1643.27 | ✅ 85.11 | 10002.42 | 501.29 |
| xml | 752.37 | 1477.19 | ✅ 19.74 | 5596.93 | 377.21 |

## Small payloads in bytes

| Input | v6 Small | v7 Small |
| --- | ---: | ---: |
| dickens | ✅ 2,459,880 | ✅ 2,459,880 |
| mozilla | 13,867,199 | ✅ 13,859,667 |
| mr | ✅ 2,391,788 | ✅ 2,391,788 |
| nci | 1,750,356 | ✅ 1,714,768 |
| ooffice | ✅ 2,125,580 | ✅ 2,125,580 |
| osdb | ✅ 2,480,572 | ✅ 2,480,572 |
| reymont | ✅ 1,096,992 | ✅ 1,096,992 |
| samba | 3,907,500 | ✅ 3,880,945 |
| sao | ✅ 4,441,752 | ✅ 4,441,752 |
| webster | ✅ 7,397,168 | ✅ 7,397,168 |
| x-ray | ✅ 3,734,794 | ✅ 3,734,794 |
| xml | 430,299 | ✅ 426,341 |
| Total | 46,083,880 | ✅ 46,010,247 |

## What the totals show

V7 Small reduced payload by 73,633 bytes (0.16%) across the 12 files. Four payloads shrank and eight tied. The sum of its restore medians increased by 0.7% relative to v6 Small. Standard v7 pack beat 7-Zip on restore time for every file, at the cost of 40.7% more space than v6 Small. No mode in this trial achieved both targets.

The +25% option took less time than 7-Zip for ten inputs, but took 645.69 ms to restore webster against 168.82 ms for 7-Zip. That one difference nearly canceled the other gains in the summed times.

## Method

Windows x64 on a Ryzen 7 9800X3D. The source folder contained 211,938,580 bytes. We verified each of 300 measured extractions, 60 warmups and 60 creation checks byte for byte. Every run used a fresh process. Results include launch and writes with warm caches. One warmup per method preceded five measured rotations. V6 and 7-Zip requested eight threads for creation and one for extraction. V7 runs serially. The 7-Zip control was standalone 26.06, solid 7z level 9. Creation ran once in fixed order. Treat creation figures as indicative. Some light background activity and local build checks overlapped setup of the first file. The +25% mode allows up to 25% more payload per frame. The v7 modes are separate from the stable app.

## Reproduce

Build the v7 lab as described in the [single-frame comparison](README.md#reproduce-on-windows) and the release CLI with `cargo build --release --locked -p quarkfold`. Obtain all twelve uncompressed [Silesia files](../../BENCHMARKS.md#public-data). The runner checks the corpus identity and compares every v7 Small frame with v6 Small for original length, CRC and packed size.

```powershell
python -B benchmarks/v7-small/whole_trial.py --cli target/release/quarkfold.exe --lab target/release/examples/v7_research.exe --seven artifacts/x64/7za.exe --silesia artifacts/silesia --work artifacts/whole --csv artifacts/whole.csv
```

In [silesia.csv](silesia.csv), use only read rounds 1 through 5 for extraction medians. The pack rows give size, creation time and creation peak. This follow-up used the local 0.9.0 CLI from commit `5bbfba9` with SHA-256 `0737b66271d259736ffd8f0a03b2a1da70802ceb1745fdab3c68a54be6789ae4` and the same lab binary as the earlier comparison. The original per-file CSVs were combined into one table.

## Separate memory check on Parquet

On the [NYC taxi Parquet file](../workloads-080/README.md), limiting worker memory reduced creation time as well as peak working set in both local runs. This setting changes how many workers the writer uses. It is a soft target. Results here apply to one input on one computer.

| Balanced setting | Peak MiB | Repeat MiB | Create ms | Repeat ms | Archive bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 8 threads, automatic | 106.57 | 106.52 | 35.01 | 35.07 | 49,808,029 |
| 8 threads, 64 MiB | ✅ 56.74 | ✅ 56.45 | ✅ 30.40 | ✅ 30.79 | ✅ 49,808,021 |
| 4 threads, automatic | 63.40 | 63.29 | 31.55 | 31.36 | ✅ 49,808,021 |

Each [first run](parquet.csv) and [repeat](parquet-repeat.csv) included one warmup per setting, followed by all six orders and a byte comparison after every extraction. The repeat reversed the sequence of orders. Create with `--preset balanced --threads 8`, add `--memory-mib 64` for the limited run, or use `--threads 4` for the four-thread control. Use the same settings to extract. The production defaults are unchanged.
