# V7 Compact planner

[Final results](RESULTS.md) · [Original SHA-256 trial](sha/RESULTS.md) · [Frame alternatives](trials.csv) · [Complete archive sizes](plans.csv) · [Lab commands](../../QFOLD-V7.md#planning-a-compact-archive)

**Planned archives reached 193.48 MiB/s on full Silesia, up 13.00% from 171.22 MiB/s for the previous reader.** Extraction time fell 11.50%. All three runs beat the 10% throughput goal. The new reader processing the original archives reached 170.92 MiB/s. Existing archives need a separate planning pass to see the benefit.

| Full Silesia | Archive bytes | Extract ms | MiB/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Compact revision 8 | 45,395,111 | 1,180.50 | 171.22 | ✅ 26.66 |
| Planned revision 9 | ✅ 45,333,445 | ✅ 1,044.68 | ✅ 193.48 | 38.51 |
| 7-Zip LZMA2 level 9 | 48,758,631 | 1,207.86 | 167.34 | 57.39 |

- Planned won 24/24 aggregate rounds against both controls in the table. It was faster than Compact on all 12 file medians. 7-Zip won on Dickens, OSDB, Reymont, Webster and XML.
- Samba accounts for 80.42 ms of the 135.82 ms reduction. Without Samba, throughput rose about 5.5%. The 23 individual frames improved 4.68% as a group, and eight additional TARs improved 3.31%. The 10% result is specific to this suite and PC.
- No archive grew. NCI saved 49,888 bytes and Samba saved 11,778. The other 41 stayed the same size. Peak working set on Silesia increased 11.85 MiB over Compact. The [first SHA-256 trial](sha/RESULTS.md) improved throughput 5.31%, with a slowdown on NCI.
- All 4,824 timed and warmup restores across the two comparisons matched byte for byte. All 43 final plans also restored exactly in parallel. The older lab reader rejected them cleanly with no destination created.

## What changed

The [planner](../../crates/engine/examples/v7_research/plan.rs) starts with a verified, locally produced Compact revision 8 file. Each candidate must fit the original frame payload. The original bytes remain an option. No file names or benchmark identities enter the choice.

1. Try a [four-lane order-zero rANS codec](../../crates/engine/examples/v7_research/ans.rs), Zstandard 3 and, for larger non-Zstandard frames, Zstandard 19. Zstandard includes FSE sequence coding. The experiment compares complete Zstandard streams. It cannot isolate the contribution of FSE.
2. If an alternate payload fits, check all restored bytes and time three decodes after a warmup. Accept a 5% time reduction, or a smaller payload with no measured slowdown. **None of the 88 rANS trials fit the original payload budget.** All individual frames retained their existing codec. The [trials table](trials.csv) shows the frame choices before considering solid compression.
3. For eligible files over 4 MiB through 32 MiB, try a single Zstandard stream at level 19, then level 22 if 19 missed the archive budget by at most 5%. This lets matches cross frame boundaries. In the final planner a solid candidate also has to cut median staged extraction time by at least 5% in a local trial. The SHA-256 control used a size-only gate for this step. Both builds chose the solid layout on NCI and Samba only.
4. Check the digest of the original before publishing. Revision 9 uses BLAKE3 for the restored file by default. The SHA-256 control keeps the previous digest algorithm. Both builds keep the outer CRC and independent SHA-256 checks for native inputs. The new reader also reuses compressed input buffers on serial LZMA and PPMd runs and streams stored data through a buffer of at most 256 KiB.

**Cost and limits.** Planning is an extra pass after Compact creation. It may try very expensive compression levels. NCI alone took 18.46 seconds to replan with three jobs sharing the PC. The `plan_ms` column includes process startup and candidate trials. It excludes creating the original archive. Preparation times overlap and are unsuitable for comparing creation speeds. The solid reader holds the original output and compressed input in memory. The planner can use substantially more RAM. The 32 MiB cap applies to the original data. Encoder memory can exceed it. Native BSC is restricted to trusted local lab data with independent fingerprints. These tests cover single files. They do not establish bundle, parallel, cross-platform or production performance.

## Method

Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1, Visual Studio 2022. All four extractors used one logical CPU (12) at normal priority. Compact uses serial `unpack`. 7-Zip 26.06 x64 uses `x -mmt=1` on the existing LZMA2 level 9 archives. The [source and baseline hashes](../readers-010/README.md) are fixed. Archive sizes exclude the separate local BSC fingerprint records.

| CSV | Reader | Input archives |
| --- | --- | --- |
| `previous` | Prior native Compact reader from the [OSDB study](../v7-osdb/README.md) | Revision 8 |
| `control` | New reader | Same revision 8 bytes |
| `planned` | New reader | Replanned revision 9 |
| `7z` | 7-Zip | Fixed 7z archives |

Each method gets an excluded warmup and eight measured rounds per file with rotating positions. The main pass covers 12 Silesia files, 23 single-frame inputs and eight additional TARs. Two further Silesia passes reverse the starting order. Each file has its own archive. The TARs restore as single files. The single-frame group overlaps the full group. The timer includes process startup, verification and output to a fresh destination. The runner then compares all restored bytes with the source outside the timer. The rounds group independently timed files by round number.

The initial SHA trial ran first. The final runs used a fresh executable and newly planned archives. Compare each candidate to its own concurrent controls. The improvements cannot all be assigned to a single change.

## Reproduce

Use the [native build instructions](../v7-bsc/replacement/README.md) and [local caches](../v7-compact-serial/README.md#method). Use the default range library in `artifacts/entropy-rebuilt/native` for both builds. Save the revision 8 reader built at `3e4aa95` before building this example. Never obtain native fingerprints from an archive sender. Use an x64 Visual Studio developer PowerShell at the project root. Choose a fresh directory and an available logical CPU.

```powershell
$work = 'artifacts/plan-rerun'
New-Item -ItemType Directory $work
$lib = (Resolve-Path artifacts/entropy-rebuilt/native).Path
cargo rustc --locked --release -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$lib"
if ($LASTEXITCODE) { throw 'Build failed' }
Copy-Item target/release/examples/v7_research.exe "$work/planner.exe"
$dir = 'benchmarks/v7-architecture'
$common = @('--lab', "$work/planner.exe", '--work', $work)
python -B "$dir/prepare.py" @common --jobs 3 --csv "$work/plans.csv"
if ($LASTEXITCODE) { throw 'Planning failed' }
python -B "$dir/trials.py" $work "$work/plans.csv"
$read = @('--cpu', '12', '--previous-lab', 'artifacts/entropy-next/rebuilt.exe',
          '--seven', 'C:/Program Files/7-Zip/7z.exe', '--plans', "$work/plans.csv")
python -B "$dir/bench.py" @common @read --csv "$work/windows.csv"
python -B "$dir/bench.py" @common @read --repeat --csv "$work/repeat.csv"
python -B "$dir/bench.py" @common @read --repeat --csv "$work/confirm.csv"
python -B "$dir/compat.py" @common --previous-lab 'artifacts/entropy-next/rebuilt.exe' --csv "$work/plans.csv"
```

The reproduction script selects `plan-deep` to keep all original candidate trials. Use the reader from `9393303` to reproduce the original extraction path. For the first design, use a separate directory and add `--sha` to `prepare.py`. This reproduces the initial format and selection rule using the current reader. Timing-dependent decisions may differ. Run `python -B benchmarks/v7-architecture/report.py` to validate both checked-in datasets and regenerate the tables.
