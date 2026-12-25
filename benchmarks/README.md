# QuarkFold benchmarks

[**Development** · A second look at Balanced blocks](balanced-20/README.md)

[**0.15.0 development** · Balanced on 751 distinct files](balanced-18/README.md) · [All creation and extraction speeds](balanced-18/RESULTS.md) · [Previous comparison](unique-v6/README.md)

[Where 7-Zip Normal saves bytes](why-7zip/README.md) · [Balanced improvement plan](why-7zip/README.md#implementation-plan)

[**0.14.0 benchmarks** · Mixed backup, Silesia and Canterbury](presets/0140/README.md)

[How to reproduce the comparisons](../BENCHMARKS.md#reproduce) · [Sample data and sources](../BENCHMARKS.md#public-data) · [Run a comparison on your files](../README.md#compare-once-save-your-choice)

For the one-thread comparison, see [QFold Small and 7-Zip with PPMd and LZMA2](reliability-010/README.md). This test extracts a single archive containing the full Silesia directory. The [space saved per second](efficiency/RESULTS.md) report measures creation efficiency separately.

[Compact and Intel Mac retests](readers-010/README.md) compare identical Compact archives on two processors and separate v5 and v6 reader changes on Intel macOS.

[Silesia extraction follow-up](decode-010/README.md) compares v6 Balanced before and after the filter changes, plus v7 Compact, Fast and 7-Zip on individual files.

[V6 Balanced reader changes](restore-010/README.md) compare full extraction, verification, elapsed time and peak memory using identical archives on both builds.

## Pick a workload

| Question | Results | What to compare |
| --- | --- | --- |
| Can v7 match v6 Small’s compression? | [Standalone file results](v7-small/README.md) · [Patch recovery](v7-ordered-next/RESULTS.md) | Compare payload and restore time separately. The lab omits file metadata. |
| Can I extract a single stream faster? | [Small restore budget](single-restore/README.md) · [Calgary and Canterbury](compact-081/README.md) | Compare one-thread restores of newly encoded archives separately from memory improvements on existing archives. |
| Does v7 need to reread moved data? | [Short rotations and ordered writes](v7-rotation/RESULTS.md) | Check time, peak memory and reread bytes against earlier v7 and standalone v6. |
| How much space do I save per second? | [Four public corpora](efficiency/RESULTS.md) · [SQLite, ZIP, small files and Parquet](workloads-080/RESULTS.md) | Compare archive size and creation rate together. A negative rate means the archive grew. |
| Which decoders benefit from reuse? | [V6 rolling history](history-080/README.md) · [PPMd](ppmd-reuse/README.md) · [V7 recovery](v7-prefix/RESULTS.md) | Full extraction, memory and reread costs in development builds after 0.8.0. |
| How long does a full restore take? | [Small](full-070/RESULTS.md#full-extraction) · [Balanced](full-070/RESULTS.md#balanced-full-extraction) | Archive bytes, extraction time and peak working set on the same five collections. |
| How much does the computer matter? | [Hosted Windows](full-070/RESULTS.md#hosted-windows-full-extraction) · [Repeat run](full-070/RESULTS.md#hosted-windows-repeat) | The same workloads on another Windows machine. |
| What if I restrict parallelism? | [One requested thread](full-070/RESULTS.md#full-extraction-with-one-requested-thread) · [Single frames](full-070/RESULTS.md#single-frames-from-silesia) | A whole archive decoded with one requested thread and an input that fits in one frame are different tests. |
| Can I restore just one file? | [Selected files](selection-070/README.md) | Individual files from indexed QFold, solid 7z and non-solid 7z archives. |
| What if RAM is limited? | [Memory targets](full-070/RESULTS.md#silesia-memory-targets) · [Compact archives](compact-070/README.md) | Compare process peak memory alongside restore time. A worker memory target covers only part of process memory. |
| Do separate archives change the result? | [Twelve packages](full-070/RESULTS.md#separate-package-archives) | Each package gets its own archive. Grouping files can change both size and parallelism. |
| How do other archive programs compare? | [Cross-application methodology](../BENCHMARKS.md) · [Earlier comparison](v0.3.0/README.md) | Check the recorded application versions and settings before comparing numbers. |

## Reading the 0.7.0 results

The [full extraction study](full-070/README.md) compares development builds leading to 0.7.0. It uses warm-cache trials and reports medians. A green check identifies the best result in a measured column for that workload.

- **QFold Small** produced smaller archives than solid 7z level 9 on all five local collections. It extracted Silesia faster on the local PC. 7-Zip won the other four and the hosted Silesia comparison.
- **QFold Balanced** extracted all five faster locally, with larger archives than 7z. A faster restore can cost more storage.
- **Selected extraction** can benefit from parallel decoding while increasing peak memory. If you usually restore one file, start with the [per-file timings](selection-070/RESULTS.md).

The desktop **Benchmark** action measures creation and testing. Full extraction also creates files on disk. Compare results within a single table before drawing conclusions across machines or versions.

## Research and historical data

[Boundary selection](v6-split/README.md) and [v7 patch recovery](../QFOLD-V7.md) describe research workloads. The shipping default in 0.7.0 is v6 Balanced. A patch recovery measurement assumes access to a base archive.

Use each study’s linked source revision, input hashes, settings and raw data to reproduce it. For a new comparison, include the hardware, software versions, input identity, presets, thread counts, memory settings, verification method and repeated timings. Keep results for every tested method, including cases where QuarkFold loses.
