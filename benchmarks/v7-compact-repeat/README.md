# Compact single-thread follow-up

[Results and individual timings](RESULTS.md) · [Main run](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv)

**No consistent single-thread lead over 7-Zip yet.** Tuned Compact won two of the three Silesia runs and 13 of 24 rounds. Pooling each file's 24 samples gave a small advantage to 7-Zip at 158.98 MiB/s against 158.05 MiB/s for tuned Compact. The runs were close enough for the winner to change with the aggregation method. Tuned Compact took 1.5% less time than the prior tuned reader, using the same 27.52 MiB peak working set. The unmodified-library build reached 155.23 MiB/s.

Webster improved from 361.70 to 344.23 ms, while OSDB rose from 120.27 to 120.97 ms. 7-Zip was faster on both in every measured round. All 2,844 restores matched byte for byte, including warmups. Compact kept the same 45,395,111 bytes across the 12 full files, 6.9% smaller than the 48,758,631 bytes from 7-Zip.

## Readers

| Label | Reader |
| --- | --- |
| previous | Previous **tuned** build at `8710cb8`, with the original Windows QLFC patch |
| compact | New Rust reader with the unmodified native library |
| tuned | New Rust reader with the [combined Windows patches](../v7-bsc/entropy/README.md#combined-inverse-sort-build) |
| 7z | 7-Zip 26.06 x64, LZMA2 level 9 |

The [Rust reader](../../crates/engine/examples/v7_research/bsc.rs) uses the idle inverse-sort table to hold the next compressed block. It releases that input before reconstructing the table. On [wrapped text](../../crates/engine/examples/v7_research/wrap.rs), the reader copies multiple unchanged lines at once. On x86-64 it scans 32 bytes at a time for possible control characters and falls back to an exact search when needed. The optional Windows build also selects entropy probabilities directly and reduces the maximum number of inverse-sort chain marks from 4,096 to 512.

## Other results

- On 23 single-frame inputs, tuned Compact took 517.83 ms against 643.66 ms for 7-Zip. On eight additional TARs, 7-Zip finished first at 210.54 ms against 217.30 ms for tuned Compact. 7-Zip used less peak memory on both groups.
- Parallel Silesia extraction slipped from 493.37 to 509.37 ms compared with the previous tuned build. Tuned Compact still restored 11 of 12 files faster than 7-Zip and reached 396.81 MiB/s against 152.20 MiB/s.
- Both new builds passed all 57 native lab tests. The combined native patch also passed 84 encoder comparisons and 168 byte-for-byte restores on generated inputs.

## How we measured

Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1. All three Compact readers used the **same revision 8 archives**. Each file has its own archive. The 12 full Silesia inputs, 23 single-frame inputs and eight additional TARs use the [previous Windows method](../v7-compact-serial/README.md#method). Some prefixes overlap full inputs. The TARs are restored as individual files. Neither directory extraction nor compression time was measured.

The [runner](../v7-compact-serial/bench.py) verifies the hashes of each source and archive and compares every restored byte. Timings include process startup, reader checks and writing to a fresh path. The independent byte comparison happens after the timer stops. 7-Zip creates a directory and restores a named file. The lab restores contents to a specified file. The lab requires trusted local encoder fingerprints, excluded from sizes. Never supply untrusted archives or third-party fingerprints.

Single-thread runs use `unpack` and 7-Zip `x -mmt=1`. The parallel control uses up to eight workers plus the caller and 7-Zip `x -mmt=8`. Each input gets one warmup excluded from the results and eight measured rounds in rotating order. Both full serial repeats reverse the initial order. The combined result uses each file's median across all 24 timed samples, then sums those medians. The round counts compare the same round number across files, with no discarded slow samples. These are repeated measurements on one computer.

## Reproduce

Prepare the [locked caches](../v7-ppmd/README.md#reproduce). Follow the [build instructions](../v7-bsc/entropy/README.md) to make each of the three readers above. Keep separate copies of the executables. Use fresh output paths under the work directory.

```powershell
$work = 'artifacts/serial-next'
$runner = 'benchmarks/v7-compact-serial/bench.py'
$opts = @('--previous-lab', "$work/previous.exe", '--lab', "$work/v7text.exe",
          '--tuned', "$work/qlfc-marks.exe", '--work', $work,
          '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B $runner @opts --csv "$work/windows.csv"
python -B $runner @opts --repeat --csv "$work/repeat.csv"
python -B $runner @opts --repeat --csv "$work/confirm.csv"
```

Use `python -B benchmarks/v7-compact-repeat/compare.py` to validate the checked-in CSV files and regenerate the report.
