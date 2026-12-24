# Balanced after 0.15.0

**The candidate created and extracted archives faster than both 7-Zip Normal settings in all 16 cases. 7-Zip made the smallest archive in every case.** Against 0.15.0, nine archives shrank and seven tied. The candidate costs extra creation time and memory on the workloads we targeted. It remains on the development branch.

[All results](RESULTS.md) · [Creation and extraction medians](summary.csv) · [Repeated creation](repeats.csv) · [Repeated extraction](restore.csv) · [Archive filters](filters.csv) · [Earlier investigation](../why-7zip/README.md)

## What changed on the backup

This backup contains 342 different files totalling 254,773,252 bytes. The eight-CPU, two-run comparison used the same data and settings for both QFold builds. The green checks compare the current options shown below. The release is a reference.

| Method | Archive bytes | Create MiB/s | Extract MiB/s | Creation peak MiB |
|---|---:|---:|---:|---:|
| QFold Balanced candidate | 128,175,586 | ✅ 134.91 | ✅ 1,748.97 | ✅ 181.3 |
| QFold 0.15.0 | 128,346,183 | 75.51 | 949.33 | 175.1 |
| 7-Zip Normal, type order | 116,730,583 | 10.46 | 140.50 | 934.8 |
| 7-Zip Normal, name order | ✅ 116,347,421 | 8.36 | 123.39 | 934.4 |
| RAR Normal | 123,438,582 | 27.10 | 233.32 | 298.5 |

**The size gap against type-sorted 7-Zip fell from 9.95% to 9.80%** on this backup. The difference is 170,597 bytes. The candidate is still 11,445,003 bytes larger than the sorted 7-Zip archive. Across the full comparison, TAR.Snappy led creation 15 times and TAR.Zstd once. QFold and TAR.Snappy each led eight extraction cases.

**The two-run speeds overstate the improvement over 0.15.0.** With six isolated runs, backup creation fell from 128.31 to 122.40 MiB/s and median peak memory rose from 172.4 to 184.0 MiB. Immediate extraction fell 1.4%. On prebuilt archives the first ten pairs showed a 4.5% slowdown. The [eight-round crossover](cross.csv) reversed that direction. The longer run below put the difference under 1%. There is no consistent speed win over 0.15.0.

## Did the new search pay off?

The candidate keeps the existing v6 frame boundaries and match lengths. It doubles the Zstandard chain table on frames that consistently look like dense markup or mixed binary data. This can cost an additional 4 MiB per active encoder. It also changes how digit-heavy fields are parsed, accepts smaller gains on near-raw binary frames and avoids allocating file buffers for complete indexed writes. The choices use the data within a frame. They have no file-name exceptions.

| Input | CPUs | Bytes saved vs 0.15.0 | Create speed change | 0.15.0 restore | Candidate restore | Restore speed change |
|---|---:|---:|---:|---:|---:|---:|
| Mozilla | 1 | 49,739 | −11.1% | 54.27 ms | 55.00 ms | −1.3% |
| Webster | 1 | 92,157 | −8.1% | 46.68 ms | 46.99 ms | −0.7% |
| Silesia | 1 | 194,546 | −3.3% | 219.85 ms | 225.61 ms | −2.6% |
| Silesia | 8 | 194,546 | −25.7% | 106.48 ms | 103.67 ms | +2.7% |
| Backup | 1 | 170,598 | −0.4% | 217.81 ms | 219.06 ms | −0.6% |
| Backup | 8 | 170,597 | −4.6% | 163.46 ms | 162.70 ms | +0.5% |
| Held-out files | 8 | 0 | −16.3% | 148.69 ms | 150.91 ms | −1.5% |

Restore times here are medians of 30 further timed pairs on prebuilt archives. Creation uses six measured runs where available and two on single-CPU Silesia and backup. Host load varied. For example, eight-CPU Silesia creation took between 2.59 and 5.50 seconds for the same release build. The candidate finished first in only 16 of 30 Mozilla restores and 15 of 30 Webster restores. The measured differences are too small and inconsistent to call the reader faster.

