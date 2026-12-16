# Trading space for faster single-stream extraction

[All medians and archive sizes](RESULTS.md) · [Calgary reader comparison on identical archives](../compact-081/README.md) · [QFold v6](../../QFOLD-V6.md)

**In both Windows runs, Small with a 25% frame budget extracted 22 of 23 single-frame inputs faster than solid 7z level 9.** Standard Small extracted 10 faster. Both choices won on time and size together for 8 inputs on repeat. These are full extractions to disk, including process startup. One machine and a small set of prefixes and packages limit what the counts tell us.

| Across the 23 inputs | Faster than 7-Zip | Smaller than 7z | Sum of archive bytes | One creation pass |
| --- | ---: | ---: | ---: | ---: |
| Small | 10 | ✅ 21 | ✅ 17,542,941 | 22.46 s |
| Small with `--restore-overhead 25` | ✅ 22 | 9 | 19,148,532 | 31.92 s |
| 7-Zip level 9 | — | — | 19,220,155 | ✅ 6.75 s |

The new option used 9.2% more total space than standard Small. It made 14 archives larger than 7z even though the total was 0.37% smaller. On **reymont** the faster candidates exceeded the budget. QFold kept the PPMd stream, which 7-Zip beat on extraction time. Existing PPMd archives need to be recreated to benefit from this writer option. The [reader optimization](../compact-081/README.md) is independent.

## Calgary and Canterbury

| Eight requested threads, repeat | Small | Small +25% | 7-Zip |
| --- | ---: | ---: | ---: |
| Calgary restore | 72.50 ms | ✅ 19.58 ms | 33.98 ms |
| Calgary archive | ✅ 758,125 B | 894,164 B | 853,151 B |
| Canterbury restore | 45.28 ms | ✅ 12.80 ms | 25.25 ms |
| Canterbury archive | ✅ 416,851 B | 496,807 B | 483,673 B |

The faster writer reduced Calgary from eleven PPMd frames to one. The archive used 4.8% more space than 7z. The two standard Small archives matched the previous writer at `423ab49` byte for byte. These new archives and the [fixed-archive reader comparison](../compact-081/README.md) answer different questions. The latter isolates how the new reader handles existing archives.

All 1,125 restores in this writer comparison passed path and byte checks. They include 900 timed trials, 150 warmups and 75 creation checks. The released reader handled all 50 QFold creation checks.

## Try the development CLI

```sh
quarkfold create backup.qfold input --preset small --restore-overhead 25
quarkfold extract backup.qfold restored --threads 1
```

The limit applies separately to the compressed payload of each frame. Small still searches for its regular size winner before trying faster decoding alternatives. See the [selection rules](../../QFOLD-V6.md#restore-budget). The default remains zero.

## Method

On Windows x64 with a Ryzen 7 9800X3D, we used the [same 23 one-frame inputs](../full-070/README.md#single-streams-and-thread-counts) as before. They include the first 4 MiB or less of each of the twelve Silesia files and eleven entire dependency TARs. Naga spans two frames and stays outside this comparison. Separate controls use the complete Calgary and Canterbury collections with eight requested extraction threads.

- Creation requested eight threads for all three writers. Standalone 7-Zip 26.06 x64 used `-t7z -mx=9 -ms=on -mmt=8`. QFold used Small with the default memory target. Creation was timed once in fixed order, so use it only to estimate cost.
- Each QFold archive passed extraction with the released 0.8.0 CLI. The harness checks frame boundaries and the per-frame size limit. Each restore runs in a fresh process and writes to a fresh directory. Verification outside the timer compares file paths and every byte. Source and archive SHA-256 checks guard against changes.
- Each extraction sweep starts with a warmup for each method and then uses all six possible orders. The single-frame test requests one thread with `--threads 1` or `-mmt=1`. The tables report medians for wall time and Windows peak working set. Small differences can reflect noise. These are warm-cache trials.
- The first single-stream pass used a development build with the same writer and single-frame reader. The repeat and compact controls used the combined build with the final multi-frame worker policy. SHA-256 values follow.

| Executable | SHA-256 |
| --- | --- |
| First | `4d5db62f70c34362ac876c6bd1dc72708476ff435199e3b09305d016f818fc42` |
| Combined | `853ec67b64e083c5b1bd1734c72d657d4ab93e01682733d3d31ca0c11ddeca8d` |
| Published reader | `71c6f7422b2428393147d793ff0bf99b0cec0ac8b3d8dd8e32d3187e7e1585d4` |
| 7-Zip | `dd3757f31c97e33776f2590317d4fb12f2da075db3dbb1e3f94d0f2a01d84ffa` |

## Reproduce

Use 64-bit Python 3.11 or newer on Windows. Extract [public inputs](../../BENCHMARKS.md#public-data) into `artifacts/silesia`, `artifacts/calgary` and `artifacts/canterbury`. Set the cache and executable paths below for your system. Start with fresh output and work directories.

```powershell
cargo build --locked --release -p quarkfold
python -B benchmarks/compact-070/packages.py "$env:CARGO_HOME/registry/cache" artifacts/locked
$code = 'benchmarks/single-restore'
$common = @('--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe',
    '--packages','artifacts/locked','--silesia','artifacts/silesia',
    '--release',"$env:LOCALAPPDATA/Programs/QuarkFold/quarkfold.exe")
foreach ($prefix in @('', 'compact-')) {
    $options = $common + @('--work',"artifacts/${prefix}restore")
    if ($prefix) { $options += @('--compact','artifacts') }
    python -B "$code/run.py" pack @options --csv "artifacts/${prefix}pack.csv"
    python -B "$code/run.py" read @options --csv "artifacts/${prefix}read.csv"
    python -B "$code/run.py" read @options --csv "artifacts/${prefix}repeat.csv"
}
python -B "$code/report.py"
```

The last command validates the six committed files and rebuilds the tables. To report a new run, put the six new CSVs alongside the script first.

| Workload | Creation | First run | Repeat |
| --- | --- | --- | --- |
| Single frame | [pack.csv](pack.csv) | [read.csv](read.csv) | [repeat.csv](repeat.csv) |
| Compact collections | [compact-pack.csv](compact-pack.csv) | [compact-read.csv](compact-read.csv) | [compact-repeat.csv](compact-repeat.csv) |
