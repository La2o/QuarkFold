# Where 7-Zip Normal saves bytes

**Start with how Balanced chooses matches inside a frame.** On the public Silesia corpus, switching 7-Zip from its normal decision process to a faster one cost 3.91 MB. Turning off solid compression cost 0.032 MB. Different workloads need different fixes. On the earlier source-code sample, solid compression mattered much more.

[Implementation plan](#implementation-plan) · [Archive sizes](results.csv) · [Permission test](modes.csv) · [Frame trials](frames.csv) · [Previous real-world measurements](../balanced-18/README.md)

## What 7-Zip does differently

- **It estimates the cost of several possible matches.** For example, a short match now can leave room for a cheaper long match a few bytes later. The [Normal LZMA encoder](https://github.com/ip7z/7zip/blob/26.06/C/LzmaEnc.c#L1230-L1501) compares literal bytes, new matches and recently used distances. It bounds the search and takes some long matches immediately. [The level 5 defaults](https://github.com/ip7z/7zip/blob/26.06/C/LzmaEnc.c#L70-L108) use a binary tree (BT4) and a nominal 32 MiB dictionary, which can shrink on short inputs.
- **It keeps earlier data available.** In a solid group, LZMA2 can retain history across file boundaries. With parallel encoding, [independent blocks](https://github.com/ip7z/7zip/blob/26.06/C/Lzma2Enc.c#L232-L337) can reset that history. The default block size at a 32 MiB dictionary is 128 MiB when block parallelism is active. Grouping files by type can bring related bytes closer. [7-Zip sorting FAQ](https://www.7-zip.org/faq.html)
- **QFold v6 already shares data across files.** The [writer](../../crates/engine/src/pack/v5.rs) packs file data continuously into frames. [Balanced](../../crates/engine/src/qf/encoder.rs) uses 3 MiB frames on this full Silesia input and 4 MiB on the 350-file backup. Its [patch search](../../crates/engine/src/qf/hybrid.rs) can look back eight frame positions for exact runs of at least 4 KiB. This limit applies to cross-frame copies. The compressor within each frame can use much shorter matches. The writer already uses Zstandard's cost-based search on some frames, but other paths accept a candidate early to limit CPU or memory.

## Evidence from the same 12 files

Silesia is 211,938,580 bytes. Each row below is a separate full archive using one CPU. The control is Linux 7-Zip 26.06 Normal with solid LZMA2 and type sorting. Larger values in the last column mean worse compression. These effects overlap and cannot be added or assigned directly to QFold.

| Setting | Archive bytes | Change from Normal |
|---|---:|---:|
| Normal | 49,235,395 | 0 |
| Sort by name | 49,235,395 | 0 |
| Disable solid mode | 49,266,910 | +31,515 |
| Disable filters | 49,569,565 | +334,170 |
| Reduce dictionary to 4 MiB | 50,066,476 | +831,081 |
| Use 4 MiB LZMA2 blocks, also reducing dictionary | 51,224,828 | +1,989,433 |
| Use HC4 hash chains with Normal parsing | 51,633,483 | +2,398,088 |
| Use fast parsing while retaining BT4 | 53,142,576 | +3,907,181 |
| QFold v6 Balanced | 55,816,669 | +6,581,274 |

The explicit Normal control and the default produced identical SHA-256 hashes. Both parser settings held BT4, fast bytes and match cycles fixed. The fast setting changes the way 7-Zip chooses matches. Even that setting still beat QFold by 2,674,093 bytes on this input.

**Sorting is a weak explanation here.** The 12 files have no extensions. Both ordering settings produced identical archives at each CPU limit. In [nine earlier comparisons](../balanced-18/summary.csv) that included both orders, sorting helped three times, tied once and hurt five times. It cost 6,039 bytes on the 127-file mix at eight CPUs. The 350-file backup still needs its own unsorted control.

**File permissions affected the baseline.** [7-Zip checks execute bits](https://github.com/ip7z/7zip/blob/26.06/CPP/7zip/Archive/7z/7zUpdate.cpp#L1039-L1155) when deciding which Linux files to inspect for executable code. On a temporary copy at eight CPUs, changing only the file modes from 0644 to 0755 enabled the BCJ executable filter. Normal shrank from 49,597,382 to 49,267,036 bytes. Disabling filters gave 49,597,382 in both cases. QFold stayed at 55,848,519. This reproduces almost all the difference from the [earlier Silesia control](../balanced-18/RESULTS.md), which did not record modes or filters. We cannot establish the old modes from archive size alone.

## Where to spend the next CPU second

We also archived each file separately on one CPU. The table compares each archive with type-sorted Normal on that file. For the last column, we kept the original QFold frame cuts, compressed the raw bytes at Zstandard levels 9, 16 and 19, and counted only improvements over the existing payload. This estimates how many payload bytes these particular trials could save. They do not include new index costs, candidate selection cost or a full archive speed test.

| File | QFold minus Normal | 7-Zip fast parser penalty | 7-Zip 4 MiB dictionary penalty | Potential payload savings |
|---|---:|---:|---:|---:|
| mozilla | +3,229,932 | 1,156,378 | 228,473 | 922,973 |
| webster | +1,177,868 | 601,926 | 397,446 | 260,134 |
| ooffice | +600,225 | 160,707 | 1,768 | 35,767 |
| samba | +557,575 | 225,062 | 62,769 | 140,451 |
| sao | +391,973 | 405,300 | 3,322 | 0 |
| nci | +265,324 | 109,715 | 86,348 | 296,249 |
| mr | −141,980 | 186,023 | 5,092 | 0 |
| x-ray | −696,604 | 431,080 | 1,113 | 0 |

Across all 12 separate archives, the net gap was 6,313,603 bytes. Mozilla and Webster accounted for 4,407,800 bytes. The best of the three candidates and the original payload saved 1,756,193 bytes in the probe. About 94% of those savings came from frames already compressed to half their input size or less. Only 73,208 bytes came from the 50–70% band. Start with better choices for compressible frames. A blanket level increase would spend CPU even on the frames where it saved nothing.

These are separate-file tests. They cannot reconstruct the combined Silesia archive or explain the 11,749,552-byte gap on the [350-file backup](../balanced-18/README.md). The [earlier category study](../presets/diagnosis/README.md) found different causes for source trees, binaries and video. It used a different backup.

## Implementation plan

The first milestone is to close **one percentage point** of the 8.51% backup gap. At the recorded 7-Zip size that means saving at least 1,380,255 bytes, bringing QFold to 148,394,736 bytes or less. Recalculate against a fresh paired control if metadata changes. The experiments will determine whether that target is feasible.

1. **Freeze the comparison.** Rebuild the 350-file backup and 127-file mix once, record the content identity privately, and pin paths, order, timestamps and Unix modes. Run name-ordered and type-sorted Normal, current Balanced and the candidate on the same trees with one and eight CPUs. Record 7-Zip methods, filter groups and header bytes. If the original input cannot be reproduced, label a new baseline. Reserve a second collection for validation before tuning.
2. **Measure the bytes QFold leaves behind.** Add research-only counters for frame length, selected method, reason for skipping a candidate, CPU cost and compressed bytes including commands. On fixed frames compare the incumbent with a short-match cost-based search, the plain form before executable conversion and the full compressed patch when the parallel path skips it. Rank by bytes saved per extra millisecond. Start with Mozilla and Webster, then check the private backup without publishing filenames. Use NCI and Samba for confirmation. Protect the existing MR, X-ray and CSV wins.
3. **Try one bounded writer change.** On a small sample predict which frames benefit from a deeper search. Spend the budget there, reuse worker scratch space and keep the smaller valid result. Compare replacing the original pass with adding a second pass. Keep the existing v6 decoder, its memory limits and selective extraction. Invalidate stale search checkpoints and exercise Small, which also uses Balanced work.
4. **Test history separately.** For Webster and related source files, vary file grouping and frame cuts independently, then together. Keep the codec settings fixed. Compare within-file history with cross-file reuse. For managed binaries, compare ordinary bytes against the executable transform. Avoid another broad packet deduplication pass unless new [media evidence](../presets/media/README.md) supports it.
5. **Make a release decision from full archives.** Use RAM-backed samples under 1 GiB. Rotate order, exclude warmups, and repeat close leads in isolation at least six times. Measure creation and full extraction in ms and MiB/s, peak memory in both directions, and selected-file latency. Test each reader on the same archives as well as its own output. Verify paths and bytes across reader generations. Retest Windows and Linux. Keep the change in research if it slows extraction consistently, gives back compression on the controls, or raises peak memory. Report any creation cost and keep tuning toward the previous creation throughput.

## Reproduce the size study

Linux x64 under WSL 2, Ryzen 7 9800X3D. The [7-Zip 26.06 release](https://github.com/ip7z/7zip/releases/tag/26.06) and [QFold development engine](https://github.com/La2o/QuarkFold/commit/03598758081f7d701ab2d1a2a1a08160bc7fbea1) ran on tmpfs. The Windows-mounted Silesia files appeared as mode 0777 and were copied preserving metadata. Input names and bytes are checked against the pinned public corpus. Do not change the original files. The permission control changes a private temporary copy only.

The size study performed one creation and byte-verified extraction per configuration. Some one-CPU trials ran concurrently on separate logical CPUs. There are no timing claims from this run. The main study restored 61 archives, the permission control six, and the frame probe another 12. All 408 candidate payloads on 136 frames decoded byte for byte with libzstd 1.5.5. The recorded hashes are for this staging. File attributes and timestamps can change them.

Use Python 3.11+, `taskset` from util-linux, libzstd and an empty output folder. Put the matching `7zz` and `quarkfold` binaries on PATH. The scripts use logical CPUs 0, 2, 4, 6, 8, 10, 12 and 14. Use a host with those CPUs available. Run from this directory with a RAM-backed folder named `silesia` containing [the original 12 files](../../BENCHMARKS.md#public-data).

```sh
python3 -B check.py
mkdir -p /dev/shm/qf-study
python3 -B study.py /dev/shm/silesia /dev/shm/qf-study/results.csv
python3 -B permissions.py /dev/shm/silesia /dev/shm/qf-study/modes.csv
python3 -B frame_probe.py /dev/shm/silesia /dev/shm/qf-study/results.csv /dev/shm/qf-study/frames.csv
python3 -B check.py /dev/shm/qf-study
```

[Study harness](study.py) · [Permission control](permissions.py) · [Frame probe](frame_probe.py) · [Recorded result checks](check.py)
