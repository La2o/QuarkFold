# QFold Balanced on 751 distinct files

**QFold Balanced created and extracted archives faster than type-sorted 7-Zip Normal in all 11 comparisons.** It made one smaller archive, on CSV tables. Against the full set of methods available for each case, QFold led six times on extraction speed, zero times on creation speed and zero times on size. Snappy or Zstandard won every creation race.

[All results with times and speeds](RESULTS.md) · [Trial data](local) · [Methods](METHODS.md) · [Input counts](inventory.csv) · [Interactive viewer](#offline-viewer)

## A 350-file backup with eight CPUs

On a 266.10 MiB backup of source, documents, arrays, media and other data, QFold took **2.03 seconds to compress** and **142 ms to restore**. It delivered 8.7× the creation throughput and 12.0× the extraction throughput of type-sorted 7-Zip Normal. Its archive was 9.48% larger. Zstandard created the backup fastest. QFold restored it fastest.

| Method | Archive bytes | Create MiB/s | Create ms | Extract MiB/s | Extract ms | Saved MiB/s | Peak MiB create / extract |
|---|---:|---:|---:|---:|---:|---:|---:|
| QFold Balanced | 151,106,403 | 131.11 | 2,029.63 | ✅ 1,874.85 | 141.93 | 60.15 | 159.3 / 50.0 |
| 7-Zip Normal sorted | ✅ 138,025,435 | 15.03 | 17,706.68 | 155.84 | 1,707.56 | 7.60 | 978.0 / 326.3 |
| RAR Normal | 145,358,012 | 35.60 | 7,474.39 | 294.07 | 904.89 | 17.06 | 299.2 / 45.2 |
| ZIP Deflate 5 | 163,843,941 | 107.89 | 2,466.54 | 283.98 | 937.05 | 44.59 | 187.3 / 7.3 |
| TAR.Zstd 3 | 165,507,985 | ✅ 944.21 | 281.83 | 691.02 | 385.09 | ✅ 385.27 | 141.7 / 6.7 |
| TAR.LZ4 1 | 197,863,265 | 427.65 | 622.25 | 508.07 | 523.75 | 124.40 | 9.6 / 9.6 |
| TAR.Snappy | 199,163,772 | 849.04 | 313.42 | 1,189.87 | 223.64 | 243.04 | 6.3 / 6.0 |

The [earlier backup](../balanced-16/README.md) included loose files that also appeared inside ZIPs. Here we removed exact duplicates across all datasets and skipped ZIP signatures in the private samples. The earlier 0.11% size lead over 7-Zip did not carry over. The selection and size of the backup also changed, so this comparison cannot isolate how much each factor mattered.

## How often QFold won

Each cell counts strict QFold wins over the named method in matching dataset and CPU combinations. We ran ten datasets and tested one of them at both CPU limits. Nine cases had 16 current settings. The two largest inputs had seven current settings. Every case included a prior QFold build as a separate control. One-CPU cases shared the host. Check the repeats below before interpreting close timings.

| QFold vs | Smaller archive | Faster creation | Faster extraction | More saved per second |
|---|---:|---:|---:|---:|
| 7-Zip Normal sorted | 1 / 11 | 11 / 11 | 11 / 11 | 11 / 11 |
| 7-Zip Normal | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| RAR Normal | 1 / 11 | 8 / 11 | 11 / 11 | 8 / 11 |
| ZIP Deflate 5 | 10 / 11 | 8 / 11 | 11 / 11 | 10 / 11 |
| TAR.Zstd 3 | 10 / 11 | 1 / 11 | 11 / 11 | 0 / 11 |
| TAR.LZ4 1 | 11 / 11 | 0 / 11 | 11 / 11 | 2 / 11 |
| TAR.Snappy | 11 / 11 | 0 / 11 | 6 / 11 | 2 / 11 |
| TAR.Gzip 6 | 8 / 9 | 3 / 9 | 9 / 9 | 3 / 9 |
| TAR.Bzip2 6 | 5 / 9 | 5 / 9 | 9 / 9 | 5 / 9 |
| TAR.Brotli 5 | 6 / 9 | 4 / 9 | 9 / 9 | 4 / 9 |
| TAR.XZ 6 | 0 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |

### Additional size-focused settings

| QFold vs | Smaller archive | Faster creation | Faster extraction | More saved per second |
|---|---:|---:|---:|---:|
| 7-Zip PPMd | 3 / 9 | 6 / 9 | 9 / 9 | 6 / 9 |
| 7-Zip Ultra | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| RAR Best | 1 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |
| TAR.XZ 9e | 0 / 9 | 9 / 9 | 9 / 9 | 9 / 9 |

The [CSV result](RESULTS.md#csv-tables--1-cpu) is a narrow size win against 7-Zip Normal sorted, 5,852,503 vs 5,868,747 bytes. QFold created the archive at 15.09 MiB/s against 2.12 MiB/s. 7-Zip PPMd was smaller at 5,762,264 bytes. The biggest percentage size loss against sorted 7-Zip Normal was 24.5% on executables and libraries.

## What changed in Balanced

[Development build 282a419](https://github.com/La2o/QuarkFold/commit/282a419e4e95949059e6404ad688b6983ff5c91f) adjusts match searches for text and executables, keeps more useful results from searches already performed and reduces copying and unnecessary work on short files. It keeps the v6 format and old readers. Against [f19dd20](https://github.com/La2o/QuarkFold/commit/f19dd20f9e347895f4c214f94da446da3faafa7b), Silesia shrank by **43,371 bytes** and the 127-file mixed sample by **6,504 bytes** at both tested limits on that sample. The other eight datasets kept the same sizes.

The [Windows](hosted/windows-latest/results.md) and [Ubuntu](hosted/ubuntu-24.04/results.md) GitHub runners independently reproduced the Silesia saving at one and four CPUs. Both reader generations restored both writers’ archives byte for byte. The [hosted run](https://github.com/La2o/QuarkFold/actions/runs/51408262145) reports verification and extraction separately.

## Isolated repeats

We ran both QFold builds and TAR.Snappy six more times after a fresh warmup, one dataset at a time. [Repeat data](recheck) · [Medians and peak memory](repeats.csv)

| Dataset | CPU limit | QFold create MiB/s | Prior create MiB/s | QFold extract ms | Prior extract ms | Snappy extract ms |
|---|---:|---:|---:|---:|---:|---:|
| Backup | 8 | 128.39 | 131.92 | 139.83 | 142.95 | 224.66 |
| Mixed files | 8 | 147.54 | 149.19 | 44.84 | 46.03 | 56.14 |
| Mixed files | 1 | 31.40 | 31.05 | 56.74 | 60.49 | 55.89 |
| Silesia | 8 | 99.51 | 100.49 | 83.99 | 84.22 | 192.42 |
| Source and markup | 1 | 12.63 | 12.58 | 16.79 | 17.20 | 20.57 |
| CSV tables | 1 | 15.60 | 15.54 | 20.65 | 21.36 | 25.08 |
| PDFs | 1 | 243.27 | 241.54 | 15.70 | 15.81 | 11.52 |
| Photos | 1 | 455.44 | 445.14 | 11.81 | 11.96 | 12.09 |
| Executables and libraries | 1 | 18.92 | 18.84 | 9.89 | 10.00 | 8.52 |
| Canterbury | 1 | 16.80 | 16.76 | 4.76 | 4.82 | 4.73 |
| Calgary subset | 1 | 13.73 | 13.68 | 4.71 | 4.71 | 4.98 |

- With one CPU, the new mixed-file restore took 6.2% less time than the prior build. Snappy still edged it by 0.85 ms. The photo winner changed on repeat. Several other margins were below a millisecond.
- With eight CPUs, the mixed sample lost 4.3% in creation throughput in the first pair and 1.1% in the repeats. The repeat showed 2.7% higher extraction throughput. On the backup the new build created 2.7% slower, extracted 2.2% faster and used 6.0% more peak creation memory in the repeats. The speed and memory changes were mixed.
- Across both local series, **738 restores** matched the input paths, types and bytes, including warmups. The 536 timed runs used RAM-backed storage on a Ryzen 7 9800X3D under WSL. Disk performance, other machines and unrelated backups can differ. These are development results. The [release tests](../presets/0140/README.md) use other inputs.

## Offline viewer

Run this command from this directory and open the resulting HTML file in a browser. It works offline. Select a dataset, CPU limit and run, or sort by creation, extraction, space saved per second or peak memory. Green checks mark the best values in the selected comparison.

```sh
python3 explorer.py summary.csv results.html --repeats repeats.csv
```
