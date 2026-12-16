# Compact extraction with lower peak memory

[Per-file results](RESULTS.md) · [Main trials](read.csv) · [Whole TARs](extra.csv) · [One-thread archive comparison](solid.csv) · [Format and limitations](../../QFOLD-V7.md)

**Compact reduced peak memory by 19.3% and parallel restore time by 2.6% on full Silesia.** All 43 Compact archives and their verification files were byte-for-byte identical to the previous build. Fast still achieved 3.17 times the throughput of Compact. Compact used 33.3% fewer archive bytes than Fast.

## Each full Silesia file archived separately

| Parallel restore | Archive bytes | Time, ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 159.14 | ✅ 1,270.07 | ✅ 33.80 |
| Previous Compact | ✅ 45,395,111 | 517.61 | 390.49 | 59.06 |
| Compact | ✅ 45,395,111 | 503.91 | 401.10 | 47.67 |
| 7-Zip level 9 | 48,758,631 | 1,220.38 | 165.62 | 68.93 |

Compact restored 8 of 12 faster than its predecessor and 11 of 12 faster than 7-Zip in parallel. Fast won all 12. Serial Compact improved from 1,285.86 to 1,265.05 ms. Serial 7-Zip took 1,206.60 ms. The [full tables](RESULTS.md) include Small, serial results and all inputs.

| Selected parallel restores | Previous ms | Current ms | Previous peak MiB | Current peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Samba | 53.62 | 38.40 | 28.32 | 30.30 |
| Webster | 103.59 | 110.66 | 59.06 | 47.33 |
| Mozilla | 76.60 | 78.41 | 46.95 | 40.87 |
| Dickens | 42.30 | 38.63 | 50.47 | 47.67 |
| OSDB | 44.66 | 45.79 | 50.36 | 47.57 |

Webster took 6.8% longer while saving 11.73 MiB. Samba's faster restore cost an extra 1.98 MiB. Overall timings vary across sessions. Comparing this build with the previous build in the same run avoids attributing changes in machine speed to the new code.

The 23 one-frame inputs took 395.46 ms in parallel, down from 433.52 ms. Peak memory went from 27.17 to 26.40 MiB. The eight additional TARs took 149.70 ms, down from 157.86 ms, and the peak fell from 17.81 to 17.28 MiB. The Calgary TAR took 27.73 ms versus 31.28 ms previously.

All 3,506 restores matched byte for byte, including 442 warmups. Both builds also read each other's 43 archives serially and in parallel, for 172 additional verified restores. All 88 frame payloads kept their original sizes.

## One thread, one archive with all 12 files

This separate test compares **v6 Small in the local 0.9.0 CLI** with two explicit 7-Zip 26.06 codecs. Each program archived the same Silesia directory (211,938,580 bytes) with one thread requested. Both 7-Zip archives used level 9 and one solid block. The listing reported `LZMA2:28` and `PPMD:o32:mem28`. The compressors choose different models and memory sizes. This is a preset comparison, with no claim of matching memory budgets.

| Method | Archive bytes | Restore ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| QuarkFold 0.9.0 Small | ✅ 46,514,373 | 4,405.89 | 45.88 | ✅ 24.52 |
| 7-Zip LZMA2 | 48,686,799 | ✅ 1,113.38 | ✅ 181.54 | 210.48 |
| 7-Zip PPMd | 48,056,247 | 18,429.06 | 10.97 | 264.36 |

Small saved 3.2% over this PPMd configuration and 4.5% over LZMA2. LZMA2 restored the directory 3.96 times as fast as Small. Each method ran one warmup followed by three measured extractions in rotated order. The table reports medians, including startup and writes. [Every restore](solid.csv) passed a path and byte comparison outside the timer. The v7 lab only handles single files, so its results above cannot substitute for this test.

To repeat, run [solid.py](solid.py) with the same binaries and a fresh working directory.

```powershell
python -B benchmarks/v7-parallel/solid.py --source artifacts/silesia --work artifacts/solid-control --cli target/release/quarkfold.exe --seven artifacts/x64/7za.exe --csv artifacts/solid-control.csv
```

## What changed in the three rounds

1. **Schedule large frames and reuse prediction buffers.** Limit plain LZMA to six concurrent dictionaries. A short final byte-pair record can start while earlier dictionary frames finish. The [16-bit predictor](../../crates/engine/src/qf/v7_predict.rs) saves the low bytes and writes recovered samples into the original decompression buffer. At a 4 MiB frame size this saves 2 MiB of scratch.
2. **Parallelize text reconstruction.** The [inverse Burrows–Wheeler transform](../../crates/engine/examples/v7_research/bsc.rs) uses the existing block indexes to reconstruct independent ranges in parallel and checks the end of each walk. The [queue](../../crates/engine/examples/v7_research/dense.rs) admits at most two simultaneous inverse tables per restore, including mixed-content records. [Byte pairs](../../crates/engine/src/qf/v7_pairs.rs) expand backwards after the model is released. The [JPEG decoder](../../crates/engine/examples/v7_research/jpeg.rs) reuses its prefix buffer and checks four bytes at a time for marker escapes.
3. **Speed up repeated symbols.** Each worker counts four lanes of bytes independently, then combines their counts. A packed counter produces both the occurrence rank and the byte in one step. Six blocks tested with four and eight workers all took less time in an isolated inverse-transform comparison. The tables above measure whole restores against the build before all three rounds.

