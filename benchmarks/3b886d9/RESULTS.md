# QFold development benchmarks

[All archive results](README.md) · [Paired runs by platform](PAIRED.md) · [0.3.0 release results](../v0.3.0/README.md) · [Test protocol](../../BENCHMARKS.md)

**The clearest v5 gain was on Silesia.** In the five-pass Windows comparison, median creation time dropped from 307.39 to 129.80 ms. The archive stayed at 63,591,101 bytes. On enwik9 the new median was 432.32 ms, up from 420.31 ms. [Raw paired runs](paired.csv) include every result, order and input hash.

## What changed in v5

Adaptive matching checks a few locations in eligible files before scanning for shared sections. For unrelated inputs, skipping a full read can save substantial time. Nearby edits or unsampled regions can hide matches. Choose `--thorough` when reuse matters more than scan time. Adaptive and the release made equally sized archives on these ten Windows inputs. The [regression suite](../../crates/engine/tests/reliability.rs) covers restoration, and [the matching tests](../../crates/engine/tests/adaptive_matching.rs) exercise the sampling logic. Archive sizes can differ on other data.

| Windows, eight requested threads | 0.3.0 create | Adaptive create | Thorough create | Adaptive archive |
|---|---:|---:|---:|---:|
| Calgary | 15.56 ms | 15.09 ms | 16.10 ms | 1,045,720 B |
| Canterbury | 13.38 ms | 13.27 ms | 13.76 ms | 630,019 B |
| Large Corpus | 29.41 ms | 24.76 ms | 29.50 ms | 3,111,675 B |
| Silesia | 307.39 ms | 129.80 ms | 220.67 ms | 63,591,101 B |
| enwik9 | 420.31 ms | 432.32 ms | 419.26 ms | 314,934,246 B |

