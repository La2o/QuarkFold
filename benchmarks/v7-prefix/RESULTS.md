# Recovery after scattered output writes

[Method](../../QFOLD-V7.md#hashing-completed-output-ranges) · [First run](first.csv) · [Repeat](repeat.csv)

✅ marks the shortest median time and lowest median peak working set per row. A dash means no patch was used. Rereads count logical output bytes checked from the staging file.

## Repeat with an additional grouped reorder

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 12.30 | 12.38 | ✅ 10.56 | 10.42 | ✅ 10.40 | 11.11 | 0 | 0 |
| crate quick-xml-0.42.0.tar | ✅ 9.19 | 9.41 | 9.27 | ✅ 6.98 | 6.98 | ✅ 6.98 | — | — |
| crate brotli-9.1.5.tar | 12.97 | 13.50 | ✅ 11.38 | ✅ 10.98 | 11.07 | 11.02 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 25.45 | 25.47 | ✅ 16.47 | ✅ 14.32 | 14.55 | 25.64 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | ✅ 8.71 | 8.98 | 9.25 | 8.33 | 8.32 | ✅ 6.96 | 0 | 0 |
| windows quarkfold.exe | 16.10 | 16.12 | ✅ 11.51 | 12.70 | ✅ 12.26 | 15.13 | 0 | 0 |
| windows quarkfold-desktop.exe | 23.00 | 23.07 | ✅ 14.24 | 16.64 | ✅ 15.98 | 23.98 | 0 | 0 |
| ubuntu quarkfold | 15.18 | 15.13 | ✅ 11.08 | ✅ 12.22 | 12.39 | 15.89 | 0 | 0 |
| ubuntu quarkfold-desktop | 28.50 | 28.57 | ✅ 16.79 | 20.29 | ✅ 19.87 | 32.33 | 0 | 0 |
| macos quarkfold | 14.54 | 14.32 | ✅ 10.95 | ✅ 11.91 | 11.93 | 13.79 | 0 | 0 |
| macos quarkfold-desktop | 20.23 | 20.68 | ✅ 12.52 | ✅ 15.48 | 15.49 | 22.17 | 0 | 0 |
| synthetic large-update.bin | 43.99 | 44.82 | ✅ 24.14 | ✅ 31.07 | 31.08 | 39.47 | 33,552,694 | 33,552,694 |
| synthetic seek-update.bin | 129.66 | 128.58 | ✅ 49.02 | ✅ 42.81 | 42.82 | 53.44 | 92,247,429 | 88,064,207 |
| synthetic group-update.bin | 73.88 | 68.62 | ✅ 34.21 | ✅ 31.88 | 31.95 | 39.47 | 65,035,263 | 50,424,436 |

## First run during concurrent builds

| Input | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB | Full v6 MiB | Prior reread B | New reread B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 14.79 | 15.07 | ✅ 13.35 | 10.42 | ✅ 10.41 | 11.12 | 0 | 0 |
| crate quick-xml-0.42.0.tar | 11.27 | 11.65 | ✅ 11.19 | 6.98 | 6.99 | ✅ 6.98 | — | — |
| crate brotli-9.1.5.tar | 14.37 | 14.88 | ✅ 13.01 | ✅ 11.03 | 11.06 | 11.04 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 28.12 | 28.36 | ✅ 18.04 | 14.47 | ✅ 14.41 | 25.63 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | 12.79 | ✅ 11.65 | 12.19 | 8.30 | 8.32 | ✅ 6.96 | 0 | 0 |
| windows quarkfold.exe | 24.29 | 20.81 | ✅ 15.68 | 12.48 | ✅ 12.27 | 15.14 | 0 | 0 |
| windows quarkfold-desktop.exe | 69.57 | ✅ 30.18 | 48.30 | ✅ 15.93 | 15.96 | 21.83 | 0 | 0 |
| ubuntu quarkfold | 26.39 | 28.72 | ✅ 21.27 | 12.38 | ✅ 12.24 | 15.86 | 0 | 0 |
| ubuntu quarkfold-desktop | 35.26 | 34.72 | ✅ 20.18 | ✅ 20.27 | 20.29 | 32.34 | 0 | 0 |
| macos quarkfold | 18.99 | 19.11 | ✅ 14.83 | ✅ 11.89 | 11.92 | 13.80 | 0 | 0 |
| macos quarkfold-desktop | 26.35 | 26.22 | ✅ 16.75 | 15.73 | ✅ 15.67 | 22.09 | 0 | 0 |
| synthetic large-update.bin | 52.91 | 53.78 | ✅ 31.87 | ✅ 31.07 | 31.08 | 39.48 | 33,552,694 | 33,552,694 |
| synthetic seek-update.bin | 141.40 | 139.64 | ✅ 57.36 | ✅ 42.80 | 42.82 | 53.43 | 92,247,429 | 88,064,207 |
