# Compact extraction and Intel Mac follow-up

[Windows and Linux comparisons](RESULTS.md) · [43 Windows inputs](WIDE.md) · [Hosted Ubuntu run](https://github.com/La2o/QuarkFold/actions/runs/49812260642)

**Compact preserved the compressed bytes and remains well behind Fast on extraction.** The small elapsed-time differences below are observations from one rotation per host. They do not establish a general speedup.

| Parallel Silesia extraction | Old Compact ms | Compact ms | Compact MiB/s | Peak MiB, old → new | Fast ms | 7-Zip ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Windows 11 | 485.91 | 480.85 | 420.34 | 47.63 → 47.71 | ✅ 158.83 | 1,204.38 |
| Ubuntu 24.04 | 1,050.57 | 1,044.22 | 193.56 | 90.30 → 102.99 | ✅ 175.36 | 2,456.77 |

Each row covers 12 separate Silesia files. Total archive sizes were ✅ **45,395,111 bytes for Compact**, 48,757,480 for 7-Zip LZMA2 level 9 and 68,017,916 for Fast. The same Compact bytes were read by both builds and matched the earlier [reference hashes](../v7-parallel/creation.csv). Checks mark the smallest size and fastest parallel extraction. On Windows 7-Zip still beat Compact in serial extraction, 1,200.18 versus 1,258.82 ms. On Linux Compact won that comparison, 1,766.08 versus 2,450.88 ms.

Windows used a Ryzen 7 9800X3D and 7-Zip 26.06. Hosted Ubuntu had four logical CPUs on a Xeon 6975P-C and 7-Zip 23.01. On x-ray the revised predictor cut peak memory from 20.83 to 17.34 MiB on Windows and 21.09 to 17.60 MiB on Ubuntu. Linux reymont took 7.1% longer. Mozilla improved on both hosts at slightly higher peak memory. The new reader checks LZP expansion in Rust, avoids copying independent blocks and accounts for finished LZMA dictionaries while preserving write order.

## Longer Windows rotation

All 3,506 restores matched, including warmups. The revision 8 Compact hashes for all 43 workloads match the earlier data. Summed parallel medians fell from 377.84 to 376.57 ms on the 23 single-frame inputs, 486.89 to 484.62 ms on Silesia and 141.89 to 141.10 ms on eight TAR files. Serial TAR extraction rose from 184.62 to 184.91 ms. Full Silesia peak stayed at 47.71 MiB. Compact beat 7-Zip on 11 of 12 files in parallel and six serially. Fast was quicker on all 12.

In this rotation Mozilla improved from 81.01 to 78.47 ms in parallel. Webster went from 96.63 to 99.51 ms, reversing its small improvement in the shorter run. On Webster, even matching Fast's time on every other input would leave a large gap. A faster text decoding path is still needed.

## Webster memory on Linux

Peak RSS on the hosted runner rose on Webster, from 90.30 to 102.99 MiB. Four measured restores per reader ranged from 76 to 104 MiB before and 73 to 104 MiB after. A [separate 16-round repeat](webster.csv) under Ubuntu 24.04 in WSL 2 on the Ryzen machine gave these medians.

| Four logical CPUs | Previous ms | Compact ms | Previous peak MiB | Compact peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Default allocation | 166.01 | 165.24 | 106.78 | 104.48 |
| Fixed 128 KiB mapping threshold | 184.67 | 185.27 | 45.28 | 45.37 |

Both builds varied widely at default settings. With a fixed threshold in the benchmark subprocess, the new reader stayed between 44.96 and 45.54 MiB but took 12% longer. This suggests allocation behavior contributes to peak RSS on this system. It does not establish the cause on the hosted runner. No allocator setting changed in QuarkFold.

[webster.py](webster.py) uses glibc 2.39 here, GNU time for peak RSS and a freshly created archive matching the reference hash. It rotates four combinations after a warmup, reverses direction every four rounds, and sets `MALLOC_MMAP_THRESHOLD_=131072` only for the fixed case. All 68 restores matched. Run it on Linux with four available logical CPUs, substituting the CPU list and paths as needed.

```sh
taskset -c 0-3 python3 -B benchmarks/readers-010/webster.py --previous-lab ./prior-lab --lab ./current-lab --src ./silesia/webster --csv webster-repeat.csv
```

## Intel Mac

The current workflow uses `--compare-writers` when compression has changed. It keeps the historical four cases below and adds `before-new` and `current-new`. Those two readers open the same new archive. Compare readers within one fixed file. All three archive hashes must stay constant throughout the run. Each case occupies each position twice across twelve measured rotations. Omitting the flag retains the historical byte-identical writer check.

[Four-way retest](https://github.com/La2o/QuarkFold/actions/runs/49809046546) · [Raw data](intel.csv) · [Original result](../decode-010/README.md#separate-comparison-with-v5)

The previous five-run slowdown against v5 did not recur consistently. Revised v6 finished extraction sooner than legacy v5 in 11 of 16 rounds. Switching only the format with the revised reader gave eight wins each. Holding the v6 archive fixed, the revised reader won nine times and the median paired change was −9.38 ms. Yet its separate median was 363.08 ms versus 345.65 ms before, about 5% slower. Those statistics answer different questions. Subtracting each round’s two times before taking the median keeps each comparison together.

Extraction on the earlier v6 build ranged from 243 to 5,179 ms. The revised build ranged from 244 to 1,491 ms. The revised build’s median extraction CPU time fell from 807 to 780 ms. Wall time includes waiting and file output. These observations do not isolate a cause or justify an Intel-specific code change. Repeat on an idle physical Mac.

This test ran on an Intel Core i7-8700B with four logical CPUs available, macOS 15.8.3 and Rust 1.100.1. The [workflow](../../.github/workflows/intel.yml) builds the legacy 0.3.0 reader, the previous v6 reader at `daa9634` and the revised reader at `95ede91`. It uses three workers and one Balanced archive of the entire Silesia directory per format. The two v6 writers produced identical bytes. [The harness](intel.py) runs a warmup and 16 measured rounds, rotating and reversing order. Each reader runs a separate integrity test before extraction to a fresh directory. All 68 restores passed byte comparison. This is a v5/v6 test. Compact is a separate prototype.

### Independent v5 and v6 run

The [regular regression workflow](https://github.com/La2o/QuarkFold/actions/runs/49812261069) also ran after the reader changes. Both hosts had lower median Silesia extraction times on v6 in this run. All 300 measured restores and 12 v5 cross-reads matched across the six datasets. [This harness](../../scripts/v5_regression.py) rotates five configurations through five passes without a separate warmup, using different archives and binaries. These times cannot isolate a reader change. Memory was not recorded.

| Silesia directory | v5 create ms | v6 create ms | v5 extract ms | v6 extract ms |
| --- | ---: | ---: | ---: | ---: |
| [Intel Mac](mac-v5-v6.csv) | 1,418.17 | 416.38 | 178.11 | 171.01 |
| [Ubuntu](ubuntu-v5-v6.csv) | 636.70 | 367.77 | 103.83 | 93.15 |

## Reproduce the Compact trials

Build the CLI and native lab using [the pinned build instructions](../v7-bsc/BUILD.md). The baseline is [df480da](https://github.com/La2o/QuarkFold/commit/df480daa13b7036bf38427e39550da342eadef44) and the revised code is [6a05b43](https://github.com/La2o/QuarkFold/commit/6a05b43aac3e0ce11989a5ff190bc22f32111c09). Use the [paired workflow](../../.github/workflows/decoder.yml) or follow the [Windows procedure](../decode-010/README.md#reproduce) with those two builds. Only run the native reader on archives created locally with trusted encoder fingerprints. It still depends on native entropy decoding.

[The harness](../decode-010/compact.py) creates one archive per file and format before timing. The two Compact readers share identical input bytes. The 7-Zip control uses LZMA2 level 9 and a single encoding thread. Extraction requests one or eight threads where supported. A single LZMA2 stream can limit parallelism. V6 Fast stores archive metadata while Compact restores a single byte stream. Times include process startup and output, with byte comparison after timing. Each method gets a warmup and four measured positions. Each host contributes 480 restores including warmups.

Times sum the per-file medians. Throughput divides 211,938,580 input bytes by that sum. Peak memory is the largest per-file median of process peak working set on Windows or peak RSS on Linux. Compare within a host and rotation. The [wider Windows run](WIDE.md) uses the [43-input procedure](../v7-parallel/README.md#reproduce-on-windows), including the cached 7-Zip controls and extra TARs. The two rotations have different controls and sample counts.

Rebuild the tables from the repository root with Python 3.12.

```sh
python -B benchmarks/readers-010/results.py
python -B benchmarks/v7-bsc/report.py --memory --csv benchmarks/readers-010/read.csv --extra benchmarks/readers-010/extra.csv --output benchmarks/readers-010/WIDE.md
```
