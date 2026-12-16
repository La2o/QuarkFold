# Compact on mixed data and large files

[Detailed results](RESULTS.md) · [Main trials](read.csv) · [Whole TAR trials](extra.csv) · [Creation checks](creation.csv) · [Format](../../QFOLD-V7.md)

**Calgary restored 3.93 times as fast** as in the previous Compact build. Its archive shrank by 7,426 bytes and the median peak working set fell by 32.2%. Fast and 7-Zip both restored it more quickly. Calgary and Mozilla guided the changes in this round.

| Calgary TAR | Archive bytes | Median ms | Restore MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 1,185,029 | ✅ 12.35 | ✅ 252.21 | ✅ 6.09 |
| Previous Compact | 794,783 | 238.39 | 13.06 | 25.61 |
| Compact | ✅ 787,357 | 60.64 | 51.35 | 17.36 |
| 7-Zip | 853,365 | 35.21 | 88.46 | 11.31 |

The Calgary archive needs a local block fingerprint. The Windows verification file grew from 66 to 132 bytes. Even counting both archive and verification file, the new pair takes 7,360 fewer bytes. On all eight whole TARs together, serial Compact took 349.08 ms versus 532.96 ms previously. Most of the improvement came from Calgary. None of the six new packages selected the mixed record. The unchanged PPMd record in rust-embed took 151.79 ms alone.

**Calgary creation took 19.4% longer**, rising from 5.11 to 6.10 seconds. Median peak creation memory was 54.99 MiB previously and 55.03 MiB now. Each writer ran once for warmup and four times in alternating order, one process at a time. All ten direct writes matched their respective refined archives byte for byte. See the [creation trials](calgary-create.csv) and [runner](create.py).

## Mozilla and full Silesia

Mozilla's archive stayed at 13,859,893 bytes. Its parallel peak fell 6.8% while time was effectively flat. NCI's parallel peak fell 26.2% with the new Brotli decoder. Both results are medians of eleven trials per method.

| File | Reader | Previous ms | New ms | Previous peak MiB | New peak MiB |
| --- | --- | ---: | ---: | ---: | ---: |
| Mozilla | Serial | 338.15 | 329.23 | 15.11 | 15.08 |
| Mozilla | Parallel | 85.49 | 85.69 | 51.05 | 47.58 |
| NCI | Serial | 57.62 | 54.79 | 13.29 | 9.27 |
| NCI | Parallel | 37.39 | 34.64 | 30.32 | 22.38 |

Across full Silesia, parallel Compact cut its highest median peak by 7.0%. Its change in total time was under 1%. With eight threads requested, Fast took 191.25 ms against Compact's 680.48 ms. Compact produced 33.3% fewer archive bytes than Fast and restored faster than 7-Zip in 10 of 12 parallel comparisons. Actual thread use can differ between formats.

| Full Silesia | Archive bytes | Restore ms | Restore MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast, parallel | 68,017,916 | ✅ 191.25 | ✅ 1,056.81 | ✅ 33.86 |
| Previous Compact, parallel | ✅ 45,395,111 | 684.28 | 295.38 | 68.09 |
| Compact, parallel | ✅ 45,395,111 | 680.48 | 297.03 | 63.33 |
| 7-Zip, parallel | 48,758,631 | 1,408.06 | 143.54 | 68.93 |

Webster determined the highest parallel peak. Its time stayed near 139 ms. In serial mode, Compact went from 1,495.02 to 1,472.96 ms across Silesia, still behind 7-Zip at 1,388.19 ms. Dickens regressed from 128.99 to 135.11 ms. The 23 one-frame cases took 648.92 ms compared with 657.16 ms previously and 749.55 ms for 7-Zip. Fast won every timing against Compact in each group.

See the [revision 8 comparison](../v7-entropy/README.md) for parallel reads of single frames, the JPEG record and updated Webster, Dickens and rust-embed results.

## What changed

- The new [mixed-content record](../../crates/engine/examples/v7_research/mixed.rs) groups text-like and binary chunks by byte distribution. Calgary now uses BSC for the text and Brotli for the binary data. The split is independent of file names and TAR metadata. The writer tries this after all earlier alternatives have failed to replace PPMd. Both streams, two checksums, lengths and the chunk map must fit the earlier payload.
- The [parallel reader](../../crates/engine/examples/v7_research/dense.rs) admits at most seven simultaneous plain LZMA frames. It can start the next decoder before the caller hashes and writes the previous result, preserving original order. A failed late checksum still discards the staging file.
- [Brotli](../../crates/engine/src/qf/v7_lab.rs) can return its window allocation directly when it contains exactly the complete frame. Smaller windows that wrap have a copying fallback. [Native BSC](../../crates/engine/examples/v7_research/bsc.rs) drops an owned compressed buffer before waiting for inverse sorting. A separate trial of sharing inverse-sort scratch showed inconsistent benefits and was dropped.

