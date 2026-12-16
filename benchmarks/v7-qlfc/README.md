# Compact extraction with a replacement range decoder

[Detailed results](RESULTS.md) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv) · [Decoder timings](entropy.csv)

**No consistent single-thread win yet.** New native Compact reached 149.45 MiB/s against 148.65 for 7-Zip and 148.64 for the previous build on full Silesia. It beat 7-Zip in 13 of 24 rounds and in one of three runs, and beat the previous build in 10 rounds. The bounded Rust reader reached 141.19 MiB/s. All 2,844 restores matched byte for byte, including warmups. Compact kept the exact same 45,395,111 archive bytes, 6.9% smaller than 7-Zip's 48,758,631.

- The native entropy stage alone went from 347.92 to 346.14 ms. Full extraction of the four files using it went from 653.54 to 648.57 ms. 7-Zip took 384.13 ms and won all 24 rounds on each of these four. Webster improved from 347.14 to 345.29 ms while OSDB slipped from 121.28 to 121.71 ms.
- Timings also moved on unaffected files. In the first run, the new native build took 794.12 ms on those eight files versus 688.62 ms previously. The pooled gap shrank to 703.85 vs 706.21 ms. The small overall lead could reflect ordinary timing variation.
- The native replacement's pooled peak working set rose from 26.71 to 27.51 MiB. 7-Zip used 57.42 MiB. In parallel the replacement took 538.99 ms versus 532.10 previously and 1,360.95 for 7-Zip.
- On the 23 single-frame inputs the replacement took 520.66 ms against 647.80 for 7-Zip. The eight extra TARs favored 7-Zip at 208.26 ms against 216.59. 7-Zip used less memory on both groups.

Both replacements stay optional. A stronger candidate needs to improve the four affected files reliably, with unchanged archive bytes and checks, across more than one CPU.

## What changed

Only fast QLFC (coder 3) gets a new entropy decoder. Dickens, OSDB, Reymont and Webster use it in 17 frames. Eight other Silesia files act as controls. Other codecs and the archive writer retain their existing implementations. All v7 readers use the same revision 8 archive bytes and require independent fingerprints from a trusted local encoder.

| CSV name | Reader |
| --- | --- |
| previous | Previous Windows Compact build at `5ae1605` with [combined patches](../v7-bsc/entropy/README.md#combined-inverse-sort-build) |
| compact | [Bounded Rust](../../crates/engine/examples/v7_research/qlfc.rs) with the previous library for other native operations |
| tuned | [New native](../v7-bsc/replacement/README.md) with dedicated range state and combined exponent and probability updates, compiled for AMD64 |
| 7z | 7-Zip 26.06 x64, LZMA2 level 9 |

Rust checks the input length and output capacity, tracks the first eight symbols in a register and validates the final range state. Native decoding still assumes trusted input. Neither build is suitable for untrusted archives. The [native build check](../v7-bsc/replacement/build_range.py) verified 84 identical generated archives and 168 byte-for-byte restores. The two lab builds passed 61 Rust-path tests and 57 native-path tests respectively.

## Method

Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1. The [runner](../v7-compact-serial/bench.py) verifies hashes and checks output bytes after timing. Each file has its own archive. Timings include startup, archive checks and writing to a fresh path. 7-Zip creates a directory and restores a named file. Compact restores a file to a specified path. Archive sizes exclude the local fingerprint records. No creation timings are included.

One warmup per reader and input precedes eight timed rounds in rotating order. Each full Silesia file gets two more serial runs with the starting order reversed. Pool the 24 samples per file before taking medians. Serial tests use `unpack` and `7z x -mmt=1`. The parallel control uses up to eight workers plus the caller and `7z x -mmt=8`. Some single-frame inputs overlap full files. The extra TARs are individual files.

The [decoder-only test](entropy.py) alternates native libraries for one warmup and 12 timed calls each per frame. Each output is compared with the prior decoder’s bytes. The timer covers the in-memory entropy call only. It excludes allocation of the destination, inverse sorting and all later steps.

## Reproduce

Use a VS 2022 x64 developer PowerShell, the [previous combined build](../v7-bsc/entropy/README.md#combined-inverse-sort-build), the [replacement library](../v7-bsc/replacement/README.md) and the [same local caches](../v7-compact-serial/README.md#method). Keep the prior combined executable as `previous.exe` in a fresh work folder. Never accept fingerprints from an archive sender.

```powershell
$work = 'artifacts/entropy-next'
$old = (Resolve-Path artifacts/qlfc-marks/native).Path
$new = (Resolve-Path artifacts/entropy-rebuilt/native).Path
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc --cfg qfold_qlfc -L "native=$old"
Copy-Item target/release/examples/v7_research.exe "$work/rust.exe"
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$new"
Copy-Item target/release/examples/v7_research.exe "$work/rebuilt.exe"
$runner = 'benchmarks/v7-compact-serial/bench.py'
$opts = @('--previous-lab', "$work/previous.exe", '--lab', "$work/rust.exe",
          '--tuned', "$work/rebuilt.exe", '--work', $work,
          '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B $runner @opts --csv "$work/windows.csv"
python -B $runner @opts --repeat --csv "$work/repeat.csv"
python -B $runner @opts --repeat --csv "$work/confirm.csv"
python -B benchmarks/v7-qlfc/entropy.py --work $work --previous "$old/libbsc.lib" --native "$new/libbsc.lib" --csv "$work/entropy.csv"
```

Run `python -B benchmarks/v7-qlfc/results.py` to validate the committed measurements and regenerate the tables.