A separate JPEG check used 74 local images and one package TAR. Both versions accepted the same 28 samples and declined the other 47. The accepted payloads matched exactly, and both readers restored all original bytes. This check used the original length as the transform's size limit. The full Compact selector also requires its candidate to fit the previous winner.

## How to read these results

- One Windows x64 machine with a Ryzen 7 9800X3D and warm caches. The previous Compact executable came from [the revision 8 baseline](../v7-entropy/README.md) at `13f4c40`. The new reader uses the same archive layout. Both builds ran in the same rotation. The tested inputs guided tuning, so the results do not predict performance on unseen files.
- Each trial uses a new process and destination. Timing includes startup, decode, built-in checks and output writes. An additional byte comparison runs outside the timer. Fast and 7-Zip restore a named file in a directory. The research reader restores one file's contents. Native code still requires trusted local encoder fingerprints. Their files are excluded from archive sizes and use 2,046 bytes for full Silesia, 2,178 for the one-frame group and 726 for the TARs.
- Each method gets a warmup and visits each position in the rotation once. Each full file has 11 measured restores per method. The one-frame and TAR groups use separate rotations of six serial methods and four parallel methods. Parallel controls request eight threads. Compact uses up to eight workers plus the caller. Actual concurrency depends on the input.
- Total time sums the per-file medians. Throughput divides total original MiB by that sum in seconds. Peak memory is the highest per-file median peak working set. Small timing differences may reflect noise. Twelve one-frame cases are prefixes of full files, so we report the groups separately.
- The [direct creation check](creation.csv) compares 35 direct Compact encodes with the same inputs refined from Small. Six writers shared the machine with build and regression checks. Their creation times are diagnostic. All compilation and creation checks ended before extraction timing began.

## Reproduce on Windows

Start with the [same input caches and control binaries](../v7-entropy/README.md#reproduce-on-windows) and [pinned native dependency](../v7-bsc/BUILD.md). Preserve the previous executable and the corresponding locally generated verification files. Here they are under `artifacts/v7-r5`. Set `$crates` to the registry cache containing the pinned [.crate inputs](../v7-memory/extra.py). Use an empty output directory.

```powershell
$native = (Resolve-Path artifacts/v7text/native).Path
cargo rustc --release --locked -p quarkfold-engine --example v7_research --features v7-lab -- --cfg qfold_bsc -L "native=$native"
$lab = 'target/release/examples/v7_research.exe'
$old = 'artifacts/v7-r5/measured.exe'
$work = 'artifacts/parallel/evidence'
$base = @('--lab',$lab,'--previous-lab',$old,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe')
$opts = @('--work',$work,'--previous-work','artifacts/v7-r5/evidence','--previous-csv','benchmarks/v7-entropy/creation.csv','--revision','8','--previous-revision','8')
python -B benchmarks/v7-bsc/measure.py @base @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 6 --csv artifacts/parallel/creation.csv
python -B benchmarks/v7-memory/extra.py @base --inputs artifacts --work artifacts/parallel/additional --crates $crates --revision 8 --previous-revision 8 --parallel-frames --csv artifacts/parallel/extra.csv
python -B benchmarks/v7-bsc/measure.py @base @opts --parallel-controls --parallel-frames --read-only --csv artifacts/parallel/read.csv
python -B benchmarks/v7-bsc/report.py --csv artifacts/parallel/read.csv --extra artifacts/parallel/extra.csv --memory --output artifacts/parallel/RESULTS.md
python -B benchmarks/v7-memory/compat.py --lab $lab --work $work --previous-lab $old --previous-work artifacts/v7-r5/evidence --previous-revision 8 --previous-results benchmarks/v7-entropy --results artifacts/parallel --extra-work artifacts/parallel/additional
```

| Measured binary | SHA-256 |
| --- | --- |
| Compact | `9d1db9e502e527561324616f9eed221d49be185e9e476b4de12babc86d31c2f3` |
| Previous Compact | `51e89909b82c74eedf82cee858b6dd659d370e1d53a1f3bedf1d1a28c651d838` |
| QuarkFold CLI | `0737b66271d259736ffd8f0a03b2a1da70802ceb1745fdab3c68a54be6789ae4` |
| 7-Zip | `dd3757f31c97e33776f2590317d4fb12f2da075db3dbb1e3f94d0f2a01d84ffa` |
| libbsc | `1c99e5841128458b2b0e438110a7b3bd7005fe3a1672d22f357c7e036338983f` |
