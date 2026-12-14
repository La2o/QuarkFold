# QFold v5 and the indexed hybrid

[Complete tables, ranges and peak memory](TABLES.md) · [Raw paired runs](paired.csv) · [Individual Silesia files](individual.csv)

[Comparison with 7-Zip, RAR, ZIP, Zstandard and LZ4](FORMATS.md) · [Windows libraries](binaries.csv) · [Earlier large-file check](large-check.csv)

✅ marks the faster median. A timing gap under 1% of the slower median is too close for a check. Small differences can be noise.

All **516 timed round trips** restored the original bytes. On the ten original inputs, the indexed hybrid produced 6 smaller archives and 4 equal sizes. Median creation time was lower on 7 inputs. On 4, the hybrid was both smaller and faster to create.

| Original input | Size change vs v5 | v5 creation | Hybrid creation | Hybrid faster in paired passes |
|---|---:|---:|---:|---:|
| Calgary | Same | ✅ 15.50 ms | 15.66 ms | 1/6 |
| Canterbury | Same | 13.00 ms | 12.88 ms | 3/6 |
| Large Corpus | -7.161% | 23.82 ms | ✅ 21.83 ms | 6/6 |
| Silesia | -0.990% | 125.84 ms | ✅ 116.23 ms | 6/6 |
| enwik9 | -0.120% | 432.94 ms | ✅ 426.70 ms | 5/6 |
| Synthetic project versions | -4.575% | ✅ 24.96 ms | 27.34 ms | 4/6 |
| Synthetic shifted snapshots | -5.295% | 11.11 ms | 11.16 ms | 4/6 |
| Synthetic duplicate ZIPs | Same | 13.13 ms | 13.00 ms | 3/6 |
| Synthetic random data | Same | 10.84 ms | ✅ 10.72 ms | 4/6 |
| Synthetic telemetry | -2.567% | 13.98 ms | ✅ 9.95 ms | 6/6 |

**Large files.** V6 made smaller archives and had lower median creation times on Large Corpus, Silesia, enwik9 and both Windows libraries. V5 restored Silesia, enwik9 and both libraries faster and used less peak memory on those four. On enwik9, v6 saved only 376,807 bytes out of 314,934,246 and the creation lead was small. V5 varied from 414 to 806 ms. The [earlier six-pass check](large-check.csv) of this same build measured just 0.4% less creation time on enwik9. Treat that speed difference as inconclusive.

**Other inputs.** The hybrid took longer to create the smaller synthetic project versions archive. Of the twelve Silesia files tested individually, two shrank and ten kept the same archive size. The staged TAR comparisons measure a separate workload. The hybrid was smaller than the first v6 stream on nine of ten TAR inputs and faster to create on eight.

**Tuning history.** An earlier build used a single wide match table for long text. It took 513.20 ms versus 497.35 ms for v5 on enwik9. The measured build varies the table by sample and queues fewer large frames. All results below use the measured build.

## How to read these numbers

The baseline is the [0.4.0 Windows CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.4.0) writing indexed QFold v5. The candidate is the [indexed hybrid](../../QFOLD-V6.md#indexed-hybrid). Both used Balanced, eight requested threads and a 256 MiB worker target on Windows 11 Pro with a Ryzen 7 9800X3D. Both formats support password protection and selected extraction. Timings cover unencrypted creation and full restoration. V5 remains the default.

- **Original paths** measure creating and restoring the original files and folders. Both writers see filenames and directory boundaries. The first five datasets are public corpora. The other five are synthetic, designed to exercise repeats, high entropy or structured rows.
- **Staged TAR** measures each CLI on the same single, deterministic USTAR file, prepared outside the timers. This removes the opportunity to use file-level matching. It also allows comparison with the first v6 stream prototype, which accepts only one byte stream. That prototype has different framing, verification and memory controls. Its size includes no directory index.
- **Individual files** cover every member of Silesia, reported separately because they overlap with the corpus test.
- **Windows libraries** add the Rust compiler driver and Chrome 158.0.8127.109. Compare the input hashes before using local copies. Only measurements are included.
- **Earlier large-file check** repeats the same pair on four of the larger inputs. Its 48 measurements are reported separately from the main suite. The extra three-pass comparison with other formats has its own report.

Each method gets one unreported warmup and six measured runs. The driver alternates the two native methods and uses all six orderings on TAR. Each timed command starts a new process and includes file I/O. Extraction is timed separately. The driver compares restored paths and file contents byte for byte after timing. Each input ID hashes the sorted relative file paths and file digests. The small timing differences on short tests can be process startup or system noise. These corpora were used during tuning, so the numbers do not estimate performance on unseen data.

## Reproduce

Use [the corpus preparation instructions](../3b886d9/RESULTS.md#reproduce) to create the data folders and place enwik9 in `artifacts/enwik9`. Extract the official 0.4.0 portable build under `artifacts/release`. Run from the root in PowerShell 7.4 or newer.

```powershell
cargo build --release --locked -p quarkfold --features quarkfold-engine/hybrid-lab --target-dir target/hybrid
cargo build --release --locked -p quarkfold-engine --example v6_lab
$base = "artifacts/release/quarkfold.exe"
$hybrid = "target/hybrid/release/quarkfold.exe"
$stream = "target/release/examples/v6_lab.exe"
$data = "artifacts/data"
$sets = @("$data/calgary", "artifacts/canterbury", "$data/large", "artifacts/silesia", "artifacts/enwik9", "$data/versions", "$data/shifted", "$data/duplicate_zips", "$data/noise", "$data/telemetry")
$files = @(Get-ChildItem artifacts/silesia -File | Sort-Object Name | ForEach-Object FullName)
python -B scripts/hybrid_trials.py $base $hybrid @sets --stream $stream --runs 6 > artifacts/paired.csv
python -B scripts/hybrid_trials.py $base $hybrid @files --layout native --runs 6 > artifacts/individual.csv
# Set these paths to your own copies of the measured libraries.
$rust = "artifacts/rustc_driver-d24bea50b893912f.dll"
$chrome = "artifacts/chrome.dll"
python -B scripts/hybrid_trials.py $base $hybrid $rust $chrome --layout native --runs 6 > artifacts/binaries.csv
python -B scripts/hybrid_trials.py $base $hybrid artifacts/silesia $rust $chrome artifacts/enwik9 --layout native --runs 6 > artifacts/large-check.csv
python -B scripts/hybrid_report.py artifacts > artifacts/TABLES.md
```

### SHA-256 of measured executables

| Method | SHA-256 |
|---|---|
| Released v5 | `78c2a113d79cc7121e750fd3868e5bebc04704d9dd649eab6b42a7a5702c340c` |
| Indexed hybrid | `0c1015c4bf5b8cfd664b76b06e4418d8f0d6a6518c577da3d48237c840a3093a` |
| Original v6 stream | `4ff7fbaa3c0af1cdd3496ef58d398defe2216866cfa7b713aa901e33c87f266a` |
