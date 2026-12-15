# Measured results

[Method and limitations](README.md) · [Report generator](report.py)

✅ marks the lowest median in each comparison. Side-by-side tables mark ties at the displayed precision. Checks do not establish statistical significance. Times include process startup and file I/O. MiB columns report peak working set unless marked as targets.

## Small restores on the development PC

6 rotated runs per reader after warmup. The memory target applies to QFold. 7-Zip uses the same solid level 9 settings in each row. The two QFold readers use the exact same archive. [Raw data](small.csv)

| Input | Target MiB | 0.6 ms | 0.7 ms | 7z ms | 0.6 MiB | 0.7 MiB | 7z MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| canterbury | 64 | 60.02 | 49.02 | ✅ 24.69 | 56.86 | 58.66 | ✅ 10.42 |
| canterbury | auto | 49.05 | 49.06 | ✅ 25.16 | 90.48 | 74.48 | ✅ 10.42 |
| canterbury | 256 | 47.04 | 47.86 | ✅ 24.36 | 90.49 | 90.46 | ✅ 10.42 |
| calgary | 64 | 84.13 | 76.73 | ✅ 33.32 | 56.45 | 58.65 | ✅ 11.23 |
| calgary | auto | 76.32 | 74.51 | ✅ 32.95 | 106.46 | 74.67 | ✅ 11.23 |
| calgary | 256 | 72.63 | 74.73 | ✅ 32.52 | 138.27 | 137.21 | ✅ 11.23 |
| large | 64 | 196.71 | 196.50 | ✅ 60.80 | 50.65 | 50.58 | ✅ 20.40 |
| large | auto | 200.01 | 195.92 | ✅ 60.59 | 50.62 | 50.62 | ✅ 20.40 |
| large | 256 | 189.54 | 192.51 | ✅ 60.52 | 50.63 | 50.59 | ✅ 20.40 |
| office | 64 | 53.79 | ✅ 53.48 | 65.48 | 19.54 | 19.53 | ✅ 15.50 |
| office | auto | ✅ 52.76 | 53.62 | 65.84 | 19.55 | 19.54 | ✅ 15.50 |
| office | 256 | ✅ 54.92 | 56.94 | 65.45 | 19.54 | 19.54 | ✅ 15.50 |
| silesia | 64 | 2,681.55 | 2,701.99 | ✅ 1,119.66 | ✅ 57.37 | 57.39 | 255.88 |
| silesia | auto | 1,397.07 | 1,404.98 | ✅ 1,117.74 | 114.36 | ✅ 114.30 | 255.88 |
| silesia | 256 | 1,110.67 | ✅ 1,098.01 | 1,115.23 | ✅ 193.50 | 193.82 | 255.88 |

## Small restores on hosted Windows

3 rotated runs per reader after warmup. The memory target applies to QFold. 7-Zip uses the same solid level 9 settings in each row. The two QFold readers use the exact same archive. [Raw data](hosted.csv)

| Input | Target MiB | 0.6 ms | 0.7 ms | 7z ms | 0.6 MiB | 0.7 MiB | 7z MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| office | 64 | 69.73 | ✅ 67.99 | 105.90 | 19.34 | 19.32 | — |
| office | auto | 65.92 | ✅ 65.27 | 105.76 | 19.32 | 19.31 | — |
| office | 256 | ✅ 63.87 | 67.13 | 112.56 | 19.29 | 19.31 | — |
| silesia | 64 | 4,373.24 | 4,252.27 | ✅ 1,593.74 | 57.89 | 57.12 | — |
| silesia | auto | 3,227.77 | 3,333.27 | ✅ 1,634.57 | 114.00 | 114.01 | — |
| silesia | 256 | 3,474.25 | 3,571.19 | ✅ 1,671.87 | 193.32 | 193.36 | — |

Hosted 7z reported about 15 MiB for both inputs. Only the launched process was measured. The CSV retains the raw values, but the memory comparison is omitted.

## Repeat on the smaller corpora

Thirty alternating rounds on the same archives after one warmup per reader. The win count uses paired, unrounded times. It is descriptive and measures neither statistical significance nor the magnitude of the difference. [Raw data](repeat.csv)

