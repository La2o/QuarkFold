# V6 extraction memory and table data

**Lower peak memory and faster mixed restores on this PC. Table extraction still needs work.** The 9.99 GiB backup produced a 6,149,436,678-byte archive, saving 42.67%. All creation trials matched the control's SHA-256 digest within each workload. The installed release was unchanged.

[Retained reader and raw data](retained/RESULTS.md) · [Queue experiments](TRIALS.md) · [First comparison](RESULTS.md) · [Scheduling comparison](SCHEDULING.md)

## Retained reader versus c512abf

| Workload | Before | After | Time change | Wins | Peak MiB, before → after |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full backup after creation | 10.024 s | ✅ 9.173 s | −8.49% | 2/2 | 84.29 → 82.45 |
| Saved full backup | 9.139 s | ✅ 8.396 s | −8.12% | 2/2 | 84.31 → 82.50 |
| Tables after creation | ✅ 634.07 ms | 668.97 ms | +5.50% | 4/8 | 55.96 → 55.73 |
| Saved tables | ✅ 645.49 ms | 684.71 ms | +6.08% | 2/6 | 56.00 → 55.68 |
| Source code | 1.877 s | ✅ 1.864 s | −0.68% | 3/4 | 38.89 → 37.68 |
| Documents | ✅ 677.24 ms | 698.80 ms | +3.18% | 2/4 | 75.56 → 75.21 |
| Silesia | ✅ 75.45 ms | 75.96 ms | +0.68% | 3/6 | 45.63 → 45.35 |
| Four snapshots | ✅ 23.05 ms | 23.21 ms | +0.71% | 4/6 | 26.09 → 25.84 |

Checks mark the lower median elapsed time. Wins count faster extractions within paired rounds. These can disagree, particularly on small samples. The two full-backup comparisons each have only two pairs. Earlier runs of the candidate schedules varied substantially. The size of the improvement needs replication. Median creation time on the mixed folder rose from 7.83 to 7.98 seconds, with no writer change.

We measured the two scheduling choices before combining them. The first candidate kept short writes on the reader thread. The second allowed smaller writer groups whenever directory creation ran concurrently. The final build allows those smaller writer groups only on wide trees, using the existing 1,024-directory threshold. The fresh tests above cover that exact build. The workload used to select the settings also appears in the final comparison. Test another machine and dataset before generalizing.

The table sample consists of 513 files and 242 folders totaling 1.50 GiB. Timings went in opposite directions in different runs. Earlier saved-table gains did not hold in the final comparison. A useful next test is to time frame decoding separately from file writes and metadata on multiple table collections.

The [two-pair category screen](retained/RESULTS.md#separate-categories) showed longer median times in six of seven categories. The largest increases were documents (+29.13%), tables (+25.40%) and media (+11.32%). Those quick checks are independent of the longer trials. Do not infer a general speedup from the mixed backup alone.

All 134 final restores and 412 earlier development and comparison restores including warmups matched their source trees. [First comparison](RESULTS.md) and [scheduling comparison](SCHEDULING.md) use intermediate readers and different timings. The table above only includes the final build.

## How the reader changed

- Full and selective indexed restores look up recipe sources in the checked directory. A source must be an earlier ordinary file of at least 64 KiB. Streaming formats keep their original lookup table. This avoids building a second map of file names during full indexed restores.
- The concurrent Windows folder worker keeps no list of joined output paths. After the files and directories finish and the payload passes verification, a bounded timestamp pass uses the index directly. Other Windows indexed restores can apply directory timestamps in parallel from 128 directories.
- On eligible Windows v6 trees, a folder worker can run when at least a quarter of the entries are folders and there are either 1,024 folders or at least 128 folders with 1 GiB of original data. This uses one of the requested workers, requires at least three workers and skips single-frame archives. During concurrent folder creation the reader can use a smaller group of writers for short file batches. Otherwise it waits for at least two files per available writer, up to four writers, before handing them off.
- When indexed v6 payloads average at least 512 KiB per frame including framing, an 8 KiB read buffer replaces the 256 KiB read buffer. This limits the amount copied for short headers. [Alternative queue sizes](TRIALS.md) saved more RAM but had inconsistent extraction performance.

The writer, checksum checks and archive format are unchanged. The peak figures measure total process working set during extraction. They include the reader, libraries and operating system effects and do not measure total machine memory.

## How we tested

The same Windows 11 machine used a Ryzen 7 9800X3D, NTFS and the local release CLI with v6 Balanced and eight requested workers. [Previous study](../pipeline/README.md) · [Workload definitions](../README.md#what-the-benchmark-measures).

We rebuilt the local sample of 10,726,377,619 bytes, 5,274 files and 4,581 directories counting the root. Directory timestamps can differ between studies. Within each creation test, archive SHA-256 digests must match across builds. The saved-archive checks use one archive created by the control and confirm its digest after the last restore. After every timed extraction the harness compares the paths, entry types and every file byte against the source. Only aggregate measurements are included.

Runs were serial with normal filesystem caching. We verified one warmup per build in each case and excluded it from medians. The final comparisons alternate which of two builds ran first. The earlier three-build studies rotated the three positions on the mixed folder and used all six orders on the smaller workloads. Compare results within the same workload and session. Machine throughput changed over the course of testing. Small differences need replication.

## Reproduce on a local folder

Use the [sampling instructions](../README.md#assemble-a-mix) or supply an existing ordinary folder. Follow the [setup for public controls](../README.md#run-on-another-folder) for Silesia and the snapshots. Place the previous c512abf CLI at before.exe and the revised CLI at after.exe in the working folder. The commands below use these two readers. Our three-build runs also included 8f47021 in the first comparison or the intermediate reader in the scheduling study. Open PowerShell at the repository root and use fresh output paths.

```powershell
$w = 'artifacts/local-comparison'
$b = 'benchmarks/v6-real'
$opts = @('--work', $w, '--before', "$w/before.exe", '--after', "$w/after.exe")
python -B "$b/run.py" @opts --source "$w/mix" --rounds 2 --csv "$w/mixed.csv"
python -B "$b/run.py" @opts --source "$w/mix/Tables" --rounds 8 --csv "$w/tables.csv"
python -B "$b/run.py" @opts --source "$w/mix/Sources" --rounds 4 --csv "$w/sources.csv"
python -B "$b/run.py" @opts --source "$w/mix/Documents" --rounds 4 --csv "$w/documents.csv"
python -B "$b/run.py" @opts --source "$w/silesia" --rounds 6 --csv "$w/silesia.csv"
python -B "$b/run.py" @opts --source "$w/versions" --rounds 6 --csv "$w/versions.csv"
python -B "$b/restore.py" @opts --source "$w/mix" --whole --rounds 2 --csv "$w/fixed.csv"
python -B "$b/run.py" @opts --source "$w/mix" --groups --rounds 2 --csv "$w/groups.csv"
python -B "$b/restore.py" @opts --source "$w/mix" --group 7 --rounds 6 --csv "$w/fixed-tables.csv"
python -B "$b/report.py" --published-labels --fixed "$w/fixed-tables.csv"
python -B "$b/report.py" --published-labels --paired "$w/mixed.csv" "$w/tables.csv" "$w/sources.csv" "$w/documents.csv" "$w/silesia.csv" "$w/versions.csv" "$w/groups.csv" --fixed "$w/fixed.csv"
```

Group 7 is Tables in this sample. Change it to the one-based position of your table folder in sorted order. The group command requires a source consisting entirely of folders. Omit `--published-labels` if your categories differ.
