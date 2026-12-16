# Compact PPMd extraction after 0.8.0

[All timings and memory peaks](RESULTS.md) · [First sweep](first.csv) · [Repeat](repeat.csv) · [Final repeat](third.csv) · [Discarded schedule](discarded.csv) · [Reader](../../crates/engine/src/qf/decoder.rs)

## Findings

**Calgary peak working set fell in all 72 measured pairs against the reuse reader.** Across the three passes the median fell from 28.82 to 27.11 MiB. The pre-reuse build still used 0.59 MiB less than the candidate. Canterbury dropped from 19.72 to 19.28 MiB.

Calgary’s earlier 1.3% time regression did not reproduce consistently. The candidate took 74.71 ms against 75.40 ms before reuse, with exactly 36 of 72 individual pairs faster. Against the reuse build it took 0.11% longer overall, ranging from 2.77% less time to 2.26% more across the three passes. Treat that as a tie. Canterbury took less time than the reuse build in all three passes. **7-Zip still restored both archives faster.** The QFold Small archives were smaller.

Every path and byte matched in 800 extractions, including 32 warmups and 192 measured runs of a discarded approach. Only the three sweeps of the final approach contribute to the pooled medians.

## What changed

The [previous comparison](../ppmd-reuse/README.md) measured a Calgary slowdown of 1.3% and 2.44 MiB more peak memory with eight requested threads. The earlier sweeps had found faster extractions, so we repeated the comparison with every possible order of four readers.

A worker in a compact batch takes the largest remaining PPMd payload. When it finishes a large frame, its next frame can be much smaller. Resetting the model reuses its 16 MiB allocation, which can keep previously touched pages resident. The new reader releases that allocation when its next packed payload is less than half the largest since allocation. A drop from 100 KiB to 75 KiB to 40 KiB therefore triggers a release even though neither individual step halved the payload. The threshold is a scheduling heuristic. The model order and memory, stream validation and checksums are unchanged. The writer and archive bytes for this test are fixed.

**Discarded attempt.** Charging a minimum cost per frame instead of a fixed surcharge reduced Calgary from four concurrent PPMd models to three. The trial took 66.14 ms versus 67.16 ms with unrestricted reuse but increased peak working set from 28.73 to 31.29 MiB. We kept the existing concurrency policy.

## Measurement

Windows x64, Ryzen 7 9800X3D, Rust 1.100.1 release profile, eight requested threads, automatic memory. Calgary and Canterbury were used for tuning. Every reader consumes an existing archive, with fresh process startup and output I/O included. Windows peak working set covers the entire process. File caches were warm. The [runner](run.py) verifies every restored path and byte separately from the timed extraction.

| Method | Reader |
| --- | --- |
| previous | Local build of `c1bb92a` before PPMd reuse |
| reuse | Local build of `423ab49`, reusing one allocation for all tasks in each compact PPMd lane |
| compact | Development reader with selective model release. Local CLI SHA-256 `c6dbab6faa1887e2dcc049268b6722b01ae7877cd5dbacbedd7f8b16f22b79c6` also includes concurrent writer development. |
| 7za | Standalone 7-Zip 26.06, solid 7z level 9 on its own archives |

Each sweep measured all 24 possible method orders once per corpus after a verified warmup of all four methods. The repeats shuffled those orders using two more seeds. Compare within each sweep because processor load can vary. Timings and memory are separate medians. The [report](report.py) checks every row against the original input and archive fingerprints from the [PPMd trials](../ppmd-reuse/final.csv), validates order and rejects missing, duplicated or unverified rows.

## Reproduce

Use 64-bit Python on Windows. Build each CLI with `cargo build --release --locked -p quarkfold` and save the programs under distinct paths. Extract [Calgary and Canterbury](../../BENCHMARKS.md#public-data) into directories named `calgary` and `canterbury`. Run in PowerShell from the repository root.

```powershell
$options = @('--calgary','artifacts/calgary','--canterbury','artifacts/canterbury',
    '--work','artifacts/compact-input','--previous','previous.exe',
    '--reuse','reuse.exe','--compact','compact.exe','--7za','7za.exe')
python -B benchmarks/compact-081/run.py @options --seed 1 --output artifacts/first.csv
python -B benchmarks/compact-081/run.py @options --seed 2 --output artifacts/repeat.csv
python -B benchmarks/compact-081/run.py @options --seed 3 --output artifacts/third.csv
python -B benchmarks/compact-081/report.py
```

Use the same work directory in all passes. The runner creates any missing archives. Fresh QFold Small and solid 7z archives can differ in metadata. For the exact recorded tests the archive copies matched the preceding comparison by SHA-256. The last command regenerates the committed tables from the recorded CSVs.
