# V7 PPMd extraction

[Results for every input](RESULTS.md) · [Raw Windows runs](windows.csv) · [Reader](../../crates/engine/src/qf/v7_lab.rs) · [Reproduction script](extract.py)

On the seven full Silesia files containing plain PPMd, **serial Small extraction took 4.2% less time in the first run and 1.9% less in the repeat**. Peak memory fell about 12% in both runs. The repeat improved six files, with `mr` 0.1% slower. Single-frame inputs and the additional TARs changed by only 0.1% in the first run. Profile-guided builds gave mixed results and remain optional.

All 4,086 restores matched the originals byte for byte, including warmups and the [repeat](repeat.csv). Archive hashes stayed identical across builds. The 12 full Compact archives used a different decode path and showed no consistent speed gain.

## What changed

A serial restore of v7 Small now writes plain PPMd frames in chunks of up to 128 KiB to the private staging file. Consecutive frames can reuse the 16 MiB model allocation. Each starts with fresh probabilities and a new range coder. A short decode, incomplete termination, extra bytes, failed write or bad checksum stops the restore. The output becomes visible only after all archive checks pass.

The writer and wire formats are unchanged. Every comparison uses the exact same archive for all three builds of each mode. The old build comes from `d7a552b`. The new build adds streaming. The PGO build adds [profile-guided compilation of ppmd-turbo](training/README.md) using application source and generated examples. The regular build does not require a profile. The PGO measurements used the original training harness. The packaged reproduction helper matched the decoder symbol, function hash and all 199 counters for that function.

Small revision 4 uses plain PPMd (tag 10) on 12 single-frame inputs, seven Silesia files and four additional TARs. Compact revision 8 has no plain PPMd here. Three Compact archives use PPMd for byte-pair tokens (tag 19), which still need a separate expansion pass. The serial streaming change does not speed up that path. Parallel extraction continues to decode each frame independently. A trial moving models between parallel workers increased peak memory on Webster for less than 1% improvement in median elapsed time, so we dropped it.

## How to read the results

- Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1, 7-Zip 26.06 x64, `ppmd-turbo` 0.2.3. The CPU-only [libbsc](../v7-bsc/BUILD.md) library had SHA-256 `1c99e5841128458b2b0e438110a7b3bd7005fe3a1672d22f357c7e036338983f`.
- For each of 43 inputs we timed three builds each of Small and Compact, plus v6 Fast and 7-Zip LZMA2 level 9. The 12 full Silesia files also ran with up to eight workers. These are **separate single-file archives**. The [single solid directory comparison](../reliability-010/README.md) uses a different layout and the stable v6 writer.
- Each method ran once as a warmup and eight more times in a rotating order. Each method occupied each position once. Each run started a new process, extracted to a fresh destination and included the reader's checks and file writes. The runner compared every output byte with the source after stopping the timer. The caches were warm. Other development builds overlapped parts of the single-frame and full-file rotations. Small differences can be noise.
- The tables sum per-file median elapsed times and divide total original MiB by that sum in seconds. Peak memory is the highest per-file median process peak working set. Measures in the PPMd subsets cover **whole files**, including any other codecs inside them. Subsets overlap the total tables. Some single-frame inputs are prefixes of the full files.
- V7 restores the contents of one file. Fast and 7-Zip restore a named file into a directory. Fast and 7-Zip request one or eight threads. The v7 parallel path can use up to eight workers plus the caller. Separate fingerprints generated during local creation protect the lab's native decoder and are excluded from the archive sizes. Never use untrusted archives or external fingerprint files with this lab.

## Reproduce

Use the [locked Small inputs](../v7-small/README.md) and [Compact preparation steps](../v7-parallel/README.md#reproduce-on-windows). Keep the locally generated archive caches and encoder fingerprints. The runner checks all input and archive hashes against [the earlier results](../readers-010/README.md). Supply the two cache directories with `--cache` (containing `single` and `full`) and `--extra` (containing the eight TARs and their archives). Build the native library locally. Create a fresh work directory and keep the old lab executable before building the new reader.

```powershell
$native = (Resolve-Path artifacts/v7text/native).Path
# Run this compilation at d7a552b and again at the revision under test.
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$native"
# Preserve each target/release/examples/v7_research.exe separately as before.exe and after.exe.
cargo build --release --locked -p quarkfold
python -B benchmarks/v7-ppmd/training/build.py --out first --lab
python -B benchmarks/v7-ppmd/extract.py --previous-lab artifacts/ppmd-next/before.exe --lab artifacts/ppmd-next/after.exe --pgo artifacts/ppmd-next/first/applied/release/examples/v7_research.exe --cli target/release/quarkfold.exe --seven 'C:/Program Files/7-Zip/7z.exe' --work artifacts/ppmd-next --cache artifacts/v7-r6/evidence --extra artifacts/dec011/additional --csv artifacts/ppmd-next/repeat.csv
```

For the second run, repeat the last command with `--repeat` and a new CSV path. It alternates just the regular old and new Small readers for eight measured pairs per file after warmup, on all seven full Silesia inputs containing PPMd.

Run `python -B benchmarks/v7-ppmd/report.py` to validate the checked-in CSV and regenerate [the tables](RESULTS.md).
