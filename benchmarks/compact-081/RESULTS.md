# Compact extraction on existing v6 archives

[Method](README.md) · [First pass](first.csv) · [Repeat](repeat.csv) · [Final repeat](third.csv)

✅ marks the smallest archive, shortest median restore or lowest median peak. Changes compare medians to the reuse reader from 423ab49. Negative values indicate a reduction.

## All three passes · 72 measured restores per reader and corpus

| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| calgary | previous | ✅ 758,125 | 75.40 | 26.52 | +1.04% | -2.30 MiB |
| calgary | reuse | ✅ 758,125 | 74.63 | 28.82 | — | — |
| calgary | compact | ✅ 758,125 | 74.71 | 27.11 | +0.11% | -1.71 MiB |
| calgary | 7za | 853,151 | ✅ 35.02 | ✅ 11.30 | -53.07% | -17.52 MiB |
| canterbury | previous | ✅ 416,848 | 46.87 | 19.25 | -1.75% | -0.47 MiB |
| canterbury | reuse | ✅ 416,848 | 47.70 | 19.72 | — | — |
| canterbury | compact | ✅ 416,848 | 46.79 | 19.28 | -1.92% | -0.44 MiB |
| canterbury | 7za | 483,668 | ✅ 25.99 | ✅ 10.48 | -45.51% | -9.23 MiB |

## First pass

| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| calgary | previous | ✅ 758,125 | 75.03 | 26.41 | +1.27% | -2.41 MiB |
| calgary | reuse | ✅ 758,125 | 74.09 | 28.82 | — | — |
| calgary | compact | ✅ 758,125 | 74.22 | 27.07 | +0.18% | -1.75 MiB |
| calgary | 7za | 853,151 | ✅ 34.86 | ✅ 11.30 | -52.94% | -17.52 MiB |
| canterbury | previous | ✅ 416,848 | 46.20 | 19.31 | -3.32% | -0.47 MiB |
| canterbury | reuse | ✅ 416,848 | 47.79 | 19.79 | — | — |
| canterbury | compact | ✅ 416,848 | 46.56 | 19.26 | -2.57% | -0.53 MiB |
| canterbury | 7za | 483,668 | ✅ 26.41 | ✅ 10.49 | -44.74% | -9.30 MiB |

## Repeat

| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| calgary | previous | ✅ 758,125 | 76.63 | 26.61 | +0.39% | -2.17 MiB |
| calgary | reuse | ✅ 758,125 | 76.33 | 28.78 | — | — |
| calgary | compact | ✅ 758,125 | 78.05 | 27.11 | +2.26% | -1.66 MiB |
| calgary | 7za | 853,151 | ✅ 35.49 | ✅ 11.30 | -53.51% | -17.47 MiB |
| canterbury | previous | ✅ 416,848 | 51.24 | 19.27 | -0.05% | -0.37 MiB |
| canterbury | reuse | ✅ 416,848 | 51.27 | 19.64 | — | — |
| canterbury | compact | ✅ 416,848 | 50.39 | 19.27 | -1.72% | -0.37 MiB |
| canterbury | 7za | 483,668 | ✅ 28.57 | ✅ 10.48 | -44.27% | -9.15 MiB |

## Final repeat

| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| calgary | previous | ✅ 758,125 | 74.60 | 26.55 | +0.31% | -2.29 MiB |
| calgary | reuse | ✅ 758,125 | 74.37 | 28.84 | — | — |
| calgary | compact | ✅ 758,125 | 72.31 | 27.18 | -2.77% | -1.66 MiB |
| calgary | 7za | 853,151 | ✅ 34.38 | ✅ 11.30 | -53.77% | -17.54 MiB |
| canterbury | previous | ✅ 416,848 | 43.54 | 19.12 | +1.04% | -0.62 MiB |
| canterbury | reuse | ✅ 416,848 | 43.09 | 19.74 | — | — |
| canterbury | compact | ✅ 416,848 | 42.65 | 19.31 | -1.04% | -0.43 MiB |
| canterbury | 7za | 483,668 | ✅ 24.80 | ✅ 10.48 | -42.45% | -9.26 MiB |

## Discarded scheduling trial

Here compact refers to the [three-lane candidate](discarded.csv), which retained more memory on Calgary.

| Input | Reader | Archive bytes | Full restore ms | Peak MiB | Time vs reuse | Peak vs reuse |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| calgary | previous | ✅ 758,125 | 67.67 | 26.51 | +0.76% | -2.22 MiB |
| calgary | reuse | ✅ 758,125 | 67.16 | 28.73 | — | — |
| calgary | compact | ✅ 758,125 | 66.14 | 31.29 | -1.52% | +2.56 MiB |
| calgary | 7za | 853,151 | ✅ 33.64 | ✅ 11.30 | -49.91% | -17.43 MiB |
| canterbury | previous | ✅ 416,848 | 44.84 | 19.22 | +3.37% | -0.56 MiB |
| canterbury | reuse | ✅ 416,848 | 43.38 | 19.78 | — | — |
| canterbury | compact | ✅ 416,848 | 45.82 | 19.80 | +5.61% | +0.02 MiB |
| canterbury | 7za | 483,668 | ✅ 25.50 | ✅ 10.48 | -41.21% | -9.29 MiB |
