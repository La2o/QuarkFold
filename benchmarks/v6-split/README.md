# Small preset and adaptive frame splitting

Splitting let more workers decode long files at the same time. On all three public corpora, it shortened extraction by 29–41% but increased both archive size and peak working set. **The size guard kept the original layout on all three corpora.** Only the synthetic transition saved space. The experiment stays in the test suite. Ordinary v6 creation is unchanged.

## Results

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

The [test writer](../../crates/engine/src/pack/split_lab.rs) tries one extra frame boundary per independently stored file from 384 KiB through 4 MiB. It compares byte histograms on either side of each 16 KiB boundary, keeping at least 128 KiB at each end. It chooses the first strongest shift above 0.25 total variation, or the midpoint when no shift qualifies. The same deduplication, codecs, checksums and directory builder run for both layouts. Split wins only if its complete file is no larger. A future investigation could test individual boundaries before committing an entire collection to the split layout.

## Repeat with either reader

Prepare the [public input folders](../../BENCHMARKS.md#reproduce) named `canterbury`, `calgary` and `large`. Root names and timestamps affect sizes. Run the [driver](../../scripts/v6_split.py) from the repository root with Rust, Python 3.12 and an extracted 0.6.0 CLI. Replace paths as needed. Each folder is limited to 16 MiB. The driver builds the test writer, generates the synthetic case with `--mixed` and uses the same reader for both layouts in each run.

```powershell
$inputs = 'artifacts/canterbury','artifacts/next/data/calgary','artifacts/next/data/large'
python -B scripts/v6_split.py path/to/0.6.0/quarkfold.exe @inputs --mixed --runs 12 > baseline-layouts.csv
cargo build --release --locked -p quarkfold
python -B scripts/v6_split.py target/release/quarkfold.exe @inputs --mixed --runs 12 > candidate-layouts.csv
```

On Linux or macOS omit `.exe`. Compare the two layouts within each run. For direct comparisons between readers on one fixed archive, use [v6_restore_compare.py](../../scripts/v6_restore_compare.py).
