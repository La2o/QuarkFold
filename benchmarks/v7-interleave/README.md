# Interleaving fast QLFC streams on one thread

[Full results](RESULTS.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv) · [Entropy only](entropy.csv)

**Keep the previous native decoder.** It finished first in all three full Silesia runs, reaching 168.05 MiB/s against 165.59 for Paired and 165.29 for 7-Zip. Previous won 21 of 24 rounds against 7-Zip on this PC, up from [13 of 24 in a separate run](../v7-qlfc/README.md) with the same executable. Timing variation matters at this margin. All 2,844 restores matched byte for byte, including warmups. Compact retained the same 45,395,111 bytes, 6.9% smaller than 7-Zip's 48,758,631 bytes.

- Across 17 fast QLFC frames the isolated decoder took 386.80 ms with Previous, 419.12 ms with Control and 444.14 ms with Paired. Interleaving added 6.0% over Control and 14.8% over Previous.
- On the four affected files, extraction rose from 550.99 to 583.06 ms. 7-Zip finished in 338.43 ms and won every round on each of those files. The other eight files favored Compact. Their timings also moved despite bypassing this change.
- Paired increased the full serial peak working set from 27.11 to 27.52 MiB. Parallel extraction was close at 483.46 ms for Previous and 483.96 ms for Paired. On the 23 single-frame inputs Previous won at 507.83 ms. On the eight extra TARs 7-Zip won at 204.30 ms.
- Each new build passed 57 lab tests, 84 identical archive comparisons and 168 byte-for-byte restores. Generated cases covered 1, 2, 4, 6 and 8 partitions, including mixed stored and compressed data. The tests checked bytes beyond the decoded output as well.

## What was tested

The [paired decoder](../v7-bsc/replacement/pair.patch) advances two adjacent compressed streams on the calling thread. It decodes both symbol ranks, then both run lengths. When one ends, the remaining stream finishes alone. Stored partitions are copied directly. OpenMP is disabled. The parallel comparison uses the existing Rayon path, which dispatches individual streams and bypasses the paired loop.

| Label | CSV method | Reader |
| --- | --- | --- |
| Previous | `previous` | [Previous native range build](../v7-qlfc/README.md) with one model |
| Control | `compact` | Same code and two initialized models as Paired, first stream decoded to completion before the second |
| Paired | `tuned` | Two models, alternating rank and run operations on one thread |
| 7-Zip | `7z` | 7-Zip 26.06 x64, LZMA2 level 9 |

The isolated CSV uses `previous`, `control` and `native` respectively. Comparing Paired with Control measures the effect of changing the schedule. The control also changes the organization of the decoder, so a difference from Previous cannot be attributed solely to memory allocation.

## Method

The [fixed archive comparison](../v7-qlfc/README.md#method) ran on Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1. Each file has a separate archive. All Compact runs used the same revision 8 archives. Archive sizes exclude the independent local fingerprint records. The timed path includes startup, checks and writing to a fresh path. 7-Zip restores a named file in a new directory. The lab writes the contents to a specified file. The runner verifies source and archive hashes and compares every output byte outside the timer.

Each file gets one excluded warmup and eight measured rounds per reader in rotating order. The full Silesia serial suite runs three times, the latter two starting in reverse order. Serial uses `unpack` and `7z x -mmt=1`. Parallel uses up to eight workers plus the caller and `7z x -mmt=8`. Single-frame inputs can overlap the full files. The extra TAR inputs are extracted as individual files. The decoder-only comparison rotates three libraries over one warmup and 12 measured calls per frame. It checks the entropy output against Previous on every call.

## Reproduce

Use a Visual Studio 2022 x64 developer PowerShell, the [native range baseline](../v7-bsc/replacement/README.md) and the [trusted local caches](../v7-compact-serial/README.md#method). Use only archives and fingerprint records generated locally. The native decoder assumes valid input.

```powershell
$work = 'artifacts/interleave-run'
New-Item -ItemType Directory $work
$old = (Resolve-Path artifacts/entropy-rebuilt/native).Path
foreach ($variant in 'control','paired') {
    python -B benchmarks/v7-bsc/replacement/build_range.py --name "lane-$variant" --lanes $variant
    if ($LASTEXITCODE) { throw 'Library build or validation failed' }
}
foreach ($variant in 'previous','control','paired') {
    $lib = if ($variant -eq 'previous') { $old } else { (Resolve-Path "artifacts/lane-$variant/native").Path }
    cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$lib"
    if ($LASTEXITCODE) { throw 'Reader build failed' }
    Copy-Item target/release/examples/v7_research.exe "$work/$variant.exe"
}
python -B benchmarks/v7-qlfc/entropy.py --work $work --previous "$old/libbsc.lib" --control artifacts/lane-control/native/libbsc.lib --native artifacts/lane-paired/native/libbsc.lib --csv "$work/entropy.csv"
$runner = 'benchmarks/v7-compact-serial/bench.py'
$opts = @('--previous-lab', "$work/previous.exe", '--lab', "$work/control.exe",
          '--tuned', "$work/paired.exe", '--work', $work, '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B $runner @opts --csv "$work/windows.csv"
python -B $runner @opts --repeat --csv "$work/repeat.csv"
python -B $runner @opts --repeat --csv "$work/confirm.csv"
```

Run `python -B benchmarks/v7-qlfc/results.py --interleave` to validate the checked-in data and regenerate the tables.
