# Small preset and adaptive frame splitting

The first trial split every eligible file. This let more workers decode long files at the same time. On all three public corpora, it shortened extraction by 29–41% but increased both archive size and peak working set. **The size guard kept the original layout on all three corpora.** Only the synthetic transition saved space. A [second pass](#individual-boundary-follow-up) saved 0.12% across seven real inputs. The experiment stays in the test suite. Ordinary v6 creation is unchanged.

## First pass

Windows 11 Pro on a Ryzen 7 9800X3D. Both layouts used the development Small writer and the released Windows x64 0.6.0 reader, eight requested threads and automatic memory settings. Pairs show the original layout → the proposed split. ✅ marks the lower measurement. The guard compares the complete archive including its compressed index.

| Input | Archive bytes | Size change | Extract ms | Extract peak MiB | Guard kept |
|---|---:|---:|---:|---:|---|
| Canterbury | ✅ 416,848 → 434,609 | +4.26% | 49.69 → ✅ 35.17 | ✅ 90.44 → 119.16 | Original |
| Calgary | ✅ 758,125 → 776,105 | +2.37% | 75.61 → ✅ 52.75 | ✅ 106.42 → 122.81 | Original |
| Large Corpus | ✅ 2,295,645 → 2,324,703 | +1.27% | 195.55 → ✅ 114.50 | ✅ 50.62 → 82.76 | Original |
| Synthetic text then noise | 1,063,232 → ✅ 1,049,003 | −1.34% | 30.94 → ✅ 7.53 | 10.47 → ✅ 8.61 | Split |

[Raw measurements](results.csv) include all 96 timed restores. One warmup per layout preceded twelve alternating rounds on each input. Medians include process startup, disk I/O and reconstruction. Every restore used a fresh directory. The driver checked paths and every file byte outside the timer, including warmups and rejected layouts. There was no forced cache flush. The public sets have been used for tuning. The synthetic input deliberately puts a sharp change at the midpoint of a 2 MiB file.

The guard requires writing both candidates. A single creation of each layout took 458 + 414 ms on Canterbury, 496 + 470 ms on Calgary, 1,690 + 1,920 ms on Large and 299 + 53 ms on the synthetic case. These are one-time in-process engine measurements in fixed order, repeated as context in the CSV. The two temporary archives also require space together. The restore improvements on rejected layouts do not apply to the selected archives.

## How the test works

The [test writer](../../crates/engine/src/pack/split_lab.rs) tries one extra frame boundary per independently stored file from 384 KiB through 4 MiB. It compares byte histograms on either side of each 16 KiB boundary, keeping at least 128 KiB at each end. It chooses the first strongest shift above 0.25 total variation, or the midpoint when no shift qualifies. The same deduplication, codecs, checksums and directory builder run for both layouts. Split wins only if its complete file is no larger. The follow-up below tests one boundary at a time.

## Repeat with either reader

Prepare the [public input folders](../../BENCHMARKS.md#reproduce) named `canterbury`, `calgary` and `large`. Root names and timestamps affect sizes. Run the [driver](../../scripts/v6_split.py) from the repository root with Rust, Python 3.12 and an extracted 0.6.0 CLI. Replace paths as needed. Each folder is limited to 16 MiB. The driver builds the test writer, generates the synthetic case with `--mixed` and uses the same reader for both layouts in each run.

```powershell
$inputs = 'artifacts/canterbury','artifacts/next/data/calgary','artifacts/next/data/large'
python -B scripts/v6_split.py path/to/0.6.0/quarkfold.exe @inputs --mixed --runs 12 > baseline-layouts.csv
cargo build --release --locked -p quarkfold
python -B scripts/v6_split.py target/release/quarkfold.exe @inputs --mixed --runs 12 > candidate-layouts.csv
```

On Linux or macOS omit `.exe`. Compare the two layouts within each run. For direct comparisons between readers on one fixed archive, use [v6_restore_compare.py](../../scripts/v6_restore_compare.py).

## Individual boundary follow-up

This second test keeps the original 4 MiB boundaries. Within each frame it looks for the strongest byte-frequency shift above 0.20 total variation, comparing adjacent 8 KiB windows every 2 KiB and leaving at least 32 KiB on both sides. If no shift qualifies, the frame stays whole. It tests one qualifying boundary per archive, keeps other frames intact and chooses the smallest complete archive. Ties favor the original. The extra work and disk space required to write several full copies confine this search to the lab.

The same Windows host ran the [e8d463a reader](https://github.com/La2o/QuarkFold/commit/e8d463a) for every layout in this pass. The three public corpora from the first test are joined by all four Silesia files between 4 and 8 MiB, each in its own folder. The synthetic transition is shown separately. The [raw data](individual.csv) contains each layout, including rejected proposals. In a name like `file3_at524288`, the first number is the zero-based archive entry index including directories, and the second is the byte offset in that file. There was one warmup per layout and at least six measured rounds, rotating all layouts through every position equally. Each candidate was written once in a fixed order. Creation times include scanning the baseline, and each layout's single observation is repeated across extraction trials. Compare times only within this pass.

Four of seven public inputs got smaller. Across their seven archives the guard saved 14,240 of 11,565,985 bytes (0.12%). All 152 timed restores, including discarded layouts and the synthetic case, passed byte comparisons. Gains on real data were too small and inconsistent to justify the extra writes. Large Corpus saved 209 bytes but needed another 16 MiB of peak memory during extraction.

The table compares the original archive → the selected archive. A single value means the guard kept the original. Build times show one original creation → the sum of all builds needed by the search. Extraction times and peak process working sets are medians. Small differences can be timing noise.

| Input | Proposals | Archive bytes | Total build ms | Extract ms | Extract peak MiB |
|---|---:|---:|---:|---:|---:|
| Canterbury | 2 | 416,848 | 358 → 1,065 | 44.22 | 74.38 |
| Calgary | 4 | 758,125 | 423 → 2,060 | 68.23 | 74.60 |
| Large Corpus | 1 | 2,295,645 → 2,295,436 | 1,524 → 3,012 | 175.76 → 177.02 | 50.57 → 66.62 |
| Silesia ooffice | 2 | 2,125,768 → 2,118,885 | 1,924 → 5,361 | 52.09 → 52.07 | 19.53 → 19.78 |
| Silesia reymont | 1 | 1,097,180 → 1,091,132 | 1,276 → 2,568 | 149.23 → 148.67 | 44.94 → 45.16 |
| Silesia sao | 1 | 4,441,936 | 1,660 → 3,100 | 75.04 | 23.85 |
| Silesia xml | 2 | 430,483 → 429,383 | 754 → 2,233 | 65.43 → 62.92 | 43.09 → 43.41 |
| Synthetic text then noise | 1 | 1,063,232 → 1,049,003 | 308 → 359 | 30.40 → 7.11 | 10.48 → 8.61 |

Two faster proposals still failed the size guard. The first split on ooffice restored in 45.78 ms but added 25,479 bytes, and the split on sao restored in 66.19 ms but added 7,985 bytes.

Repeat with the same three folders and the unpacked Silesia corpus. Use the e8d463a CLI to reproduce this comparison or supply a newer build to repeat it with a different reader.

```powershell
python -B scripts/v6_split.py path/to/e8d463a/quarkfold.exe @inputs --individual --silesia artifacts/silesia --mixed --runs 6 > individual.csv
```

## Package boundaries

We repeated the same individual boundary experiment on [twelve package TARs](../compact-070/README.md#twelve-additional-package-inputs). All [300 measured restores](individual-packages.csv) reproduced the original bytes. Only one split passed the whole-archive size check. Together the selected archives used 3,266,811 bytes vs 3,267,329 originally, a saving of **518 bytes (0.016%)**. The accepted layout raised extraction peak memory from 12 to 28 MiB.

The first naga split illustrates the tradeoff. It cut median restore time from 113.41 to 68.28 ms but added 3,473 bytes. This version of the writer keeps the original layout whenever a split increases size.

Each row compares the original with one proposed split. Creation shows a single measurement for the original and the total after trying that proposal. For naga the actual search tried both proposals, paying for the original once. Restore times and peak memory are medians of twelve rotations after warmup. The last column marks the proposal selected by size.

| Input | Cut offset | Size change (bytes) | Create ms | Restore ms | Peak MiB | Selected |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| icu_normalizer-2.4.0 | 120832 | -518 | 554 → 1074 | 21.10 → 19.88 | 12.06 → 28.08 | ✅ |
| ms-cabinet-0.1.5 | 741376 | +6,891 | 250 → 492 | 20.13 → 38.78 | 8.37 → 24.04 | No |
| ms-compress-0.2.1 | 2248704 | +20,349 | 487 → 923 | 19.31 → 24.75 | 10.72 → 26.76 | No |
| naga-27.0.3 | 1787904 | +3,473 | 988 → 1527 | 113.41 → 68.28 | 42.12 → 58.23 | No |
| naga-27.0.3 | 4235264 | +1,056 | 988 → 1957 | 113.41 → 113.00 | 42.12 → 58.16 | No |
| objc2-0.6.5 | 1138688 | +4,917 | 269 → 520 | 48.68 → 44.92 | 22.64 → 38.85 | No |
| objc2-core-foundation-0.3.2 | 311296 | +4,174 | 288 → 567 | 32.77 → 27.56 | 22.78 → 39.01 | No |
| objc2-foundation-0.2.2 | 2117632 | +2,864 | 412 → 781 | 43.32 → 38.14 | 23.63 → 39.92 | No |
| portable-atomic-1.15.0 | 561152 | +10,259 | 234 → 460 | 10.35 → 24.74 | 8.08 → 38.92 | No |
| rustls-0.23.49 | 1206272 | +12,585 | 389 → 756 | 62.04 → 45.77 | 23.39 → 39.66 | No |
| syn-3.0.10 | 2168832 | +1,943 | 461 → 855 | 50.92 → 45.36 | 23.83 → 40.09 | No |
| wgpu-core-27.0.3 | 612352 | +6,760 | 365 → 709 | 53.34 → 38.25 | 23.14 → 39.34 | No |
| zip-9.9.0 | 161792 | +1,186 | 259 → 517 | 46.84 → 40.27 | 22.65 → 38.83 | No |

Use the input preparation and `$single` list from the [compact comparison](../compact-070/README.md#reproduce) and a release build of `c7d680d`.

```powershell
python -B scripts/v6_split.py $now @single --work $work --individual --runs 12 > "$work/individual-packages.csv"
```
