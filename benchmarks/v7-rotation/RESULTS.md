# Recovery with ordered writes and short rotations

[Method](../../QFOLD-V7.md#reading-a-short-moved-tail-ahead) · [Final](final.csv) · [Larger buffers](pipeline.csv)

✅ marks the lowest median time and peak working set per row. Rereads count logical bytes read from the staging file. Both candidates also read 4,210,688 extra base payload bytes and 255 header bytes for the 36 MiB move (large-update.bin). A dash means no patch was used.

## Final with two 512 KiB ordered write buffers

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 12.14 | 10.89 | ✅ 9.63 | ✅ 10.39 | 11.38 | 11.14 | 0 | 0 |
| crate quick-xml-0.42.0.tar | 8.45 | ✅ 8.31 | 8.46 | 7.02 | 7.01 | ✅ 7.00 | — | — |
| crate brotli-9.1.5.tar | 11.49 | 10.52 | ✅ 9.54 | 11.11 | 11.83 | ✅ 11.05 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 22.88 | 19.95 | ✅ 14.04 | ✅ 14.55 | 15.94 | 25.65 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | 8.38 | ✅ 8.11 | 8.16 | 8.32 | 8.34 | ✅ 6.98 | 0 | 0 |
| windows quarkfold.exe | 16.32 | 14.10 | ✅ 11.81 | ✅ 12.27 | 13.64 | 15.13 | 0 | 0 |
| windows quarkfold-desktop.exe | 23.43 | 19.48 | ✅ 14.04 | ✅ 16.64 | 17.88 | 23.96 | 0 | 0 |
| ubuntu quarkfold | 15.67 | 12.95 | ✅ 11.67 | ✅ 12.58 | 13.64 | 15.90 | 0 | 0 |
| ubuntu quarkfold-desktop | 29.67 | 24.06 | ✅ 17.83 | ✅ 19.88 | 21.37 | 32.40 | 0 | 0 |
| macos quarkfold | 14.51 | 13.08 | ✅ 10.87 | ✅ 11.90 | 12.86 | 13.82 | 0 | 0 |
| macos quarkfold-desktop | 20.80 | 17.47 | ✅ 12.59 | ✅ 15.27 | 16.38 | 22.12 | 0 | 0 |
| synthetic large-update.bin | 44.67 | 35.43 | ✅ 22.82 | 27.07 | 31.15 | ✅ 23.46 | 33,552,694 | 0 |
| synthetic seek-update.bin | 125.40 | 126.23 | ✅ 43.16 | 36.82 | 36.82 | ✅ 32.42 | 88,064,207 | 88,064,207 |
| synthetic group-update.bin | 67.43 | 68.16 | ✅ 31.35 | 27.91 | 27.95 | ✅ 23.43 | 50,424,436 | 50,424,436 |

## First run with two 1 MiB ordered write buffers

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 11.59 | 10.95 | ✅ 9.63 | ✅ 10.40 | 12.34 | 11.14 | 0 | 0 |
| crate quick-xml-0.42.0.tar | 8.34 | 8.40 | ✅ 8.27 | 7.00 | 7.00 | ✅ 7.00 | — | — |
| crate brotli-9.1.5.tar | 11.59 | 11.31 | ✅ 9.78 | 11.09 | 12.15 | ✅ 11.06 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 23.73 | 21.20 | ✅ 14.86 | ✅ 14.55 | 16.35 | 25.66 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | ✅ 8.67 | 9.19 | 9.28 | 8.31 | 8.32 | ✅ 6.99 | 0 | 0 |
| windows quarkfold.exe | 16.86 | 14.57 | ✅ 12.35 | ✅ 12.49 | 14.23 | 15.18 | 0 | 0 |
| windows quarkfold-desktop.exe | 26.92 | 21.71 | ✅ 16.27 | ✅ 16.62 | 18.55 | 24.03 | 0 | 0 |
| ubuntu quarkfold | 48.87 | ✅ 44.34 | 47.64 | ✅ 12.18 | 14.39 | 12.64 | 0 | 0 |
| ubuntu quarkfold-desktop | 34.66 | 27.21 | ✅ 19.94 | ✅ 19.88 | 22.32 | 32.37 | 0 | 0 |
| macos quarkfold | 16.64 | 14.93 | ✅ 12.80 | ✅ 11.92 | 13.78 | 13.82 | 0 | 0 |
| macos quarkfold-desktop | 24.73 | 19.78 | ✅ 14.90 | ✅ 15.71 | 16.46 | 22.13 | 0 | 0 |
| synthetic large-update.bin | 47.36 | 37.67 | ✅ 24.69 | 27.07 | 31.13 | ✅ 23.46 | 33,552,694 | 0 |
| synthetic seek-update.bin | 129.81 | 130.99 | ✅ 44.87 | 36.81 | 36.82 | ✅ 32.45 | 88,064,207 | 88,064,207 |
| synthetic group-update.bin | 70.00 | 69.16 | ✅ 32.90 | 27.89 | 27.96 | ✅ 23.45 | 50,424,436 | 50,424,436 |
