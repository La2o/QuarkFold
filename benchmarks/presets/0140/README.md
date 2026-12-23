# QuarkFold 0.14.0 benchmarks

[All tables](RESULTS.md) · [Raw warmups and measurements](runs.csv) · [Interactive chart](https://quarkfold.la2o.chatgpt.site/#benchmarks) · [Public run](https://github.com/La2o/QuarkFold/actions/runs/51343159767)

**Choose the metric that matters to you.** On the 934-file backup with eight threads, QFold Balanced took 4.56 seconds to create the archive and 0.51 seconds to restore it. 7-Zip Normal took 65.66 seconds and 3.54 seconds. Its archive was 18,046,881 bytes smaller. TAR + Zstd saved the most space per second. ZIP used the least memory.

![Matched Balanced settings for the mixed backup](mix.svg)

## What changed

The v6 writer groups related inputs and looks for shared ZIP members beyond its local window. On compressible frames it tries a deeper Zstandard search. It retains a replacement only if the encoded payload saves at least one fifteenth of the current best. A large search on almost incompressible data can cost time twice, first to find short matches and again to decode them. The deeper trial skips inputs below 256 KiB and frames already packed to 1% or less or still larger than 50% of their original size. The v6 reader can now send verified literal spans in changed files directly to their output.

The size rule applies to individual candidates. It does not guarantee a smaller archive on arbitrary inputs, a strict memory cap or unchanged extraction speed. The file format remains v6.

## Comparison with 0.13.0

Both versions used Balanced on the same frozen backup. The [paired runner](../../v6-real/run.py) alternated versions and checked every restore against the source. These times include creation followed by immediate extraction. The two measurements per version after warmup are a small sample. The earlier executable came from the published Linux package. The candidate was built locally in release mode.

| Threads | Version | Archive bytes | Create s | Extract s | Create peak MiB | Extract peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | 0.13.0 | 611,180,368 | 2.868 | 0.748 | 70.75 | 44.34 |
| 1 | 0.14.0 | 590,106,377 | 23.383 | 0.931 | 72.56 | 42.88 |
| 8 | 0.13.0 | 611,989,709 | 0.706 | 0.491 | 198.87 | 75.59 |
| 8 | 0.14.0 | 590,915,720 | 4.585 | 0.551 | 198.86 | 68.45 |

[One-thread pairs](paired-1.csv) · [Eight-thread pairs](paired-8.csv) · Run with `--compare-writers --rounds 2` and the same CPU limits as below.

At one thread the new archive was 3.18% larger than 7-Zip Normal. QFold created it in 23.20 s and restored it in 0.93 s. Normal took 256.48 s and 7.71 s. This is a single timed run.

### Extracting existing backups

The new writer saved **21,073,991 bytes** at both thread limits. Immediately after creation, extraction took longer at both limits. The two versions also differed in how much time they spent creating each archive. To measure opening a backup later, we prepared the two archives first, checked both readers against both archives, then alternated readers with their own archives for six measured rounds after warmup.

| Threads | 0.13.0 full restore | 0.14.0 full restore | Change in time |
|---:|---:|---:|---:|
| [1](restore-1.csv) | 650.37 ms | 644.95 ms | −0.83% |
| [8](restore-8.csv) | 448.80 ms | 430.89 ms | −3.99% |

These medians exclude archive creation. One-thread times overlap. The eight-thread run is encouraging but needs independent replication. Timing differences between the two test designs do not establish a specific cause.

Use the [existing-archive runner](../../v6-serial/restore.py) with `--pair balanced --compare-balanced --cpu-time --rounds 6` on files named `mix-balanced.qfold` and `mix-balanced-new.qfold`, each created with the matching thread count. The older reader is the 0.13.0 Linux release. The newer CLI was built from the release code in WSL. Input and output stayed on RAM storage.

## Test conditions

- Local mixed backup, **1,039,770,416 bytes** in 934 files and 1,495 folders. A frozen, development-used sample with documents, source code, tables, binaries, media and packaged data. Only aggregate counts and timings are published. This sample guided optimization. It is a case study on a single PC.
- AMD Ryzen 7 9800X3D, Ubuntu 24.04 on WSL 2, Rust 1.100.1. Balanced used CPU 10 or CPUs 0, 2, 4, 6, 8, 10, 12 and 14. The four methods ran sequentially. After one warmup, the eight-thread comparison has two measured rounds. There is just one measured round at one thread, so use that timing as a spot check.
- Public Silesia and Canterbury inputs use the pinned [GitHub Actions workflow](../../../.github/workflows/preset-benchmark.yml). It checks the total bytes and a digest over file names and contents before timing. The CLI and engine at [6c0cfee](https://github.com/La2o/QuarkFold/tree/6c0cfee) match the release code. Later desktop work and a test fixture change do not enter these measurements. Two measured rounds follow warmup. Each Silesia preset ran on a separate hosted Ubuntu 24.04 VM. Compare methods within a preset. Avoid comparing throughput across different hosts.
- Archives, inputs and restored data were on RAM storage to isolate CPU and file handling and limit SSD writes. Real storage, antivirus and background tasks can change results. Each timing includes process startup and the GNU time wrapper. Peak RSS is the maximum resident process size per operation, reported as a median when several runs exist. It excludes the RAM filesystem and WSL overhead.
- Each case creates a new archive, then extracts it immediately into a fresh destination. Full extraction includes writing the restored files. Outside the timers the runner checks names, directories, file lengths and contents byte for byte. It rejects changed archive digests across rounds. It does not compare filesystem permissions or timestamps. Round zero is excluded, then the method order rotates. Treat small timing differences as inconclusive.
- QuarkFold runs its own QFold, ZIP and TAR + Zstd writers with the named presets. Zstd uses levels 1, 3 and 12. Official 7-Zip 26.06 uses solid LZMA2 and explicit type sorting, with levels 3, 5 and 9. The thread count sets both CPU affinity and the requested worker limit. Some formats use fewer threads. Preset names express user intent and do not equalize CPU time or memory.

## Public data

Balanced compressed and extracted faster than 7-Zip Normal on both public datasets, with larger archives. Small beat Ultra on size on both. Ultra created and extracted both faster.

![Silesia Balanced](silesia.svg)

![Canterbury Balanced](canterbury.svg)

## Reproduce the comparison

Use Python 3.11 or later on Linux with GNU time and taskset. Build the CLI with `cargo build --release --locked -p quarkfold`. Put an ordinary directory up to 1 GiB in RAM, keep the work directory separate and select CPUs available on the test host. Provide the official Linux 7-Zip command as `$seven`. The runner writes a new CSV and refuses to overwrite it.

```sh
work=$(mktemp -d /dev/shm/quarkfold.XXXXXXXX)
export TMPDIR="$work"
taskset -c 0,2,4,6,8,10,12,14 python3 -B benchmarks/presets/release.py \
  --dataset mix --source "$input" --work "$work" --threads 8 \
  --cli target/release/quarkfold --seven "$seven" --rounds 2 \
  --methods qfold 7z tar.zst zip --presets balanced --csv "$work/mix8.csv"
python3 -B benchmarks/presets/release_report.py "$work/mix8.csv"
```

For the single-thread backup use `taskset -c 10`, `--threads 1` and `--rounds 1`. Use the workflow above for the two public datasets, including exact corpus revisions and checksums. To regenerate the published charts from the combined data, run the following in the main checkout.

```sh
python3 -B benchmarks/presets/release_report.py benchmarks/presets/0140/runs.csv
python3 -B benchmarks/presets/test_release_report.py
```
