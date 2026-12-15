# Extracting selected files from Small archives

[All timings, memory measurements and raw data](RESULTS.md) · [Reader change](https://github.com/La2o/QuarkFold/commit/d0b59be16d3f1c0d400c8f968931d3433084450f) · [Runner](../../scripts/v6_restore_compare.py)

**The new v6 reader reduced the time to extract one file from the Silesia archive on all twelve files.** The median of the twelve per-file reductions was 42.3% at automatic memory settings and 37.7% with a 64 MiB worker budget. Parallel decoding uses more memory. The highest per-file median process peak rose from 30.04 to 88.48 MiB on automatic and to 47.29 MiB with the smaller budget.

## What improved

Each measurement extracts one named member into an empty directory. A ✅ marks the fastest median. Both settings used eight requested threads.

| File | Prior, automatic | New, automatic | Prior, 64 MiB | New, 64 MiB |
| --- | ---: | ---: | ---: | ---: |
| mozilla | 445.60 ms | ✅ 172.40 ms | 445.00 ms | 266.45 ms |
| webster | 1,770.26 ms | ✅ 568.45 ms | 1,768.60 ms | 917.86 ms |

The reader now decodes up to four independent, complete Small frames in parallel within a selected range. The memory calculation reserves two buffers and a 16 MiB model per frame. Each frame still needs to match the indexed size and CRC. Output remains in order. Partial frames, retained sources and dependent patches use the original selection logic. The archive format is unchanged. The candidate and prior writers produced identical SHA-256 hashes for all fourteen QFold archives.

## Solid and non-solid 7z

The 7z layout matters here. Solid compression can require decoding earlier members before the requested file. The non-solid test gives 7-Zip independent access to each member. Both used level 9. These two series each include their own matching QFold run. File order and which member you select can change the result substantially.

| Collection | QFold bytes | Solid 7z bytes | Non-solid 7z bytes | QFold faster than solid | QFold faster than non-solid |
| --- | ---: | ---: | ---: | ---: | ---: |
| Silesia | ✅ 46,085,463 | 48,688,206 | 48,757,665 | 11 of 12 | 5 of 12 |
| Twelve package TARs | ✅ 3,265,953 | 3,286,876 | 3,440,981 | 10 of 12 | 1 of 12 |

The [non-solid Silesia series](RESULTS.md#each-silesia-member-with-non-solid-7z) repeated the gain against the prior reader with a median 42.5% time reduction. Most package files fit inside one frame. Selecting from the package bundle changed median time by less than 1% versus the prior reader in each series. [Extracting each separate archive in full](RESULTS.md#full-extraction-of-separate-packages) was also effectively unchanged. QFold beat 7z on one of those twelve timings. These results leave single-stream performance open.

## Full extraction on hosted Windows

The [Windows runner](https://github.com/La2o/QuarkFold/actions/runs/49601339619/job/152745199918) also checked whole-archive extraction against **0.6.0**. This exercises the existing full reader. It is separate from the local selected-file measurements above. All 342 timed restores verified. The [54 office and Silesia rows](hosted-small.csv) include three rotations after warmup at each budget. ✅ marks the fastest median.

| Full archive | QFold target | 0.6.0 ms | Candidate ms | Solid 7z ms |
| --- | ---: | ---: | ---: | ---: |
| Office | 64 MiB | ✅ 76.01 | 78.28 | 119.20 |
| Office | Automatic | 78.17 | ✅ 76.45 | 118.18 |
| Office | 256 MiB | ✅ 76.76 | 77.35 | 119.88 |
| Silesia | 64 MiB | 3,821.17 | 3,916.08 | ✅ 1,651.64 |
| Silesia | Automatic | 3,018.67 | 2,968.83 | ✅ 1,654.87 |
| Silesia | 256 MiB | 3,070.53 | 3,030.92 | ✅ 1,680.63 |

The [288 compact restores](hosted.csv) used the [previous sampling method](../compact-070/README.md#method) with four rounds. All twelve archive hashes matched the earlier corpus. Relative to 0.6.0, median per-input times were 3.3% higher immediately after creation and 0.4% higher on existing archives at automatic settings. Existing restores at 64 MiB were 0.3% higher. The hosted 7z process counters may omit child memory, so the table compares times only. The [workflow](../../.github/workflows/ci.yml) records the commands and inputs.

## Cross-platform check

Windows x64 and Ubuntu 24.04 under WSL 2 created identical Small and Balanced archives of the full Silesia corpus. On each OS, the [exchange test](../compact-070/exchange.py) restored all twelve files and selected only `mozilla` from each archive produced by the other OS. The same test used the 96 MiB base and target from the [v7 scatter trial](../../QFOLD-V7.md#reading-nearby-references-in-target-order). Both systems produced identical compressed bases and 850,079-byte patches. Each restored the other's patch byte for byte. These correctness checks are excluded from the timings. Ubuntu also passed all eight indexed archive tests and all 24 v7 lab tests.

## How to repeat

The local series includes 1,392 verified timed restores on Windows x64 with a Ryzen 7 9800X3D, 64 GiB RAM and 7-Zip 26.06. The [prior reader](https://github.com/La2o/QuarkFold/commit/b41b92d) is the preceding development build. Each method had one warmup per target. The command order rotated through all positions. Counts use unrounded median times per member. The reported percentage is the median of the twelve per-member percentage reductions. Small differences can be noise. Timings include process startup and disk I/O under warm-cache conditions. Each result required the exact output paths and bytes. Creation time in the raw data is a single reference measurement repeated for context.

Build both versions with `cargo build --locked --release -p quarkfold`. Prepare the [Silesia corpus and locked packages](../compact-070/README.md#reproduce). Use Python 3.12 and PowerShell 7.4 or newer. Set the paths below to your builds, input folders and a new results directory.

```powershell
$baseline = 'path/to/prior/quarkfold.exe'
$now = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$src = 'path/to/locked'
$single = Get-ChildItem $src -Directory -Exclude bundle | Sort-Object Name | Select-Object -ExpandProperty FullName
$out = 'artifacts/selection-repeat'
New-Item -ItemType Directory -Path $out
$work = $out
python -B scripts/v6_restore_compare.py $baseline $now artifacts/silesia --check-writer --each --seven $seven --runs 6 --work $work > "$out/silesia.csv"
python -B scripts/v6_restore_compare.py $baseline $now "$src/bundle" --check-writer --each --seven $seven --runs 6 --work $work > "$out/bundle.csv"
python -B scripts/v6_restore_compare.py $baseline $now @single --check-writer --seven $seven --runs 12 --work $work > "$out/single.csv"
python -B scripts/v6_restore_compare.py $baseline $now artifacts/silesia --each --memory 64 --runs 4 --work $work > "$out/budget.csv"
python -B scripts/v6_restore_compare.py $baseline $now artifacts/silesia --each --seven $seven --non-solid --runs 6 --work $work > "$out/silesia-independent.csv"
python -B scripts/v6_restore_compare.py $baseline $now "$src/bundle" --each --seven $seven --non-solid --runs 6 --work $work > "$out/bundle-independent.csv"
python -B benchmarks/selection-070/report.py $out
```

The [report generator](report.py) uses the same [locked package list](../compact-070/packages.py). The script checks input identities, archive sizes, rotation, coverage and verification flags before generating the tables.

| Local CLI | SHA-256 |
| --- | --- |
| Prior | `3e2a32f8fcbab3a7ebbc52a22c7dc33979e9bf0ef8481078ab19b68a9701b932` |
| Candidate | `059804c7966a99367ba88b2808db84d410d05ac61b70ef42d91f8f1b43dc9eb2` |
