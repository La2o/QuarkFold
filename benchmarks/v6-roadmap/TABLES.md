# QFold v6 roadmap measurements

[Method and limitations](README.md). ✅ marks the smallest archive or a median at least 1% below the runner-up.

## Existing Small archives

All three QFold rows restore the same file. Four measured passes per reader.

| Input | Method | Bytes | Restore ms | Peak restore MiB |
|---|---|---:|---:|---:|
| Canterbury | Old 256 MiB | ✅ 416,848 | 62.37 | 54.09 |
|  | New 256 MiB | ✅ 416,848 | 49.21 | 90.48 |
|  | New 64 MiB | ✅ 416,848 | 62.20 | 54.02 |
|  | 7-Zip level 9 | 483,668 | ✅ 25.29 | ✅ 10.41 |
| Calgary | Old 256 MiB | ✅ 758,125 | 114.90 | 56.05 |
|  | New 256 MiB | ✅ 758,125 | 75.65 | 138.25 |
|  | New 64 MiB | ✅ 758,125 | 111.66 | 56.05 |
|  | 7-Zip level 9 | 853,151 | ✅ 34.32 | ✅ 11.22 |
| Large Corpus | Old 256 MiB | ✅ 2,327,179 | 254.45 | 63.78 |
|  | New 256 MiB | ✅ 2,327,179 | 204.26 | 82.57 |
|  | New 64 MiB | ✅ 2,327,179 | 422.80 | 26.54 |
|  | 7-Zip level 9 | 2,556,415 | ✅ 60.98 | ✅ 20.39 |
| Silesia | Old 256 MiB | ✅ 46,085,463 | 2,252.31 | 73.29 |
|  | New 256 MiB | ✅ 46,085,463 | 1,271.42 | 199.22 |
|  | New 64 MiB | ✅ 46,085,463 | 4,623.92 | ✅ 28.92 |
|  | 7-Zip level 9 | 48,688,206 | ✅ 1,102.85 | 255.87 |

## Held-out files

Three measured passes per method. The QFold worker target is 256 MiB.

| Input | Method | Bytes | Create ms | Restore ms | Peak restore MiB |
|---|---|---:|---:|---:|---:|
| NEWS.txt | Small | ✅ 346,220 | 446.78 | 100.65 | 23.34 |
|  | 7-Zip level 9 | 425,555 | 168.03 | ✅ 19.28 | ✅ 9.36 |
|  | RAR level 5 | 449,818 | ✅ 67.94 | 38.40 | 24.76 |
| pip-25.0.1-py3-none-any.whl | Small | 1,805,334 | 467.95 | 49.25 | 10.68 |
|  | 7-Zip level 9 | 1,800,478 | 86.42 | ✅ 26.71 | 10.74 |
|  | RAR level 5 | ✅ 1,794,397 | ✅ 61.83 | 38.77 | 22.54 |
| python312.dll | Small | 1,829,856 | 1,558.15 | ✅ 48.28 | 20.75 |
|  | 7-Zip level 9 | ✅ 1,718,863 | 415.04 | 51.01 | ✅ 16.95 |
|  | RAR level 5 | 1,962,708 | ✅ 123.93 | 50.65 | 30.65 |
| sqlite3.c | Small | ✅ 1,506,778 | 1,338.89 | 195.58 | 63.73 |
|  | 7-Zip level 9 | 1,654,721 | 1,060.63 | ✅ 46.18 | ✅ 17.53 |
|  | RAR level 5 | 1,783,649 | ✅ 165.44 | 46.73 | 32.72 |

## Small encoder regression checks

Four measured passes per method. Each reader restores its own writer’s output.

| Input | Method | Bytes | Create ms | Restore ms | Peak restore MiB |
|---|---|---:|---:|---:|---:|
| telemetry | Old Small | 604,398 | ✅ 1,563.21 | 30.20 | 18.23 |
|  | Adaptive Small | ✅ 524,145 | 1,587.06 | ✅ 17.18 | ✅ 12.63 |
| E.coli | Old Small | 1,191,408 | 1,605.02 | 132.20 | 43.06 |
|  | Adaptive Small | ✅ 1,159,874 | ✅ 1,568.95 | ✅ 9.44 | ✅ 11.03 |
| canterbury | Old Small | 416,848 | ✅ 493.13 | 47.10 | 90.43 |
|  | Adaptive Small | 416,848 | 501.31 | 47.29 | 90.67 |
| fill.bin | Old Small | 10,930 | 1,685.92 | 28.51 | ✅ 71.83 |
|  | Adaptive Small | 10,930 | ✅ 492.14 | ✅ 28.07 | 74.25 |

## Balanced on synthetic sparse files

Two passes per writer in reversed order. Checks require a lead of at least 1% in both passes. Every archive passed integrity testing. The updated writer’s first 1 and 50 GiB outputs were also restored and compared byte for byte. No full 200 GiB restore was timed.

| GiB | Method | Bytes | Create s | GiB/s | Peak create MiB | Test s | Peak test MiB |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | Previous | 40,110 | 0.221 | 4.53 | 61.9 | 0.015 | 29.8 |
| 1 | Updated | 40,110 | ✅ 0.111 | 9.00 | 61.9 | 0.015 | 29.8 |
| 50 | Previous | 1,997,924 | 7.982 | 6.26 | 62.6 | 0.363 | 30.2 |
| 50 | Updated | 1,997,924 | 6.230 | 8.03 | 62.6 | 0.361 | 30.2 |
| 200 | Previous | 7,991,673 | 31.415 | 6.37 | 63.7 | 1.401 | 30.9 |
| 200 | Updated | 7,991,673 | 31.306 | 6.39 | 63.6 | 1.405 | 30.8 |
