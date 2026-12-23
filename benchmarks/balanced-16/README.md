# Balanced v6 on a 934-file backup

**On this backup, QFold Balanced beat type-sorted 7-Zip Normal on archive size and extracted 7.7× to 11.2× as fast.** The size difference was about 0.11%. Treat that as a close result. Some files in this backup also appeared inside ZIPs, giving the v6 writer more opportunities to reuse data.

These figures describe [development commit `5bf2c83`](https://github.com/La2o/QuarkFold/commit/5bf2c830668fc949066ff8b2148e96efcc3f59fb). The current release has [separate results](../presets/0140/README.md).

| Workers | Previous size vs 7-Zip | New size vs 7-Zip | Bytes smaller than 7-Zip | Extraction speed vs 7-Zip | Creation time vs previous QFold |
|---:|---:|---:|---:|---:|---:|
| 1 | +2.61% | -0.11% | 614,639 | 11.18× | -13.21% |
| 8 | +2.60% | -0.11% | 648,228 | 7.74× | -5.19% |

The [earlier comparison](../paired-015/RESULTS.md) measured a 2.70% gap at eight workers. This run rebuilt all three archives on the same staged tree. At eight workers that gave a starting gap of 2.60%. Directory timestamps differ between stagings, and the 7-Zip archive sizes changed by more than the size difference between formats. Size percentages use the fresh 7-Zip archive as the denominator.

## Extracting an existing backup

Each reader restored its own output into a new directory. The table gives medians of three timed rotations after one warmup each. All bytes and paths were checked after each extraction. Peak memory is the median of process peak RSS. CPU time adds up work across all threads.

| Workers | Reader | Archive bytes | Time (ms) | MiB/s | CPU (ms) | Peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | 03f9972 | 587,544,714 | 675.22 | 1,468.6 | 622.2 | 42.63 |
| 1 | **5bf2c83** | 572,010,761 | 653.82 | 1,516.6 | 638.4 | 44.96 |
| 1 | 7-Zip Normal | 572,625,400 | 7,312.28 | 135.6 | 6,869.0 | 40.95 |
| 8 | 03f9972 | 588,354,055 | 430.44 | 2,303.7 | 672.2 | 69.84 |
| 8 | **5bf2c83** | 572,769,035 | 432.53 | 2,292.6 | 686.9 | 62.68 |
| 8 | 7-Zip Normal | 573,417,263 | 3,346.39 | 296.3 | 7,988.7 | 1,461.52 |

Against the previous QFold build, single-worker extraction took 3.2% less time but needed 2.3 MiB more memory. At eight workers the medians differed by 2.1 ms, and the median of the within-round time changes was effectively zero. Peak memory fell by 7.2 MiB.

[One worker](local/post1.csv) · [Eight workers](local/post8.csv) · [Restore runner](../v6-serial/restore.py)

## Creation and immediate extraction

The two QFold builds alternated order for two measured rounds after a warmup. Each trial created a fresh archive, extracted it immediately and compared the output byte for byte. The runner checked that each build produced identical archive bytes across repeats. These measurements include process startup. We compared 7-Zip on size and extraction only.

| Input | Workers | Build | Archive bytes | Create (ms) | MiB/s | Create peak MiB | Extract (ms) | Extract peak MiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| Mix | 1 | 03f9972 | 587,544,714 | 22,535.28 | 44.00 | 72.45 | 930.03 | 42.88 |
| Mix | 1 | **5bf2c83** | 572,010,761 | 19,558.38 | 50.70 | 75.34 | 960.63 | 45.08 |
| Mix | 8 | 03f9972 | 588,354,055 | 4,495.50 | 220.58 | 199.29 | 545.09 | 70.45 |
| Mix | 8 | **5bf2c83** | 572,769,035 | 4,262.04 | 232.66 | 202.34 | 572.26 | 62.18 |
| Silesia | 1 | 03f9972 | 56,038,043 | 13,255.54 | 15.25 | 30.89 | 178.29 | 14.09 |
| Silesia | 1 | **5bf2c83** | 55,861,727 | 13,225.01 | 15.28 | 30.70 | 179.66 | 13.89 |
| Silesia | 8 | 03f9972 | 56,069,893 | 2,031.68 | 99.48 | 131.88 | 86.39 | 46.21 |
| Silesia | 8 | **5bf2c83** | 55,893,577 | 2,006.91 | 100.71 | 125.73 | 81.17 | 46.21 |
| Canterbury | 1 | 03f9972 | 582,175 | 160.73 | 16.68 | 14.82 | 4.82 | 6.91 |
| Canterbury | 1 | **5bf2c83** | 582,175 | 161.15 | 16.63 | 14.01 | 4.77 | 6.87 |
| Canterbury | 8 | 03f9972 | 581,145 | 43.30 | 61.91 | 74.03 | 4.89 | 9.69 |
| Canterbury | 8 | **5bf2c83** | 581,145 | 42.60 | 62.92 | 74.05 | 4.85 | 9.47 |

[Mix 1](local/mix-1.csv) · [Mix 8](local/mix-8.csv) · [Silesia 1](local/silesia-1.csv) · [Silesia 8](local/silesia-8.csv) · [Canterbury 1](local/canterbury-1.csv) · [Canterbury 8](local/canterbury-8.csv) · [Creation runner](../v6-real/run.py)

### Eight-worker repeat

Immediate extraction of the mixed backup took 5.0% longer in the first two rounds, while the existing-archive comparison was nearly even. We repeated creation and immediate extraction for [six more alternating rounds](local/repeat-8.csv) after another warmup. The two runs are reported separately.

| Input | Workers | Build | Archive bytes | Create (ms) | MiB/s | Create peak MiB | Extract (ms) | Extract peak MiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| Repeat | 8 | 03f9972 | 588,354,055 | 4,507.51 | 219.99 | 195.91 | 558.79 | 69.88 |
| Repeat | 8 | **5bf2c83** | 572,769,035 | 4,367.27 | 227.05 | 200.37 | 557.55 | 62.49 |

In the repeat, creation took 3.1% less time and needed 4.5 MiB more peak memory. Immediate extraction times were within 0.3% of each other. At one worker in the first run, immediate extraction took 3.3% longer even though extracting an existing archive was faster. The single-worker result depends on the test.

## Reader comparison on identical bytes

Both readers extracted each archive six times in alternating order after a warmup. The paired column takes the median of each round’s percentage change in elapsed time. A negative number means the new reader took less time. Each row holds the archive constant so changes in compression cannot affect the reader comparison.

| Workers | Archive writer | Old reader (ms) | New reader (ms) | Paired change | New faster | Old peak MiB | New peak MiB |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 03f9972 | 676.01 | 684.04 | +2.19% | 0/6 | 42.79 | 42.87 |
| 1 | 5bf2c83 | 661.83 | 673.06 | +1.54% | 2/6 | 45.05 | 45.14 |
| 8 | 03f9972 | 444.17 | 427.44 | -3.61% | 5/6 | 70.49 | 63.77 |
| 8 | 5bf2c83 | 438.23 | 425.00 | -3.50% | 5/6 | 79.78 | 62.69 |

[Old archive 1](local/same-old-1.csv) · [New archive 1](local/same-new-1.csv) · [Old archive 8](local/same-old-8.csv) · [New archive 8](local/same-new-8.csv)

At eight workers the new reader won five of six rounds on each archive. On one worker it was slower in ten of twelve rounds. Reducing single-worker memory and elapsed time remains an open target.

## Independent Silesia results

GitHub runners confirmed the 176,316-byte reduction on both systems and worker counts. Here each build extracted its own archive to the runner filesystem. These medians cover two creation and four extraction runs, plus a separate warmup. The runners had four logical CPUs.

| Host | Workers | Create time, previous → new | Create peak MiB, previous → new | Extract time, previous → new |
|---|---:|---:|---:|---:|
| [Ubuntu](hosted/ubuntu-24.04/results.md) | 1 | 18.12 → 18.70 s | 31.36 → 31.37 | 190.51 → 190.79 ms |
| Ubuntu | 4 | 6.66 → 6.74 s | 77.79 → 71.69 | 91.26 → 93.65 ms |
| [Windows](hosted/windows-latest/results.md) | 1 | 19.30 → 19.30 s | 24.86 → 23.76 | 252.68 → 242.28 ms |
| Windows | 4 | 7.41 → 7.86 s | 69.64 → 65.87 | 119.83 → 123.83 ms |

On four CPUs both runners used less peak memory to create the archive, while creation and extraction took longer. Windows single-worker extraction improved by 4.1%. [Ubuntu trials](hosted/ubuntu-24.04/runs.csv) · [Windows trials](hosted/windows-latest/runs.csv)

## Where the gains came from

- On backups with related ZIPs, bounded samples can bring an overlapping ordinary file within reach of the existing v6 copy window. The archive still stores each file exactly. ZIP metadata affects ordering only. The matcher compares the actual bytes before making a reference.
- A second search on large, lightly compressed binary frames must save at least 1% to replace the first result. Executable frames have a separate test after address normalization. Dense decimal tables use smaller search tables.
- Buffered reads and concurrent searches are limited during sustained binary runs. The reader reuses storage for shuffled records and patch literals. The format stays v6. Old compression checkpoints are bypassed for the changed searches.

### Synthetic ZIP example

The [overlap generator](zip_overlap.py) puts the same 15 MiB member in two ZIPs and a standalone file, with padding to move it outside the original copy window. This is a deliberately favorable example. On 102,761,020 input bytes the previous build produced **31,461,833 bytes** and the new build produced **15,732,723 bytes**. Each reader restored each archive byte for byte. Run it with a separate writable temporary directory.

```sh
python -B benchmarks/balanced-16/zip_overlap.py --before OLD_CLI --after NEW_CLI --work RAM_DIR
```

## Correctness checks

The focused Windows suite passed 209 tests and the Linux release suite passed 289, including the v7 research tests. Compatibility checks covered the v2–v5 fixtures, the preceding development reader, checkpointed archives and selective extraction. An additional local sample of 608 files passed 24 cross-version restores and 4,864 file comparisons. All 12 deliberately truncated archives were rejected without publishing output.

## How to reproduce

The private backup contained 1,039,770,416 bytes in 934 files and 1,495 directories. Rounded by extension, it included 252 MB of documents, 234 MB of tables, 158 MB of media, 131 MB of archives and packages, 111 MB of source and structured text, 67 MB of binaries and databases and 87 MB of other files. Only aggregate measurements are included. The [public Silesia procedure](../paired-015/README.md) and [hosted run](https://github.com/La2o/QuarkFold/actions/runs/51400106491) provide a separate comparison on public data.

The local machine used a Ryzen 7 9800X3D and Ubuntu 24.04 under WSL2. CPU affinity was 10 or 0, 2, 4, 6, 8, 10, 12, 14. The input, archives and restored files lived on tmpfs. These are cached filesystem speeds. Physical disks and antivirus scanning can change the balance. RSS excludes the RAM filesystem.

1. Build the CLI at `03f9972` and `5bf2c83` separately using `cargo build --release --locked -p quarkfold`. Both report 0.14.0. The Linux builds used Rust 1.100.1.
2. Use a frozen folder named `mix` of up to 1 GiB. Set `QFOLD_GNU_TIME=1` and pin each runner and its children to the same CPUs. Run the creation script with `--compare-writers --rounds 2`. Keep warmups, which have round number zero, out of the medians.
3. Prepare the two fixed archives with `quarkfold create --preset balanced --threads N ARCHIVE mix`. Use `mix-balanced.qfold` for the baseline and `mix-balanced-new.qfold` for the candidate. Use 7-Zip 26.06 for Linux x64 with `7zz a -t7z -mx=5 -m0=lzma2 -ms=on -mqs=on -mmt=N mix.7z -- mix`. Replace N with 1 or 8.
4. Run the restore script with `--balanced-only --seven-preset normal-type --cpu-time --rounds 3`. For the reader-only comparisons point both QFold filenames at the same archive and use `--pair balanced --cpu-time --rounds 6`. Each run verifies the tree and compares all files after timing. Throughput divides uncompressed bytes by 1,048,576 and elapsed seconds.

Linux executable SHA-256 values

| Build | Digest |
|---|---|
| Previous | `f46e64b17cd009bb5d0a6dee901fbd19b13f0e746b44151b00284260e79aad8f` |
| Candidate | `24409a7bced6ce6ce2e973633c2771231c5075395f2e8573ed2f267e7dfdde28` |
| 7-Zip | `f94066e93f9a807547a3bff1021b3ec79d5ea4f57dfead018e9698182ad283b5` |
