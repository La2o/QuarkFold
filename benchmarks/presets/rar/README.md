# QFold vs WinRAR on Windows

The [0.14.0 Windows CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.14.0) and the RAR 7.23 x64 console program bundled with WinRAR were tested on the same files. The Windows host had other CPU-intensive work running. **Use sizes for direct comparisons and treat timings as preliminary.** Launch overhead and background load matter especially for the small Canterbury corpus. Do not combine these numbers with the Linux results.

For a separate size comparison on 934 files, see the [mixed backup measurements](../../paired-015/RESULTS.md#full-extraction-from-fixed-archives).

## Canterbury · 0.14.0

On this 11-file, 2,810,784-byte corpus, QFold Small made archives about 17.2% smaller than RAR Best, while RAR Best created and extracted faster. RAR Fast and Normal produced smaller archives than QFold Fast and Balanced. QFold Fast and Balanced had lower median creation and extraction times in these runs.

[Raw runs including warmups](canterbury-0140.csv)

| Threads | Setting | Bytes | Create ms | Extract ms | Create MiB/s | Extract MiB/s | Saved MiB/s | Peak MiB create / extract |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | QFold Fast | 694,875 | 44.57 | 38.62 | 60.14 | 69.41 | 45.27 | 7.16 / 5.94 |
| 1 | RAR Fast | 572,762 | 248.19 | 144.72 | 10.80 | 18.52 | 8.60 | 79.51 / 18.29 |
| 1 | QFold Balanced | 582,175 | 285.59 | 52.33 | 9.39 | 51.22 | 7.44 | 13.86 / 5.95 |
| 1 | RAR Normal | 507,756 | 323.42 | 85.17 | 8.29 | 31.47 | 6.79 | 79.57 / 18.51 |
| 1 | QFold Small | 416,848 | 1490.97 | 196.38 | 1.80 | 13.65 | 1.53 | 17.98 / 13.37 |
| 1 | RAR Best | 503,653 | 300.76 | 71.50 | 8.91 | 37.49 | 7.32 | 154.59 / 18.50 |
| 8 | QFold Fast | 694,875 | 23.61 | 31.55 | 113.53 | 84.97 | 85.46 | 11.16 / 9.60 |
| 8 | RAR Fast | 572,767 | 107.13 | 81.76 | 25.02 | 32.79 | 19.92 | 85.67 / 25.40 |
| 8 | QFold Balanced | 585,477 | 108.26 | 27.59 | 24.76 | 97.17 | 19.60 | 71.09 / 9.25 |
| 8 | RAR Normal | 507,839 | 125.26 | 79.61 | 21.40 | 33.67 | 17.53 | 84.11 / 24.29 |
| 8 | QFold Small | 416,848 | 1124.82 | 132.11 | 2.38 | 20.29 | 2.03 | 25.48 / 18.67 |
| 8 | RAR Best | 503,739 | 191.51 | 85.56 | 14.00 | 31.33 | 11.49 | 158.86 / 24.29 |

## Six Silesia files · Unreleased candidate

This Windows development build still reported 0.14.0. Its executable hash in the [raw runs](silesia-six-candidate.csv) differs from the published build above. The six files (`dickens`, `mr`, `ooffice`, `osdb`, `x-ray` and `xml`) total 50,220,406 bytes and represent a subset of Silesia.

QFold Balanced extracted faster in both measured rounds and used less process memory. Its archive was 2.37% larger than RAR Normal. **Creation speed was inconclusive.** RAR's two creation times ranged from 2.48 to 11.59 seconds and the lead changed hands. These timings include Windows access to WSL's RAM-backed filesystem and are sensitive to host load.

| Threads | Setting | Bytes | Create ms | Extract ms | Create MiB/s | Extract MiB/s | Saved MiB/s | Peak MiB create / extract |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 8 | QFold Balanced | 16,607,322 | 3712.53 | 491.70 | 12.90 | 97.40 | 8.63 | 92.15 / 33.16 |
| 8 | RAR Normal | 16,222,677 | 7034.86 | 1065.51 | 6.81 | 44.95 | 4.61 | 305.56 / 56.35 |

## Method

- Windows 11 Pro, AMD Ryzen 7 9800X3D. Canterbury used Windows temporary directories on local storage. The Silesia subset used WSL 2 shared memory for input, archives and restored files. The process affinity masks restricted both tools to CPU 10 for one thread and CPUs 0, 2, 4, 6, 8, 10, 12 and 14 for eight. Each tool was also given the matching requested worker limit.
- Matched settings by intended use. QFold v6 Fast, Balanced and Small used the built-in presets. RAR used Fast (`-m2`), Normal (`-m3`) and Best (`-m5`) respectively. We enabled solid compression (`-s`) with RAR's normal ordering. `-cfg-` ignores local configuration and `-idq` suppresses progress. The measurements cover the console tools, without the WinRAR or QuarkFold user interfaces.
- The programs ran sequentially. After one warmup per setting, the two measured rounds reversed execution order within each pair. The table reports medians. Round zero does not count. Cold-cache and quiet-machine performance remain unmeasured.
- Timers include process startup and storage. Each new archive was immediately restored in full to a fresh destination. Outside the timers we verified every directory, filename, file length and byte against the source, checked the source tree for changes and checked the archive SHA-256 for repeatability within a setting. All 36 Canterbury restores and six Silesia subset restores passed. We did not compare permissions or timestamps.
- Speeds divide original MiB by elapsed seconds. Saved MiB/s divides the space saved by creation seconds. Memory is each process's Windows peak working set, with separate medians for creation and extraction. The CSV records the corpus identity and executable hashes.
- This is a separate public-data comparison. The 934-file private backup was not tested against RAR in this run.

## Reproduce

Use 64-bit Python 3.11 or later on Windows with 16 logical CPUs. Obtain the public files from the [pinned dataset workflow](../../../.github/workflows/preset-benchmark.yml). The runner validates exact corpus contents and directory names before measuring. Set `$cli` and `$rar` to your local paths to `quarkfold.exe` and `Rar.exe`. Run from the repository root using a new CSV path.

```powershell
python -B benchmarks/presets/rar/measure_rar.py --cli $cli --rar $rar --source artifacts/canterbury --work $env:TEMP --csv canterbury.csv
python -B benchmarks/presets/rar/rar_report.py canterbury.csv
```

To repeat the Silesia subset test, set `$candidate` to the development CLI. The example uses Ubuntu 24.04 running in WSL 2. Substitute your distribution name if needed.

```powershell
python -B benchmarks/presets/rar/measure_rar.py --cli $candidate --rar $rar --source artifacts/silesia --subset --threads 8 --presets balanced --work '\\wsl.localhost\Ubuntu-24.04\dev\shm' --csv silesia-six.csv
python -B benchmarks/presets/rar/rar_report.py silesia-six.csv
```