| Input | Target MiB | 0.6 ms | 0.7 ms | 0.6 MiB | 0.7 MiB | 0.7 faster / 30 |
| --- | --- | --- | --- | --- | --- | --- |
| canterbury | 64 | 59.11 | ✅ 48.63 | ✅ 56.60 | 58.60 | 30 |
| canterbury | auto | ✅ 47.72 | 48.72 | 90.49 | ✅ 74.38 | 7 |
| canterbury | 256 | ✅ 48.36 | 48.96 | ✅ 90.47 | ✅ 90.47 | 13 |
| calgary | 64 | 85.49 | ✅ 77.37 | ✅ 56.43 | 58.68 | 30 |
| calgary | auto | 74.77 | ✅ 73.78 | 106.47 | ✅ 74.66 | 18 |
| calgary | 256 | ✅ 75.19 | 75.74 | 138.21 | ✅ 137.14 | 13 |

## Balanced restores

Automatic memory setting. Selected restores request only the largest file. [Raw data](balanced.csv)

| Input | Selection | 0.6 ms | 0.7 ms | 0.6 MiB | 0.7 MiB |
| --- | --- | --- | --- | --- | --- |
| canterbury | all | 10.42 | ✅ 9.94 | ✅ 9.69 | ✅ 9.69 |
| canterbury | largest | ✅ 7.74 | 7.84 | 6.18 | ✅ 6.16 |
| calgary | all | 12.61 | ✅ 12.54 | ✅ 10.57 | ✅ 10.57 |
| calgary | largest | ✅ 7.19 | 7.29 | 6.24 | ✅ 6.19 |
| large | all | 11.40 | ✅ 11.19 | ✅ 19.72 | 19.73 |
| large | largest | ✅ 10.10 | 10.16 | 8.21 | ✅ 8.20 |
| silesia | all | 75.10 | ✅ 74.52 | 52.50 | ✅ 52.48 |
| silesia | largest | ✅ 63.22 | 67.33 | ✅ 18.35 | 19.28 |
| noise | all | ✅ 56.18 | 56.86 | ✅ 53.79 | 53.84 |
| noise | largest | 67.59 | ✅ 66.49 | 32.09 | ✅ 32.07 |

## New archives

Each build creates and restores its own archive. Four alternating rounds after warmup. [Raw data](paired.csv)

| Input | Preset | Build | Bytes | Create ms | Restore ms | Create MiB | Restore MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| python-source | balanced | 0.6 | ✅ 278,048 | 13.42 | 31.80 | ✅ 15.37 | 7.52 |
| python-source | balanced | 0.7 | ✅ 278,048 | ✅ 13.11 | ✅ 31.62 | 15.44 | ✅ 7.51 |
| python-source | small | 0.6 | ✅ 213,286 | ✅ 286.40 | 52.92 | 22.81 | 119.31 |
| python-source | small | 0.7 | ✅ 213,286 | 286.46 | ✅ 51.97 | ✅ 22.76 | ✅ 71.36 |
| linear-rows | balanced | 0.6 | ✅ 1,218 | 11.72 | 9.10 | ✅ 31.23 | ✅ 10.32 |
| linear-rows | balanced | 0.7 | ✅ 1,218 | ✅ 11.59 | ✅ 8.84 | 31.29 | 10.36 |
| linear-rows | small | 0.6 | ✅ 322 | 15.83 | 11.04 | ✅ 25.26 | ✅ 8.81 |
| linear-rows | small | 0.7 | ✅ 322 | ✅ 15.37 | ✅ 10.77 | ✅ 25.26 | 8.82 |
| canterbury | balanced | 0.6 | ✅ 630,019 | ✅ 12.89 | ✅ 12.52 | 30.53 | 9.70 |
| canterbury | balanced | 0.7 | ✅ 630,019 | 13.07 | 12.96 | ✅ 30.38 | ✅ 9.68 |
| canterbury | small | 0.6 | ✅ 416,848 | ✅ 459.16 | ✅ 48.93 | ✅ 38.37 | 90.48 |
| canterbury | small | 0.7 | ✅ 416,848 | 474.88 | 52.72 | 38.39 | ✅ 74.91 |
| calgary | balanced | 0.6 | ✅ 1,045,720 | 14.95 | 15.36 | 31.84 | ✅ 10.56 |
| calgary | balanced | 0.7 | ✅ 1,045,720 | ✅ 14.67 | ✅ 14.94 | ✅ 31.81 | 10.57 |
| calgary | small | 0.6 | ✅ 758,125 | ✅ 520.74 | ✅ 78.25 | ✅ 40.64 | 106.40 |
| calgary | small | 0.7 | ✅ 758,125 | 524.43 | 81.28 | 40.86 | ✅ 74.69 |
| large | balanced | 0.6 | ✅ 2,888,853 | 21.92 | ✅ 14.01 | ✅ 30.79 | 19.72 |
| large | balanced | 0.7 | ✅ 2,888,853 | ✅ 21.65 | 14.09 | ✅ 30.79 | ✅ 19.68 |
| large | small | 0.6 | ✅ 2,295,645 | 1,808.30 | 192.63 | ✅ 99.99 | ✅ 50.62 |
| large | small | 0.7 | ✅ 2,295,645 | ✅ 1,745.88 | ✅ 191.82 | 102.64 | ✅ 50.62 |
| mixed | balanced | 0.6 | ✅ 67,115,386 | ✅ 96.24 | ✅ 100.72 | 118.50 | ✅ 69.05 |
| mixed | balanced | 0.7 | ✅ 67,115,386 | 99.67 | 104.48 | ✅ 118.34 | 69.09 |