- **Memory.** On Silesia the 64 MiB worker target reduced peak working set from 84.8 to 40.1 MiB, and increased creation time to 273.11 ms. On Calgary it added 32,164 bytes. The target controls worker concurrency. Process memory also includes metadata and buffers.
- **Synthetic inputs.** Four project snapshots dropped from 50.42 to 25.54 ms. Duplicate ZIPs went from 13.94 to 15.22 ms, and shifted snapshots from 12.38 to 12.84 ms. Both snapshots and duplicates intentionally contain shared material.
- **Cross-platform.** Silesia creation also fell from 514.88 to 342.53 ms on Linux and from 2,085.46 to 964.64 ms on Intel macOS. On that Mac, the synthetic telemetry case rose from 47.60 to 69.40 ms. Built-in tar.zst created Silesia faster than Adaptive on both hosted runners. The [hosted checks](https://github.com/La2o/QuarkFold/actions/runs/49347569745) built both programs from source with three requested threads. Compare within each host. Shared runners are noisy, and small timing differences are inconclusive.

## Full archive comparison

All 1,122 measurements passed file-by-file verification. On the five public corpora, Balanced QFold v5 made smaller archives than built-in Balanced tar.zst on four sets. On enwik9 it was 2,830,981 bytes larger. XZ Extreme made a smaller archive than both on every public corpus, at a higher creation cost.

| Input | QFold bytes | tar.zst bytes | XZ -9e bytes | QFold create / extract ms | tar.zst create / extract ms | XZ -9e create / extract ms |
|---|---:|---:|---:|---:|---:|---:|
| Calgary | 1,045,720 | 1,052,634 | 851,640 | 14.63 / 13.01 | 18.04 / 13.48 | 684.73 / 28.64 |
| Canterbury | 630,019 | 632,879 | 486,088 | 12.60 / 10.60 | 16.01 / 11.74 | 844.01 / 24.14 |
| Large Corpus | 3,111,675 | 3,221,116 | 2,555,756 | 26.27 / 13.26 | 36.72 / 20.64 | 2,956.10 / 62.06 |
| Silesia | 63,591,101 | 66,217,133 | 48,447,820 | 103.57 / 75.41 | 103.62 / 214.83 | 55,481.08 / 1,062.24 |
| enwik9 | 314,934,246 | 312,103,265 | 214,153,760 | 419.84 / 321.09 | 563.27 / 1,121.93 | 117,711.12 / 2,472.38 |

Silesia creation times of 103.57 and 103.62 ms are effectively tied. The TAR and QFold containers include different metadata. Input hashes cover file contents and paths. Extraction timing includes filesystem work. The XZ column uses GNU tar piped into `xz -9 -e --threads=24`. See [all 36 Silesia settings](README.md#silesia), including speed-oriented alternatives.

![Silesia size and time for all twelve common settings](silesia.svg)

The chart and [full tables](README.md) use a separate run with three passes for each configuration. The five-pass test above rotates the release, Adaptive, Thorough, the worker target and built-in tar.zst through every position. Different run order and system load can shift the medians. Both suites compare every restored file byte for byte and include new process startup. The paired suite also cross-reads archives with the other version on the first pass.

## V6 lab

The [experimental stream](../../QFOLD-V6.md) saved about 3.0% against the independent-block control on Silesia. Encoding took 386 ms versus 165 ms. It produced larger streams on Calgary, Canterbury, Large Corpus and enwik9. The largest savings were on synthetic project snapshots and shifted snapshots, where repeats are common. The experiment stays separate from the v5 writer. [See every timing and block choice](v6.csv).

## Additional measurements

- [Small-file encoder samples](small-files.csv) cover in-memory legacy blocks, without the v5 archive index or process launch.
- [Windows creation I/O](read-operations.csv) counts process reads, including cached reads. It cannot measure physical disk access or antivirus behavior.
- [Sentinel-2B results](sentinel.csv) use the [Zarr protocol](../../zarr/SENTINEL.md). On the lossless 8 MiB image QFold Fast stored 4,794,253 bytes and wrote/read in 8.66/6.81 ms. Zstd 1 stored 6,340,446 bytes and took 4.86/3.48 ms. See [peak RAM](memory.csv), [scaling with fixed chunks](scale.csv) and [the separate, potentially lossy BitRound test](bitround.txt). The 512 MiB case peaked at 82.7 MiB writing and 67.9 MiB reading, including Python. These are streaming tests with eight concurrent operations.

## Reproduce

The Windows candidate is [3b886d9](https://github.com/La2o/QuarkFold/tree/3b886d9) built with Cargo's locked release profile. Its executable still carries the 0.3.0 package version. Use the hashes to distinguish it from the [published release](https://github.com/La2o/QuarkFold/releases/tag/v0.3.0). The hosted revision [8f370c7](https://github.com/La2o/QuarkFold/commit/8f370c7) changed the workflow input to Silesia after the Calgary host rejected a download. The engine code was identical.

| Windows executable | SHA-256 |
|---|---|
| Published 0.3.0 | `6eea6cb426f04f57ab7128cc13ee6eed2cfb6972b93ad95b9378dc638d69cf5b` |
| Development 3b886d9 | `1a25992a4569de6b07f103b65d5fdb1538c108e84fde9ff75043c639dc8151e6` |

Use the [same machine settings, external programs and datasets](../../BENCHMARKS.md#how-we-measured) as the release comparison. Follow [the six-group procedure](../../BENCHMARKS.md#reproduce) with the candidate CLI. For the additional trials, start with a fresh `artifacts/data` folder. Place the release binary in `artifacts/release` and use the original corpus downloads. The paired driver generates five extra synthetic inputs itself.

```powershell
cargo build --locked --release -p quarkfold
cargo build --locked --release -p quarkfold-engine --example v6_lab
python -c "import sys,tarfile,pathlib; sys.path.insert(0,'scripts'); import extended_benchmark,project_versions; d=pathlib.Path('artifacts/data'); d.mkdir(); extended_benchmark.generate(d,pathlib.Path('artifacts/extended/large.tar.gz')); project_versions.generate(d/'versions'); tarfile.open('artifacts/calgary.tar.gz').extractall(d/'calgary',filter='data')"
$inputs = @('artifacts/data/calgary','artifacts/canterbury','artifacts/data/large','artifacts/silesia','artifacts/enwik9')
python scripts/v5_regression.py artifacts/release/quarkfold.exe target/release/quarkfold.exe @inputs --work artifacts > paired.csv
python scripts/v6_lab.py target/release/examples/v6_lab.exe @inputs artifacts/data/versions artifacts/data/shifted artifacts/data/noise --threads 8 --runs 3 --memory-mib 256 --work artifacts > v6.csv
```

The three report scripts on main regenerate the committed tables and figure from the saved CSVs.

```powershell
python scripts/archive_report.py benchmarks/3b886d9 "dev 3b886d9"
python scripts/archive_chart.py benchmarks/3b886d9 "dev 3b886d9"
python scripts/development_report.py benchmarks/3b886d9
```
