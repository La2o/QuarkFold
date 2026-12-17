# V6 reader comparison on Windows

**The new reader restored 9.99 GiB in 9.21 seconds at 1,111 MiB/s.** Median time fell 1.21% from the preceding build and 3.57% from the original. All twelve mixed archives had identical SHA-256 digests and sizes of 6,149,435,944 bytes. The new reader finished first in two of three measured rounds. This is a small local result on a Windows 11 Ryzen 7 9800X3D with NTFS. Both public controls took slightly longer to restore. Silesia went from 69.58 to 70.53 ms and the four snapshots went from 21.79 to 22.00 ms.

[Full results and raw trials](RESULTS.md) · [Mixed backup](mixed.csv)

| Median | Original | Before | After |
| --- | ---: | ---: | ---: |
| Create | 7.064 s | ✅ 6.919 s | 6.930 s |
| Full extraction | 9.549 s | 9.321 s | ✅ 9.208 s |
| Peak working set on creation | 188.64 MiB | ✅ 177.44 MiB | 178.94 MiB |
| Peak working set on extraction | 83.06 MiB | ✅ 82.70 MiB | 82.85 MiB |

Across the reported studies, all 330 restores including warmups and the discarded duplicate trial passed the independent path, type and file-byte check.

The previous [mixed backup test](../README.md) flagged slower document and source restores. This run compares three Windows release builds from the same PC using v6 Balanced and eight requested workers.

- **Original** is `212c2e4`, before the first round of v6 changes.
- **Before** is `5525e09`, the build that showed the possible regressions.
- **After** is the reader in this change. It uses the same writer.

## Did the two slowdowns recur?

| Fixed archive | Control | Control ms | Current ms | Time change | Current wins |
| --- | --- | ---: | ---: | ---: | ---: |
| Documents | Original | 681.89 | 517.30 | −24.14% | 5/6 |
| Documents | Before | 543.17 | 533.83 | −1.72% | 21/36 |
| Source code | Original | 1,954.57 | 1,945.97 | −0.44% | 10/18 |
| Source code | Before | 1,988.77 | 1,928.79 | −3.02% | 10/12 |

The two large slowdowns from the first study did not recur in the pooled fixed-archive comparisons. **Treat source code as tied with the original.** A 0.44% difference on this PC is too small to call a repeatable gain. Documents varied substantially. The first 12 pairs against 5525e09 were 3.29% slower by median, the next 24 were 4.39% faster. A 24% improvement against the original in just six pairs is unlikely to generalize. Timing a different drive and computer remains useful.

### Restore immediately after creating an archive

