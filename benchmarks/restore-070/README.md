# QuarkFold 0.7.0 development benchmarks

[Full tables with ✅ winners](RESULTS.md) · [Source for this run](https://github.com/La2o/QuarkFold/commit/e8d463a50e21a16d77fb272d437809b39b31e484) · [Hosted run](https://github.com/La2o/QuarkFold/actions/runs/49566234717) · [V7 recovery study](../../QFOLD-V7.md#recovering-two-versions-with-a-bounded-cache)

The v6 decoder limits the number of active PPMd models on compact Small archives and starts the larger PPMd payloads first. Frames still go to the output in their original order. **The main gain was lower peak memory on automatic settings.** The writer and the archive format are unchanged. All eleven paired creation cases matched the previous release's size.

## Existing Small archives

The following are medians from six rotated rounds on this PC. Each comparison uses the same archive for both readers. A ✅ marks the lower measurement. See [all local rows](RESULTS.md#small-restores-on-the-development-pc) for other budgets and corpora.

| Input | Target | 0.6.0 ms | Candidate ms | 0.6.0 peak MiB | Candidate peak MiB |
| --- | --- | ---: | ---: | ---: | ---: |
| Canterbury | 64 MiB | 60.02 | ✅ 49.02 | ✅ 56.86 | 58.66 |
| Calgary | 64 MiB | 84.13 | ✅ 76.73 | ✅ 56.45 | 58.65 |
| Canterbury | Auto | ✅ 49.05 | 49.06 | 90.48 | ✅ 74.48 |
| Calgary | Auto | 76.32 | ✅ 74.51 | 106.46 | ✅ 74.67 |

Results depended on the workload. When restoring immediately after creation, Small used less memory on the Python source set (119.31 to 71.36 MiB) with similar time. On Canterbury and Calgary it used less memory but took 7.7% and 3.9% longer respectively. Balanced full Silesia extraction was within 1% of the baseline. Restoring only its largest member took 67.33 ms vs 63.22 ms. See [new archives](RESULTS.md#new-archives) and [Balanced restores](RESULTS.md#balanced-restores).

In a [30-round repeat](RESULTS.md#repeat-on-the-smaller-corpora), the candidate restored both collections faster in every pair at 64 MiB. Median time fell by 17.7% on Canterbury and 9.5% on Calgary, with about 2 MiB more peak memory. At automatic settings Canterbury was 2.1% slower and Calgary 1.3% faster. Peak memory savings persisted. At 256 MiB the candidate was slightly slower on both. Keep these results separate from the immediate post-create tests.

## Other tools

- **Size and speed are different goals.** In the [nine-setting comparison](RESULTS.md#other-archivers), Small produced the smallest archive on Canterbury, Calgary and Large. Fast had the lowest median creation time on each. Choosing Fast gives up some of Small's size savings.
- **7-Zip** restored faster than the candidate in 11 of 15 local Small comparisons. QFold was quicker on the office sample at each budget on both machines. The previous reader was also faster than 7-Zip on that sample. For full Silesia the candidate narrowly beat solid 7z at 256 MiB locally (1,098 vs 1,115 ms). On [hosted Windows](RESULTS.md#small-restores-on-hosted-windows), 7-Zip was faster on Silesia at every setting in this trial. Hosted 7z reported about 15 MiB even for full Silesia. Our measurement covers the launched process alone, so the hosted comparison omits the 7z memory ranking. The hosted inputs check the wider workload and do not independently establish the Calgary or Canterbury memory gains.
- **XZ Extreme** produced a 48,447,820-byte TAR.XZ on Silesia. QFold Small produced 46,085,463 bytes. Small created that archive in 24.08 s vs 57.59 s, then restored it in 1.43 s vs 1.10 s. [Raw public corpus rows](public.csv)
- **TAR + Zstandard** with QuarkFold's Balanced settings beat QFold Balanced on creation time for many individual files. Across 45 files QFold was smaller on 40, faster to create on 17 and faster to restore on 29. [Individual rows](individual.csv)

## Experiments

The [adaptive split experiment](../v6-split/README.md) used the older reader to isolate the layout. A [repeat with this candidate](RESULTS.md#split-trial-with-the-candidate-reader) cut restore time on the proposed splits but all three public inputs grew by 1.27–4.26%. The guard rejected every one. Only the synthetic transition saved bytes and time together. These proposed splits are test-only.

[Two-version v7 recovery](../../QFOLD-V7.md#recovering-two-versions-with-a-bounded-cache) reduced the time to recover ten real patches by a median 20.6%. A separate full v6 archive still restored faster for each of them. This lab has its own results and is excluded from the v6 tables.

## How to read the tables

- [Measured results](RESULTS.md) contains the comparisons and links each group to its raw rows. ✅ identifies the lowest median per metric within that group. Differences of a few milliseconds can be noise. Warm file caches, process startup, antivirus activity and host load can all affect the numbers. No scanner settings were changed.
- **Small on existing archives** uses an archive made once with the published 0.6.0 CLI, eight requested threads and a 256 MiB writer budget. The candidate and 0.6.0 read exactly the same bytes at three memory settings. 7-Zip uses a separate solid level 9 archive of the same files with eight requested threads. The QFold memory target controls worker allocations. It does not cap process memory or configure 7-Zip. Rotated runs follow one warmup per reader. Each row's source creation values refer to that single setup operation.
- **Balanced** also measures selection of the largest file. The 128 MiB deterministic noise case contains a single member. For **new archives**, each build creates and extracts its own output. The two synthetic inputs in that table are numeric text and a 256 MiB mixed file. Python package sources are from Python 3.12.10. The office sample is one member of Silesia, so these inputs overlap.
- **Other archivers** includes all QFold presets, 7-Zip 26.06 levels 5 and 9, RAR 7.23 levels 3 and 5 with default non-solid behavior, Zstandard 1.5.7 level 3 and XZ 5.8.4 level 9 extreme. These runs request eight threads except XZ extreme, which requests 24. Zstandard and XZ include GNU tar 1.35 for creation and extraction. Peaks for a pipeline sum the process peaks, which can occur at different times. The separate test command checks the compressed stream. All extracted files must also match. These settings have different speed and size goals.
- **Extended groups** repeat the [four earlier suites](../v6-followup/EXTENDED.md) with the same harness, three rotated rounds and no excluded warmups. Tool lists vary. The preset sweep includes uncompressed TAR on Calgary. Synthetic cases isolate specific patterns. The familiar public inputs have been used during tuning.
- Times are wall-clock milliseconds through process exit. Every timed restore writes to a fresh destination. Verification checks paths and file bytes outside the timer. File system metadata is outside this comparison. Peak working set is measured by Windows per process.

## Reproduce

Use the [pinned inputs and tool setup](../../BENCHMARKS.md#reproduce), the [0.6.0 Windows CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.6.0), Python 3.12 and PowerShell 7.4 or newer. The local system was Windows x64, Ryzen 7 9800X3D, 64 GiB RAM. Run from the repository root and substitute local paths. Keep HatchZip on PATH. Output files below go to a separate folder.

```powershell
cargo build --workspace --release --locked
$old = "$env:LOCALAPPDATA\Programs\QuarkFold\quarkfold.exe" # confirm 0.6.0
$now = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$work = 'artifacts/restore-repeat'
$names = 'artifacts/canterbury','artifacts/next/data/calgary','artifacts/next/data/large'
$tools = '--7za',$seven,'--rar','artifacts/rar-723/Rar.exe','--tar','C:\Program Files\Git\usr\bin\tar.exe','--xz','C:\Program Files\Git\ucrt64\bin\xz.exe','--zstd','artifacts/fair/external/zstd-v1.5.7-win64/zstd.exe'
New-Item -ItemType Directory -Path "$work/office"
Copy-Item -LiteralPath 'artifacts/silesia/ooffice' -Destination "$work/office"
python -B scripts/v6_restore_compare.py $old $now @names "$work/office" artifacts/silesia --seven $seven --memory 64 0 256 --runs 6 --work $work > "$work/small.csv"
python -B scripts/v6_restore_compare.py $old $now @names artifacts/silesia --noise-mib 128 --selection --preset balanced --runs 4 --work $work > "$work/balanced.csv"
python -B scripts/v6_candidate.py $old $now @names --work $work > "$work/paired.csv"
python -B benchmarks/v6-followup/run.py formats $now @names @tools > "$work/formats.csv"
python -B scripts/v6_split.py $now @names --mixed --runs 12 --work $work > "$work/split.csv"
foreach ($group in 'public','levels','individual','synthetic') {
    python -B scripts/archive_trials.py $group $now @tools --bsdtar C:\Windows\System32\tar.exe > "$work/$group.csv"
    if ($LASTEXITCODE) { throw "Failed $group" }
}
python -B scripts/v6_restore_compare.py $old $now artifacts/canterbury artifacts/next/data/calgary --memory 64 0 256 --runs 30 --work $work > "$work/repeat.csv"
```

The [hosted Windows workflow](https://github.com/La2o/QuarkFold/actions/runs/49566234717) repeats Small with three rotated rounds on a separate machine. Download the `hosted-small` artifact for `hosted.csv`. Run `python -B benchmarks/restore-070/report.py` to rebuild the tables from the checked-in CSVs, or copy the generator beside all eleven new CSVs and run it there.

| Windows x64 reader | SHA-256 |
| --- | --- |
| Published 0.6.0 | `6a608d41a5fa42d7590f524fb8cd89f1cc68dec2f00b1d2fcddd5ebf1ad4a764` |
| Local 0.7.0 development | `f1bd7aba0c506010f3ae574c23d9417ed376a8dfcf67e0d76a5344c2f42088cf` |
