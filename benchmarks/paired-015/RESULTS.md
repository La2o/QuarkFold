# Balanced v6 on a mixed backup and two public corpora

**QFold Balanced restored the mixed backup faster than type-sorted 7-Zip Normal at both worker limits.** At eight workers the archive was 7.00 MB smaller than RAR Normal and 15.49 MB larger than 7-Zip Normal. QFold still needs a faster way to create these archives.

These are development measurements. [Published 0.14.0 results](../presets/0140/README.md) use an earlier snapshot. The reconstructed backup has the same counts and byte total, but its archives differ slightly. All comparisons below use freshly measured controls from the same inputs.

## Full extraction from fixed archives

The input had 934 files, 1,495 directories and 1,039,770,416 bytes. Each reader opened its own writer's output for timing, so the comparison includes the change in archive size. Each QFold reader also restored the other version's archive outside the timed trials. The table shows medians of three timed rotations after a separate warmup. Each trial extracted a full directory tree onto Linux RAM storage, and every output matched the original. CPU time sums work across threads. Peak is median peak resident memory.

| Threads | Reader | Archive bytes | Elapsed ms | MiB/s | CPU ms | Peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | 0.14.0 | 590,106,852 | 830.47 | 1,194.03 | 772.62 | 42.67 |
| 1 | Candidate | 587,542,997 | 808.40 | 1,226.62 | 739.20 | 42.80 |
| 1 | 7-Zip Normal | 571,840,659 | 9,809.85 | 101.08 | 9,037.39 | 41.07 |
| 8 | 0.14.0 | 590,916,197 | 990.33 | 1,001.29 | 1,406.38 | 68.02 |
| 8 | Candidate | 588,352,340 | 887.32 | 1,117.53 | 1,292.07 | 68.19 |
| 8 | 7-Zip Normal | 572,861,141 | 6,628.87 | 149.59 | 16,734.01 | 1,460.86 |

[One worker](local/post1.csv) · [Eight workers](local/post8.csv) · [Restore runner](../v6-serial/restore.py)

The size gap to 7-Zip moved from **3.19% to 2.75%** on one worker and from **3.15% to 2.70%** on eight. Percentages use 7-Zip bytes as the denominator. The large eight-worker 7-Zip peak is a measured process peak on this input. It varies with block layout and concurrency. At one worker 7-Zip used less memory.

In a separate size check on the same backup, RAR 7.23 Normal solid produced **595,328,677 bytes** at one worker and **595,351,164 bytes** at eight. QFold Balanced saved 7,785,680 and 6,998,824 bytes respectively compared with RAR. We used `Rar.exe a -cfg- -idq -mtN -s -m3 backup.rar -- mix` with N set to 1 or 8. The Windows CLI read the same RAM-backed directory over the WSL share. Both runs restored all 934 files byte for byte. Only size is compared across that filesystem boundary. See the separate [public RAR comparison](../presets/rar/README.md) for timed tests on Windows.

## Creation and immediate extraction

The same backup was compressed again before each extraction. We rotated the two programs, ran one warmup each and took the median of two timed trials each. Small differences are inconclusive. The comparison with 7-Zip above measures extraction only.

| Threads | Build | Create s | Create MiB/s | Create peak MiB | Extract ms | Extract peak MiB |
|---:|---|---:|---:|---:|---:|---:|
| 1 | 0.14.0 | 38.969 | 25.45 | 71.62 | 1,275.74 | 42.76 |
| 1 | Candidate | 33.701 | 29.42 | 72.24 | 1,300.71 | 42.75 |
| 8 | 0.14.0 | 6.496 | 152.66 | 197.93 | 706.65 | 68.77 |
| 8 | Candidate | 6.556 | 151.25 | 200.47 | 708.88 | 72.20 |

[One worker](local/confirm-1.csv) · [Eight workers](local/confirm-8.csv) · [Creation runner](../v6-real/run.py)