**Decision.** Keep 0.15.0 as the stable build. Test the cost of the larger chain separately before adopting the candidate. The best next target is to reduce search work on frames that rarely benefit, then confirm with a quiet second machine.

## Reproduce the comparison

- Build the Linux CLI from `c3d9e7a` and `712d76f` with the same Rust 1.100.1 toolchain and locked dependencies. Both identify as 0.15.0. The second commit is a development candidate. The 0.15.0 release binary and our rebuild produced identical archives on the backup, Silesia, Mozilla and Webster control runs.
- Run under WSL Ubuntu 24.04 on a Ryzen 7 9800X3D using RAM-backed files. Set file modes to 0644, directories to 0755 and timestamps to 2024-01-01 UTC. The [inventory](inventory.csv) covers 782 distinct files totalling 897,059,856 bytes, checked across all 11 datasets by SHA-256. The two individual tests reuse Silesia members. Neither is counted twice in that inventory.
- Local data includes source files, photos, PDF documents, binaries, numeric tables, arrays and video. It excludes local files with ZIP local-header signatures. Private inputs and the local manifest stay off GitHub. The earlier 350-file backup and 127-file mix could not be reproduced exactly, so this study uses a fresh baseline on both builds. The held-out files were set aside before tuning.
- Compare 7-Zip 26.06 solid LZMA2 Normal (`-mx=5`) in both orders, RAR 7.30 solid Normal, ZIP Deflate 5, TAR.Zstd 1.5.5 level 3, TAR.LZ4 1.9.4 level 1 and QuarkFold TAR.Snappy. The [logged filter chains](filters.csv) show BCJ on the backup and executables. Type sorting made four archives smaller and seven larger, with five ties.
- The [main run](main) used one warmup followed by two timed rounds in opposite order. Twelve single-CPU cases shared the host in eight lanes pinned to separate cores. The four eight-CPU cases ran alone, followed by [six timed runs](repeats) on seven cases, one at a time. CPU affinity limits available processors. Individual codecs may use fewer. Timings include CLI startup. Peak memory is process RSS and excludes other processes in some pipelines.
- For the [existing-archive comparison](fixed), alternate the order of readers for ten timed pairs. For the nine primary cases, also time all four reader and writer combinations in [eight rotated rounds](cross) and run [30 further pairs](confirm) using the unchanged archives. Report the 30-pair figures wherever available, including regressions. The [ten-pair results](fixed.csv) and [reader comparison](cross.csv) remain available. Short timing differences can change direction across runs.
- Check every restored tree and every file's content outside the timer. The 1,881 verified restores include warmups and 68 additional cross-reads outside timing. Results describe these inputs on this host. They do not predict performance on a physical disk.

### Example on a public input

Run from the repository root with the two executables in the current directory and a source directory called `silesia` under `/dev/shm/sets`. The scratch directory must already exist. Use fresh output paths.

```sh
taskset -c 2 python3 -B benchmarks/unique-v6/run_unique.py \
  --source /dev/shm/sets/silesia --work /dev/shm/scratch \
  --before ./base --after ./new --cpus 1 --rounds 2 --offset 2 \
  --methods qfold-old qfold 7z-type 7z rar zstd lz4 zip snappy \
  --record-methods --output silesia-1.csv
```

Use the [restore runner](../v6-serial/restore.py) with `--pair balanced --compare-balanced --cpu-time` for existing archives. Add `--time-cross-reads` to rotate both readers across both writers. Run `python3 -B benchmarks/balanced-19/report.py` to verify the recorded trials and regenerate the tables.

```sh
cd benchmarks/balanced-19
python3 -B ../unique-v6/explorer.py summary.csv Balanced.html \
  --repeats repeats.csv --restores restore.csv --prior c3d9e7a --candidate 712d76f
```
