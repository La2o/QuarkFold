# PPMd model reuse within one archive

[Timing tables](RESULTS.md) · [Raw runs](trials.csv) · [Repeat and segmented XML](followup.csv) · [Earlier decoder profile](../ppmd-080/README.md)

## Final reader

[Final sweep](final.csv) · [All medians](RESULTS.md#final-reader-with-short-streams-excluded-from-serial-reuse)

After excluding short streams from serial reuse, 210 more extractions passed path and byte checks, including 30 warmups. Across all three sweeps, **756 of 756** passed. The updated Windows CLI SHA-256 was `9507882b98ce4973a709f47ca722c45b08cf6302da51ab43183ce94c6d00bdb1`. The archive hashes matched the earlier sweeps. Changes below compare this final reader with the same locally built baseline within the final sweep.

- With one thread, the package bundle took 427.60 ms versus 440.67 ms (3.0% less time). Calgary took 11.3% less time, Canterbury 2.9% less and segmented XML 3.6% less. The two-frame Naga control took 0.6% longer.
- With eight threads the compact results varied across runs. Calgary took 1.3% longer and used 2.44 MiB more peak memory in the final pass. Canterbury took 0.8% longer and used 0.94 MiB more. Both had taken less time in the two earlier passes. A second host is needed to judge the parallel policy.
- 7-Zip still restored the four real inputs faster at both thread counts. QFold made smaller archives for all four. The synthetic XML split was smaller with 7-Zip.

## Prototype findings

**All 546 extractions restored every path and byte**, including 78 warmups. In both sweeps the two QFold readers used identical archives. The candidate reused only memory within one archive. The 7-Zip comparison uses its own solid archive.

| Workload | Threads | First change in time | Repeat change in time | Repeat change in peak |
| --- | ---: | ---: | ---: | ---: |
| Twelve-package bundle | 1 | −3.9% | −3.1% | +0.07 MiB |
| Calgary | 1 | −2.2% | −3.0% | −0.02 MiB |
| Canterbury | 1 | +4.4% | −2.8% | +0.05 MiB |
| Calgary | 8 | −8.4% | −1.7% | +1.77 MiB |
| Canterbury | 8 | −3.4% | −2.2% | +0.54 MiB |
| Naga | 1 | +3.8% | +2.7% | +0.02 MiB |

Changes use the original unrounded medians. Negative changes mean less elapsed time or less memory. The eight-thread bundle and Naga are parallel controls because they bypass the compact queue. On segmented XML, the serial trial took 81.24 ms versus 85.64 ms, down 5.1%. At eight threads this input started with LZMA, bypassing the compact PPMd queue. The small speed difference at eight threads cannot be credited to model reuse.

**Both initial sweeps measured the prototype before adding the short-tail rule.** Because Naga slowed down twice, the [development reader](../../crates/engine/src/qf/decoder.rs) starts a serial cache only with three or more frames left including the current frame. An existing cache continues across consecutive PPMd frames until the last frame, a change of codec or the end of the job. The two-frame Naga input now skips reuse. The parallel policy is unchanged from the measured prototype.

7-Zip extracted all eight single-frame controls faster, while QFold Small made every one smaller. Reuse cannot speed up that first stream. The one-thread bundle and Calgary improved in both sweeps. The repeated parallel Calgary test also shows a memory cost, as the already-touched pages of the decoder can remain resident across more than one short stream. Cross-machine validation remains open.

## What changed

The [earlier profile](../ppmd-080/README.md) measured a previously allocated model, excluding its first allocation and final release. This test measures complete extractions in fresh processes. Both builds read the same existing QFold Small archives and require the exact declared byte count, complete input consumption, a finished range coder and the original frame and archive checksums.

- **Prior** is a local Windows x64 release build from `c1bb92a`, with a new PPMd model per frame.
- **Reuse** tries restarting the PPMd decoder with the same fixed order 8 and 16 MiB model allocation. On the serial path the decoder can keep its allocation between adjacent PPMd frames. For a compact parallel batch each dedicated PPMd worker can reuse its own allocation until the queue runs out. General parallel workers still start each frame fresh. The candidate also includes early release of unreachable history. The tested frames have no history references. The local prototype executable SHA-256 was `fcdf776c3b9de6a079ce62e89889a4a8c2048fce7a31ff4ce76ec609bb75179b`. The eight single-frame inputs are controls and cannot benefit from reuse.
- **7-Zip** is 7za 26.06, solid level 9. It uses its own archive and method selection. This compares elapsed restore times and archive sizes across formats.

## Method

Windows x64, Ryzen 7 9800X3D, Rust 1.100.1 release profile. The [runner](trials.py) rotates all three methods through each position twice in six measured rounds, after one warmup per method. Process launch, file reads and writes and shutdown count toward elapsed time. A separate pass compares every restored path and byte with the source. The tables report independent medians of elapsed time and process peak working set. All runs use warm caches. Ordinary machine activity can affect timing, including the single-frame controls.

The first eight tests use the same XML prefix and seven TAR files as the earlier profile. The bundle contains all twelve [package inputs](../compact-070/packages.py). Naga spans two PPMd frames. The bundle mixes PPMd and LZMA. Calgary and Canterbury exercise the compact worker queue at eight requested threads. The follow-up splits the same first 4 MiB of Silesia XML into 32 files of 128 KiB each to create a deliberate repeated-model workload. This segmentation is artificial.

The [report script](report.py) checks input and archive identities across readers and repeats, the set of workloads, run order, peak memory, timings and verification flags. The input identity includes paths as in [archive_trials.py](../../scripts/archive_trials.py). The raw CSV records the original QFold frame tags even on the 7-Zip rows for the corresponding workload. Tag 10 is PPMd.

## Reproduce

Use 64-bit Python 3.11 or newer on Windows. To measure the current policy, build the previous and candidate CLIs with `cargo build --release --locked -p quarkfold` and save the binaries under separate paths. Use the [public corpora](../../BENCHMARKS.md#public-data), extracting Calgary and Canterbury directly into directories named `calgary` and `canterbury`. Supply the original Silesia XML file. Replace paths as needed.

```powershell
python -B benchmarks/compact-070/packages.py "$env:CARGO_HOME/registry/cache" artifacts/ppm-packages
$options = @('--previous','previous.exe','--reuse','reuse.exe','--seven','7za.exe',
    '--packages','artifacts/ppm-packages','--calgary','artifacts/calgary',
    '--canterbury','artifacts/canterbury','--xml','artifacts/silesia/xml',
    '--work','artifacts/ppm-archives')
python -B benchmarks/ppmd-reuse/trials.py @options --output artifacts/first.csv
python -B benchmarks/ppmd-reuse/trials.py @options --followup --output artifacts/second.csv
python -B benchmarks/ppmd-reuse/report.py
```

Start with an empty work directory. The second pass reuses archives from the first one. The original tests reused existing Small archives for the public corpus and package inputs. New archives can vary in metadata. The last command displays the tables from the committed data. To collect the final sweep, run the follow-up command again with the final reader supplied to `--reuse` and a new CSV path. The prototype numbers predate the serial short-stream exclusion. To evaluate another sweep, call `report.render(path)` and `report.render(path, followup=True)` with the two CSV paths.
