# QFold Balanced on 751 distinct files

**QFold created and extracted archives faster than type-sorted 7-Zip Normal in all 11 comparisons.** The CSV set was the only size win against that setting. Across all current settings, QFold was fastest at extraction in six cases. Other settings took every creation and size win. These results cover development builds.

[All times and speeds](RESULTS.md) · [Raw trials](local) · [Six-run repeats](#isolated-repeats) · [Hosted tests](#silesia-on-other-machines) · [Input counts](../unique-v6/inventory.csv)

## A 350-file backup with eight CPUs

On 266.10 MiB of real files, the new writer saved **1,331,298 bytes** against the previous build. The gap to 7-Zip fell from **9.48% to 8.51%**. That closes 10.2% of the original difference, with 11,749,552 bytes left. QFold delivered **8.6× the creation throughput** and **11.6× the extraction throughput** of 7-Zip.

| Method | Archive bytes | Create MiB/s | Create ms | Extract MiB/s | Extract ms | Saved MiB/s | Peak MiB create / extract |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 149,774,991 | 131.83 | 2,018.55 | ✅ 1,765.60 | 150.72 | 61.10 | 162.4 / 40.3 |
| 7-Zip Normal sorted | ✅ 138,025,439 | 15.40 | 17,281.02 | 152.40 | 1,746.10 | 7.78 | 977.0 / 325.5 |
| RAR Normal | 145,358,012 | 36.15 | 7,361.25 | 292.01 | 911.27 | 17.33 | 298.6 / 45.0 |
| ZIP Deflate 5 | 163,843,941 | 105.95 | 2,511.60 | 274.72 | 968.65 | 43.74 | 186.6 / 6.4 |
| TAR.Zstd 3 | 165,508,210 | ✅ 993.47 | 267.85 | 728.24 | 365.40 | ✅ 404.19 | 145.8 / 6.3 |
| TAR.LZ4 1 | 197,863,143 | 442.57 | 601.27 | 481.10 | 553.12 | 128.93 | 9.4 / 9.5 |
| TAR.Snappy | 199,163,746 | 844.30 | 315.18 | 1,089.52 | 244.24 | 241.66 | 4.6 / 4.1 |
| Prior QFold | 151,106,289 | 131.86 | 2,018.02 | 1,879.51 | 141.58 | 60.45 | 155.7 / 47.4 |

✅ marks the smallest archive and highest rates among the current methods. Peak memory is the median peak for each operation. A TAR pipeline can use more memory across its processes. The prior build is a control.

## Isolated repeats

These are separate medians of six timed runs per method after warmup. Each case ran alone with the prior and new QFold builds and TAR.Snappy. The percentages and byte changes below compare new QFold with prior QFold. Higher rates are better. Lower memory and fewer bytes are better. [All repeat results](repeats.csv) · [Individual trials](recheck)

| Dataset | CPUs | Archive bytes vs prior | Create MiB/s | Change | Extract MiB/s | Change | Peak create MiB | Peak extract MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 8 | -1,331,298 | 131.65 | -0.1% | 1,683.41 | +2.1% | 163.3 (+5.1%) | 39.7 (-16.2%) |
| Mixed files | 8 | -11,304 | 141.62 | -1.8% | 1,453.65 | -0.3% | 91.9 (-5.6%) | 39.6 (+0.2%) |
| Mixed files | 1 | -11,306 | 29.97 | -4.2% | 1,182.69 | -0.5% | 35.9 (-0.1%) | 15.1 (+0.0%) |
| Silesia | 8 | -1,687 | 103.48 | +1.5% | 2,489.21 | +1.4% | 122.7 (+1.1%) | 43.7 (+0.1%) |
| Source and markup | 1 | -2,606 | 11.99 | -4.9% | 945.38 | -0.8% | 14.1 (+0.1%) | 6.3 (-0.1%) |
| CSV tables | 1 | 0 | 15.67 | +0.8% | 775.88 | +1.0% | 14.7 (+0.8%) | 6.3 (+0.0%) |
| PDFs | 1 | 0 | 249.68 | +0.9% | 1,027.28 | +0.1% | 28.0 (+0.2%) | 17.2 (+0.1%) |
| Photos | 1 | 0 | 465.96 | +0.7% | 1,355.95 | -1.0% | 24.1 (-0.2%) | 7.6 (+0.4%) |
| Executables and libraries | 1 | 0 | 18.95 | +0.1% | 564.43 | +1.0% | 18.8 (+0.2%) | 6.7 (+0.3%) |
| Canterbury | 1 | 0 | 16.80 | +0.2% | 548.17 | -0.2% | 11.5 (+1.4%) | 4.5 (+2.1%) |
| Calgary subset | 1 | 0 | 13.78 | +0.4% | 530.55 | +0.0% | 11.4 (+0.0%) | 4.4 (-0.7%) |

- On the backup, creation took 2.021 s versus 2.019 s previously. Peak creation memory rose 5.1% and peak extraction memory fell 16.2%. Extraction throughput improved 2.1% here but fell 6.1% in the two-run main comparison. A consistent extraction speedup remains unproven.
- On the 127-file mix, creation throughput fell 4.2% with one CPU and 1.8% with eight. The main eight-CPU comparison showed a larger 13.3% drop. Peak creation memory fell 5.6% with eight CPUs. The source set saved 2,606 bytes at a 4.9% throughput cost.
- No dataset grew. Four datasets shrank and six held their prior size. The new writer compares numeric transforms with complete patches, refines structured text and video searches, and reuses buffers. These measurements include the changes together.

## How often QFold won

Each cell counts strict wins by QFold in cases where both settings ran. The main comparison used two timed trials per method after warmup. The one-CPU cases shared the host. The 127-file mix appears under both CPU limits. Counts describe this selection of data and settings.

| QFold vs | Smaller archive | Faster creation | Faster extraction | More saved per second |
|---|---:|---:|---:|---:|
| 7-Zip Normal sorted | 1 / 11 | 11 / 11 | 11 / 11 | 11 / 11 |
| 7-Zip Normal | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| RAR Normal | 1 / 11 | 8 / 11 | 11 / 11 | 7 / 11 |
| ZIP Deflate 5 | 10 / 11 | 8 / 11 | 11 / 11 | 10 / 11 |
| TAR.Zstd 3 | 10 / 11 | 1 / 11 | 11 / 11 | 0 / 11 |
| TAR.LZ4 1 | 11 / 11 | 0 / 11 | 11 / 11 | 2 / 11 |
| TAR.Snappy | 11 / 11 | 0 / 11 | 6 / 11 | 2 / 11 |
| TAR.Gzip 6 | 8 / 9 | 3 / 9 | 9 / 9 | 3 / 9 |
| TAR.Bzip2 6 | 5 / 9 | 5 / 9 | 9 / 9 | 5 / 9 |
| TAR.Brotli 5 | 6 / 9 | 4 / 9 | 9 / 9 | 4 / 9 |
| TAR.XZ 6 | 0 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| 7-Zip PPMd | 3 / 9 | 6 / 9 | 9 / 9 | 6 / 9 |
| 7-Zip Ultra | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| RAR Best | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| TAR.XZ 9e | 0 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |

The last four rows are extra compression references. We used type-sorted solid LZMA2 at level 5 for the main 7-Zip comparison. The two largest inputs used a shorter list of seven current methods. The other nine cases used 16.

## Silesia on other machines

[GitHub Actions](https://github.com/La2o/QuarkFold/actions/runs/51471803043) rebuilt the same engine and the prior revision. Each reader restored archives from both writers on the same runner. Each row gives the size and creation time for that build, then the time it took to extract each writer’s archive to the runner filesystem. Peak memory covers creation and extraction of the build’s own archive. Medians exclude warmups and use two creations and four restores per pairing.

| Host | CPUs | Reader | Archive bytes | Create ms | Restore prior ms | Restore new ms | Peak MiB create / restore own |
|---|---:|---|---:|---:|---:|---:|---:|
| Ubuntu | 1 | Prior | 55,818,354 | 19,861.71 | 199.67 | 199.50 | 30.4 / 14.6 |
| Ubuntu | 1 | New | 55,816,667 | 19,344.55 | 199.68 | 198.95 | 31.1 / 14.9 |
| Ubuntu | 4 | Prior | 55,850,204 | 7,705.14 | 92.62 | 92.83 | 70.4 / 32.4 |
| Ubuntu | 4 | New | 55,848,517 | 7,604.83 | 93.18 | 93.72 | 71.6 / 32.6 |
| Windows | 1 | Prior | 55,818,357 | 18,282.99 | 245.47 | 239.79 | 22.8 / 13.7 |
| Windows | 1 | New | 55,816,670 | 17,731.31 | 239.98 | 238.03 | 22.8 / 13.7 |
| Windows | 4 | Prior | 55,850,207 | 6,760.45 | 110.88 | 120.16 | 65.1 / 29.9 |
| Windows | 4 | New | 55,848,520 | 6,700.52 | 113.27 | 120.05 | 62.8 / 29.9 |

Both hosts reproduced the 1,687-byte saving on Silesia at both CPU limits. Creation was quicker in all four comparisons. Restoring each build’s own archive took slightly less time with one CPU and longer with four. On Windows with four CPUs, the time rose from 110.88 to 120.05 ms. The prior reader also took 120.16 ms on the new archive. The slowdown in this sample persisted across readers, so attributing it all to the new reader would overstate the evidence. Timings on shared runners can vary.

[Ubuntu results](hosted/ubuntu-24.04/results.md) · [Windows results](hosted/windows-latest/results.md) · [Measurement code](../paired-015/paired.py)

## Reproduce

- Local builds used [0359875](https://github.com/La2o/QuarkFold/commit/03598758081f7d701ab2d1a2a1a08160bc7fbea1) and [76a5ea6](https://github.com/La2o/QuarkFold/commit/76a5ea6e5d2453e93573e23bc8c19ad008c850fc) with the same stable v6 format. The [hosted build](https://github.com/La2o/QuarkFold/commit/dda17f342638db4b3ab9cecc6cb8536922eade5e) includes a desktop test correction and a benchmark pin check.
- We reused the [selection rules, tool versions and commands](../unique-v6/METHODS.md) on a Ryzen 7 9800X3D under WSL 2 with RAM-backed storage. The [prior study](../unique-v6/README.md) used different build labels. We measured both builds again because timestamps and host load can change between studies. Private samples come from one collection. Network, SSD and antivirus costs can differ.
- The [input audit](../unique-v6/audit.py) checked for duplicate contents across all ten datasets. All 738 local restores passed path, type and byte checks, including 202 warmups. The 536 timed trials include process startup. Extraction wrote a new file tree every time. Validation ran outside the timer.
- To validate the tables and generate an offline viewer from this directory, use Python 3.11 or later.

```sh
python3 rebuild.py
python3 ../unique-v6/explorer.py summary.csv results.html --repeats repeats.csv --candidate 0359875 --prior 76a5ea6
```
