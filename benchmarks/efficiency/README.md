# How much space does each second of compression save?

[**Matched presets** · Fast, Balanced and Small on a 915-file backup and Silesia](../presets/README.md)

[All results](RESULTS.md) · [360 trials, including warmups](trials.csv) · [Runner](../../scripts/space_saved.py) · [Chart and table generator](report.py)

**Saved MiB/s** = (original file bytes − final archive bytes) ÷ 1,048,576 ÷ creation seconds. For example, shrinking 100 MiB to 40 MiB in 2 seconds saves 30 MiB/s. The input throughput is 50 MiB/s. A larger archive gives a negative rate. When all archives grow, no setting wins this metric.

Use this measure when both creation time and disk space matter. If uploading over a slow connection, compare final sizes too. For restores, see the extraction column. Energy consumption and CPU efficiency are outside this test.

The fastest combined savings rate was **995.25 MiB/s for QFold v6**. TAR + Zstd followed at **821.93 MiB/s**. Silesia was close enough that the winner changed between rounds. The built-in 7z writer produced the smallest archives overall. On random noise every writer expanded the input. The smaller the expansion, the less overhead is added, but a slower writer can also make a negative rate closer to zero. Compare archive bytes on that workload.

## Measurement

- Windows x64 on a Ryzen 7 9800X3D. The [published QuarkFold 0.7.0](https://github.com/La2o/QuarkFold/releases/tag/v0.7.0) CLI ran all 13 built-in writers on Balanced, including QFold v6 adaptive. Standalone 7-Zip 26.06 used 7z level 5. RAR 7.23 used level 3 with user configuration disabled. All requested eight threads. Some codecs use fewer. The presets have different speed and size goals. TAR + Zstd uses QuarkFold’s TAR writer. Results do not generalize to standalone Zstd or every compression level.
- For each dataset the [harness](../../scripts/archive_trials.py) launches each program in a fresh process, writes an archive, tests it, extracts it and compares every restored path and byte with the source. Creation time includes startup and I/O through process exit. Test and extraction times are separate. File caches were warm. This was a working PC with some background development activity, including low-priority builds. Treat close races as uncertain.
- Each workload starts in a seeded shuffled order. After one warmup (run 0), the start rotates five places on each of three measured runs. Tables report independent medians. The range is the minimum and maximum measured savings rate. Peak is the Windows process peak working set during creation.
- The combined result treats the four public datasets as four separate archive jobs. For each round we divide the sum of bytes saved by the sum of creation times, then take the median of the three rates. Peak memory uses the largest job peak per round. Silesia accounts for most input bytes. Read the individual rows for small jobs. These public corpora have also been used in earlier development. Both synthetic workloads are excluded from the combined score.
- QuarkFold 0.8.0 adds the same formula to the app and CLI. In-app measurements run inside one process, so their times can differ from the fresh-process trials.

## Reproduce

Use Python 3.12 on 64-bit Windows. Put the original [Calgary](https://corpus.canterbury.ac.nz/resources/calgary.tar.gz) and [Large](https://corpus.canterbury.ac.nz/resources/large.tar.gz) downloads in `artifacts/calgary.tar.gz` and `artifacts/extended/large.tar.gz`. Extract [Canterbury](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) directly to `artifacts/canterbury/` and put the [12 Silesia files](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) directly in `artifacts/silesia/`. The runner generates the [four overlapping ZIP snapshots](../../scripts/project_versions.py) and [8 MiB of random noise](../../scripts/extended_benchmark.py). Compare input hashes in the CSV to check source paths and bytes. Metadata and packed sizes may vary.

Run in PowerShell 7 from the repository root, replacing the executable paths with your copies. Use a separate checkout for a rerun because these commands overwrite the tracked results.

```powershell
python -B scripts/space_saved.py --data artifacts --cli .\quarkfold.exe --7za .\7za.exe --rar .\Rar.exe > benchmarks/efficiency/trials.csv
python -B benchmarks/efficiency/report.py
```

To regenerate just the tables and README image from the committed data, run only the last command.
