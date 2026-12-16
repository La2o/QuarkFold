# Recovery with overlapping writes and SHA-256

[Method](../../QFOLD-V7.md#overlapping-output-writes-and-sha-256) · [Final](bounded.csv) · [Initial pipeline](pipeline.csv)

✅ marks the lowest median time and peak working set per row. Rereads count logical bytes read from the staging file. Both candidates and the baseline also read 4,210,688 extra base payload bytes and 255 header bytes for the 36 MiB move (large-update.bin). A dash means no patch was used.

## Pipeline with a shorter dictionary window

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 10.84 | 10.14 | ✅ 9.70 | 11.39 | ✅ 10.93 | 11.14 | 0 | 0 |
| crate quick-xml-0.42.0.tar | ✅ 8.35 | 8.45 | 8.42 | ✅ 6.99 | 7.00 | 7.01 | — | — |
| crate brotli-9.1.5.tar | 12.80 | 11.98 | ✅ 11.43 | 11.81 | 11.41 | ✅ 11.06 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 21.07 | 17.72 | ✅ 14.44 | ✅ 15.95 | 16.33 | 25.64 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | 8.36 | ✅ 8.17 | 8.41 | 8.31 | 8.01 | ✅ 6.98 | 0 | 0 |
| windows quarkfold.exe | 14.50 | 13.82 | ✅ 11.49 | ✅ 13.62 | 13.69 | 15.13 | 0 | 0 |
| windows quarkfold-desktop.exe | 20.75 | 18.66 | ✅ 14.10 | ✅ 16.96 | 18.45 | 24.00 | 0 | 0 |
| ubuntu quarkfold | 13.77 | 13.55 | ✅ 12.28 | 13.62 | ✅ 13.45 | 15.89 | 0 | 0 |
| ubuntu quarkfold-desktop | 24.89 | 23.16 | ✅ 16.78 | ✅ 21.35 | 21.39 | 32.40 | 0 | 0 |
| macos quarkfold | 13.43 | 13.61 | ✅ 11.09 | ✅ 12.84 | 13.00 | 13.82 | 0 | 0 |
| macos quarkfold-desktop | 19.20 | 17.45 | ✅ 13.79 | ✅ 16.66 | 16.87 | 22.10 | 0 | 0 |
| synthetic large-update.bin | 35.98 | 30.25 | ✅ 23.11 | 31.09 | 30.53 | ✅ 23.46 | 0 | 0 |
| synthetic seek-update.bin | 124.97 | 118.75 | ✅ 44.48 | 36.80 | 36.34 | ✅ 32.42 | 88,064,207 | 88,064,207 |
| synthetic group-update.bin | 68.97 | 61.94 | ✅ 32.93 | 27.94 | 28.75 | ✅ 23.45 | 50,424,436 | 50,424,436 |

## First run with an independent output checksum worker

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 12.26 | 11.79 | ✅ 11.16 | 11.39 | 11.87 | ✅ 11.15 | 0 | 0 |
| crate quick-xml-0.42.0.tar | ✅ 8.37 | 8.54 | 8.66 | ✅ 6.99 | 7.02 | 7.01 | — | — |
| crate brotli-9.1.5.tar | 10.95 | 11.11 | ✅ 9.73 | 11.81 | 11.97 | ✅ 11.05 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 22.16 | 18.35 | ✅ 15.55 | ✅ 15.79 | 16.38 | 25.67 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | 8.34 | ✅ 8.23 | 8.46 | 8.30 | 8.32 | ✅ 6.98 | 0 | 0 |
| windows quarkfold.exe | 14.67 | 14.66 | ✅ 11.64 | ✅ 13.65 | 14.20 | 15.14 | 0 | 0 |
| windows quarkfold-desktop.exe | 20.12 | 18.87 | ✅ 14.10 | ✅ 16.97 | 18.08 | 24.06 | 0 | 0 |
| ubuntu quarkfold | 13.69 | 12.78 | ✅ 11.25 | ✅ 13.63 | 14.18 | 15.89 | 0 | 0 |
| ubuntu quarkfold-desktop | 24.58 | 22.90 | ✅ 16.60 | ✅ 21.36 | 22.06 | 32.43 | 0 | 0 |
| macos quarkfold | 12.84 | 12.24 | ✅ 10.56 | ✅ 12.83 | 13.34 | 13.84 | 0 | 0 |
| macos quarkfold-desktop | 18.29 | 16.53 | ✅ 12.62 | ✅ 16.04 | 17.23 | 22.09 | 0 | 0 |
| synthetic large-update.bin | 36.41 | 30.30 | ✅ 23.63 | 31.10 | 30.70 | ✅ 23.45 | 0 | 0 |
| synthetic seek-update.bin | 125.38 | 117.33 | ✅ 43.78 | 36.80 | 36.47 | ✅ 32.44 | 88,064,207 | 88,064,207 |
| synthetic group-update.bin | 70.01 | 63.54 | ✅ 33.56 | 27.93 | 28.26 | ✅ 23.45 | 50,424,436 | 50,424,436 |
