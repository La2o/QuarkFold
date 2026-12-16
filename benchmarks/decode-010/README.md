# Silesia extraction follow-up

[Paired timings and memory](RESULTS.md) · [All 43 Windows workloads](WIDE.md) · [Linux workflow](https://github.com/La2o/QuarkFold/actions/runs/49806173712)

**The revised v6 Balanced reader beat both Windows baselines.** The new reader was faster in 21 of 24 measured pairs against the last build and 16 of 24 against the original build from before the regression. Both readers used the same 62,961,387-byte Windows archive in each pair. This is a small gain on a particular workload.

| Silesia directory, 3 workers | Previous ms | Revised ms | Change in time | Revised MiB/s |
| --- | ---: | ---: | ---: | ---: |
| Windows vs previous | 69.75 | 68.14 | −2.3% | 2,966.28 |
| Windows vs original | 70.15 | 68.79 | −1.9% | 2,938.16 |
| WSL vs previous | 56.27 | 52.40 | −6.9% | 3,857.33 |
| WSL vs original | 54.57 | 51.81 | −5.0% | 3,900.86 |
| Hosted Ubuntu vs previous | 101.37 | 97.76 | −3.6% | 2,067.58 |

On the hosted Intel Xeon the revised reader won all 24 repeat pairs. Median peak RSS fell from 37.28 to 35.35 MiB. On Windows median peak working set went from 31.65 to 31.36 MiB. The archives match within each pair. Host-specific metadata can change the bytes between platforms.

On Windows the three-worker snapshot control took 17.95 ms, within 0.02 ms of the previous build. Shifted data, telemetry and duplicate ZIPs took slightly longer. All [eight workload and worker combinations](RESULTS.md#windows-11) include verification time, extraction time, throughput and peak memory.

The [synthetic filter test](filters.rs) isolates 3 MiB blocks with the same 28-byte shuffle stride as the two Silesia records. Median time per delta block fell from 1.112 to 0.884 ms with scratch reuse and was 1.090 ms without reuse. Unshuffling went from 1.181 to 0.811 ms. These are [15 rotated batches](filters.csv) of 20 operations per method after a warmup. They exclude decompression, file I/O and checksums.

## How close is Compact to Fast?

**Compact kept its size and gained speed in parallel. Fast remains faster and uses less peak memory.** Both hosts produced the same 45,395,111 Compact bytes, 33.3% less than Fast and 6.9% less than 7-Zip LZMA2 level 9 on these files. Timings below sum the median extraction times for the 12 files.

| Parallel extraction | Previous Compact ms | Compact ms | Compact MiB/s | Compact peak MiB | Fast ms | 7-Zip ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Windows | 467.66 | 454.03 | 445.17 | 47.62 → 47.63 | ✅ 149.41 | 1,180.48 |
| Hosted Ubuntu | 1,162.81 | 1,007.06 | 200.70 | 101.05 → 91.13 | ✅ 164.95 | 2,393.50 |

Compact took 2.9% less time on Windows and 13.4% less on hosted Ubuntu. On Windows it took slightly longer on Mozilla, Samba and XML. On Ubuntu XML was 0.7% slower. The highest median memory on Linux came from Webster. The Windows memory result was effectively unchanged. Serial Compact remained slower than 7-Zip on Windows and faster on hosted Ubuntu. The hosts used different processors and 7-Zip versions.

The [longer Windows comparison](WIDE.md#12-complete-silesia-files) used 11 measured restores per method per file, with the previous benchmark's fixed archives. Compact improved from 464.61 to 446.10 ms in parallel. It restored 11 of 12 files faster than 7-Zip in parallel and 6 of 12 serially. Serial time rose from 1,220.28 to 1,228.74 ms. Parallel time was essentially flat on the 23 single-frame inputs (359.21 → 359.47 ms) and eight TAR files (133.40 → 132.87 ms). The larger rotation uses a different set of controls and previously generated 7-Zip archives. Compare results within each rotation.

Every one of the **5,004 restores** in the paired and wider tables matched the original paths and bytes, including warmups. This includes 538 Balanced restores, 960 direct Compact and control restores and 3,506 restores in the wider pass. All 12 new Compact files on both hosts matched the [earlier hashes](../v7-parallel/creation.csv). The wider pass reuses 35 fixed archives and checks both builds' outputs on eight more TARs.

## Separate comparison with v5

The [regular regression job](https://github.com/La2o/QuarkFold/actions/runs/49803467312) compares QuarkFold 0.3.0 writing v5 with the development CLI writing v6. It rotates five configurations through five passes without a separate warmup. Different writers and archive bytes mean this cannot isolate the effect of the reader changes. The CSV files leave memory blank because the original Ubuntu measurements included the launcher and the macOS runner did not capture it.

| Silesia directory | Create ms, v5 → v6 | Extract ms, v5 → v6 |
| --- | ---: | ---: |
| [Ubuntu](v5-ubuntu.csv) | 641.83 → 370.53 | 99.14 → 94.82 |
| [Intel macOS](v5-macos.csv) | 1,678.98 → 589.77 | 277.56 → 472.67 |

The Intel Mac showed a large extraction slowdown against v5 in this run. V6 ranged from 228 to 2,475 ms over five runs. The [earlier Intel results](../restore-010/README.md#hosted-v5-comparison) also varied. A controlled same-archive retest on an Intel Mac remains open. All 300 measured restores and 12 v5 cross-reads in this separate job matched.


## Method and limitations

**Balanced** uses one archive of the whole directory, including file metadata. The [runner](../restore-010/compare.py) requires both writers to generate identical bytes locally. It alternates reader order, skips one warmup pair and reports eight measured pairs, or 24 for the dedicated repeats. The three-worker preset, corpus and comparison procedure match the [original investigation](../restore-010/README.md). The separate “vs original” repeats compare directly against [5c3744e](https://github.com/La2o/QuarkFold/commit/5c3744e5001d089b64544470c8eadb82919618bb), the reader from before the patch scheduling change. WSL uses the same Ryzen host as Windows, with Linux executables and data on ext4. The hosted Ubuntu run provides a second processor.

The 68-frame Silesia archive has 58 Zstandard frames including four retained frames, six delta frames, two shuffled frames and two branch-filter frames. None uses patches. The new delta inverse reconstructs eight samples per group and reuses the compressed buffer for the low bytes. The shuffle inverse writes four fields at a time into 16 KiB tiles. This addresses time in non-patch filters. The earlier measurements alone cannot establish what caused a roughly 1% difference.

**Compact** is the single-file v7 research example. The [portable runner](compact.py) checks the original 211,938,580 bytes against the pinned Silesia tree digest. It creates each archive locally and uses only fingerprints emitted by that encoder. Both Compact readers see the same revision 8 bytes. The reported size excludes those local trust records. Native entropy decoding remains limited to trusted test data. The new parallel inverse Burrows–Wheeler transform interleaves four walks on blocks with 15 or 16 runs.

Each of the 12 complete files gets separate serial and parallel rotations. Each method receives one excluded warmup and four measured trials, one per position. Total time is the sum of per-file medians. Throughput divides original MiB by that total in seconds. Peak memory is the largest per-file median. The v6 Fast writer requests eight workers. 7-Zip uses LZMA2 level 9 with one compression thread. Parallel extraction requests eight threads for Fast and 7-Zip. Compact can use up to eight workers plus the caller. Actual concurrency depends on the codec and processor. The [solid archive comparison](../reliability-010/README.md) covers 7-Zip PPMd separately.

All timings use fresh processes with warm filesystem caches. Extraction includes startup and writing output. Every timed restore and warmup gets a separate path and byte comparison outside the timer. Verification is a separate v6 command. Windows reports peak working set. Linux uses `QFOLD_GNU_TIME=1` to capture the reader’s peak RSS via GNU time. Its launch is included in Linux timings. The [first hosted run](https://github.com/La2o/QuarkFold/actions/runs/49803484492) used direct `wait4` and included the launcher's memory. Its Silesia medians improved from 130.47 to 125.36 ms for Balanced and from 1,246.82 to 1,126.59 ms for parallel Compact. We repeated Linux and WSL with isolated memory measurements for the main tables. Compare memory within each system. Small timing differences can reflect scheduling and background load. These public inputs guided tuning, so results may differ on other data.

## Reproduce

Use [the previous development build](https://github.com/La2o/QuarkFold/commit/daa96347a17c96e180e77029db4bc2b18ab488cf) and [the revised code](https://github.com/La2o/QuarkFold/commit/46126849510c070193f37717cf9aa3d1c597b7ac). Build the release CLI and the native v7 example in independent target directories with the [pinned libbsc revision](../v7-bsc/BUILD.md). Windows used a Ryzen 7 9800X3D and 7-Zip 26.06. The hosted repeat used four logical processors on an Intel Xeon 6975P-C with 7-Zip 23.01. The first hosted run used four logical processors on an AMD EPYC 7763. The [manual workflow](../../.github/workflows/decoder.yml) contains the exact corpus revision, builds and commands for Linux. Use 64-bit Python 3.12 and fresh output paths. Here is the equivalent PowerShell run with paths set to the built binaries.

```powershell
$pair = @('--before',$prior,'--after',$current,'--silesia',$silesia)
python -B benchmarks/restore-010/compare.py @pair --csv windows.csv
python -B benchmarks/restore-010/compare.py @pair --repeat-silesia --csv windows-repeat.csv
python -B benchmarks/restore-010/compare.py --before $original --after $current --silesia $silesia --repeat-silesia --csv windows-original.csv
python -B benchmarks/decode-010/compact.py --cli $current --lab $lab --previous-lab $oldLab --seven $seven --silesia $silesia --jobs 5 --csv windows-compact.csv
rustc --edition=2024 -O benchmarks/decode-010/filters.rs -o filters.exe
./filters.exe > filters.csv
```

The preparation jobs finish before timing starts. Run [report.py](report.py) in UTF-8 mode to regenerate the paired tables from the published CSV files. The [wider Windows pass](WIDE.md) uses the [previous procedure](../v7-parallel/README.md#reproduce-on-windows) with both lab readers pointed at the same locally generated cache validated against [these hashes](../v7-parallel/creation.csv). Use `--read-only` for the 35 cached inputs and generate both versions of each additional TAR using [extra.py](../v7-memory/extra.py). Only use verification files generated locally. Rebuild the wider tables with `python -B benchmarks/v7-bsc/report.py --memory --csv read.csv --extra extra.csv --output WIDE.md` from the repository root with paths adjusted to the CSV directory.
