# Compact extraction on text and embedded JPEG data

[All per-file measurements](RESULTS.md) · [Main trials](read.csv) · [Whole TARs](extra.csv) · [Direct creation checks](creation.csv) · [Format and limits](../../QFOLD-V7.md)

On full Silesia, **parallel Compact took 8.5% less time and used 7.5% less peak memory** than the previous build. Both produced 45,395,111 archive bytes. Compact beat 7-Zip on 11 of 12 parallel extraction timings. Fast won all 12 and was 3.32 times as fast overall. Compact produced 33.3% fewer archive bytes than Fast.

| Full Silesia, parallel | Archive bytes | Restore ms | Restore MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| v6 Fast | 68,017,916 | ✅ 196.17 | ✅ 1,030.32 | ✅ 33.24 |
| Previous Compact | ✅ 45,395,111 | 711.33 | 284.15 | 64.02 |
| Compact | ✅ 45,395,111 | 650.65 | 310.65 | 59.20 |
| 7-Zip | 48,758,631 | 1,443.88 | 139.98 | 68.93 |

Serial Compact took 1,540.18 ms, up 0.6% from 1,531.04 ms. Serial 7-Zip took 1,436.31 ms. Samba was the clearest parallel regression. It went from 62.55 to 67.25 ms and from 24.01 to 28.68 MiB peak.

### Extraction on the three target files

Parallel times and memory were measured in the same run. The previous build used a serial fallback on rust-embed because the whole TAR fits one frame.

| Input | Previous ms | New ms | Previous peak MiB | New peak MiB | New archive bytes | Bytes saved |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Webster | 154.87 | 134.27 | 64.02 | 59.20 | 7,153,201 | 0 |
| Dickens | 74.62 | 57.93 | 50.25 | 50.46 | 2,407,675 | 0 |
| rust-embed TAR | 146.88 | 27.61 | 19.71 | 7.51 | 792,644 | 52,707 |

Rust-embed also improved in serial mode, from 145.06 to 26.28 ms and from 19.72 to 7.48 MiB. The embedded JPEG now uses the new transform. Dickens took 142.11 ms serially versus 137.62 ms previously. Webster's serial time rose from 420.74 to 422.97 ms. The parallelism within native frames benefits the parallel reader only.

### Smaller files

Across 23 one-frame inputs, parallel extraction took 522.07 ms versus 637.00 ms previously. Fast took 237.04 ms and 7-Zip took 727.32 ms. Peak memory across this group rose from 26.72 to 27.15 MiB. Serial Compact took 646.92 ms, up from 638.66 ms.

Across the eight additional TARs, parallel extraction went from 349.42 to 183.31 ms. The highest median peak decreased from 19.71 to 17.78 MiB. Calgary went from 57.92 to 35.47 ms in parallel. Its archive remained 787,357 bytes. Rust-embed accounts for most of the group improvement.

For the next three reader improvements, see the [same-format comparison](../v7-parallel/README.md).

## What changed

- **Dickens.** A native frame can contain multiple independent entropy streams. The [reader](../../crates/engine/examples/v7_research/bsc.rs) checks the local encoder fingerprint, validates the complete partition and assigns disjoint output slices to the existing worker pool. Single-frame archives can also use this path. This preserves the compressed bytes and avoids nested thread pools.
- **Webster.** The [line-ending decoder](../../crates/engine/examples/v7_research/wrap.rs) restores line breaks inside the same allocation. It moves the input to the end, writes forward through the gap and rejects an invalid expansion count. The [scheduler](../../crates/engine/examples/v7_research/dense.rs) allows up to three native BSC frames in flight and two concurrent inverse sorts. It can dispatch the next job before hashing and writing the last completed frame.
- **rust-embed.** The [JPEG record](../../crates/engine/examples/v7_research/jpeg.rs) stores a supported baseline scan using rANS models for Huffman symbols. The encoder preserves amplitude bits, tables, metadata and surrounding TAR bytes. No pixels are reconstructed. The writer tries this only on a remaining PPMd frame. The complete record must fit the previous payload. It can decline unsupported or unprofitable scans.

## What the numbers measure

Windows x64, Ryzen 7 9800X3D, warm caches. The baseline is [Compact revision 7](../v7-mixed/README.md) at `5e8cf65`. The comparison uses a native revision 8 research build. These trials include process startup, decoding, verification inside each program and writes to a fresh local destination. Full byte comparison happens outside the timer. V7 stores a single file's content. V6 and 7-Zip also restore a named file in a directory. Archive lengths exclude the native lab's separate local verification files. The native decoder is restricted to trusted local trials.

