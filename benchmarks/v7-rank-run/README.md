# Fast QLFC rank and run profile

[Validated tables](RESULTS.md) · [Counters](counts.csv) · [Decoder timings](entropy.csv) · [Full comparison](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

**Keep the previous decoder.** Each of the three full Silesia runs had a different winner. AVX2 led the pooled single-thread result by 1.25 ms over Previous, but won only 12 of 24 rounds against it. The previous reader beat 7-Zip in 10 rounds versus [21 in the last comparison](../v7-interleave/README.md) with the same executable. The small differences in pooled speed were unreliable.

- On the four files using fast QLFC, Previous took 668.85 ms, AVX2 took 668.87 ms and Early update took 683.41 ms. 7-Zip took 401.63 ms. Both candidates lost all 24 rounds to 7-Zip on that group. The isolated stage took 346.40, 345.38 and 351.32 ms respectively for the three Compact builds.
- AVX2 took 539.67 ms on parallel Silesia versus 541.24 ms for Previous. On 23 single-frame inputs it slipped from 642.55 to 660.58 ms. The eight extra TARs favored 7-Zip at 215.26 ms versus 223.20 ms for AVX2.
- All 2,844 restores matched byte for byte, including warmups. Compact used the same 45,395,111 bytes for full Silesia, 6.9% smaller than 7-Zip at 48,758,631 bytes. Serial peak working set stayed within 0.02 MiB of Previous.

## Where the work goes

A run represents consecutive copies of one byte. The decoder reads a rank to update its symbol list, then a length to decide how many copies to write. Across 17 frames, rank decoding used 90,037,727 of 128,841,971 binary decisions (69.9%). These counts exclude headers and alphabet setup. The [counter build](../v7-bsc/replacement/counts.patch) ran separately from the timers.

OSDB accounted for 1,417,529 of 2,301,293 ranks above 15 (61.6%). Only 47.6% of ranks fit in the first 16 slots there, compared with 94.7–96.9% on the three text inputs. The current x86 decoder already handles those first 16 slots in a vector register. A change limited to that path would miss more than half of OSDB's ranks.

## Compared builds

| Reader | Extraction CSV | Decoder CSV | Change |
| --- | --- | --- | --- |
| Previous | `previous` | `previous` | [Prior native range decoder](../v7-qlfc/README.md), native CPU options |
| AVX2 | `compact` | `control` | Compile just the QLFC source with MSVC `/arch:AVX2` |
| Early update | `tuned` | `native` | Same AVX2 setting plus [move the probability update](../v7-bsc/replacement/predict.patch) before advancing the range |
| 7-Zip | `7z` | — | 26.06 x64, LZMA2 level 9 |

The two probability targets and update rate stay the same. The early update chooses the target from the decoded bit and writes the predictor once. Each of the three new native configurations passed 84 generated archive comparisons, 168 byte-for-byte restores and checks for 1, 2, 4, 6 and 8 partitions. Both timed builds passed 57 v7 lab tests each.

## Measurement and reproduction

The [single-thread and parallel protocol](../v7-interleave/README.md#method) uses separate archives per file, rotating order, excluded warmups and verified output. The 12 full Silesia files each get 24 serial samples per reader. The other groups get eight. Extract times include startup, archive checks and writing the output. The isolated comparison uses 12 timed decoder calls per frame. The three readers were compiled for Windows x64 on a Ryzen 7 9800X3D with Rust 1.100.1 and Visual Studio 2022. These CPU-specific builds require locally generated revision 8 archives and independent trusted fingerprints. Never use untrusted data.

Use the [prior library](../v7-bsc/replacement/README.md), [local caches](../v7-compact-serial/README.md#method) and an x64 VS developer PowerShell at the repo root. Choose fresh work directories.

```powershell
$work = 'artifacts/rank-run-test'
New-Item -ItemType Directory $work
$old = (Resolve-Path artifacts/entropy-rebuilt/native).Path
foreach ($v in 'counts','avx2','predict') {
    python -B benchmarks/v7-bsc/replacement/build_range.py --name "rr-$v" --variant $v
    if ($LASTEXITCODE) { throw 'Build or verification failed' }
}
foreach ($v in 'previous','avx2','predict') {
    $lib = if ($v -eq 'previous') { $old } else { (Resolve-Path "artifacts/rr-$v/native").Path }
    cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$lib"
    if ($LASTEXITCODE) { throw 'Reader build failed' }
    Copy-Item target/release/examples/v7_research.exe "$work/$v.exe"
}
python -B benchmarks/v7-rank-run/counts.py --work $work --library artifacts/rr-counts/native/libbsc.lib --csv "$work/counts.csv"
python -B benchmarks/v7-qlfc/entropy.py --work $work --previous "$old/libbsc.lib" --control artifacts/rr-avx2/native/libbsc.lib --native artifacts/rr-predict/native/libbsc.lib --csv "$work/entropy.csv"
$runner = 'benchmarks/v7-compact-serial/bench.py'
$opts = @('--previous-lab', "$work/previous.exe", '--lab', "$work/avx2.exe",
          '--tuned', "$work/predict.exe", '--work', $work, '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B $runner @opts --csv "$work/windows.csv"
python -B $runner @opts --repeat --csv "$work/repeat.csv"
python -B $runner @opts --repeat --csv "$work/confirm.csv"
```

Run `python -B benchmarks/v7-rank-run/analyze.py` to validate the checked-in counters and timings and regenerate the tables.