## Split trial with the candidate reader

Twelve alternating rounds after warmup. Only the smaller complete archive passes the guard. The standard writer keeps the original layout. [Raw data](split.csv)

| Input | Layout | Bytes | Restore ms | Peak MiB | Kept |
| --- | --- | --- | --- | --- | --- |
| canterbury | whole | ✅ 416,848 | 49.64 | ✅ 74.39 | yes |
| canterbury | split | 434,609 | ✅ 40.53 | 74.47 |  |
| calgary | whole | ✅ 758,125 | 76.01 | 74.65 | yes |
| calgary | split | 776,105 | ✅ 62.10 | ✅ 74.22 |  |
| large | whole | ✅ 2,295,645 | 201.25 | ✅ 50.58 | yes |
| large | split | 2,324,703 | ✅ 117.52 | 82.76 |  |
| mixed | whole | 1,063,232 | 31.14 | 10.47 |  |
| mixed | split | ✅ 1,049,003 | ✅ 7.53 | ✅ 8.61 | yes |

## Other archivers

Three rotated rounds after warmup. QFold uses the candidate. See the method notes for thread counts and pipeline memory. [Raw data](formats.csv)

| Input | Format | Bytes | Create ms | Test ms | Restore ms | Create MiB | Restore MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| canterbury | qfold/small | ✅ 416,848 | 484.25 | 50.98 | 49.60 | 38.45 | 74.32 |
| canterbury | qfold/balanced | 630,019 | 12.66 | 9.88 | ✅ 9.64 | 30.60 | ✅ 9.66 |
| canterbury | qfold/fast | 694,875 | ✅ 10.07 | ✅ 9.30 | 9.72 | ✅ 12.05 | 9.90 |
| canterbury | 7za/9 | 483,668 | 280.97 | 24.69 | 25.88 | 45.93 | 10.42 |
| canterbury | 7za/5 | 485,804 | 265.15 | 22.10 | 27.15 | 45.93 | 10.42 |
| canterbury | rar/5 | 510,782 | 69.60 | 41.51 | 42.51 | 69.00 | 22.61 |
| canterbury | rar/3 | 514,484 | 60.24 | 41.31 | 41.69 | 47.90 | 22.59 |
| canterbury | zstd/3 | 632,120 | 23.79 | 9.89 | 16.85 | 17.92 | 15.99 |
| canterbury | xz/9e | 486,088 | 856.36 | 25.65 | 22.12 | 103.57 | 19.36 |
| calgary | qfold/small | ✅ 758,125 | 522.25 | 73.53 | 77.20 | 40.92 | 74.96 |
| calgary | qfold/balanced | 1,045,720 | 14.52 | 10.43 | ✅ 12.35 | 31.79 | ✅ 10.57 |
| calgary | qfold/fast | 1,184,751 | ✅ 11.00 | ✅ 9.68 | 12.49 | ✅ 13.23 | 10.88 |
| calgary | 7za/9 | 853,151 | 306.94 | 28.33 | 33.14 | 49.74 | 11.24 |
| calgary | 7za/5 | 855,772 | 282.93 | 27.94 | 33.27 | 49.74 | 11.23 |
| calgary | rar/5 | 954,433 | 80.14 | 45.74 | 47.72 | 68.63 | 22.70 |
| calgary | rar/3 | 957,896 | 69.48 | 44.91 | 47.95 | 47.57 | 22.80 |
| calgary | zstd/3 | 1,052,192 | 27.62 | 10.16 | 18.62 | 18.93 | 16.46 |
| calgary | xz/9e | 851,396 | 687.70 | 30.32 | 29.08 | 110.73 | 20.57 |
| large | qfold/small | ✅ 2,295,645 | 1,773.43 | 198.64 | 193.89 | 101.80 | 50.61 |
| large | qfold/balanced | 2,888,853 | 21.27 | 11.86 | 10.86 | 30.86 | 19.72 |
| large | qfold/fast | 3,248,329 | ✅ 14.14 | ✅ 11.21 | ✅ 10.73 | ✅ 19.77 | 19.96 |
| large | 7za/9 | 2,556,415 | 1,801.13 | 57.46 | 59.79 | 141.63 | 20.40 |
| large | 7za/5 | 2,571,827 | 1,780.14 | 57.85 | 59.77 | 141.64 | 20.40 |
| large | rar/5 | 2,778,409 | 226.10 | 53.23 | 52.71 | 218.85 | 28.48 |
| large | rar/3 | 2,828,164 | 153.56 | 55.06 | 54.46 | 135.95 | 28.46 |
| large | zstd/3 | 3,220,272 | 53.55 | 15.50 | 23.00 | 29.95 | ✅ 16.65 |
| large | xz/9e | 2,555,756 | 2,970.29 | 58.91 | 62.42 | 179.32 | 37.08 |

