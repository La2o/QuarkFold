# V6 on a mixed 10 GiB backup

**[1 GiB tests with the sample and outputs in RAM](low-write/README.md)** · Compares 19 categories and the mixed folder. Separates in-memory verification, CLI verification and full restore.

**[Earlier Windows extraction memory and table-data tests](memory/README.md)** · The new reader reduced peak memory on the mixed backup by about 1.8 MiB. Full restores were faster, but tables were slower.

**[Previous Windows backup and source-code results](pipeline/README.md)** · Full extraction after creation took 2.05% less time, saved-archive extraction took 1.66% less time and compressed bytes were unchanged.

**[Previous comparison of document, Silesia and full restores](restore/README.md)** · Includes all six build orders and CLI timings.

**[Follow-up with three builds and longer document and source tests](reader/README.md)** · The original comparison follows below.

**A 5.73 GiB archive, byte-identical in both builds.** On this Windows PC the final v6 changes saved about a second on a full restore and about 10 MiB of peak memory during creation. This is a local development comparison. The installed 0.10.0 app is unchanged.

| Median of four runs | Before | Revised | Change |
| --- | ---: | ---: | ---: |
| Create | 7.89 s | ✅ 7.71 s | −2.26% |
| Peak working set during creation | 192.45 MiB | ✅ 182.57 MiB | −5.14% |
| Extract to a new directory | 10.93 s | ✅ 9.88 s | −9.62% |
| Peak working set during extraction | 83.04 MiB | 82.86 MiB | −0.22% |

There were 10,726,377,619 input bytes and 6,149,436,435 archive bytes, saving 42.67%. By size and SHA-256, 309 files were repeats accounting for 565.28 MiB of original data. Speed varied. The revision finished first in three out of four pairs for each operation. The slowest relative results were +0.33% for creation and +2.85% for extraction. Creation used less peak memory in all four pairs. The extraction memory change was small.

[All results](RESULTS.md) · [Mixed trials](mixed.csv) · [Separate groups](groups.csv) · [Fixed archives](fixed.csv) · [Silesia](silesia.csv) · [Snapshots](versions.csv)

## Which changes helped?

The encoder reuses Zstandard workspaces on active workers, keeps the queue depth and frame order, and releases the collection path set before compression. Patch construction and restoration reuse their output buffers. The indexed reader checks directory entries once and reuses those validated names. These changes preserve the v6 layout and existing compression choices.

In the [initial run](initial.csv), creation went from 7.92 to 7.82 seconds and peak creation memory fell from 192.50 to 183.33 MiB. Extraction went from 9.84 to 9.94 seconds. Several [individual groups](initial-groups.csv) also slowed down. We then skipped redundant parent directory creation in the indexed reader and used up to four workers to apply Windows directory times after writing all files on large trees. Serial metadata restoration remains available with one requested worker.

The baseline itself varied by over a second between runs. Compare the final build with the baseline run alongside it. The observed difference between the two experiments cannot be attributed to the timestamp change alone. Public controls also had tradeoffs. Silesia extraction was essentially unchanged, and peak creation memory for the four snapshots rose from 63.44 to 63.80 MiB.

### Where the new build was slower

With a fixed archive for each group, source code took 4.41% longer to restore across six measured pairs. Documents took 17.61% longer, so we ran [24 additional pairs](documents.csv). The document medians were 612.78 ms before and 725.78 ms after (+18.44%). Both builds often finished near either 580 or 850 ms. The revision won 11 of 24 pairs and the median difference within a pair was +0.86 ms. Splitting the measurements into two sets and taking their medians can magnify a change between these clusters. Treat documents and source code as possible regressions until we can isolate the cause.

Across the initial and final builds, controls and fixed-archive checks, all 288 extractions including warmups passed an independent comparison of paths, entry types and file bytes. The Windows tests also checked directory timestamps separately.

## What KittenRed suggests for v6

