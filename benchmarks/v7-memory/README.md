# Compact extraction speed and memory

[Per-file sizes, times and peak memory](RESULTS.md) · [All restore trials](read.csv) · [Creation checks](creation.csv) · [Calgary and Canterbury](extra.csv) · [Lab format](../../QFOLD-V7.md)

On the 12 complete Silesia files, **parallel Compact used 25.2% less peak memory and took 8.9% less time** than the previous parallel reader. The archives shrank by 114,217 bytes. The released v6 Fast preset remains faster even with one extraction thread. Parallel Compact took 2.15 times as long as Fast and produced 33.3% fewer archive bytes.

| Full Silesia | Archive bytes | Restore ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast, one thread | 68,017,916 | 307.50 | 657.29 | 15.12 |
| Previous Compact, serial | 45,509,328 | 1,565.02 | 129.15 | 27.00 |
| Compact, serial | 45,395,111 | 1,465.76 | 137.89 | 27.02 |
| Previous Compact, parallel | 45,509,328 | 726.73 | 278.12 | 90.56 |
| Compact, parallel | 45,395,111 | 661.97 | 305.33 | 67.78 |
| 7-Zip, one thread | 48,758,631 | 1,388.04 | 145.62 | 57.17 |

On the 23 one-frame inputs, serial Compact went from 687.67 to 628.25 ms and saved 66,678 bytes. It beat 7-Zip on summed time here, while 7-Zip took less time on full Silesia in the serial comparison. Fast won every serial timing. All 2,046 main restores matched the original bytes.

Most of the time savings came from SAO. Serial extraction dropped from 99.96 to 18.45 ms, close to Fast at 16.55 ms. Webster drove the parallel memory reduction and went from 146.64 to 137.19 ms in parallel, but serial extraction rose from 393.36 to 400.15 ms. Mozilla's parallel peak rose from 50.38 to 52.21 MiB with little change in time. The highest serial peak across the full suite barely changed.

See the [revision 7 follow-up](../v7-mixed/README.md) for the Calgary and Mozilla retest and additional parallel controls.

## Where the changes helped

- The [field encoder](../../crates/engine/src/qf/v7_lanes.rs) detected 28-byte records in SAO. It tried whole words and separated bytes for each four-byte field. Two frames replaced LZMA with independent Zstandard streams, reducing the full archive by 113,127 bytes.
- The [byte-pair encoder](../../crates/engine/src/qf/v7_pairs.rs) reduced the three remaining plain PPMd records in the main study. It uses an 8 MiB PPMd model after tokenization, down from 16 MiB. Together the affected records in objc2, Samba and XML saved 4,016 bytes, including the new tables. Training those tables requires extra creation work.
- [Parallel decoding](../../crates/engine/examples/v7_research/dense.rs) can have five native blocks in flight. Only two workers at a time reserve scratch space for inverse block sorting. The previous reader allowed four workers in that stage. The new reader still checks the local encoder fingerprint, native checksums, output length, frame CRC, file digest and archive checksum.
- Serial plain LZMA now stages up to 256 KiB of output per write. The earlier output allocation could reach 4 MiB per frame. A failed checksum discards the staged file. On Mozilla, the highest process working set stayed near 15 MiB even with the smaller LZMA buffer.

## Additional whole TARs

Each input was a complete TAR restored as one file. All 84 restores matched byte for byte, including 12 warmups. Compact kept exactly the previous archive size for both. Canterbury's LZMA decoder used less memory. Calgary still used plain PPMd and took about seven times as long as 7-Zip.

| TAR | Method | Archive bytes | Median ms | Peak MiB |
| --- | --- | ---: | ---: | ---: |
| Calgary | v6 Fast | 1,185,029 | 12.88 | 6.06 |
| Calgary | Previous Compact | 794,783 | 245.80 | 25.60 |
| Calgary | Compact | 794,783 | 245.35 | 25.61 |
| Calgary | 7-Zip | 853,365 | 34.46 | 11.32 |
| Canterbury | v6 Fast | 696,660 | 10.29 | 5.96 |
| Canterbury | Previous Compact | 484,218 | 22.91 | 10.72 |
| Canterbury | Compact | 484,218 | 22.67 | 8.27 |
| Canterbury | 7-Zip | 484,852 | 24.26 | 10.51 |