## Public corpora

These groups use different method lists. Each cell shows the lowest of the three-run medians. [Raw data](public.csv)

| Input | Methods | Smallest (bytes) | Fastest creation (ms) | Fastest restore (ms) |
| --- | --- | --- | --- | --- |
| canterbury | 14 | ✅ qfold/small (416,848) | ✅ qfold/fast (9.86) | ✅ qfold/fast (9.69) |
| large | 14 | ✅ qfold/small (2,295,645) | ✅ qfold/fast (13.94) | ✅ qfold/balanced (10.69) |
| silesia | 14 | ✅ qfold/small (46,085,463) | ✅ qfold/fast (79.31) | ✅ qfold/fast (72.14) |

## Preset sweep

These groups use different method lists. Each cell shows the lowest of the three-run medians. [Raw data](levels.csv)

| Input | Methods | Smallest (bytes) | Fastest creation (ms) | Fastest restore (ms) |
| --- | --- | --- | --- | --- |
| canterbury | 18 | ✅ tar.lzma/small (484,967) | ✅ zip/fast (10.97) | ✅ tar.lz4/small (9.69) |
| calgary | 34 | ✅ qfold/small (758,125) | ✅ tar/balanced (8.75) | ✅ tar/balanced (12.07) |

## Individual files and source collections

These groups use different method lists. Each cell shows the lowest of the three-run medians. [Raw data](individual.csv)

