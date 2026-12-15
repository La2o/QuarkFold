# QFold v6 restore measurements for 0.6.0 development

On Silesia, the updated reader restored the same Small archive in 1.95 s versus 2.06 s for 0.5.0. Peak working set fell from 94.52 to 89.62 MiB. **7-Zip extracted faster on all four Small comparisons** and produced larger archives. On Calgary the new reader took 88.72 ms versus 85.81 ms for 0.5.0.

The largest memory improvement came from reusing a single buffer for raw frames. Full Balanced restore of 128 MiB of deterministic noise used 53.77 MiB versus 77.79 MiB. Selected restore of that one file took 73.27 ms versus 99.06 ms. That workload tests incompressible bytes. It says little about typical text or mixed archives. On Silesia the full Balanced times were within 1%, and the updated reader used slightly more memory.

✅ marks the smallest archive, or a median at least 1% below the next value for time or memory in each group. Both QuarkFold rows share a single archive. The selected rows report the size of the entire archive.

## Small archives

[Raw results](small.csv)

| Input | Reader | Archive bytes | Restore ms | Peak MiB |
|---|---|---:|---:|---:|
| Canterbury | 0.5.0 | ✅ 416,848 | 51.46 | 89.63 |
|  | Updated v6 | ✅ 416,848 | 49.41 | 90.48 |
|  | 7-Zip | 483,668 | ✅ 28.61 | ✅ 10.41 |
| Calgary | 0.5.0 | ✅ 758,125 | 85.81 | 89.15 |
|  | Updated v6 | ✅ 758,125 | 88.72 | 89.14 |
|  | 7-Zip | 853,151 | ✅ 35.81 | ✅ 11.23 |
| Large | 0.5.0 | ✅ 2,295,645 | 219.81 | 50.53 |
|  | Updated v6 | ✅ 2,295,645 | 207.89 | 50.59 |
|  | 7-Zip | 2,556,415 | ✅ 67.35 | ✅ 20.40 |
| Silesia | 0.5.0 | ✅ 46,085,463 | 2,063.23 | 94.52 |
|  | Updated v6 | ✅ 46,085,463 | 1,945.63 | ✅ 89.62 |
|  | 7-Zip | 48,688,206 | ✅ 1,250.98 | 255.88 |

## Balanced archives, including a selected file

[Raw results](balanced.csv)

| Input | Reader | Archive bytes | Restore ms | Peak MiB |
|---|---|---:|---:|---:|
| Silesia | 0.5.0 | 62,961,387 | 82.53 | 50.18 |
|  | Updated v6 | 62,961,387 | 81.94 | 50.64 |
|  | 7-Zip | ✅ 48,688,206 | 1,269.88 | 255.89 |
| silesia/mozilla · selected | 0.5.0 | 62,961,387 | 83.31 | 21.11 |
|  | Updated v6 | 62,961,387 | ✅ 81.65 | ✅ 18.32 |
|  | 7-Zip | ✅ 48,688,206 | 431.81 | 81.36 |
| Noise | 0.5.0 | ✅ 134,218,628 | 67.25 | 77.79 |
|  | Updated v6 | ✅ 134,218,628 | ✅ 63.39 | ✅ 53.77 |
|  | 7-Zip | 134,226,216 | 127.74 | 263.39 |
| noise/random.bin · selected | 0.5.0 | ✅ 134,218,628 | 99.06 | 38.13 |
|  | Updated v6 | ✅ 134,218,628 | ✅ 73.27 | ✅ 32.07 |
|  | 7-Zip | 134,226,216 | 127.33 | 263.40 |

## Small archives at different worker budgets

[Raw results](budgets.csv)

| Input | Reader | Archive bytes | Restore ms | Peak MiB |
|---|---|---:|---:|---:|
| Silesia · 64 MiB | 0.5.0 | 46,085,463 | 4,590.76 | 28.94 |
|  | Updated v6 | 46,085,463 | 4,555.37 | ✅ 27.07 |
| Silesia · 256 MiB | 0.5.0 | 46,085,463 | 1,386.82 | 199.18 |
|  | Updated v6 | 46,085,463 | ✅ 1,177.09 | ✅ 193.52 |

## Method and limits

- Windows x64, AMD Ryzen 7 9800X3D, eight requested threads, unencrypted archives. Other development and build tasks ran on the machine during these trials. These local measurements are sensitive to scheduling and file caches. The four [public corpora](../v6-tuning/README.md) are familiar tuning inputs. This is a regression check.
- The [0.5.0 release](https://github.com/La2o/QuarkFold/releases/tag/v0.5.0) wrote each QFold input once with a 256 MiB worker setting. Both the released CLI and a local release-mode development CLI read the same bytes. The development executable included the updated reader before the 0.6.0 version bump and also reported 0.5.0. Its SHA-256 distinguishes it from the published binary. Other work was in progress in the same checkout.
- 7-Zip 26.06 x64 created its own solid archive with `-mx=9 -ms=on -mmt=8`. This comparison shows the tradeoff against a size-focused preset. A solid stream may need to decode preceding content to extract one file. Noise contains exactly one file, so selecting it still restores all bytes.
- One warmup per reader, followed by three rotated passes in the comparisons with 7-Zip or four alternating passes for the two-reader budget comparison. The tables give medians including process launch and file I/O. Each run used a fresh destination. The [driver](../../scripts/v6_restore_compare.py) checked restored file paths and compared every byte outside the timer. It also checked the dataset fingerprints after the trials.
- Peak MiB is the Windows process peak working set. Auto uses a 128 MiB worker target for full v6 restores. Metadata and process overhead are additional. The CSV columns `source_create_ms` and `source_create_peak_kib` repeat the single writer run for each source archive. They give context and cannot establish an encoder speed change.

## Reproduce

Use the published CLI, a release-mode build of the updated reader and 7za.exe. From the repository root, adapt the first three paths below. Preserve the directory names for matching input fingerprints.

```powershell
$old = 'artifacts/0.5.0/quarkfold.exe'
$new = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
python -B scripts/v6_restore_compare.py $old $new artifacts/canterbury artifacts/next/data/calgary artifacts/next/data/large artifacts/silesia --preset small --seven $seven --runs 3 --work artifacts > small.csv
python -B scripts/v6_restore_compare.py $old $new artifacts/silesia --noise-mib 128 --selection --preset balanced --seven $seven --runs 3 --work artifacts > balanced.csv
python -B scripts/v6_restore_compare.py $old $new artifacts/silesia --preset small --memory 64 256 --runs 4 --work artifacts > budgets.csv
```

| Executable | SHA-256 |
|---|---|
| 0.5.0 | `2aa46d12d552f7864b4128379652973873efc546cc666a2197193b3727862dd6` |
| Updated v6 | `cf1cefa148b28280286ce98ad6713b227b27933ee5e444f2a85f0f2f5c1a633c` |
| 7za.exe | `dd3757f31c97e33776f2590317d4fb12f2da075db3dbb1e3f94d0f2a01d84ffa` |
