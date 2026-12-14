# Seven archive settings compared

[Raw measurements](formats.csv) · [V5 and v6 on more inputs](README.md) · [Reproduction script](../../scripts/hybrid_formats.py)

On **Silesia**, QFold v6 was fastest to create and QFold v5 was fastest to extract. On **Canterbury**, TAR + LZ4 created fastest and QFold v6 extracted fastest. 7-Zip produced the smallest archive in both tests. These rankings apply only to the seven settings and two inputs below.

✅ marks the smallest archive, fastest creation and fastest full extraction in each table. Equal sizes and timing gaps under 1% of the runner-up get no check. This is a display convention. Three passes are too few to establish small differences reliably, especially for Canterbury where process startup can dominate.

### Canterbury

| Method | Archive bytes | Create ms | Extract ms |
|---|---:|---:|---:|
| QFold v5 | 630,019 | 13.25 | 10.87 |
| QFold v6 | 630,019 | 12.39 | ✅ 10.34 |
| TAR + Zstandard | 632,879 | 15.54 | 12.09 |
| TAR + LZ4 | 1,234,343 | ✅ 12.08 | 10.60 |
| ZIP | 745,585 | 16.00 | 13.09 |
| 7-Zip 7z -mx5 | ✅ 485,804 | 258.01 | 27.66 |
| RAR -m3 | 514,484 | 62.69 | 43.47 |

### Silesia

| Method | Archive bytes | Create ms | Extract ms |
|---|---:|---:|---:|
| QFold v5 | 63,591,101 | 128.38 | ✅ 80.66 |
| QFold v6 | 62,961,387 | ✅ 108.62 | 85.94 |
| TAR + Zstandard | 66,217,133 | 140.94 | 202.49 |
| TAR + LZ4 | 101,809,576 | 337.32 | 139.64 |
| ZIP | 68,896,184 | 1,822.60 | 334.13 |
| 7-Zip 7z -mx5 | ✅ 49,597,377 | 15,331.01 | 804.36 |
| RAR -m3 | 54,211,743 | 2,178.24 | 392.90 |

## Method

- Windows 11 Pro, Ryzen 7 9800X3D. Each method received the same original paths, one warmup and three measured runs in rotating order. All 42 measured extractions matched the original paths and bytes. Medians include process startup and file I/O. The CSV also includes a separate archive test and peak working set.
- The [released QuarkFold 0.4.0 CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.4.0) wrote v5, ZIP, TAR + Zstandard and TAR + LZ4. The [separate hybrid CLI](../../QFOLD-V6.md#indexed-hybrid) wrote v6. Each used Balanced, eight requested threads and automatic worker memory. These are complete archive operations. The Zstandard and LZ4 rows measure QuarkFold’s TAR writers. QFold itself uses Zstandard on many blocks.
- The other tools were 7-Zip 26.06 x64 (`7za -mx=5 -mmt=8`) and RAR 7.23 x64 (`rar -cfg- -m3 -mt8`). Settings differ in effort, memory and actual parallelism. A check compares measured outcomes within the table. It makes no claim about other presets or tools.
- The separate [six-pass comparison](TABLES.md) uses a 256 MiB worker target for QFold and a different run order. Its times should be read within that comparison. Both public corpora were used while tuning.

## Reproduce

Prepare the [original inputs](../../BENCHMARKS.md#reproduce) and [hybrid build](README.md#reproduce). Supply locally installed copies of the external tools. Run from the repository root in PowerShell 7.4 or newer.

```powershell
python -B scripts/hybrid_formats.py measure artifacts/release/quarkfold.exe target/hybrid/release/quarkfold.exe artifacts/x64/7za.exe artifacts/rar-723/Rar.exe artifacts/canterbury artifacts/silesia > artifacts/formats.csv
python -B scripts/hybrid_formats.py report artifacts/formats.csv
```
