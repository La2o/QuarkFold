# Can v7 restore faster at v6 Small's size?

[Compact and parallel follow-up](../v7-bsc/README.md) · [Full-file follow-up](SILESIA.md) · [Time, payload and memory tables](RESULTS.md) · [Creation](pack.csv) · [First sweep](read.csv) · [Repeat](repeat.csv) · [Patch recovery](../v7-ordered-next/RESULTS.md)

**Seven of 23 frames switched to a faster codec within the Small size limit.** The v7 Small payloads used 17,492,433 bytes, 46,797 fewer than v6 Small. Mozilla switched to Zstandard. Six other inputs switched to Brotli, including XML, which took 10.6 ms to restore on repeat versus 63.4 ms with v6 Small. Twelve retained PPMd, the main remaining bottleneck. On repeat the sum of the per-file medians fell from 1.617 s to 1.542 s. Several unchanged streams were slower in the lab reader.

| Mode | Faster than 7-Zip on repeat | Total file bytes | Create once |
| --- | ---: | ---: | ---: |
| v6 Small | 10/23 | 17,542,568 | 18.46 s |
| v6 Small with 25% allowance | 22/23 | 19,148,159 | 28.32 s |
| v7 pack | ✅ 23/23 | 23,114,070 | ✅ 0.55 s |
| v7 Small | 11/23 | ✅ 17,494,043 | 81.21 s |

The new mode still falls short of the 25% option on speed. The default v7 pack mode used about 32% more space than v6 Small. **V7 is a single-file lab.** It stores bytes without path or timestamp metadata and writes one output file directly. V6 and 7-Zip create a directory and restore a named file. Compare the payload table for the size limit, since container features differ. These figures cover the Windows development build only.

## Test method

We used the [same inputs](../single-restore/README.md) as the previous 23-file comparison. Each command received the single file directly. Each of twelve Silesia prefixes and eleven package TARs fits a single v6 Small and v7 Small frame. The v7 pack control can span multiple records. The 7-Zip control is 26.06 x64 at level 9 with solid compression. Creation uses eight requested threads on 7-Zip and v6 to match the previous frame settings. Both v7 commands run serially. Creation times are indicative, with one fixed-order pass, and some background work overlapped setup.

Each extraction uses one requested thread, a new process and a fresh destination. Each sweep includes one warmup per method and five measured rotations. The repeat reverses the orders. The timer includes startup and writing to disk. Windows peak working set is per process. All 1,150 measured restores, 230 warmups and 115 creation checks matched every byte. The runner checks source and archive hashes, payload sizes and framing. The machine was a Windows x64 Ryzen 7 9800X3D with warm file caches.

The lab and CLI were built before the release version bump. Their SHA-256 values were `44a133c7f207c914065fd937afa4e977c4413293b9ec335f0f71efbb0c87d025` and `310ef783301acc7642525e753716e6597671839406fe476f38510c6c1fa0669e` respectively. The v7 commands are absent from the shipping binaries.

## Reproduce on Windows

Use the [previous input setup](../single-restore/README.md#reproduce) with 64-bit Python 3.11 or newer and fresh paths.

```powershell
cargo build --release --locked -p quarkfold-engine --example v7_research --features v7-lab
cargo build --release --locked -p quarkfold --features quarkfold-engine/v7-lab
$common = @('--cli','target/release/quarkfold.exe','--lab','target/release/examples/v7_research.exe',
    '--seven','artifacts/x64/7za.exe','--silesia','artifacts/silesia',
    '--packages','artifacts/locked','--work','artifacts/trial')
foreach ($phase in @('pack','read','repeat')) {
    python -B benchmarks/v7-small/trial.py $phase @common --csv "artifacts/$phase.csv"
}
python -B benchmarks/v7-small/report.py
```

The report uses the three committed CSVs. To regenerate it with your own measurements, replace the three files beside the report script first.
