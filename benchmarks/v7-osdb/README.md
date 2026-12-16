# Compact extraction on OSDB

[Validated tables](RESULTS.md) · [Decoder timings](entropy.csv) · [Main run](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

**The OSDB change helps one stage of extraction.** The [follow-up on one logical CPU](PINNED.md) reduced the time for the two fast QLFC frames from 52.33 to 49.08 ms. Each text input took 1.1–1.3% longer in that stage. Across 17 frames the difference was just 0.07 ms.

Local cut complete OSDB extraction from 105.23 to 101.45 ms, winning 20/24 rounds against Previous. 7-Zip won all 24 against Local at a median 66.96 ms. The three text files together increased from 449.02 to 451.81 ms. Across all 12 files Local gained only 0.96 ms over Previous, and its peak working set rose from 26.65 to 27.51 MiB. Keep the new builds optional.

Local reached 172.66 MiB/s versus 168.84 for 7-Zip on the pooled Silesia run. Its round wins against 7-Zip fell from 7/8 to 6/8 to 1/8. All readers slowed in the last run even with fixed affinity. The pooled lead does not establish a consistent win.

## Original comparison with normal scheduling

Front led pooled single-thread Silesia at 163.02 MiB/s versus 162.69 for Previous and 158.68 for 7-Zip. It beat 7-Zip in 16/24 rounds. The three runs had three different winners. OSDB was especially variable in the last run, with all four readers slowing down. Both new readers lost all 24 OSDB rounds to 7-Zip. Their gains over Previous on that file were much smaller in the first two runs.

On 23 single-frame inputs, Front regressed from 825.84 to 891.52 ms and Adaptive to 939.54 ms. Front took 466.19 ms on parallel Silesia versus 472.84 for Previous. 7-Zip won on the eight additional TARs at 189.48 ms versus 193.29 for Front. The decoder alone took 348.24 ms for Previous, 349.63 for Front and 364.54 for Adaptive.

All 2,844 restores in the original comparison and 1,296 in the follow-up matched byte for byte, including warmups. Compact used the same 45,395,111 bytes in both comparisons, 6.9% smaller than 7-Zip's 48,758,631 bytes. OSDB used 2,456,292 versus 2,851,796 bytes, 13.9% smaller.

## What changed

The [rank profile](../v7-rank-run/README.md) showed that OSDB accounts for 61.6% of moves beyond the first 16 symbols. To restore the next run of bytes, the decoder moves the first symbol down the list by a decoded distance. Longer moves can require updating several groups of symbols. We compared two ways to speed up this step without changing how archives are written.

| Reader | Extraction CSV | Decoder CSV | Change |
| --- | --- | --- | --- |
| Previous | `previous` | `previous` | [Existing native range decoder](../v7-qlfc/README.md) |
| Front | `compact` | `control` | [Advance the first 16 symbols](../v7-bsc/replacement/front.patch) before shifting the remaining groups |
| Adaptive | `tuned` | `native` | [Choose a 64-symbol register](../v7-bsc/replacement/adaptive.patch) for streams with at least 128 distinct symbols on AVX-512 VBMI hardware, otherwise use Front |
| 7-Zip | `7z` | — | 26.06 x64, LZMA2 level 9 |

The follow-up uses Adaptive in the `compact` and `control` columns and [Local](../v7-bsc/replacement/local.patch) in `tuned` and `native`. Local passes the input pointer, code and range separately and reconstructs the decoder state in the loop function. The symbol updates and archive layout are unchanged.

The choice depends on the stream alphabet and processor capabilities. There are no filename rules. All three candidates passed 57 lab tests each and the [native differential checks](../v7-bsc/replacement/README.md#symbol-list-experiments). The adaptive build targets the local processor. Its runtime check for VBMI does not make the entire library portable.

## Measurement and reproduction

The [single-thread and parallel protocol](../v7-interleave/README.md#method) uses separate archives per file, rotating order, excluded warmups and verified output. The 12 full Silesia files each get 24 serial samples per reader. The other groups get eight. Extract times include startup, archive checks and writing the output. The isolated comparison uses 12 timed decoder calls per frame. The Compact readers were compiled for Windows x64 on a Ryzen 7 9800X3D with Rust 1.100.1 and Visual Studio 2022. These CPU-specific builds require locally generated revision 8 archives and independent trusted fingerprints. Never use untrusted data.

Use the [prior library](../v7-bsc/replacement/README.md), [local caches](../v7-compact-serial/README.md#method) and an x64 VS developer PowerShell at the repo root. Choose fresh work directories.

```powershell
$work = 'artifacts/osdb-rerun'
New-Item -ItemType Directory $work
$old = (Resolve-Path artifacts/entropy-rebuilt/native).Path
foreach ($v in 'front','adaptive','local') {
    python -B benchmarks/v7-bsc/replacement/build_range.py --name "test-osdb-$v" --variant $v
    if ($LASTEXITCODE) { throw 'Build or verification failed' }
}
foreach ($v in 'previous','front','adaptive','local') {
    $lib = if ($v -eq 'previous') { $old } else { (Resolve-Path "artifacts/test-osdb-$v/native").Path }
    cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$lib"
    if ($LASTEXITCODE) { throw 'Reader build failed' }
    Copy-Item target/release/examples/v7_research.exe "$work/$v.exe"
}
python -B benchmarks/v7-qlfc/entropy.py --work $work --previous "$old/libbsc.lib" --control artifacts/test-osdb-front/native/libbsc.lib --native artifacts/test-osdb-adaptive/native/libbsc.lib --csv "$work/entropy.csv"
$runner = 'benchmarks/v7-compact-serial/bench.py'
$opts = @('--previous-lab', "$work/previous.exe", '--lab', "$work/front.exe",
          '--tuned', "$work/adaptive.exe", '--work', $work, '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B $runner @opts --csv "$work/windows.csv"
python -B $runner @opts --repeat --csv "$work/repeat.csv"
python -B $runner @opts --repeat --csv "$work/confirm.csv"
```

### Follow-up with fixed affinity

The [runner](pin.py) sets affinity for its own process and child processes. All four readers used logical CPU 12, with no priority changes. The follow-up used three serial runs, each with the reversed starting order and eight rotating rounds after warmup. Use an available logical CPU on your machine and record its number. Do not pool these samples with normally scheduled runs.

```powershell
$pin = 'benchmarks/v7-osdb/pin.py'
python -B $pin 12 decoder --work $work --previous "$old/libbsc.lib" --control artifacts/test-osdb-adaptive/native/libbsc.lib --native artifacts/test-osdb-local/native/libbsc.lib --csv "$work/pinned-entropy.csv"
foreach ($i in 1..3) {
    python -B $pin 12 extract --repeat --previous-lab "$work/previous.exe" --lab "$work/adaptive.exe" --tuned "$work/local.exe" --work $work --seven 'C:/Program Files/7-Zip/7z.exe' --csv "$work/pinned-$i.csv"
    if ($LASTEXITCODE) { throw 'Extraction check failed' }
}
```

Run `python -B benchmarks/v7-osdb/analyze.py` to validate the checked-in timings and regenerate the tables.
