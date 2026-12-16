# Silesia full extraction on one thread

[Raw trials](solid.csv) · [Runner](../v7-parallel/solid.py) · [Earlier 0.9.0 run](../v7-parallel/README.md#one-thread-one-archive-with-all-12-files)

Windows 11 Pro x64 on an AMD Ryzen 7 9800X3D. The QuarkFold release-mode CLI from the 0.10.0 development tree and 7-Zip 26.06 x64 each archived the same 12 Silesia files in a single directory (211,938,580 bytes). Creation and extraction requested one thread. The two 7-Zip archives used `-mx=9 -ms=on -mmt=1`. The runner checked the reported codec and block count. QFold used `--preset small --threads 1`.

| Archiver and setting | Archive bytes | Extract MiB/s ↑ | Time | Peak working set |
| --- | ---: | ---: | ---: | ---: |
| QuarkFold 0.10.0 dev · v6 Small | ✅ 46,514,373 | 47.41 | 4.263 s | ✅ 24.49 MiB |
| 7-Zip 26.06 · LZMA2 | 48,686,799 | ✅ 184.04 | ✅ 1.098 s | 210.47 MiB |
| 7-Zip 26.06 · PPMd | 48,056,247 | 12.39 | 16.314 s | 264.36 MiB |

Small produced the smallest archive here. LZMA2 extracted 3.88 times as fast. Both 7-Zip runs used level 9 and one solid block. The presets use different memory budgets. Results depend on the workload and machine.

Time includes process startup, decoding and writing the complete directory to a fresh location. The runner checks all relative file paths and compares contents byte for byte outside the timer. All 12 restores passed. Round zero warms up each method. The next three rounds rotate the order so every method goes first, second and last. Throughput is original MiB divided by median elapsed seconds. Memory is the median of the Windows process peak working sets during extraction. These are warm-cache measurements on one computer. They say nothing about relative creation times.

## Reproduce

Place the [uncompressed Silesia files](../../BENCHMARKS.md#public-data) under `artifacts/silesia` and 7-Zip's standalone `7za.exe` in `artifacts/x64`. Use 64-bit Python, a fresh working directory and a new output CSV. Run from the repository root.

```powershell
cargo build --release --locked -p quarkfold
python -B benchmarks/v7-parallel/solid.py --source artifacts/silesia --work artifacts/silesia-010 --cli target/release/quarkfold.exe --seven artifacts/x64/7za.exe --csv artifacts/silesia-010.csv
```
