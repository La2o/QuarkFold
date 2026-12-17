# Windows v6 restore with concurrent directory creation

[All results](RESULTS.md) · [Design trials and rejected changes](TRIALS.md) · [Previous measurements](../restore/README.md)

**The 9.99 GiB backup restored in 8.37 seconds at 1,222 MiB/s immediately after creation.** The new reader was quicker in all three rounds against both earlier builds. The first win against the previous build was just 3 ms. All 12 full archives including warmups had identical SHA-256 digests and sizes of 6,149,436,112 bytes, saving 42.67% of the input.

| Median extraction after creation | Original `0a06000` | Before `8f47021` | After | Time vs before | Wins vs before |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full backup | 8.661 s | 8.546 s | ✅ 8.370 s | −2.05% | 3/3 |
| Source code | 1.889 s | 1.810 s | ✅ 1.752 s | −3.18% | 4/6 |
| Documents | 516.60 ms | 621.01 ms | ✅ 505.16 ms | −18.66% | 5/6 |
| Silesia | 66.38 ms | 65.24 ms | ✅ 65.12 ms | −0.19% | 3/6 |
| Four project snapshots | 20.04 ms | ✅ 19.78 ms | 19.99 ms | +1.03% | 1/6 |

A check marks the lowest measured median. The reader saved 175 ms on the mixed backup and 57 ms on the source tree against the previous build. Peak working set on the mixed restore rose from 83.02 to 84.34 MiB. Median creation went from 7.089 to 7.082 seconds. Silesia was effectively tied. The snapshot difference was 0.21 ms. Document times varied enough that the gain should be treated as provisional, especially since the new reader split its six rounds evenly with the original.

**Saved archive.** Alternating between the two readers on a single 5.73 GiB archive, extraction went from 11.209 to 11.023 seconds (−1.66%). The new reader won four of four pairs. The different workload and cache conditions make these absolute timings unsuitable for comparison to the create-then-restore run.

**Limitations.** Only two pairs per category were measured in the separate screen. Six categories had lower median times, including source code (−6.56%) and documents (−23.63%). Tables took 5.28% longer and lost both pairs. Repeat that comparison before drawing a conclusion.

All 148 restores in the final study and 106 in the development trials passed byte comparison, including warmups.

## What changed

For Windows v6 restores with at least 1,024 directories, at least one directory per four entries, three available workers and multiple frames, one worker creates directories while files are written. If a parent is still missing, the file writer can create it. Parent creation is idempotent. File creation remains exclusive. The staging directory is published only after both jobs succeed and all checksums pass. Directory timestamps are applied last. Small trees, verification and selective extraction skip the extra worker.

Within a verified frame, short file batches now distribute work evenly across up to four writers with at least two files per writer. Trees with more directories than files retain streaming writes. Recycled Zstandard input buffers retain their initialized storage and the decoder reads exactly the declared compressed bytes for each frame. The writer, archive format and checksum rules are unchanged.

## How we measured

Windows 11, Ryzen 7 9800X3D, NTFS, local release CLIs, v6 Balanced, eight requested workers. [Earlier study](../restore/README.md) · [Workload definitions](../README.md#what-the-benchmark-measures).

The rebuilt private sample has 10,726,377,619 bytes in 5,274 files and 4,581 directories, counting the root. Folder timestamps can change between studies. We compare archive SHA-256 digests within each case, then compare all restored paths, types and file bytes with their sources after stopping the timer. Only aggregate measurements are included.

All timed jobs ran sequentially with normal Windows caching. One warmup per build was verified and excluded. The full creation and extraction trial rotates three builds across the three positions. Source code, documents, Silesia and four project snapshots use all six orders. The saved backup and separate category tests alternate two builds. A win counts the faster extraction in the same round. Small differences can reverse between sessions. The development trials used the same machine and inputs, so the final tests do not establish performance on other computers.

## Reproduce on a local folder

Use the [sampling instructions](../README.md#assemble-a-mix) or supply an existing ordinary folder. Follow the [setup for public controls](../README.md#run-on-another-folder) for Silesia and the snapshots. Place the three Windows release CLIs in the working folder. Open PowerShell at the repository root and use fresh output paths.

```powershell
$w = 'artifacts/local-comparison'
$b = 'benchmarks/v6-real'
$opts = @('--work', $w, '--before', "$w/before.exe", '--after', "$w/after.exe")
$original = @('--original', "$w/original.exe")
python -B "$b/run.py" @opts @original --source "$w/mix" --rounds 3 --csv "$w/mixed.csv"
python -B "$b/run.py" @opts @original --source "$w/mix/Sources" --all-orders --rounds 6 --csv "$w/sources.csv"
python -B "$b/run.py" @opts @original --source "$w/mix/Documents" --all-orders --rounds 6 --csv "$w/documents.csv"
python -B "$b/run.py" @opts @original --source "$w/silesia" --all-orders --rounds 6 --csv "$w/silesia.csv"
python -B "$b/run.py" @opts @original --source "$w/versions" --all-orders --rounds 6 --csv "$w/versions.csv"
python -B "$b/restore.py" @opts --source "$w/mix" --whole --rounds 4 --csv "$w/fixed.csv"
python -B "$b/run.py" @opts --source "$w/mix" --groups --rounds 2 --csv "$w/groups.csv"
python -B "$b/report.py" --published-labels --paired "$w/mixed.csv" "$w/sources.csv" "$w/documents.csv" "$w/silesia.csv" "$w/versions.csv" "$w/groups.csv" --fixed "$w/fixed.csv"
```

The group command requires a source consisting entirely of folders. Omit `--published-labels` if your categories differ.
