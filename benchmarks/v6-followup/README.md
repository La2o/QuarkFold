# QFold v6 follow-up measurements

[Reader and desktop changes](https://github.com/La2o/QuarkFold/commit/4425b8b8615fdc02800b017321bda1da2920801e) · [Extended trials](EXTENDED.md) · [Roadmap](../../ROADMAP.md) · [V7 lab](../../QFOLD-V7.md)

The reference is the published Windows x64 0.5.0 CLI. Dev is the 0.6.0 development build. Both use v6. Results are local medians on a Ryzen 7 9800X3D unless explicitly labeled hosted. Local archive measurements include process startup and file I/O except for the in-process protection trial. Every measured extraction and warmup was compared against the original file paths and contents outside the timer.

✅ marks the smallest archive or a time or memory median more than 1% below its nearest competitor. This display rule does not establish statistical significance. Times are milliseconds. Peak memory is process working set in MiB. Memory targets apply to QFold workers. The reported peaks include the entire process. Background build and test work stopped before the timed local suites. File caches remained warm.

## Small extraction by worker budget

[Local raw data](small.csv) · [Reference archive generator and extraction checks](../../scripts/v6_restore_compare.py)

The readers opened the **same** 0.5.0 Small archives. Each 7-Zip run used the same solid level 9 archive of the identical files. Eight threads were requested. Each method took each position once over three measured rounds after one warmup. Auto targets 128 MiB. 7-Zip used its own memory policy throughout. Its repeated measurements are independent timing samples, not changes in its configuration. Positive time saved means the development build finished earlier than 0.5.0.

| Corpus | QFold MiB | 0.5 ms | Dev ms | 7z ms | Time saved | 0.5 peak MiB | Dev peak MiB | 7z peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| calgary | 64 | 100.66 | 100.05 | ✅ 32.00 | +0.6% | 56.00 | 55.61 | ✅ 11.23 |
| calgary | auto | 76.02 | 74.25 | ✅ 32.39 | +2.3% | 89.18 | 89.43 | ✅ 11.23 |
| calgary | 256 | 67.41 | 66.75 | ✅ 32.54 | +1.0% | 138.11 | 138.19 | ✅ 11.23 |
| silesia | 64 | 4,423.97 | 2,124.07 | ✅ 1,079.75 | +52.0% | ✅ 28.96 | 57.40 | 255.88 |
| silesia | auto | 1,578.98 | 1,136.60 | ✅ 1,080.68 | +28.0% | ✅ 94.55 | 114.82 | 255.87 |
| silesia | 256 | 1,063.39 | ✅ 916.09 | 1,081.33 | +13.9% | 199.26 | ✅ 193.54 | 255.88 |
| canterbury | 64 | 54.54 | 53.09 | ✅ 26.84 | +2.7% | 54.02 | 56.30 | ✅ 10.42 |
| canterbury | auto | 43.02 | 42.60 | ✅ 24.31 | +1.0% | 89.64 | 90.51 | ✅ 10.42 |
| canterbury | 256 | 43.71 | 43.12 | ✅ 24.22 | +1.3% | 90.66 | 90.54 | ✅ 10.41 |
| large | 64 | 265.21 | 172.28 | ✅ 58.78 | +35.0% | 26.20 | 50.65 | ✅ 20.40 |
| large | auto | 173.96 | 169.23 | ✅ 58.59 | +2.7% | 50.56 | 50.59 | ✅ 20.40 |
| large | 256 | 173.78 | 172.53 | ✅ 58.52 | +0.7% | 50.57 | 50.59 | ✅ 20.40 |

Small output sizes on these inputs were 758,125 vs 853,151 bytes on Calgary, 46,085,463 vs 48,688,206 on Silesia, 416,848 vs 483,668 on Canterbury and 2,295,645 vs 2,556,415 on Large (QFold vs 7-Zip). QFold produced the smaller archive on all four.

**Silesia showed the clearest benefit.** At 64 MiB, active models could use otherwise idle history space. Median time fell 52.0% and peak working set grew from 28.96 to 57.40 MiB. At auto, time fell 28.0% while peak grew from 94.55 to 114.82 MiB. At 256 MiB both time and peak memory fell. Only this last case beat 7-Zip on local extraction time. Several differences on smaller inputs are close to measurement noise.

## Hosted Windows check

[Hosted raw data](hosted.csv) · [Windows job and complete log](https://github.com/La2o/QuarkFold/actions/runs/49458558937/job/152249632643)

The second machine used the GitHub-hosted Windows image and its installed 7-Zip. The CI checkout included a follow-up change to tests. The production reader code was identical. The input hash matched local Silesia. All 27 measured restores and nine warmups passed. 7-Zip used its own thread and memory allocation under the same command-line limits as the local run. Compare readers within each environment. Virtualized CPU, filesystem, versions and memory accounting can differ between machines.

| Corpus | QFold MiB | 0.5 ms | Dev ms | 7z ms | Time saved | 0.5 peak MiB | Dev peak MiB | 7z peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| silesia | 64 | 7,047.41 | 3,989.25 | ✅ 1,694.50 | +43.4% | 28.73 | 57.20 | ✅ 15.14 |
| silesia | auto | 3,510.83 | 3,251.31 | ✅ 1,688.00 | +7.4% | 94.40 | 114.12 | ✅ 15.15 |
| silesia | 256 | 3,503.43 | 3,291.27 | ✅ 1,745.15 | +6.1% | 198.85 | 193.36 | ✅ 15.14 |

V6 improved on 0.5.0 at all three budgets. **7-Zip was faster on every hosted comparison.** The local 256 MiB win did not repeat. The 7-Zip working set differed substantially across hosts. This process measurement alone cannot establish an algorithmic memory requirement.

## Balanced and selective restores

[Balanced raw data](balanced.csv) · [Earlier reader results](../v6-restore-060/README.md)

Pairs show **0.5.0 → Dev**. Four alternating rounds after one warmup per build. Noise is 128 MiB of deterministic pseudorandom bytes. Selection reads the largest file alone. The full archive is the same for both readers.

| Input | Selection | Extract ms | Peak MiB |
| --- | --- | ---: | ---: |
| silesia | full | 65.91 → 66.28 | 49.41 → 49.54 |
| silesia | silesia/mozilla | ✅ 63.53 → 64.64 | 21.10 → ✅ 18.82 |
| noise | full | ✅ 59.21 → 65.37 | 77.77 → ✅ 53.81 |
| noise | noise/random.bin | 86.55 → ✅ 65.25 | 38.13 → ✅ 32.08 |

## Paired creation and extraction

[Raw data](paired.csv) · [Input definitions and earlier comparison](../v6-development/README.md)

Pairs show **0.5.0 → Dev**. Four alternating rounds followed one warmup per build. Each reader opened its own writer's output. Python source is a prior holdout reused for regression testing. Linear rows and mixed data are targeted synthetic checks.

| Input | Preset | Bytes | Create ms | Extract ms | Create MiB | Extract MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| python-source | balanced | 278,030 → 278,030 | 12.24 → 12.35 | ✅ 26.50 → 30.75 | 15.38 → 15.33 | 7.51 → 7.52 |
| python-source | small | 213,268 → 213,268 | 276.80 → 275.17 | ✅ 46.85 → 50.06 | 22.71 → 22.81 | 119.27 → 119.26 |
| linear-rows | balanced | 1,218 → 1,218 | 11.30 → 11.27 | ✅ 8.46 → 8.78 | 31.55 → 31.64 | 10.12 → ✅ 10.00 |
| linear-rows | small | 322 → 322 | 417.78 → ✅ 15.28 | 10.96 → ✅ 10.66 | 44.52 → ✅ 25.29 | 8.79 → 8.83 |
| canterbury | balanced | 630,019 → 630,019 | 11.60 → 11.49 | ✅ 9.57 → 12.29 | ✅ 30.26 → 30.56 | 9.63 → 9.69 |
| canterbury | small | 416,848 → 416,848 | 393.04 → ✅ 363.47 | ✅ 43.40 → 46.81 | 40.75 → 40.99 | 89.66 → 90.55 |
| large | balanced | 2,888,853 → 2,888,853 | 17.47 → 17.41 | ✅ 10.73 → 13.30 | 30.67 → 30.83 | 19.55 → 19.65 |
| large | small | 2,295,645 → 2,295,645 | 1,508.17 → ✅ 1,463.90 | 171.85 → 173.05 | 102.00 → ✅ 99.92 | 50.53 → 50.62 |
| mixed | balanced | 67,115,386 → 67,115,386 | 85.70 → 86.29 | ✅ 92.01 → 94.45 | 116.18 → 116.21 | 69.05 → 69.04 |

The writer pairs produced identical sizes in all nine cases. Some immediate extracts slowed, including Canterbury Balanced (9.57 → 12.29 ms). To separate those results from existing-archive reads we repeated five cases, using a fixed 0.5.0 archive. Each reader got 12 timed trials after one warmup, alternating order. All measurements are included. The existing-archive trials did not show a consistent slowdown. The 128 MiB noise result changed direction. Treat short runs with caution.

[Repeat Balanced](repeat-balanced.csv) · [Repeat Small](repeat-small.csv)

| Input | Preset | 0.5 ms | Dev ms | 0.5 peak MiB | Dev peak MiB |
| --- | --- | ---: | ---: | ---: | ---: |
| canterbury | balanced | 10.01 | ✅ 9.70 | 9.65 | 9.69 |
| large | balanced | ✅ 10.42 | 10.56 | 19.59 | 19.68 |
| noise | balanced | 57.34 | ✅ 52.93 | 77.79 | ✅ 53.79 |
| canterbury | small | 43.37 | 43.04 | ✅ 89.66 | 90.60 |
| large | small | 171.95 | 171.07 | 50.58 | 50.62 |

## Other archivers

[Raw data](formats.csv) · [Runner](run.py)

One warmup and three rotated trials per method on three public corpora. All QFold presets, 7-Zip levels 5 and 9, RAR levels 3 and 5 and Zstandard level 3 request eight threads. RAR uses its normal non-solid settings. Zstandard and XZ include GNU tar in creation and extraction. XZ uses the requested extreme level 9 with 24 threads. TAR pipelines sum the two process peaks, which need not occur together. Their test operation checks the compressed stream. Each tool also had to restore the original contents.

| Input | Tool / preset | Bytes | Create ms | Test ms | Extract ms | Create MiB | Extract MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| canterbury | qfold/small | ✅ 416,848 | 372.01 | 44.70 | 43.04 | 41.03 | 91.14 |
| canterbury | 7za/9 | 483,668 | 223.58 | 20.95 | 25.31 | 45.93 | 10.42 |
| canterbury | 7za/5 | 485,804 | 215.09 | 20.79 | 24.77 | 45.93 | 10.43 |
| canterbury | xz/9e | 486,088 | 808.59 | 24.48 | 20.73 | 103.66 | 19.34 |
| canterbury | rar/5 | 510,782 | 67.00 | 40.14 | 40.64 | 68.89 | 22.63 |
| canterbury | rar/3 | 514,484 | 56.80 | 38.54 | 40.08 | 47.89 | 22.61 |
| canterbury | qfold/balanced | 630,019 | 11.38 | 9.45 | ✅ 9.34 | 30.64 | ✅ 9.68 |
| canterbury | zstd/3 | 632,120 | 22.50 | 9.49 | 16.00 | 17.95 | 16.00 |
| canterbury | qfold/fast | 694,875 | ✅ 9.34 | ✅ 9.08 | 10.01 | ✅ 12.24 | 9.91 |
| calgary | qfold/small | ✅ 758,125 | 412.15 | 72.77 | 72.97 | 40.66 | 89.52 |
| calgary | xz/9e | 851,396 | 646.94 | 29.38 | 26.35 | 110.78 | 20.55 |
| calgary | 7za/9 | 853,151 | 241.63 | 27.25 | 32.84 | 49.72 | 11.25 |
| calgary | 7za/5 | 855,772 | 222.98 | 26.83 | 33.50 | 49.72 | 11.24 |
| calgary | rar/5 | 954,433 | 75.75 | 43.46 | 55.29 | 68.62 | 22.71 |
| calgary | rar/3 | 957,896 | 66.32 | 42.41 | 45.76 | 47.64 | 22.75 |
| calgary | qfold/balanced | 1,045,720 | 13.03 | 9.53 | 29.41 | 31.82 | ✅ 10.57 |
| calgary | zstd/3 | 1,052,192 | 26.35 | 9.66 | 17.52 | 18.89 | 16.49 |
| calgary | qfold/fast | 1,184,751 | ✅ 10.61 | ✅ 9.25 | ✅ 11.28 | ✅ 13.26 | 10.90 |
| large | qfold/small | ✅ 2,295,645 | 1,433.01 | 173.94 | 173.13 | 100.09 | 50.59 |
| large | xz/9e | 2,555,756 | 2,778.79 | 56.97 | 53.55 | 179.31 | 37.03 |
| large | 7za/9 | 2,556,415 | 1,484.31 | 55.91 | 57.99 | 141.63 | 20.41 |
| large | 7za/5 | 2,571,827 | 1,476.15 | 55.73 | 57.86 | 141.63 | 20.40 |
| large | rar/5 | 2,778,409 | 208.51 | 50.89 | 50.20 | 218.91 | 28.55 |
| large | rar/3 | 2,828,164 | 144.94 | 51.47 | 50.91 | 136.01 | 28.56 |
| large | qfold/balanced | 2,888,853 | 17.49 | 10.91 | ✅ 10.22 | 31.00 | 19.66 |
| large | zstd/3 | 3,220,272 | 45.36 | 14.60 | 21.45 | 29.96 | ✅ 16.64 |
| large | qfold/fast | 3,248,329 | ✅ 12.64 | ✅ 10.62 | 10.37 | ✅ 19.68 | 19.96 |

QFold Small produced the smallest archives on these three inputs. Fast had the shortest creation times. The advantages came from different presets. For example, on Large, Small created 2,295,645 bytes in about 1.43 seconds, while Fast created 3,248,329 bytes in about 13 ms. These three familiar corpora cannot establish a general ranking.

## Small frame and model trial

[Frame results](models.csv) · [Runner](run.py)

The single-threaded Small writer caps frames at 2 MiB. The eight-thread writer caps them at 4 MiB. Both use eight requested threads for extraction with the automatic budget. The PPMd column measures the fraction of original bytes carried by PPMd frames. Changing the split may change codec selection as well as parallelism. These trials measure whole restores. They cannot isolate the cost of a single codec.

| Input | Frame cap MiB | Frames | Bytes using PPMd | Archive bytes | Restore ms | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| dickens | 2 | 5 | 100.0% | 2,473,081 | 139.26 | 97.92 |
| dickens | 4 | 3 | 100.0% | 2,460,072 | 257.79 | 65.69 |
| xml | 2 | 3 | 60.8% | 418,309 | 48.37 | 45.32 |
| xml | 4 | 2 | 100.0% | 430,461 | 64.01 | 43.11 |
| x-ray | 2 | 5 | 0.0% | 3,735,372 | 35.17 | 26.17 |
| x-ray | 4 | 3 | 0.0% | 3,734,984 | 61.88 | 25.64 |

With both dickens splits using PPMd throughout, the smaller frames offered more parallel work. Median extraction fell from 257.79 to 139.26 ms but the archive grew by 13,009 bytes and peak memory rose. XML got smaller and faster with the finer split. The x-ray file used no PPMd, yet smaller frames also improved restore time. Keep the current default until an adaptive split can preserve the size wins on other inputs.

## Password overhead

[Encrypted and clear results](protection.csv) · [Rust example](../../crates/engine/examples/v6_protection.rs)

Two Balanced modes alternated over four measured rounds after a warmup on 64 MiB of synthetic records. The encrypted case includes the existing password derivation and authenticated stream. This test measures elapsed time inside one process and excludes the separate byte comparison.

| Password | Archive bytes | Create ms | Extract ms |
| --- | ---: | ---: | ---: |
| True | 16,834,921 | 285.80 | 283.28 |
| False | 16,830,643 | 19.29 | 22.36 |

## Large files and interruption

[200 GiB run](scale.csv) · [Windows restart](restart.csv) · [Linux restart](linux-restart.csv) · [Previous 50 GiB fully written test](../v6-development/README.md#restart-after-forced-interruption)

The 200 GiB sparse input has changing markers and a nonzero tail. The development build restored all 214,748,364,800 bytes to disk and compared every byte. Both outputs were 7,991,673 bytes with identical payloads and passed integrity testing. This was a single validation run with other work active using an intermediate development binary. It is excluded from speed rankings. The very small archive reflects how few nonzero bytes the input contains.

On Windows and Ubuntu 24.04 under WSL 2, the harness terminated its own writer during a 1 GiB non-sparse creation and retried in a separate process. The Windows run reused 140 MiB of verified work. Linux reused 328 MiB. The amount depends on when the interruption occurs. Both runs restored every byte, found no abandoned staging files and preserved an unrelated test file. This tests abrupt process termination. Power failures need separate testing. Named stages for edit verification, legacy compact writes and unsupported filesystems can still leave temporary files.

## Reproduce on Windows

Use a PowerShell 7.4 or newer shell, the [original public inputs](../../BENCHMARKS.md#reproduce), the release 0.5.0 CLI, a release build of commit `4425b8b`, 7-Zip, RAR, GNU tar, XZ and Zstandard. Replace the tool paths as needed. Run suites serially with enough free space for all temporary files. The 200 GiB validation checks for at least 404 GiB free and writes a complete restored file.

```powershell
cargo build --workspace --locked --release
cargo build --locked -p quarkfold-engine --release --example v6_protection
$old = 'artifacts/release-dcb5ca4/win/quarkfold.exe'
$now = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$run = 'benchmarks/v6-followup/run.py'
python -B scripts/v6_restore_compare.py $old $now artifacts/next/data/calgary artifacts/silesia artifacts/canterbury artifacts/next/data/large --seven $seven --memory 64 0 256 --runs 3 --work artifacts > local-small.csv
python -B scripts/v6_restore_compare.py $old $now artifacts/silesia --noise-mib 128 --selection --preset balanced --runs 4 --work artifacts > local-balanced.csv
python -B scripts/v6_candidate.py $old $now artifacts/canterbury artifacts/next/data/large --work artifacts > local-paired.csv
python -B scripts/v6_restore_compare.py $old $now artifacts/canterbury artifacts/next/data/large --noise-mib 128 --preset balanced --runs 12 --work artifacts > local-repeat-balanced.csv
python -B scripts/v6_restore_compare.py $old $now artifacts/canterbury artifacts/next/data/large --preset small --runs 12 --work artifacts > local-repeat-small.csv
python -B $run formats $now artifacts/canterbury artifacts/next/data/calgary artifacts/next/data/large --7za $seven --rar artifacts/rar-723/Rar.exe --tar 'C:\Program Files\Git\usr\bin\tar.exe' --xz 'C:\Program Files\Git\ucrt64\bin\xz.exe' --zstd artifacts/fair/external/zstd-v1.5.7-win64/zstd.exe > local-formats.csv
python -B $run models $now artifacts/silesia/dickens artifacts/silesia/xml artifacts/silesia/x-ray > local-models.csv
target/release/examples/v6_protection.exe > local-protection.csv
python -B scripts/v6_restart.py $now --gib 1 --work artifacts > local-restart.csv
python -B scripts/v6_scale.py $old $now --validation-only --gib 200 --restore-through 200 --work artifacts > local-scale.csv
```

| Windows CLI | SHA-256 |
|---|---|
| Published 0.5.0 | `2aa46d12d552f7864b4128379652973873efc546cc666a2197193b3727862dd6` |
| Intermediate build for the 200 GiB check | `26a0a239a32235ac60e2ebbf33ad0e9645854af3b3dd9330f22c5239378f30cc` |
| Development build for timed suites | `a54d2cc930508e96ea13189c1005d8439d8443fb4cf214537b21bf6ffeb98fa7` |