The one-worker median creation time fell by 13.5%, with high run-to-run variation. At eight workers creation took about 1% longer. Immediate extraction used about 3.4 MiB more peak memory. An earlier reader kept an extra buffer live during serial extraction, pushing its peak from roughly 43 to 49 MiB. The final version lets serial restores reuse retired history. Selected and queued reads still write literal bytes straight into the output buffer.

## What helped

A deeper Zstandard search already runs on compressible frames. The new writer accepts a replacement that saves at least one thirtieth of the previous payload, down from one fifteenth. The frame must still beat the previous candidate. This changes which existing v6 streams win and invalidates older compression checkpoints for these levels. Old archives remain readable.

| Initial writer comparison | Threads | 0.14.0 bytes | Candidate bytes | Saved bytes |
|---|---:|---:|---:|---:|
| [Mix](local/mix-1.csv) | 1 | 590,106,852 | 587,542,997 | 2,563,855 |
| [Silesia](local/silesia-1.csv) | 1 | 56,379,576 | 56,038,043 | 341,533 |
| [Canterbury](local/canterbury-1.csv) | 1 | 582,175 | 582,175 | 0 |
| [Mix](local/mix-8.csv) | 8 | 590,916,197 | 588,352,340 | 2,563,857 |
| [Silesia](local/silesia-8.csv) | 8 | 56,411,426 | 56,069,893 | 341,533 |
| [Canterbury](local/canterbury-8.csv) | 8 | 585,477 | 581,145 | 4,332 |

The linked local files show the first pass at `f7db864`. The CLI's single-folder runner uses the label `mix` for every input. Use the filename and input byte count to identify the corpus. The writer stayed the same through the final reader adjustment in `7986d89`. The first pass ran alongside builds and other tests. Use its archive sizes only.

- The earlier deep search won 50 of 63 trials on a separate 938-file development sample and 49 of 55 on Silesia. Lowering the search depth and target length saved time in a screening run but enlarged both public archives. We dropped that change. [Forced block splitting](../presets/split/README.md) recovered too few bytes to justify its cost.
- The section scanner can now check multiple related ZIP pairs within its existing 128 MiB budget. In a [generated stress test](bundles.py), four interleaved ZIPs contained two independent repeated 15 MiB members. Output fell from 47,280,183 to 31,619,854 bytes. Both readers restored both archives byte for byte. A separate scan of the development sample found only one eligible pair. The backup result does not establish a benefit for extra pairs.
- [Video and binary probes](../presets/media/README.md) found no repeated whole packets in 10,745 packets from two AVI inputs. [Small decoder profiling](../presets/ppmd/README.md) isolated the PPMd cost. [The v7 pair trial](../presets/pairs/README.md) measured one lab stage separately.

## Independent machines

