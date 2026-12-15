# Extended archive trials

[Back to the development comparison](README.md) · [Benchmark script](../../scripts/archive_trials.py) · [Data and tool setup](../../BENCHMARKS.md#reproduce)

These additional suites use the repository benchmark harness on the Windows development machine. Each dataset and method had three measured rounds in rotated order. Every restore was compared with the source outside the timer. The CSV files include input hashes, run order, output bytes, test times and working set peaks. The harness reports wall time including process startup. Short jobs are especially sensitive to that cost.

The summary checks identify the lowest median within each input and method list. They do not indicate statistical significance. Lists vary by group. The preset sweep on Canterbury omits QFold and the Calgary sweep includes an uncompressed TAR baseline. The public group compares QFold, its legacy matching modes, QuarkFold's TAR+Zstandard writer, GNU tar piped to Zstandard and GNU tar piped to XZ. See the [separate 7-Zip and RAR comparison](README.md#other-archivers).

## Public collections

[126 trials](public.csv)

| Input | Methods | Smallest (bytes) | Quickest create (ms) | Quickest extract (ms) |
| --- | ---: | ---: | ---: | ---: |
| canterbury | 14 | ✅ qfold/small (416,848) | ✅ qfold/fast (9.37) | ✅ qfold/balanced (9.65) |
| large | 14 | ✅ qfold/small (2,295,645) | ✅ qfold/fast (12.29) | ✅ qfold/fast (10.18) |
| silesia | 14 | ✅ qfold/small (46,085,463) | ✅ qfold/fast (66.92) | ✅ qfold/balanced (64.16) |

On Silesia, QFold Small used 46,085,463 bytes vs 48,447,820 for GNU tar + XZ Extreme. Creation took 18.50 vs 52.57 seconds. XZ was quicker to restore at 941 vs 1,144 ms. The fastest QuarkFold presets make larger archives. These results describe whole-file archiving on these collections.

<details>
<summary>All public methods and medians</summary>

| Input | Method | Bytes | Create ms | Test ms | Extract ms |
| --- | --- | ---: | ---: | ---: | ---: |
| canterbury | qfold/small | ✅ 416,848 | 363.37 | 44.18 | 42.83 |
| canterbury | xz/6 | 485,576 | 436.25 | 23.45 | 20.74 |
| canterbury | xz/9e | 486,088 | 808.37 | 24.01 | 21.80 |
| canterbury | xz/1 | 568,504 | 82.83 | 23.20 | 20.89 |
| canterbury | tar.zst/small | 592,686 | 72.83 | 11.00 | 11.57 |
| canterbury | zstd/9 | 593,750 | 42.37 | 9.35 | 16.23 |
| canterbury | qfold/dedup | 629,736 | 10.85 | 9.96 | 10.79 |
| canterbury | qfold/deep | 629,736 | 12.06 | 10.34 | 11.37 |
| canterbury | qfold/balanced | 630,019 | 11.70 | 9.26 | 9.65 |
| canterbury | zstd/3 | 632,120 | 21.27 | 8.88 | 15.68 |
| canterbury | tar.zst/balanced | 632,879 | 13.56 | 9.84 | 11.10 |
| canterbury | zstd/1 | 690,668 | 17.97 | 8.87 | 16.66 |
| canterbury | tar.zst/fast | 693,374 | 11.67 | 9.57 | 10.77 |
| canterbury | qfold/fast | 694,875 | 9.37 | 8.78 | 9.70 |
| large | qfold/small | ✅ 2,295,645 | 1,449.63 | 171.67 | 170.53 |
| large | xz/9e | 2,555,756 | 2,771.47 | 56.72 | 53.25 |
| large | xz/6 | 2,557,960 | 2,696.39 | 56.40 | 53.12 |
| large | tar.zst/small | 2,848,025 | 438.94 | 17.78 | 17.72 |
| large | qfold/balanced | 2,888,853 | 17.65 | 10.53 | 10.28 |
| large | zstd/9 | 2,927,085 | 176.67 | 14.83 | 22.42 |
| large | qfold/deep | 3,111,920 | 28.22 | 11.48 | 11.46 |
| large | qfold/dedup | 3,111,920 | 20.46 | 11.28 | 11.60 |
| large | xz/1 | 3,138,156 | 143.19 | 33.78 | 37.63 |
| large | zstd/3 | 3,220,272 | 44.98 | 14.29 | 22.36 |
| large | tar.zst/balanced | 3,221,116 | 30.34 | 17.02 | 18.67 |
| large | qfold/fast | 3,248,329 | 12.29 | 10.38 | 10.18 |
| large | zstd/1 | 3,475,362 | 30.31 | 14.13 | 21.22 |
| large | tar.zst/fast | 3,477,012 | 14.08 | 16.34 | 17.05 |
| silesia | qfold/small | ✅ 46,085,463 | 18,502.04 | 1,128.72 | 1,144.46 |
| silesia | xz/9e | 48,447,820 | 52,573.23 | 928.71 | 941.45 |
| silesia | xz/6 | 49,502,096 | 7,430.86 | 181.71 | 439.60 |
| silesia | tar.zst/small | 58,052,026 | 1,134.50 | 147.28 | 204.51 |
| silesia | xz/1 | 58,801,640 | 1,092.07 | 132.42 | 356.99 |
| silesia | zstd/9 | 59,184,813 | 546.75 | 121.71 | 212.56 |
| silesia | qfold/balanced | 62,961,387 | 96.56 | 36.42 | 64.16 |
| silesia | qfold/deep | 63,588,462 | 172.44 | 35.13 | 73.29 |
| silesia | qfold/dedup | 63,588,462 | 99.59 | 33.93 | 81.46 |
| silesia | tar.zst/balanced | 66,217,133 | 101.45 | 156.90 | 208.42 |
| silesia | zstd/3 | 66,217,181 | 355.03 | 124.53 | 208.68 |
| silesia | qfold/fast | 68,927,126 | 66.92 | 32.99 | 64.73 |
| silesia | zstd/1 | 73,306,132 | 335.35 | 111.19 | 205.57 |
| silesia | tar.zst/fast | 73,306,178 | 68.36 | 140.73 | 193.92 |

</details>

## Preset sweep

[156 trials](levels.csv)

| Input | Methods | Smallest (bytes) | Quickest create (ms) | Quickest extract (ms) |
| --- | ---: | ---: | ---: | ---: |
| canterbury | 18 | ✅ tar.lzma/small (484,967) | ✅ zip/fast (10.01) | ✅ tar.lz4/fast (9.75) |
| calgary | 34 | ✅ qfold/small (758,125) | ✅ tar/balanced (7.65) | ✅ tar/balanced (10.68) |

## Separate files

[306 trials](individual.csv)

QuarkFold Balanced made smaller archives than the built-in TAR+Zstandard Balanced on 40 of 45 individual files. It created archives faster on 15 and extracted faster on 23. Each comparison uses the lower median, including very small differences. The CSV also contains six methods on each of two grouped inputs. This sample spans individual Canterbury and Silesia files, an older QuarkFold source snapshot and mixed test artifacts. It is not an independent holdout.

## Synthetic cases

[All synthetic trials](synthetic.csv)

These cases isolate specific effects including repeated snapshots, shifted content, already compressed duplicates, noisy data and fixed-width sensor readings. Deduplication gains are not representative of all files. The synthetic methods vary by case.

| Input | Methods | Smallest (bytes) | Quickest create (ms) | Quickest extract (ms) |
| --- | ---: | ---: | ---: | ---: |
| versions | 28 | ✅ 7za/9 (10,249,305) | ✅ tar/balanced (19.20) | ✅ tar/balanced (18.64) |
| shifted | 10 | ✅ xz/6 (1,084,368) | ✅ qfold/fast (11.21) | ✅ tar.zst/balanced (10.54) |
| duplicate_zips | 10 | ✅ qfold/small (3,147,013) | ✅ qfold/dedup (11.27) | ✅ tar.zst/small (11.13) |
| noise | 10 | ✅ qfold/small (8,388,785) | ✅ qfold/small (9.64) | ✅ tar.zst/fast (8.89) |
| telemetry | 10 | ✅ qfold/small (524,145) | ✅ qfold/fast (10.13) | ✅ qfold/balanced (9.35) |
| sensor.csv | 8 | ✅ qfold/small (1,002,514) | ✅ qfold/fast (11.22) | ✅ qfold/fast (10.82) |
| events.log | 8 | ✅ qfold/small (329,831) | ✅ qfold/fast (10.50) | ✅ qfold/fast (8.82) |
| repeated.txt | 8 | ✅ tar.zst/small (818) | ✅ qfold/fast (8.37) | ✅ qfold/fast (8.41) |
| noise.bin | 8 | ✅ qfold/small (8,388,765) | ✅ tar.zst/fast (10.31) | ✅ tar.zst/balanced (8.87) |
| equal-size | 11 | ✅ qfold/fast, qfold/balanced (33,555,394) | ✅ tar.zst/fast (36.30) | ✅ tar.zst/balanced (98.77) |
| revisions | 11 | ✅ 7z/small (181,565) | ✅ tar.zst/fast (7.42) | ✅ tar.zst/balanced (8.87) |

## Reproduce

Follow the original setup instructions above for the input directories and tools. Set the CLI path to the development binary. Use PowerShell 7.4 or newer. Keep HatchZip on PATH for the Calgary comparison. Adjust paths to the other tools as needed.

```powershell
$tools=@('--7za','artifacts/x64/7za.exe','--rar','artifacts/rar-723/Rar.exe','--tar','C:\Program Files\Git\usr\bin\tar.exe','--xz','C:\Program Files\Git\ucrt64\bin\xz.exe','--zstd','artifacts/fair/external/zstd-v1.5.7-win64/zstd.exe','--bsdtar','C:\Windows\System32\tar.exe')
foreach ($group in 'public','levels','individual','synthetic') {
    python -B scripts/archive_trials.py $group target/release/quarkfold.exe @tools > "local-$group.csv"
    if ($LASTEXITCODE) { throw "Failed $group" }
}
```