[KittenRed’s format](https://github.com/FedNazar/KittenRed/blob/master/FORMAT.md) separates groups of commands from literals and offsets. Its [decoder](https://github.com/FedNazar/KittenRed/blob/master/lib/src/decompressor.c) picks an implementation for the processor at runtime. Its [encoder settings](https://github.com/FedNazar/KittenRed/blob/master/lib/include/KittenRed/compressor.h) include a minimum saving before compressing a block. Its [reported single-core codec numbers](https://github.com/FedNazar/KittenRed#benchmarks) are a different measurement from restoring a real tree to disk.

We tested the 128-byte saving threshold on the mixed backup. Of 2,175 v6 frames, 495 were already stored raw. **Zero** compressed frames saved less than 128 bytes. Applying that margin at v6 frame boundaries would have changed nothing here. KittenRed’s segment boundaries differ. V6 keeps its existing size rule.

There were 7,925 copy commands across 123 patch frames. These commands reconstruct 162,268,342 bytes, about 1.5% of the original input. That excludes whole-file and section references. Two ideas are worth testing on versioned backups. Batch validation of copy commands in the reader, and choose cheaper copies when two matches have the same encoded cost. V6 copies from earlier frames, so the best distance may differ from a codec that copies from its current output. Require a portable path and measure a copy-heavy workload as well as the whole backup. No KittenRed code or new format was added.

The diagnostic uses the actual v6 writer and tests the archive before counting headers. Reproduce it with `python -B benchmarks/v6-real/frames.py --cli "$work/after.exe" --source "$work/mix" --work $work`.

## What the benchmark measures

The local mix contains 5,274 intact files in 4,581 directories including the top-level folder. Original files stayed in place. This sample combines actual project data, software installations, dependency sources and application release packages. The inputs are private. Only aggregate counts, timings, memory and archive sizes are recorded in this repository. Different source trees produce different results.

| Group | Target MiB | Examples |
| --- | ---: | --- |
| Applications | 1,536 | Executables, libraries, Python extensions |
| Archives | 2,048 | ZIP and XZ files |
| Documents | 768 | Office files, PDFs, photos, text |
| Media | 3,072 | AVI and MP4 video |
| Packages | 768 | Release builds and installation packages |
| Sources | 512 | Python, Rust, C and headers |
| Tables | 1,536 | CSV, Parquet and NumPy archives |

The target was 10 GiB. The sampler shuffles candidates with seed 610 and prioritizes large files in the remaining slots to stay near the byte budget. It keeps relative paths and timestamps, excludes files above 512 MiB and skips names longer than 152 characters relative to the parent of each input root. It neither truncates nor duplicates files to fill space. Packages fell about 10.53 MiB short. This deliberately mixed workload does not model a single giant file or a random desktop population.

### Controls

- Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1. Both release builds used the same lockfile. The baseline was `212c2e4`. Each CLI used v6 Balanced with eight requested workers and the normal memory policy. Each trial ran alone on the same drive.
- One excluded warmup per build and case. Alternate the first build each round. Compare four measured pairs for the complete folder, two per category and eight for each public control. Group timings are separate tests. They do not sum to the mixed run because grouping affects compression and reuse.
- In the main comparison each trial creates a new archive and then extracts it to a new directory. Timers include startup, I/O and the built-in checks. They exclude archive SHA-256 and an independent comparison of all paths, entry types and file bytes. Changes to the archive signature or hash abort a case. Windows caches remain active. Cold starts and removable drives can behave differently.
- For the separate extraction check, create one archive per group with the baseline. Restore it with both executables for one warmup and six measured pairs, reversing the starting order from the main comparison. Repeat with 24 measured pairs for documents.
- Report the median elapsed time and median process peak working set for each operation. Throughput is original MiB divided by elapsed seconds. A check marks the higher observed throughput. Small differences may be noise, especially with two pairs. Treat the individual groups as diagnostics.
- No private paths, manifests or archive fingerprints are needed to share the timing CSVs. Review any logs for private information before sharing them.

## Run on another folder

Use Python 3.11 or newer and two independently built CLI executables. From the repository root in PowerShell, choose a work folder outside the input, with space for the sample, a temporary archive and a complete extraction. The commands below assume the binaries have already been saved in that work folder.

```powershell
$b = 'benchmarks/v6-real'
$work = 'artifacts/local-comparison'
$opts = @('--before', "$work/before.exe", '--after', "$work/after.exe", '--work', $work)
python -B "$b/run.py" @opts --source "$work/mix" --rounds 4 --csv "$work/mixed.csv"
python -B "$b/run.py" @opts --source "$work/mix" --groups --rounds 2 --csv "$work/groups.csv"
python -B "$b/restore.py" @opts --source "$work/mix" --csv "$work/fixed.csv"
python -B "$b/restore.py" @opts --source "$work/mix" --group 3 --rounds 24 --csv "$work/documents.csv"
python -B "$b/report.py" "$work/mixed.csv" "$work/groups.csv" --fixed "$work/fixed.csv"
```

Use any stable folder for `--source`. The optional `--groups` run expects only subdirectories at the top level and numbers them in sorted order. Each CSV must be new. The timer uses Windows peak working set counters. Platforms without these counters leave peak columns blank.

### Assemble a mix

Alternatively, run the sampler before the comparison. Pass ordinary, non-overlapping folders that you are comfortable copying. Repeat flags for additional roots. The seed and the order of the roots both affect selection. Preview first. Omit `--preview` to copy files into a new directory. The sampler makes real local copies and keeps them for reruns. It does not redact sensitive content. Keep this folder private.

```powershell
python -B "$b/sample.py" --preview --output "$work/mix" --data 'D:\Data' --apps 'D:\Programs' --code 'D:\Sources' --packages 'D:\Packages'
```

For the two controls use the full [Silesia folder](../restore-010/README.md) and the four snapshots created by `python -B scripts/project_versions.py "$work/versions"`. Run each separately with `--rounds 8`. Use `--published-labels` only for the exact seven categories above.