| Input | Methods | Smallest (bytes) | Fastest creation (ms) | Fastest restore (ms) |
| --- | --- | --- | --- | --- |
| canterbury/alice29.txt | 2 | ✅ qfold/balanced (53,515) | ✅ tar.zst/balanced (6.87) | ✅ tar.zst/balanced (6.55) |
| canterbury/asyoulik.txt | 2 | ✅ qfold/balanced (49,919) | ✅ tar.zst/balanced (7.62) | ✅ qfold/balanced (7.35) |
| canterbury/cp.html | 2 | ✅ qfold/balanced (8,039) | ✅ tar.zst/balanced (6.62) | ✅ qfold/balanced (6.22) |
| canterbury/fields.c | 2 | ✅ qfold/balanced (3,232) | ✅ tar.zst/balanced (6.23) | ✅ qfold/balanced (6.46) |
| canterbury/grammar.lsp | 2 | ✅ qfold/balanced (1,377) | ✅ tar.zst/balanced (6.05) | ✅ tar.zst/balanced (6.07) |
| canterbury/kennedy.xls | 2 | ✅ qfold/balanced (111,145) | ✅ qfold/balanced (7.82) | ✅ qfold/balanced (7.04) |
| canterbury/lcet10.txt | 2 | ✅ qfold/balanced (141,122) | ✅ tar.zst/balanced (7.84) | ✅ tar.zst/balanced (6.81) |
| canterbury/plrabn12.txt | 2 | ✅ qfold/balanced (189,496) | ✅ tar.zst/balanced (8.11) | ✅ qfold/balanced (6.71) |
| canterbury/ptt5 | 2 | ✅ qfold/balanced (53,653) | ✅ tar.zst/balanced (6.58) | ✅ qfold/balanced (6.40) |
| canterbury/sum | 2 | ✅ qfold/balanced (13,038) | ✅ tar.zst/balanced (6.05) | ✅ tar.zst/balanced (6.04) |
| canterbury/xargs.1 | 2 | ✅ qfold/balanced (1,880) | ✅ tar.zst/balanced (5.95) | ✅ qfold/balanced (5.94) |
| silesia/dickens | 2 | ✅ qfold/balanced (3,521,873) | ✅ qfold/balanced (23.01) | ✅ qfold/balanced (10.86) |
| silesia/mozilla | 2 | ✅ qfold/balanced (18,236,102) | ✅ qfold/balanced (46.15) | ✅ qfold/balanced (23.03) |
| silesia/mr | 2 | ✅ qfold/balanced (2,580,842) | ✅ qfold/balanced (18.24) | ✅ qfold/balanced (11.45) |
| silesia/nci | 2 | ✅ qfold/balanced (2,748,863) | ✅ qfold/balanced (21.62) | ✅ qfold/balanced (15.99) |
| silesia/ooffice | 2 | ✅ qfold/balanced (2,870,679) | ✅ qfold/balanced (12.62) | ✅ qfold/balanced (9.40) |
| silesia/osdb | 2 | ✅ qfold/balanced (3,486,832) | ✅ qfold/balanced (23.94) | ✅ qfold/balanced (10.37) |
| silesia/reymont | 2 | ✅ qfold/balanced (1,909,014) | ✅ qfold/balanced (16.43) | ✅ qfold/balanced (9.24) |
| silesia/samba | 2 | ✅ qfold/balanced (4,943,867) | ✅ qfold/balanced (26.72) | ✅ qfold/balanced (14.06) |
| silesia/sao | 2 | ✅ qfold/balanced (4,786,472) | ✅ qfold/balanced (16.44) | ✅ qfold/balanced (10.70) |
| silesia/webster | 2 | ✅ qfold/balanced (12,082,793) | ✅ qfold/balanced (35.74) | ✅ qfold/balanced (19.67) |
| silesia/x-ray | 2 | ✅ qfold/balanced (3,780,665) | ✅ qfold/balanced (12.96) | ✅ qfold/balanced (10.77) |
| silesia/xml | 2 | ✅ qfold/balanced (603,365) | ✅ qfold/balanced (13.08) | ✅ qfold/balanced (8.71) |
| rust-source/crates-app-src-drives.rs | 2 | ✅ tar.zst/balanced (900) | ✅ qfold/balanced (6.32) | ✅ qfold/balanced (5.95) |
| rust-source/crates-app-src-icons.rs | 2 | ✅ qfold/balanced (1,513) | ✅ tar.zst/balanced (5.84) | ✅ tar.zst/balanced (5.95) |
| rust-source/crates-app-src-main.rs | 2 | ✅ qfold/balanced (3,290) | ✅ tar.zst/balanced (5.99) | ✅ tar.zst/balanced (5.96) |
| rust-source/crates-app-src-tasks.rs | 2 | ✅ tar.zst/balanced (1,044) | ✅ qfold/balanced (6.03) | ✅ qfold/balanced (5.97) |
| rust-source/crates-app-src-theme.rs | 2 | ✅ qfold/balanced (1,633) | ✅ tar.zst/balanced (6.04) | ✅ tar.zst/balanced (6.03) |
| rust-source/crates-app-src-view.rs | 2 | ✅ qfold/balanced (6,687) | ✅ tar.zst/balanced (6.12) | ✅ tar.zst/balanced (6.06) |
| rust-source/crates-cli-src-main.rs | 2 | ✅ qfold/balanced (1,737) | ✅ tar.zst/balanced (6.01) | ✅ tar.zst/balanced (5.93) |
| rust-source/crates-engine-src-lib.rs | 2 | ✅ qfold/balanced (3,020) | ✅ tar.zst/balanced (5.93) | ✅ tar.zst/balanced (5.99) |
| rust-source/crates-engine-src-pack-auto.rs | 2 | ✅ qfold/balanced (2,019) | ✅ tar.zst/balanced (5.81) | ✅ qfold/balanced (5.96) |
| rust-source/crates-engine-src-pack.rs | 2 | ✅ qfold/balanced (4,623) | ✅ tar.zst/balanced (6.05) | ✅ qfold/balanced (6.00) |
| rust-source/crates-engine-src-qf-delta.rs | 2 | ✅ tar.zst/balanced (854) | ✅ tar.zst/balanced (5.89) | ✅ tar.zst/balanced (6.03) |
| rust-source/crates-engine-src-qf-encoder.rs | 2 | ✅ qfold/balanced (2,445) | ✅ tar.zst/balanced (6.16) | ✅ qfold/balanced (5.81) |
| rust-source/crates-engine-src-qf-rows.rs | 2 | ✅ qfold/balanced (4,316) | ✅ tar.zst/balanced (6.91) | ✅ qfold/balanced (6.87) |
| rust-source/crates-engine-src-qf-shuffle.rs | 2 | ✅ tar.zst/balanced (813) | ✅ tar.zst/balanced (6.84) | ✅ qfold/balanced (6.50) |
| rust-source/crates-engine-src-qf.rs | 2 | ✅ qfold/balanced (2,791) | ✅ tar.zst/balanced (5.92) | ✅ tar.zst/balanced (5.95) |
| rust-source/crates-engine-src-read.rs | 2 | ✅ qfold/balanced (3,071) | ✅ tar.zst/balanced (6.26) | ✅ tar.zst/balanced (6.12) |
| rust-source/crates-engine-tests-workflows.rs | 2 | ✅ qfold/balanced (2,569) | ✅ tar.zst/balanced (6.02) | ✅ tar.zst/balanced (6.08) |
| extra-checks/code.7z | 2 | ✅ tar.zst/balanced (22,992) | ✅ qfold/balanced (6.43) | ✅ tar.zst/balanced (5.99) |
| extra-checks/code.tar | 2 | ✅ qfold/balanced (20,547) | ✅ tar.zst/balanced (6.32) | ✅ qfold/balanced (6.18) |
| extra-checks/QuarkFold-6bd4e9d.exe | 2 | ✅ qfold/balanced (2,102,440) | ✅ qfold/balanced (13.82) | ✅ qfold/balanced (9.04) |
| extra-checks/QuarkFold-qfold.png | 2 | ✅ qfold/balanced (96,974) | ✅ tar.zst/balanced (6.55) | ✅ tar.zst/balanced (6.08) |
| extra-checks/silesia.zip | 2 | ✅ qfold/balanced (65,451,608) | ✅ tar.zst/balanced (44.14) | ✅ qfold/balanced (31.10) |
| rust-source | 6 | ✅ qfold/small (26,579) | ✅ tar.zst/balanced (7.25) | ✅ qfold/fast (8.78) |
| extra-checks | 6 | ✅ qfold/small (67,162,077) | ✅ tar.zst/fast (41.56) | ✅ qfold/fast (34.35) |