The [complete trials](extra.csv) include the v7 pack and Small controls.

## Measurement and compatibility

The main study used the same Windows x64 Ryzen 7 9800X3D, warm caches and [locked inputs](../v7-restore/README.md) as the previous study. It includes 23 one-frame inputs and 12 complete Silesia files. Twelve prefixes overlap the full files, so the two sets are reported separately. The two additional TARs were kept out of this round's tuning. The earlier QuarkFold project has used both corpora.

Each fresh process wrote to a new destination. We compared all output bytes with the source outside the timer. Each method ran once as warmup and then once in every position in a cyclic rotation. Full Silesia uses six serial and three parallel methods. The one-frame suites use the six serial methods. The throughput column divides total input MiB by summed per-file median seconds. Memory is the median peak Windows working set per input, with the highest of those medians shown in summary tables. Small changes can reflect timing noise. Compare the paired runs within this report, since machine load varies between studies.

V6 Fast and 7-Zip restore named files into directories. V7 stores only the contents of one file. The native libbsc trial requires separate local verification files. The byte totals exclude these files as in the [first Compact study](../v7-bsc/README.md). The native path is restricted to locally encoded research data. Use the stable app for real archives.

Every main study frame had to fit the exact previous Compact frame, including all side information inside the archive. All 80 passed. Five archives shrank and 30 retained the same length. Direct creation from raw data matched refinement of the corresponding v7 Small archive for all 35. The creation check ran six jobs concurrently and overlapped compilation. Its elapsed times are diagnostic only. The restore comparisons ran separately.

The [compatibility check](compat.py) verified that the new reader restores all 35 previous lab archives. The previous reader rejected all 35 new revision 6 headers without publishing partial files. Revision numbers here refer to the v7 research container. Neither production QFold v6 nor the installed app changed.

## Reproduce on Windows

Use the pinned [native library and notices](../v7-bsc/BUILD.md) and [cache setup](../v7-bsc/README.md#reproduce-on-windows). Follow the [previous instructions](../v7-restore/README.md) to prepare the previous reader and local revision 5 archives from commit `11186bb`. Keep the corresponding verification files from each local build. Use new output paths for each run. Download the two [public corpora](../../BENCHMARKS.md#public-data) as `artifacts/calgary.tar.gz` and `artifacts/canterbury.tar.gz`. The extra runner verifies each decompressed TAR hash.

```powershell
$native = (Resolve-Path artifacts/v7text/native).Path
cargo rustc --locked --release -p quarkfold-engine --example v7_research --features v7-lab -- --cfg qfold_bsc -L "native=$native"
$lab = 'target/release/examples/v7_research.exe'
$work = 'artifacts/new-compact'
$old = 'artifacts/v7-next2/fast.exe'
$base = @('--lab',$lab,'--previous-lab',$old,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe')
$opts = @('--work',$work,'--previous-work','artifacts/v7-next2/fast','--previous-csv','benchmarks/v7-restore/creation.csv','--revision','6')
python -B benchmarks/v7-bsc/measure.py @base @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 6 --csv artifacts/new-creation.csv
python -B benchmarks/v7-memory/compat.py --lab $lab --work $work --previous-lab $old --previous-work artifacts/v7-next2/fast
python -B benchmarks/v7-bsc/measure.py @base @opts --read-only --csv artifacts/new-read.csv
python -B benchmarks/v7-bsc/report.py --memory --csv artifacts/new-read.csv --output artifacts/new-results.md
python -B benchmarks/v7-memory/extra.py @base --inputs artifacts --work artifacts/extra --csv artifacts/extra.csv
```

The native reader SHA-256 for this run was `2d6d13276672978bf89444a77544349cc05c09c6a27d204fcb216caa6524ed84`. The previous reader SHA-256 was `fbc21fb2a70481362d7954083845a4ed9202a3b9a81ad254795d96eaf24354ed`. The [control binaries](../v7-bsc/README.md#reproduce-on-windows) are unchanged.
