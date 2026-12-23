# How much does each preset save?

[**0.14.0 results**](0140/RESULTS.md) · [Raw runs](0140/runs.csv) · [Reproduce the tests](0140/README.md) · [Interactive chart](https://quarkfold.la2o.chatgpt.site/#benchmarks)

![QFold Balanced and 7-Zip Normal on a mixed backup](0140/mix.svg)

## Historical sweep before 0.14.0

[Original results](RESULTS.md) · [Raw runs](runs.csv) · [Interactive comparison](https://quarkfold.la2o.chatgpt.site/#benchmarks)

**Balanced extracted fastest on the mixed backup and Silesia.** 7-Zip Normal made smaller archives on both. On the 915-file backup, QFold Fast also beat 7-Zip Fast on archive size, creation and extraction. On Silesia, QFold Small won on size, while 7-Zip Ultra extracted 3.75 times as fast.

![Mixed backup by preset](mix.svg)

![Public Silesia corpus by preset](silesia.svg)

### Balanced after 0.13.0

[Balanced vs type-sorted 7-Zip](ordering/README.md) compares the earlier development build with 7-Zip Normal using `-mqs=on`. Grouping related ZIPs saved 11.51 MB on a 934-file backup. QFold extracted faster. Type-sorted 7-Zip still made the smaller archive.

[The earlier Balanced comparison](reuse/README.md) checked a fresh backup against the previous development build. Eight-worker peak creation memory fell from 199.24 to 185.78 MiB and the archive shrank by 460,088 bytes. Creation took 5.3% longer in the six-pair run. 7-Zip Normal still won on size and QFold won on full extraction speed.

[The decimal-data comparison](decimal/README.md) uses a fresh 934-file snapshot. The candidate saved another 3.16 MB on the backup at both worker limits. Normal still made smaller backups. The Notes subset shrank by up to 48.8% at a cost in creation time and memory.

### Small after the preset sweep

[The updated Small test](small/README.md) compares the revised writer against the previous one, Balanced and 7-Zip Ultra. The charts above preserve the original sweep. The follow-up uses a fresh snapshot and measures the optional faster restore setting separately.

## Settings

| Goal | QFold v6 | 7-Zip 26.06 solid LZMA2 | QuarkFold TAR + Zstd | QuarkFold ZIP |
|---|---|---|---|---|
| Speed | Fast | Fast · 3 | 1 | Fast · 1 |
| Everyday use | Balanced | Normal · 5 | 3 | Balanced · 6 |
| Size | Small | Ultra · 9 | 12 | Small · 9 |

The groups represent the programs' preset choices. Resource budgets and search strategies differ. Zstd 12 is QuarkFold's Small setting. ZIP levels are starting points. The writer can store incompressible data and tune large files. Each method archived the same folder and restored all files and directories. A green check marks the best measured value within that preset. Close timings can switch order.

- Ryzen 7 9800X3D, Ubuntu 24.04 in WSL 2, RAM-backed input, archives and output. Each process had one logical CPU and one thread requested. These numbers include startup and output writes. Physical drive performance will differ.
- Silesia has 12 files and 211,938,580 bytes. The private backup has 915 files and 1,034,421,668 bytes across 14 categories, including ZIP collections, video, decimal data, documents, code and executables. No private files, names or fingerprints are included. Compare the two builds within this run. File metadata differs from earlier snapshots.
- [The preset sweep](measure.py) timed one creation per setting, repeated in each CSV row for convenience. Round 0 is a warmup for restore. Rounds 1–3 are fresh full extractions. Report median wall time and median peak resident memory. Outside the timer, check all paths, types, lengths and bytes. MiB/s uses original file bytes, saved MiB/s uses original minus archive bytes, and archive MB uses decimal units.
- The reference tools ran on CPU 14 and QFold on CPU 12. Some runs overlapped on separate cores with other tests and builds. Treat creation speeds as single observations. Do not infer consistent leads from close values. The separate [rotating restore comparison](restore-1.csv) ran all three readers on CPU 8. QFold Balanced took 658.21 ms and 7-Zip Normal 7,914.87 ms, a 12.0× difference. The preset sweep gave 13.1×.
- The engine baseline was `db53431`. The final Balanced writer and reader are in `0c3beac`. ZIP and TAR + Zstd used the baseline CLI. Fast and Small used the development reader and their unchanged writers. A temporary Balanced-only workspace optimization was removed before the final Balanced creation runs. It had no effect on reading or the other presets.

## What the v6 changes cost

The final writer tries a smaller Zstd hash table for blocks containing dense short decimals. It keeps the earlier stream unless the new stream is smaller. The reader limits queued ordinary 4 MiB frames to four and reserves output on the thread that frees history. The file format stays v6.

These paired runs started after the preset sweep, comparing the same inputs with each build. Six measured pairs followed warmup, alternating order. Small speed changes below 5% are inconclusive on this host.

| Workers | Build | Archive bytes | Create ms | Create peak MiB | Immediate restore ms | Existing archive ms | Restore peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|
| 1 | Previous | 602,176,479 | 2,735.61 | 70.91 | 719.65 | 676.83 | 43.25 |
| 1 | Candidate | 599,706,444 | 2,809.30 | 70.97 | 711.99 | 665.67 | 43.12 |
| 8 | Previous | 603,655,638 | 754.84 | 190.01 | 483.39 | 466.83 | 91.02 |
| 8 | Candidate | 601,185,605 | 783.50 | 189.45 | 479.78 | 445.52 | 70.83 |

[Create and restore ×1](quiet-1.csv) · [×8](quiet-8.csv) · [Existing archives ×1](fixed-1.csv) · [×8](fixed-8.csv) · [Frame audit ×1](frames-1.csv) · [×8](frames-8.csv)

- The mixed archive shrank by 2.47 MB at either worker count. Eleven frames shrank and none grew. The gap to 7-Zip Normal narrowed from 7.02% to 6.58%. Against Ultra as a separate reference, it went from 11.06% to 10.61%. Silesia payloads were unchanged.
- Eight-worker peak restore memory fell 22.2% on existing archives. Single-worker memory was nearly unchanged. Earlier concurrent trials showed [5.8% longer immediate restore on one worker](final-1.csv) and [10.7% shorter on eight](final-8.csv). Neither difference held to the same extent in the quieter repeat.
- [Notes](final-Notes.csv) shrank from 18.02 MB to 15.64 MB but creation took 364 vs 279 ms. The standalone [ZIP collection](final-Archives.csv) kept its size, used about 41 MiB for serial extraction and took 58.8 vs 54.5 ms under load. Small produced a 604.85 MB mixed archive, **5.14 MB larger than Balanced**. The [follow-up](small/README.md) reversed this result on the mixed backup.
- Rejected trials include [seven writer slots instead of eight](slots.csv), which slowed creation, and keeping binary probe workspaces on each worker. Returning to temporary probe workspaces reduced peak memory with byte-identical archives in both [one-worker](unpool-1.csv) and [eight-worker](unpool-8.csv) comparisons. In the latter files, “before” means the pooled trial and “after” means the retained implementation.

## Reproduce

Build the CLI with `cargo build --release --locked -p quarkfold`. Use Python 3.11+, GNU time and a separate RAM-backed work directory. Choose CPU numbers available on your machine. Keep scratch and results outside the input. Use the same frozen copy for every method. The following runs the sweep sequentially to avoid competing workloads.

```sh
export TMPDIR="$work" QFOLD_GNU_TIME=1
taskset -c 14 python3 -B benchmarks/presets/measure.py --cli "$cli" --seven "$seven" \
  --mix "$mix" --silesia "$silesia" --work "$work" --csv "$work/runs.csv"
python3 -B benchmarks/presets/report.py
python3 -B benchmarks/presets/test_presets.py
```

The report reads the checked-in CSV beside the script. To render a different run, use a separate checkout, replace its CSV, and update the sample labels, methods and narrative. For our split run we used `--formats 7z tar.zst zip` and `--formats qfold`, replacing the QFold Balanced rows with the final writer's `--formats qfold --presets balanced` sweep.

For the paired comparison use [run.py](../v6-real/run.py) with `--compare-writers --rounds 6` and [restore.py](../v6-serial/restore.py) with `--pair balanced --compare-balanced --cpu-time --rounds 6`. Prepare each writer's archives as in the [serial guide](../v6-serial/README.md#reproduction). Pin to 14 for one worker or 0,2,4,6,8,10,12,14 for eight. For the rotating run supply a solid 7z archive made with `-m0=lzma2 -mx=5 -mmt=1 -ms=on` and use `--balanced-only --seven-preset normal --cpu-time --rounds 3` instead of the pair flags. Reader checks include restoring the other version's archive.
