# Comparing v6 restores across hosts

[Paired v6 restores](../../.github/workflows/paired-restore.yml) compares the checked-out candidate against a baseline on native Windows x64 and Ubuntu x64 runners. Choose **Actions → Paired v6 restores → Run workflow** and select a baseline. Changes to the engine, CLI, workflow or measurement scripts also start the corresponding comparison on these two branches.

| Manual choice | Automatic branch | Baseline |
|---|---|---|
| `release` (default) | `bench/paired-restore` | Published [0.14.0](https://github.com/La2o/QuarkFold/releases/tag/v0.14.0) CLI from the verified package |
| `pinned` | `bench/balanced-16` | Previous development commit [`03f9972`](https://github.com/La2o/QuarkFold/commit/03f99726b6b712634d3e8a5a44937ea14bae87e6), built on the runner |

The jobs use read-only repository permissions and publish only measurements and a report as Actions artifacts. Pinned runs build both CLIs with the same toolchain and locked dependencies in separate target directories. Both builds may report version 0.14.0. Use the commit identifiers and executable hashes in the report to identify the builds.

[Comparison with the preceding development build](../balanced-16/README.md) · [Earlier comparison against published 0.14.0](RESULTS.md)

## Reading the results

- **Writer** identifies which CLI produced the fixed archive. **Reader** identifies which CLI opened it. Compare each CLI on its own output to assess the overall change. Keep the writer fixed and compare both readers to isolate reader changes. Every combination must restore the same names, file types and bytes.
- **Create** includes compression and writing the archive. **Test** runs the CLI integrity check without restoring output files. It includes input reads, decoding and verification. **Extract-fs** writes the full output to the runner filesystem with normal caching. **Extract-ram** changes only the destination to Linux `/dev/shm`. Windows does not install a RAM disk driver. These timings do not measure raw disk throughput or force data to durable storage.
- The two versions use Balanced, identical versioned [Silesia](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) data (211,938,580 bytes) and the same CPU affinity. The harness pins one logical CPU and then up to eight available logical CPUs on that host. It sets the matching CLI worker limit and reports the actual cap. A four-CPU result cannot establish eight-CPU performance.
- The release package must match its published SHA-256. The runner checks the corpus digest before and after testing. Each writer must produce repeatable v6 archive bytes in three creations per CPU limit. Both readers must accept both archives. Cross-version differences in compressed size are reported, including regressions.
- Each operation has its own warmup row numbered zero. The summary uses medians of two timed creations and four timed tests or extractions per combination. Writer and reader order rotates. The timer includes process startup. Output checks, setup and cleanup run outside it. Throughput uses original bytes divided by elapsed time. Peak memory is process peak working set on Windows and maximum RSS from GNU time on Linux.
- Compare changes within each host. Different CPUs, caching, background work and antivirus activity can affect timings. Repeat small leads on another quiet host before advertising them.

## Local checks

```sh
python -B benchmarks/paired-015/test_paired.py
```

For a full run, use Python 3.11+, a release build of the candidate and a checkout of the pinned Silesia ZIPs. Use a fresh output path. On Ubuntu install GNU time and leave enough space for a full restore on `/dev/shm`. The script writes several GiB of temporary output over the course of the full comparison. Use hosted runners for repeated runs.

To compare with the unmodified 0.14.0 package, run

```sh
python -B benchmarks/paired-015/paired.py --package QuarkFold-Linux-x64.tar.gz --candidate target/release/quarkfold --corpus corpus --out results
```

To compare with the preceding development build, start with a fresh worktree and separate Cargo output directories. The runner checks the baseline revision, clean checkout, distinct executable paths and baseline version.

```sh
git worktree add --detach ../qf-03f9972 03f99726b6b712634d3e8a5a44937ea14bae87e6
cargo build --manifest-path ../qf-03f9972/Cargo.toml --target-dir ../qf-03f9972/target --release --locked -p quarkfold
cargo build --target-dir target --release --locked -p quarkfold
python -B benchmarks/paired-015/paired.py --pinned-root ../qf-03f9972 --candidate target/release/quarkfold --corpus corpus --out results-pinned
```

On Windows substitute `QuarkFold-Windows-x64.zip` and `target/release/quarkfold.exe` as applicable. Each run produces `runs.csv` and `results.md`.
