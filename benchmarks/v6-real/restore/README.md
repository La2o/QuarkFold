# Windows v6 reader follow-up

[Detailed results](RESULTS.md) · [Mixed trials](mixed.csv) · [Saved archive](fixed.csv) · [Documents](documents.csv) · [Silesia](silesia.csv) · [Sources](sources.csv) · [Snapshots](versions.csv) · [Individual categories](groups.csv)

We compared three local release builds using v6 Balanced and eight workers on Windows 11 (Ryzen 7 9800X3D, NTFS). **Original** is `5525e09`, **before** is `0a06000` and **after** is the revised reader. Except for the saved-archive test, the trials create each archive and immediately extract it into a new folder. They measure full restoration to disk.

## Full backup

**The new reader took 4.42% longer to extract immediately after creation.** Both builds wrote exactly the same 6,149,435,741 bytes, saving 42.67% of the input. There was no compression change.

| Median of four measured runs | Before | After |
| --- | ---: | ---: |
| Create | 9.35 s | 9.54 s |
| Extract | 9.80 s | 10.23 s |
| Extract throughput | 1,044 MiB/s | 1,000 MiB/s |
| Peak working set, create | 183.55 MiB | 184.73 MiB |
| Peak working set, extract | 82.93 MiB | 82.88 MiB |

The revised reader won one of four pairs on the 9.99 GiB mixed backup. Both builds ran faster towards the end of the study. These results do not support a blanket speedup claim. The writer did not change, so variation in creation times also gives a sense of run-to-run noise.

**Extracting a saved backup** took 11.76 s before and 11.72 s after (-0.34% in elapsed time). The older reader created a single archive. Each build extracted it once to warm up, then six times in alternating order, always into a new folder. Median peak working sets during extraction were 82.99 and 83.06 MiB respectively. We verified each restored tree and checked that the archive hash stayed constant.

The source tree took 2.50 vs 2.53 seconds, split three wins each. Four project snapshots went from 24.51 to 23.74 ms with seven wins in eight pairs. The individual category screen has only two measured pairs per category. Its document medians went in the opposite direction to the longer study below (574 to 846 ms). Keep the document improvement provisional until it repeats on a second machine.

## The two target workloads

| Median extraction | Original | Before | After | After vs before | Wins vs before |
| --- | ---: | ---: | ---: | ---: | ---: |
| Documents, 812 files | 681.67 ms | 764.37 ms | 678.14 ms | −11.28% | 13/18 |
| Silesia, 12 files | 70.57 ms | 69.61 ms | 69.36 ms | −0.36% | 16/24 |

Documents returned to roughly the original speed. Median times within the CLI fell from 756 to 669.5 ms against the preceding build. The paired time change was −39.21 ms. Silesia's difference of 0.25 ms is too small to call a repeatable speedup. Its median peak working set during extraction increased by 0.16 MiB against the preceding build.

## What changed

- Windows writes short runs of independent files directly from a checksum-verified frame. Only files count toward the threshold for using the existing worker pool. Directory creation stays in order.
- Indexed Windows restores try creating the file first, then create missing parents only when necessary. The retry applies only to the file open. An error applying a Windows download mark still fails the restore. Indexed output buffers are capped at the smaller of the entry size and 128 KiB.
- When reconstructing files from earlier sections, the reader reuses one buffer up to 256 KiB per recipe. It can skip a seek if the next range starts at the existing cursor.
- A growing Zstandard input buffer can reserve space based on up to eight future uses of the same queue slot. The hint is limited by the current raw frame and twice the packed size before rounding to 64 KiB. Only the current payload is read. The writer and format are unchanged.

## Why the order matters

The [prior study](../reader/README.md) had conflicting document results. We now run all six permutations of three builds on documents and Silesia. Every build occupies each position equally often. Each measured round includes one run per build. We report the change between separate medians, the median of the differences within rounds, and the number of rounds won. A small difference in a single study is not a guarantee for other machines.

The process timer includes launch and exit. The CLI timer is rounded to milliseconds and measures work after initialization. Round zero is an excluded warmup. Runs are serial, with normal Windows caching. The harness checks archive SHA-256 against the first archive in each case and compares every restored path, entry type and file byte to the source after the timer stops.

The [local sample](../README.md#what-the-benchmark-measures) was rebuilt with the same roots, quotas and seed. It includes 5,274 whole files, 4,581 directories including the root and 10,726,377,619 input bytes. Modification times on reconstructed directories can change the archive index. Compare hashes across builds within the same test. We recorded only aggregate data. Category trials are diagnostic, use two measured pairs each and do not sum to the combined backup.

## Reproduce with your own data

Follow the [sample setup](../README.md#assemble-a-mix). Save three CLI builds in a local work directory and place the two public controls there as described in the [original method](../README.md#run-on-another-folder). Use a fresh output name for every CSV. From the repository root in PowerShell run the commands below.

```powershell
$w = 'artifacts/local-comparison'
$b = 'benchmarks/v6-real'
$opts = @('--before', "$w/before.exe", '--after', "$w/after.exe", '--work', $w)
$three = @('--original', "$w/original.exe", '--all-orders')
python -B "$b/run.py" @opts @three --source "$w/silesia" --rounds 24 --csv "$w/silesia.csv"
python -B "$b/run.py" @opts @three --source "$w/mix/Documents" --rounds 18 --csv "$w/documents.csv"
python -B "$b/run.py" @opts --source "$w/mix/Sources" --rounds 6 --csv "$w/sources.csv"
python -B "$b/run.py" @opts --source "$w/versions" --rounds 8 --csv "$w/versions.csv"
python -B "$b/run.py" @opts --source "$w/mix" --rounds 4 --csv "$w/mixed.csv"
python -B "$b/run.py" @opts --source "$w/mix" --groups --rounds 2 --csv "$w/groups.csv"
python -B "$b/restore.py" @opts --source "$w/mix" --whole --rounds 6 --csv "$w/fixed.csv"
python -B "$b/report.py" --fixed "$w/fixed.csv" --published-labels --paired "$w/mixed.csv" "$w/documents.csv" "$w/silesia.csv" "$w/sources.csv" "$w/versions.csv" "$w/groups.csv"
```

Omit `--published-labels` if your groups differ from the seven documented categories. The report also accepts the earlier CSVs without CLI timing fields.