The [runner](../v7-bsc/measure.py) performs one warmup per method and cycles the order so every method occupies every timing position once. For each of the 12 full Silesia files, eleven methods share a rotation. For each of the 23 one-frame inputs and eight whole TARs, six serial and four parallel methods run in separate rotations. Fast and 7-Zip request one thread for serial extraction and eight for parallel extraction. The lab uses up to eight workers plus the calling thread. Actual CPU usage depends on the format. The earlier Compact version always ran one-frame inputs serially even when asked to use parallel extraction.

Each file's time and peak working set are medians. Group time is the sum of per-file medians. Throughput divides total original MiB by that time in seconds. Group peak is the highest per-file median peak. Small timing differences can reflect measurement noise. Twelve one-frame cases are prefixes of full Silesia files. Keep the groups separate. Webster, Dickens and rust-embed guided development, so these results do not establish performance on unseen data.

All 3,506 benchmark restores matched byte for byte, including 442 warmups. Each of the 88 frames fit its previous payload limit. One archive shrank and 42 retained their original lengths. The local verification files together used 2,046 bytes for full Silesia, 2,178 for the one-frame inputs and 726 for the additional TARs, unchanged from the previous build.

All 35 main archives matched when created directly and by refining Small. Six concurrent writers overlapped compilation, so their creation times are diagnostic. Extraction measurements ran separately. The [compatibility checks](../v7-memory/compat.py) restored all 43 previous archives both serially and in parallel. The earlier reader rejected the new revision without publishing partial output.

The [isolated rust-embed creation trials](rust-embed-create.csv) took 1.943 seconds previously and 1.923 seconds now (-1.0%). Median peak creation memory was 41.00 and 40.97 MiB respectively. One warmup per writer preceded four alternating rounds. All ten direct writes matched their refined counterparts. This measures one package on one machine.

## Reproduce on Windows

Use the [same input caches and controls](../v7-mixed/README.md#reproduce-on-windows) and [pinned native build](../v7-bsc/BUILD.md). Preserve the revision 7 executable and its locally generated archives and verification files. The commands below assume that the previous native executable was saved at `artifacts/v7-round4/measured.exe` and its work directory was `artifacts/v7-round4/evidence`. Set `$crates` to the Cargo registry cache with the six exact .crate files listed in [extra.py](../v7-memory/extra.py). Use fresh paths for new results.

```powershell
$native = (Resolve-Path artifacts/v7text/native).Path
cargo rustc --locked --release -p quarkfold-engine --example v7_research --features v7-lab -- --cfg qfold_bsc -L "native=$native"
$lab = 'target/release/examples/v7_research.exe'
$work = 'artifacts/entropy'
$old = 'artifacts/v7-round4/measured.exe'
$base = @('--lab',$lab,'--previous-lab',$old,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe')
$opts = @('--work',$work,'--previous-work','artifacts/v7-round4/evidence','--previous-csv','benchmarks/v7-mixed/creation.csv','--revision','8','--previous-revision','7')
python -B benchmarks/v7-bsc/measure.py @base @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 6 --csv artifacts/entropy-creation.csv
python -B benchmarks/v7-memory/extra.py @base --inputs artifacts --work artifacts/entropy-extra --crates $crates --revision 8 --parallel-frames --csv artifacts/entropy-extra.csv
python -B benchmarks/v7-bsc/measure.py @base @opts --parallel-controls --parallel-frames --read-only --csv artifacts/entropy-read.csv
python -B benchmarks/v7-bsc/report.py --csv artifacts/entropy-read.csv --extra artifacts/entropy-extra.csv --memory --output artifacts/entropy-results.md
python -B benchmarks/v7-memory/compat.py --lab $lab --work $work --previous-lab $old --previous-work artifacts/v7-round4/evidence --previous-revision 7 --previous-results benchmarks/v7-mixed --results benchmarks/v7-entropy --extra-work artifacts/entropy-extra
python -B benchmarks/v7-mixed/create.py --lab $lab --previous-lab $old --work artifacts/entropy-extra --input rust-embed-8.14.0 --csv artifacts/entropy-write.csv
```

Measured executable SHA-256 `51e89909b82c74eedf82cee858b6dd659d370e1d53a1f3bedf1d1a28c651d838`. The previous reader and control hashes are documented in the [prior run](../v7-mixed/README.md#reproduce-on-windows).