Restoring an archive right after creation produced a different result. The first two pairs showed slower application and document restores. We repeated both target categories for eight more pairs. Across all ten pairs against 5525e09, documents went from 627.82 to 799.56 ms (+27.36%). Source code went from 2,243.32 to 2,207.63 ms (−1.59%). Both builds won five of ten for each category. This variation makes the short tests especially sensitive to which samples fall on either side of the median. In a separate nine-round comparison, we also tried sharing a verified slice with a duplicate in the same batch and loading earlier copies of up to 256 KiB in parallel. This extra change took 556.69 ms to restore documents compared with 534.27 ms for the reader we kept and 550.21 ms for 5525e09. The extra change was discarded. Pooling all 19 immediate document pairs for the retained reader gives 771.35 ms versus 627.00 ms (+23.02%). The median within-pair difference was −6.41 ms and the retained reader won 10 of 19. Some trials clustered near half a second and others near 0.8 seconds or more. The two ways of summarizing these timings disagree. **Document performance after creation remains unresolved.** [See each session and the pooled results](RESULTS.md#restore-immediately-after-creation).

All percentages compare median wall times within the same test. Each comparison uses its own paired trials, so the current build's median changes between rows.

## Reader changes

Inspired by [KittenRed’s layout](https://github.com/FedNazar/KittenRed/blob/master/FORMAT.md), the reader groups patch commands and reuses the earlier frame slices they reference. It checks all copy ranges before replaying the table. The 1,024-command test for selective extraction uses nine read requests for dependency discovery, down from 1,026. These are calls to the reader. Buffered I/O means the number of physical reads may differ.

The inverse byte shuffle has fixed-width loops for records of 2, 3, 4 and 8 bytes, and a general fallback for the other widths. The loops expose independent fields to the compiler for vectorization. Frames still pass their original length and CRC checks. Large staged copies use reads up to 256 KiB, with cancellation and progress checks on writes.

On Windows, multiple small files can share a checksum-verified frame. A batch handles at most 128 entries. Folders are created in order, the existing workers write the complete files, then the reader resumes. Files that span frames, archive references, single-worker jobs and trees with more folders than files use the streaming path. A failed write or final checksum still aborts the entire staged restore. The Windows tests include download marks, implicit parents, directory times, copies, a reference to a file section and a failed final checksum.

## Measurement controls

The same sampling script, roots and seed produced 5,274 files and 4,581 directories, including the root, totaling 10,726,377,619 bytes. The trees were rebuilt after the previous test. Directory timestamps can change the compressed index. The mixed archive was 491 bytes smaller than in the earlier study, which cannot be attributed to a codec improvement. Compare archive hashes **within** this run. The previous data set was deleted, so matching the old counts alone cannot establish identical source bytes across study dates.

All measured jobs ran serially. Round zero is a discarded warmup for each build and case. Caches remained active. Process time includes startup, file I/O and built-in integrity checks. An independent comparison of restored paths, types and bytes runs after the timer stops. Peak memory is process working set. The published CSVs contain aggregate timings and counts only. Use the [original benchmark instructions](../README.md#run-on-another-folder) to prepare a different local sample.

The full comparison rotates which of three builds goes first, with each position used once per build across the three measured rounds. The category and public controls alternate between two builds. Timings from separately packed categories do not sum to the complete backup. Directory layout, deduplication and Windows caching affect results.

The fixed archive tests alternate two readers on the same archive. Against 5525e09, both categories initially used 12 measured pairs. Against 212c2e4 they used six. We repeated the comparisons that still showed a slowdown, adding 24 document pairs against 5525e09 and 12 source pairs against 212c2e4. The [results](RESULTS.md) include both sessions and pooled measurements. These extra trials were chosen after seeing the first results. They check repeatability on the same machine.

## Tuning trials

In short tests against 5525e09, concurrent parent creation and file writes slowed source restores by 7.10% (two pairs). Creating directories in archive order reduced the observed gap to 2.07% (four pairs). Creating all directories up front by depth still took 3.43% longer (four pairs). The final build keeps directory-heavy trees on the streaming path. It also opens local output handles with write access only. No warning policy or security software was changed.

## Choosing equal-size matches

[KittenRed’s encoder](https://github.com/FedNazar/KittenRed/blob/master/lib/include/KittenRed/compressor.h) considers the cost of decoding match distances. Our [standalone experiment](../matches.py) asks a related question for QFold, where earlier references can themselves depend on earlier frames. It generates a 96 MiB file with 32 revisions of a shared binary asset, creates a v6 archive and constructs a second copy in a temporary directory. When two prior frames contain exactly the same bytes at the same offset, it chooses the one with the shorter dependency chain. The test leaves dictionary references alone.

Changing 20 of 31 references reduced maximum depth from 13 to four. Both archives were 4,162,731 bytes. Median extraction fell from 33.27 to 32.86 ms in [12 alternating pairs](matches.csv), with the alternative ahead in 10. The offline search cost is excluded. This synthetic input is designed to offer many equal-size choices. A gain of 0.41 ms here is insufficient evidence to spend extra creation time or change the stable writer. The experiment never edits an existing user archive.

## Repeat locally

Use the same sample and saved executables throughout. Choose a work directory outside the source tree. The [sampler](../sample.py) is optional. Start with a fresh path for each CSV. The commands below are PowerShell from the repository root.

```powershell
$b = 'benchmarks/v6-real'
$work = 'artifacts/local-comparison'
$common = @('--work', $work, '--source', "$work/mix", '--after', "$work/after.exe")
python -B "$b/run.py" @common --original "$work/original.exe" --before "$work/before.exe" --rounds 3 --csv "$work/mixed.csv"
python -B "$b/run.py" @common --before "$work/before.exe" --groups --rounds 2 --csv "$work/groups.csv"
foreach ($group in 3, 6) {
    python -B "$b/restore.py" @common --group $group --before "$work/before.exe" --rounds 12 --csv "$work/pair-$group.csv"
    python -B "$b/restore.py" @common --group $group --before "$work/original.exe" --rounds 6 --csv "$work/original-$group.csv"
}
python -B "$b/restore.py" @common --group 3 --before "$work/before.exe" --rounds 24 --csv "$work/documents-repeat.csv"
python -B "$b/restore.py" @common --group 6 --before "$work/original.exe" --rounds 12 --csv "$work/sources-repeat.csv"
foreach ($folder in 'Documents', 'Sources') {
    python -B "$b/run.py" --work $work --before "$work/before.exe" --after "$work/after.exe" --source "$work/mix/$folder" --rounds 8 --csv "$work/new-$folder.csv"
}
python -B "$b/matches.py" --cli "$work/after.exe" --work $work --csv "$work/matches.csv"
python -B "$b/report.py" --published-labels "$work/mixed.csv" "$work/groups.csv" --fixed "$work/pair-3.csv"
python -B "$b/report.py" --fixed "$work/matches.csv"
```

Group numbers follow the sorted list of source folders. Documents and Sources are 3 and 6 in this seven-category sample. Pass `--published-labels` only when the categories match. The Silesia and project snapshot controls use the same two-build `run.py` command without `--groups`, with their respective folders as `--source` and six measured pairs.
