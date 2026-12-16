# One logical CPU, separate follow-up

[Method](README.md) · [Decoder](pinned-entropy.csv) · [First](pinned-1.csv) · [Second](pinned-2.csv) · [Third](pinned-3.csv)

The Windows runner and its children used logical CPU 12. The three runs used the same initial order and rotated the readers within each run. Each group sums per-file medians. The pooled rows use 24 samples per file. Peak memory is the largest per-file median peak working set. Wins count strictly faster rounds, summing matching round numbers across files.

## All 12 files

| Run | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs Adaptive | Local wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | ✅ 1,170.38 | 1,190.74 | 1,177.59 | 1,201.97 | 4/8 | 6/8 | 7/8 |
| Second | 1,185.81 | 1,192.30 | ✅ 1,184.70 | 1,235.50 | 4/8 | 5/8 | 6/8 |
| Third | 1,302.79 | 1,339.14 | 1,346.03 | ✅ 1,271.36 | 6/8 | 6/8 | 1/8 |
| Pooled | 1,171.59 | 1,180.07 | ✅ 1,170.63 | 1,197.10 | 14/24 | 17/24 | 14/24 |

## OSDB

| Run | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs Adaptive | Local wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | 104.83 | 103.84 | 101.44 | ✅ 66.85 | 8/8 | 8/8 | 0/8 |
| Second | 104.69 | 103.83 | 101.01 | ✅ 66.71 | 8/8 | 8/8 | 0/8 |
| Third | 135.89 | 135.62 | 131.90 | ✅ 80.28 | 4/8 | 6/8 | 0/8 |
| Pooled | 105.23 | 104.12 | 101.45 | ✅ 66.96 | 20/24 | 22/24 | 0/24 |

## Three text files

| Run | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs Adaptive | Local wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | 451.12 | 472.69 | 461.57 | ✅ 278.78 | 3/8 | 6/8 | 1/8 |
| Second | 449.19 | 454.30 | 448.02 | ✅ 278.12 | 3/8 | 7/8 | 0/8 |
| Third | 516.24 | 553.07 | 559.11 | ✅ 298.79 | 3/8 | 5/8 | 0/8 |
| Pooled | 449.02 | 458.66 | 451.81 | ✅ 271.80 | 9/24 | 18/24 | 1/24 |

## Pooled Silesia by file

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 45,395,111 | 1,171.59 | 172.52 | 26.65 |
| Adaptive | ✅ 45,395,111 | 1,180.07 | 171.28 | 26.68 |
| Local | ✅ 45,395,111 | 1,170.63 | ✅ 172.66 | 27.51 |
| 7-Zip | 48,758,631 | 1,197.10 | 168.84 | 57.40 |

| Input | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 99.99 | 103.12 | 102.27 | ✅ 60.96 | 6/24 | 0/24 |
| mozilla | ✅ 303.06 | 303.40 | 303.09 | 325.50 | 11/24 | 24/24 |
| mr | ✅ 25.26 | 25.28 | 25.43 | 75.70 | 10/24 | 24/24 |
| nci | 44.64 | ✅ 44.28 | 44.36 | 70.58 | 12/24 | 24/24 |
| ooffice | 57.92 | ✅ 57.81 | 58.04 | 64.64 | 7/24 | 24/24 |
| osdb | 105.23 | 104.12 | 101.45 | ✅ 66.96 | 20/24 | 0/24 |
| reymont | 53.90 | 55.25 | 54.15 | ✅ 36.78 | 9/24 | 0/24 |
| samba | 111.71 | 111.44 | 111.18 | ✅ 93.58 | 13/24 | 0/24 |
| sao | 15.20 | ✅ 15.19 | 15.37 | 89.19 | 4/24 | 24/24 |
| webster | 295.14 | 300.29 | 295.40 | ✅ 174.06 | 9/24 | 1/24 |
| x-ray | ✅ 20.87 | 21.22 | 20.92 | 116.21 | 8/24 | 24/24 |
| xml | 38.69 | 38.66 | 38.98 | ✅ 22.95 | 11/24 | 1/24 |

## OSDB archive size and memory

| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Previous | ✅ 2,456,292 | 105.23 | 91.41 | 26.65 |
| Adaptive | ✅ 2,456,292 | 104.12 | 92.38 | 26.68 |
| Local | ✅ 2,456,292 | 101.45 | 94.81 | 27.51 |
| 7-Zip | 2,851,796 | 66.96 | ✅ 143.65 | 18.16 |

| Input | Previous ms | Adaptive ms | Local ms | 7-Zip ms | Local wins vs previous | Local wins vs 7-Zip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| osdb | 105.23 | 104.12 | 101.45 | ✅ 66.96 | 20/24 | 0/24 |

## Native decoder only

Each time sums the median of 12 calls per frame. This excludes inverse sorting, other codecs, process startup and disk I/O.

| Input | Frames | Previous ms | Adaptive ms | Local ms | Local vs previous | Local vs Adaptive |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 3 | 59.39 | 61.96 | 60.17 | +1.3% | -2.9% |
| osdb | 2 | 52.33 | 51.45 | 49.08 | -6.2% | -4.6% |
| reymont | 2 | 27.43 | 28.60 | 27.72 | +1.1% | -3.1% |
| webster | 10 | 176.41 | 184.11 | 178.53 | +1.2% | -3.0% |
| Total | 17 | 315.56 | 326.13 | 315.49 | -0.0% | -3.3% |