## Synthetic cases

These groups use different method lists. Each cell shows the lowest of the three-run medians. [Raw data](synthetic.csv)

| Input | Methods | Smallest (bytes) | Fastest creation (ms) | Fastest restore (ms) |
| --- | --- | --- | --- | --- |
| versions | 28 | ✅ 7za/9 (10,249,305) | ✅ tar/balanced (20.33) | ✅ tar/balanced (20.00) |
| shifted | 10 | ✅ xz/6 (1,084,368) | ✅ tar.zst/fast (11.84) | ✅ tar.zst/balanced (10.93) |
| duplicate_zips | 10 | ✅ qfold/small (3,147,013) | ✅ qfold/dedup (11.98) | ✅ tar.zst/small (11.77) |
| noise | 10 | ✅ qfold/small (8,388,785) | ✅ qfold/small (10.48) | ✅ tar.zst/balanced (9.15) |
| telemetry | 10 | ✅ qfold/small (524,145) | ✅ qfold/fast (11.15) | ✅ qfold/balanced (10.66) |
| sensor.csv | 8 | ✅ qfold/small (1,002,514) | ✅ qfold/balanced (12.53) | ✅ qfold/fast (11.78) |
| events.log | 8 | ✅ qfold/small (329,831) | ✅ qfold/fast (12.18) | ✅ qfold/fast (9.38) |
| repeated.txt | 8 | ✅ tar.zst/small (818) | ✅ qfold/fast (8.32) | ✅ qfold/balanced (8.83) |
| noise.bin | 8 | ✅ qfold/small (8,388,765) | ✅ tar.zst/fast (11.19) | ✅ tar.zst/fast (9.15) |
| equal-size | 11 | ✅ qfold/balanced, qfold/fast (33,555,395) | ✅ qfold/balanced (47.43) | ✅ tar.zst/small (108.04) |
| revisions | 11 | ✅ 7z/small (181,589) | ✅ tar.zst/fast (7.26) | ✅ tar.zst/small (9.17) |

Verified 1,983 timed trials across these tables.
