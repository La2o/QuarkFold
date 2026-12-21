# Single-thread v6 restore versus 7-Zip

[**Updated Small vs Ultra** · mixed backup and Silesia](../presets/small/README.md)

[**Matched presets** · Fast, Balanced and Small on a 915-file backup and Silesia](../presets/README.md)

[Latest Balanced results on 915 files](containers/README.md) · [951-file backup](reuse/README.md) · [Earlier 939-file backup](ratio/README.md) · [Balanced and Small on 941 files](balanced/README.md) · [Earlier Small comparison](small/README.md)

**In the original comparison below, Balanced restores the mixed backup more than ten times as fast as 7-Zip Ultra on one CPU, but its archive is 10.9% larger. Small beats Ultra on both size and one-CPU restore time on the generated sensor CSV. Small still trails on single-thread extraction of the mixed backup and Silesia.**

[Raw observations](#raw-observations) · [Repeat the benchmark](#reproduction) · [Roadmap](../../ROADMAP.md#primary-goal)

## One logical CPU

Measured full restores to a fresh folder. More MiB/s is faster. All values are medians, except archive lengths which are exact. Time change compares the revised reader with its baseline. A negative change means a shorter restore. Each QFold row compares the previous and revised reader on one fixed archive. The size column applies to both builds. ✅ marks the fastest median and the smallest archive in each group, separately.

| Input | Reader | Archive bytes | Old ms | Restore ms | Time change | MiB/s | Peak MiB old → new |
|---|---|---:|---:|---:|---:|---:|---:|
| Mixed | QFold Balanced | 609,650,977 | 652.90 | 644.59 | -1.3% | ✅ 1,534.08 | 50.84 → 50.76 |
| Mixed | QFold Small | 613,590,452 | 22,363.26 | 22,365.73 | +0.0% | 44.21 | 28.99 → 28.79 |
| Mixed | 7-Zip Ultra | ✅ 549,805,162 | — | 7,059.31 | — | 140.08 | 263.27 |
| Silesia | QFold Balanced | 62,961,382 | 185.99 | 183.83 | -1.2% | ✅ 1,099.47 | 16.96 → 16.88 |
| Silesia | QFold Small | ✅ 46,514,370 | 4,791.41 | 4,833.47 | +0.9% | 41.82 | 25.36 → 25.23 |
| Silesia | 7-Zip Ultra | 48,295,028 | — | 1,326.72 | — | 152.35 | 202.79 |
| Sensor CSV | QFold Balanced | 715,300 | 14.24 | 11.20 | -21.4% | ✅ 527.84 | 8.62 → 8.55 |
| Sensor CSV | QFold Small | ✅ 536,684 | 15.14 | 12.09 | -20.1% | 488.95 | 10.61 → 10.57 |
| Sensor CSV | 7-Zip Ultra | 582,755 | — | 26.99 | — | 219.06 | 12.00 |

The numeric change cut restore time by 20.1% for Small and 21.4% for Balanced. Each won all 15 pairs against its own baseline. On the mixed backup, Small took essentially the same time as before, and on Silesia it was 0.9% slower. Small made Silesia 3.7% smaller than Ultra but took 3.64 times as long to extract.

Two slow runs in the mixed Balanced results prompted a second test. Across ten more alternating pairs, the median shifted from 653.04 to 652.58 ms, a 0.07% reduction. The revised reader won six pairs. Balanced already had its speed advantage over 7-Zip before these changes.

## Eight logical CPUs

These are the same archives created with one thread. Only the extraction thread allowance changes. Some methods cannot use the entire allowance. The two QFold builds run with the same memory settings.

| Input | Reader | Archive bytes | Old ms | Restore ms | Time change | MiB/s | Peak MiB old → new |
|---|---|---:|---:|---:|---:|---:|---:|
| Mixed | QFold Balanced | 609,650,977 | 434.34 | 441.59 | +1.7% | ✅ 2,239.32 | 87.67 → 91.18 |
| Mixed | QFold Small | 613,590,452 | 4,375.69 | 4,368.48 | -0.2% | 226.36 | 247.75 → 242.04 |
| Mixed | 7-Zip Ultra | ✅ 549,805,162 | — | 7,050.07 | — | 140.26 | 356.54 |
| Silesia | QFold Balanced | 62,961,382 | 83.34 | 81.42 | -2.3% | ✅ 2,482.56 | 46.02 → 45.86 |
| Silesia | QFold Small | ✅ 46,514,370 | 956.63 | 975.63 | +2.0% | 207.17 | 172.64 → 172.26 |
| Silesia | 7-Zip Ultra | 48,295,028 | — | 1,368.46 | — | 147.70 | 245.86 |

With eight CPUs available, Small completed the mixed restore in 4.37 seconds versus 7.05 for Ultra, but it needed 11.6% more archive space. Small was both faster and smaller on Silesia. These parallel advantages already existed in the baseline. The new Balanced reader used 3.5 MiB more peak memory on the mixed run and took 1.7% longer, below the timing threshold. The new Small reader took 2.0% longer on Silesia.

## Fast formats on the mixed backup

This separate run uses eight threads for creation, testing and full extraction. TAR.Zst and TAR.LZ4 use QuarkFold’s own Balanced presets. Each case gets a warmup and four measured rounds. Verification checks integrity without writing restored files. Saved MiB/s divides the reduction in bytes by creation time.

| Format | Bytes | Create ms | Create MiB/s | Saved MiB/s | Create peak MiB | Test ms | Restore ms | Restore peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| QFold revised | ✅ 609,650,977 | 597.63 | 1,654.62 | ✅ 681.77 | 196.03 | ✅ 155.07 | ✅ 456.28 | 87.74 |
| TAR.Zst | 714,723,922 | ✅ 520.42 | ✅ 1,900.12 | 590.38 | 231.84 | 367.18 | 756.78 | 8.88 |
| TAR.LZ4 | 811,500,017 | 977.57 | 1,011.54 | 219.88 | ✅ 7.54 | 256.29 | 660.36 | ✅ 6.78 |
| QFold baseline | ✅ 609,650,977 | 631.52 | 1,565.84 | 645.19 | 189.57 | 163.00 | 532.63 | 87.70 |

Balanced produced the smallest archive in this four-way test, restored fastest and saved the most MiB per second of creation. TAR.Zst finished creating first. TAR.LZ4 had the lowest peak memory. The revised Balanced run took 5.4% less time to create the archive than the baseline, with 6.5 MiB more peak memory. The apparent 14.3% restore improvement here did not repeat in the fixed-archive trial above. The timings varied widely, so this is weak evidence for a change in Balanced performance.

## Small creation on text

We used one logical CPU and separate folders containing the complete Dickens and XML files from Silesia. We measured four alternating pairs after a warmup pair. Each output must match the baseline SHA-256 for its workload.

| Format | Bytes | Create ms | Create MiB/s | Saved MiB/s | Create peak MiB | Test ms | Restore ms | Restore peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Dickens · QFold revised | 2,473,098 | 2,741.99 | 3.54 | 2.68 | 37.51 | 671.61 | 673.32 | 24.38 |
| Dickens · QFold baseline | 2,473,098 | 3,171.94 | 3.06 | 2.32 | 32.23 | 671.18 | 684.85 | 24.57 |
| XML · QFold revised | 418,328 | 983.20 | 5.18 | 4.78 | 40.16 | 88.81 | 89.98 | 20.30 |
| XML · QFold baseline | 418,328 | 1,127.36 | 4.52 | 4.17 | 37.54 | 88.30 | 88.45 | 19.23 |

The revised writer cut creation time by 13.6% on Dickens and 12.8% on XML. Peak creation memory increased by 5.3 MiB and 2.6 MiB respectively. Restore times changed by less than 2% in either direction.

## What changed

- The serial reader resets its LZMA workspace between compatible plain frames. It discards it on a codec change or a different dictionary size. There are 91 adjacent plain LZMA frames eligible for this reuse on the mixed sample and 43 on Silesia. Each frame still has exact input, output, finish-state and CRC checks.
- Numeric decoding reads common bit widths a word at a time and formats two decimal digits per division. Tests cover all 65 bit widths, truncation, nonzero padding, 18-digit values and leading zeros.
- Full indexed extraction applies directory timestamps using the validated index. Unix creates missing parents on demand. The reader preserves staging, cancellation and the separate selected-file path.
- Small tries PPMd first on likely text so the subsequent LZMA search can stop once its output is too long. Both models remain eligible and LZMA keeps tie priority. The optional faster-restore allowance uses its original search.

### Remaining bottleneck

The mixed Small archive contains 342 PPMd frames (240,172,020 uncompressed bytes), 329 LZMA-based frames, 22 numeric frames and 187 stored frames. Silesia Small contains 44 PPMd frames and 62 LZMA-based frames. The shared LZMA allocation and directory changes cannot remove the cost of updating the PPMd model for every symbol. A separate Windows screen of seven PPMd frames across seven compiler or library configurations verified all 392 results. None cleared the 5% timing threshold. The dependency and compiler settings remain unchanged.

## Method

- Ryzen 7 9800X3D, Ubuntu 24.04 on WSL 2. Linux release binaries, GNU time for peak resident memory, warm filesystem cache and RAM-backed storage. Times include CLI startup and complete file output. They exclude archive preparation, the separate integrity checks and the final comparison. Physical SSD and Windows Explorer performance can differ.
- QFold baseline `3ab9867` versus `ef81dbc`. The revised extraction rows use the final decoder. For the initial archive preparation the revised writer was built before the numeric reader optimization, which touches decoding only. All corresponding QFold archives matched byte for byte. New archives use v6 with zero permitted restore overhead.
- 7-Zip 26.06 Linux x64, Ultra, solid mode requested, default filters retained. The resulting Silesia and mixed archives each have two solid blocks, including BCJ2 for executables. The numeric archive has one block. The QFold settings have different memory and algorithm choices. Ultra targets compact output. This comparison does not represent every 7-Zip preset.
- The mixed folder is a frozen 1,036,890,121-byte sample of 940 local files across tables, arrays, documents, images, video, source, executables, packages and archives. It differs from the previous 936-file sample. The sample, paths and fingerprints stay private. Silesia is the public 12-file corpus (211,938,580 bytes). The 6,200,000-byte numeric sensor CSV is synthetic and exercises QFold’s numeric codec.
- The corpus generator normalized modification times on the RAM copies during an initial preparation attempt. The writer rejected the changed inputs. The reported archives were generated afresh from the frozen copies. A preliminary Silesia timing run overlapped other work. Its rows are retained separately and excluded from the main tables.
- Each restore group starts with one excluded warmup per reader. The five-reader order rotates by two positions each round. The other trials rotate by one. There are five measured rounds per method on one CPU for the mixed sample and Silesia, 15 for the numeric CSV, five on eight CPUs for Silesia and three on eight CPUs for the mixed sample. Treat timing changes below 5% as inconclusive. One machine cannot establish a general lead.
- Every extracted tree must have the expected paths and sizes. Every file is compared byte for byte. The runner rejects changed source metadata or archive hashes and refuses differing QFold output across writers.

## Raw observations

[Mixed, one CPU](mix1.csv) · [Silesia, one CPU](silesia1quiet.csv) · [Numeric, one CPU](telemetry1.csv) · [Mixed, eight CPUs](mix8.csv) · [Silesia, eight CPUs](silesia8.csv) · [Mixed creation and restore](speed.csv) · [Preliminary Silesia](silesia1.csv) · [Balanced recheck](mix1pair.csv) · [Dickens](dickens.csv) · [XML](xml.csv)

## Reproduction

Run from the checkout with Python 3.11 or newer and GNU time. Build both revisions using `cargo build --release --locked -p quarkfold`. Set `old`, `new` and `seven` to absolute paths to the two CLIs and 7zz. Keep the frozen input folder, scratch directory and results separate. Choose an empty workspace on a RAM filesystem with several GiB free. Use CPU numbers available on the host.

```bash
name=$(basename "$source")
parent=$(dirname "$source")
archives="$ram/fixed"
mkdir -p "$archives"
for preset in small balanced; do
    (cd "$parent" && "$old" create "$archives/$name-$preset.qfold" "$name" --preset "$preset" --threads 1)
    (cd "$parent" && "$new" create "$archives/$name-$preset-new.qfold" "$name" --preset "$preset" --threads 1)
done
(cd "$parent" && "$seven" a -t7z -mx=9 -mmt=1 -ms=on "$archives/$name.7z" "$name")

taskset -c 14 python3 -B benchmarks/v6-serial/restore.py \
    --source "$source" --work "$ram" --archives "$archives" \
    --before "$old" --after "$new" --seven "$seven" --threads 1 --rounds 5 --csv serial.csv

taskset -c 0,2,4,6,8,10,12,14 python3 -B benchmarks/v6-serial/speed.py \
    --source "$source" --work "$ram" --before "$old" --after "$new" --threads 8 --csv speed.csv
```

Use `speed.py --small --threads 1` on a single CPU for the paired writer trials and `restore.py --pair balanced --rounds 10` on one CPU for the alternating restore recheck. Use the eight-CPU affinity list with `restore.py --threads 8` to repeat the parallel reader check. Supply a fresh CSV path for every run. Use a separate empty directory for the [sensor generator](../../scripts/extended_benchmark.py) to keep its files separate from real data. The generator now normalizes only its generated paths.