[Native Windows and Linux tests](https://github.com/La2o/QuarkFold/actions/runs/51386129566) compared the published 0.14.0 binary and development commit `f543450` with the full Silesia corpus. Every full extraction matched byte for byte, including each reader opening the other writer's output. Both hosts had four logical CPUs available. We pinned the processes to one or four.

Each cell below gives the 0.14.0 median followed by the candidate median, using each build's own output. Test verifies without writing files. FS restores to regular storage with caching. RAM uses Linux tmpfs. The raw files include cross-reads, warmups and hashes.

| Host | CPUs | Create ms | Test ms | Extract FS ms | Extract RAM ms | FS peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| [Windows](hosted/windows.md) | 1 | 17,555.50 → 17,150.18 | 148.94 → 146.85 | 212.81 → 217.94 | — | 12.86 → 13.72 |
| [Windows](hosted/windows.md) | 4 | 7,126.53 → 6,909.58 | 68.94 → 68.26 | 106.53 → 107.44 | — | 29.86 → 29.87 |
| [Linux](hosted/linux.md) | 1 | 19,372.68 → 19,466.69 | 156.58 → 157.90 | 198.03 → 197.28 | 232.54 → 230.96 | 14.37 → 15.11 |
| [Linux](hosted/linux.md) | 4 | 8,292.38 → 9,010.82 | 83.43 → 82.61 | 110.87 → 111.31 | 131.10 → 135.83 | 32.16 → 32.73 |

[Windows CSV](hosted/windows.csv) · [Linux CSV](hosted/linux.csv) · [Method and runner](README.md)

Both hosts saved exactly 341,533 bytes with either CPU limit. The four-CPU Linux run took about 8.7% longer to create the archive. Windows full extraction took 2.4% longer on one CPU and 0.9% longer on four. Linux full extraction differed by less than 0.5% at either limit. The hosts do not establish a universal speed or memory improvement.

## Older archives on Intel Mac

The [Intel Mac run](https://github.com/La2o/QuarkFold/actions/runs/51391571958) used an Intel Core i7-8700B with four logical CPUs, macOS 15.8.3 and three compression or extraction workers. The [test](../readers-010/intel.py) built a v5 writer from `6761f0f`, a v6 writer from `daa9634` and the candidate from `64c26b4`. The early v6 reader is a **0.10.0** control here. For comparisons against 0.14.0, use the Windows and Linux section above.

Each row holds the input archive fixed. We rotated six cases for twelve timed rounds after one warmup. Both hosts verified every restored file in all 78 cases apiece. The old v6 reader could open the new, smaller v6 archive. These are three-worker full extractions of Silesia, with no 7-Zip measurements.

| Archive writer | Archive bytes on Mac | Reference reader | Reference median ms | Current median ms | Current faster | Median paired time change |
|---|---:|---|---:|---:|---:|---:|
| 0.3.0 v5 | 63,591,097 | 0.3.0 | 231.91 | 209.23 | 9/12 | −7.5% |
| 0.10.0 v6 | 62,961,384 | 0.10.0 | 214.70 | 228.42 | 7/12 | −3.7% |
| Candidate v6 | 56,069,891 | 0.10.0 | 204.74 | 200.80 | 6/12 | −1.1% |

The older v6 archive took 6.4% longer using the two independent medians. Calculating the percentage change within each round first gives a 3.7% lower median time. The disagreement makes a speed claim unreliable. On the new archive the two readers split the rounds evenly on both the Mac and the local Linux repeat.

[Mac measurements](hosted/intel.csv) · [Local Linux repeat](local/compat.csv) · [Rotation and writer checks](../readers-010/README.md)

## Reproduction notes

- The local runs used an AMD Ryzen 7 9800X3D, Ubuntu 24.04 under WSL2, CPU 10 or CPUs 0, 2, 4, 6, 8, 10, 12 and 14. All archives, comparison data and extracted files stayed on tmpfs. The host was shared with other work, especially during the eight-worker fixed-archive test. This is a cached filesystem comparison. Use the hosted results to see the differences between verification, RAM output and regular filesystems.
- The local 0.14.0 reference CLI had SHA-256 `d20d34736b1411318dc7c77e24b9b1b94dd2a4416653ac58f88417012e6fe9ed`. The final reader had `f46e64b17cd009bb5d0a6dee901fbd19b13f0e746b44151b00284260e79aad8f`. Both QFold readers restored the other writer's archives. The archive version remains v6.
- Use 7-Zip 26.06 for Linux x64 with `7zz a -t7z -mx=5 -m0=lzma2 -ms=on -mqs=on -mmt=N mix.7z -- mix`. Use the same worker limit for extraction. For QFold use `--preset balanced --threads N`. Run the creation script with `--compare-writers --rounds 2` and the restore script with `--balanced-only --seven-preset normal-type --cpu-time --rounds 3`. Set `QFOLD_GNU_TIME=1` for process RSS. Pin all children to the same CPUs. Throughput is total source bytes divided by 1,048,576 and elapsed seconds.
- Run the synthetic two-pair test separately with `python -B benchmarks/paired-015/bundles.py --before OLD_CLI --after NEW_CLI --work RAM_DIR`. The private mixed corpus is excluded. Use the [public corpus procedure](README.md) to reproduce the hosted tests. Input metadata can change individual archive sizes by a few bytes.