## How to interpret these results

The v7 lab stores the content of one file. The native extension is for trusted local trials only and requires verification records from a separate encoder run. Their cost is excluded from archive lengths, as in [the previous comparison](../v7-memory/README.md). Fingerprint checks are timed. V6 Fast and 7-Zip also restore file names and create directories. Each whole TAR was treated as one file. These are extraction times, including process startup and writing the result. The desktop comparison measures testing instead.

All methods ran on the same Windows x64 Ryzen 7 9800X3D with warm caches. Each trial used a fresh process and an empty destination. The runner compared restored bytes against the source outside the timer. After a warmup, every method appeared in every timing position once. Single-frame and whole TAR cases used six methods and six measured rounds each. Full files used eleven methods and eleven measured rounds each. Full-file parallel controls requested eight threads from Fast and 7-Zip. V7 uses up to eight workers plus the caller. Actual parallelism depends on the decoder and file layout.

The report sums the per-file medians and divides the total original MiB by that sum in seconds. Summary memory is the highest of the per-file median peak process working sets. No single combined score is reported. Twelve of the 23 one-frame samples are prefixes of the complete Silesia files. The eight whole TARs include Calgary, Canterbury and six additional Cargo packages fixed by [decompressed SHA-256](../v7-memory/extra.py) before timing. Keep these groups separate. Small differences on individual files may be noise.

All 2,886 restores matched byte for byte, including 318 warmups. Across 43 inputs, all 88 frames fit their previous payload limits, including the mixed record's overhead. Calgary shrank and the other 42 archives retained their sizes. The [compatibility checks](../v7-memory/compat.py) restored the 43 revision 6 archives with the new reader. The previous reader rejected all 43 revision 7 files before publishing any output.

All 35 [direct creation checks](creation.csv) matched the final archives made by refining Small. Direct creation used an earlier build from the same round with five concurrent jobs and overlapping compilation. These 35 inputs never reached the changed mixed-content fallback. The final executable repeated refinement and reproduced every recorded hash. The concurrent creation times are diagnostic only.

## Reproduce on Windows

Prepare the [locked inputs and controls](../v7-memory/README.md#reproduce-on-windows), including revision 6 archives and the native reader from commit `d32ec1e`. Use separate work directories for each build. Follow the [pinned native build instructions](../v7-bsc/BUILD.md) and keep the required notices. Only use verification files generated locally. Place `calgary.tar.gz` and `canterbury.tar.gz` in `artifacts`. Set `$crates` to the Cargo registry cache containing the exact six .crate versions listed in [extra.py](../v7-memory/extra.py).

```powershell
$native = (Resolve-Path artifacts/v7text/native).Path
cargo rustc --locked --release -p quarkfold-engine --example v7_research --features v7-lab -- --cfg qfold_bsc -L "native=$native"
$lab = 'target/release/examples/v7_research.exe'
$work = 'artifacts/mixed'
$old = 'artifacts/v7-next3/bench.exe'
$base = @('--lab',$lab,'--previous-lab',$old,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe')
$opts = @('--work',$work,'--previous-work','artifacts/v7-next3/final','--previous-csv','benchmarks/v7-memory/creation.csv','--revision','7','--previous-revision','6')
python -B benchmarks/v7-bsc/measure.py @base @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 5 --csv artifacts/mixed-creation.csv
python -B benchmarks/v7-memory/extra.py @base --inputs artifacts --work artifacts/mixed-extra --crates $crates --revision 7 --csv artifacts/mixed-extra.csv
python -B benchmarks/v7-memory/compat.py --lab $lab --work $work --previous-lab $old --previous-work artifacts/v7-next3/final --previous-revision 6 --previous-results benchmarks/v7-memory --results benchmarks/v7-mixed --extra-work artifacts/mixed-extra
python -B benchmarks/v7-bsc/measure.py @base @opts --parallel-controls --read-only --csv artifacts/mixed-read.csv
python -B benchmarks/v7-mixed/create.py --lab $lab --previous-lab $old --work artifacts/mixed-extra --csv artifacts/mixed-calgary-create.csv
python -B benchmarks/v7-bsc/report.py --csv artifacts/mixed-read.csv --extra artifacts/mixed-extra.csv --memory --output artifacts/mixed-results.md
```

The measured executable SHA-256 was `65db1c6a598085e5d9e884f82ab04abda9b505c46b47c37a55bd13a20754ffb3`. The previous [reader](../v7-memory/README.md#reproduce-on-windows) and [controls](../v7-bsc/README.md#reproduce-on-windows) retained their earlier hashes.
