# QFold v6 full extraction and single streams

[All medians and raw data](RESULTS.md) · [Development build](https://github.com/La2o/QuarkFold/commit/c90e5ea83e001f0f70c57c9744cf377195396aa9) · [V7 patch recovery](../../QFOLD-V7.md#combined-build-repeat)

**On this Windows PC, QFold Small extracted Silesia in 1.031 seconds, down from 1.196 seconds. Solid 7z took 1.093 seconds.** The QFold archive was 5.3% smaller than 7z. On the other four full collections, 7-Zip extracted faster and QFold produced smaller archives. All five QFold archives matched the prior writer byte for byte.

## Full extraction

These are medians of six warm-cache trials with eight requested threads and the automatic QFold worker memory target. ✅ marks the lowest time or smallest archive. Compare the [memory measurements](RESULTS.md#full-extraction) and [one-thread results](RESULTS.md#full-extraction-with-one-requested-thread) before generalizing to other computers.

| Input | Small bytes | 7z bytes | Prior ms | New ms | 7z ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Silesia | ✅ 46,085,463 | 48,688,206 | 1,196.06 | ✅ 1,030.93 | 1,092.81 |
| Canterbury | ✅ 416,848 | 483,668 | 43.54 | 41.37 | ✅ 24.02 |
| Calgary | ✅ 758,125 | 853,151 | 66.92 | 65.70 | ✅ 32.50 |
| Large | ✅ 2,295,645 | 2,556,415 | 172.56 | 174.70 | ✅ 58.53 |
| Twelve TARs together | ✅ 3,265,953 | 3,286,876 | 145.81 | 140.56 | ✅ 90.48 |

The new reader used less peak working memory than the previous version on all five. Silesia fell from 114.38 to 111.85 MiB, Canterbury from 58.74 to 19.29 MiB and Calgary from 74.94 to 26.37 MiB. 7-Zip used less memory on four of the five. Large took 1.2% longer with the new reader.

The [Silesia memory controls](RESULTS.md#silesia-memory-targets) used a 46,085,463-byte QFold archive at each setting. With a 256 MiB worker target the new reader took 879.82 ms and peaked at 183.47 MiB. 7z took 1,084.72 ms. At the 64 MiB target the reader took 1,989.16 ms and peaked at 54.90 MiB. 7z took 1,085.24 ms. Each setting improved on the previous QFold reader in both time and memory.

With [one extraction thread requested](RESULTS.md#full-extraction-with-one-requested-thread), Small reduced time on all five collections by a median of 8.6%. It lost to 7z on all five. Silesia took 4.09 seconds, down from 4.50 seconds. 7z took 1.08 seconds. Parallel decoding of independent frames accounts for much of the advantage in the eight-thread Silesia result.

The [Balanced control](RESULTS.md#balanced-full-extraction) beat 7z on extraction time and peak memory for all five collections. All five archives were larger than 7z, including 62,961,387 bytes on Silesia. Against the previous QFold build, Balanced retained identical archive bytes and used slightly less peak memory. Its median times increased by 0.13–1.96 ms across those five cases. These measurements do not establish a speed improvement for Balanced.

## Separate archives

On the [twelve locked packages](RESULTS.md#separate-package-archives), Small made eleven smaller archives than 7z and used 5.1% fewer bytes overall. QFold won four extraction timings, up from one in the same run. Three packages were both smaller and faster than 7z. ICU Normalizer was faster and 1,724 bytes larger.

All four speed wins used LZMA. The seven single PPMd frames and the two-frame Naga input were still substantially slower than 7z. The median time reduction across all twelve inputs was just 1.0% against the prior QFold build. Median peak memory fell 29.4% across inputs. These percentages are medians of per-input changes. Combining the packages in one archive gives a different result, shown in the table above.

The [Naga selection](RESULTS.md#bundle-and-selected-naga-file) fell from 41.88 to 25.61 MiB at automatic settings, with a 1.64 ms increase in median time. At 64 MiB it fell from 41.89 to 25.61 MiB with a 1.14 ms increase. These rows extract just that file from the bundle. The first twelve package comparisons restore separate archives in full.

## Single streams and thread counts

[One-thread extraction of the fixed packages](RESULTS.md#separate-packages-with-one-requested-thread) reproduced the same four speed wins. Compared with the prior QFold decoder, median time fell 15.1% on the four LZMA packages. The seven single-frame PPMd packages had almost unchanged median time and 31.3% lower median peak memory. Naga has two frames and is excluded from the single-frame totals below.

The [single-frame control](RESULTS.md#single-frames-from-silesia) used the first 4 MiB of **every** Silesia file, each archived separately. The runner checked for exactly one complete v6 frame and recorded its codec. Small won 5 of 12 on speed and 11 of 12 on size. 7z used less peak memory on all twelve. Relative to the previous QFold reader, the new code reduced median time by 12.7% across samples. XML was a regression at 75.33 ms versus 66.72 ms previously.

Across these twelve samples and the eleven one-frame TARs, Small beat 7z on speed for **9 of 23**, size for **21 of 23**, and both for **7 of 23**. Nine of the ten LZMA-based frames won on speed, including the branch and delta filters. All thirteen PPMd frames lost on speed and won on size. These samples overlap the full collections above. The counts describe this suite and cannot predict an overall win rate.

In a second run we reversed the order of the [sample](RESULTS.md#single-frames-repeat) and [package](RESULTS.md#separate-packages-repeat-with-one-requested-thread) series. QFold won 10 of 23 on speed and 21 on size. The Mozilla sample switched from 0.70 ms behind 7z to 1.35 ms ahead. The XML slowdown narrowed to 0.37 ms. Treat these close comparisons as uncertain. Only LZMA-based frames won both runs on time.

In a [separate one-thread creation test](RESULTS.md#single-thread-creation), QFold Small made smaller archives on ten of twelve packages but 7z finished creation and immediate extraction faster on every package. Against the previous QFold build, the median reductions were 1.4% for creation, 2.5% for immediate extraction and 25.7% for peak extraction memory. Both writers produced identical QFold bytes at matching settings.

The existing Small [encoder](../../crates/engine/src/qf/encoder.rs) uses a 2 MiB frame limit with one worker and 4 MiB with multiple workers. Changing the writer's thread count can change the archive. The fixed-archive trials keep that variable constant. Immediate extraction also follows a freshly written file, while the fixed tests repeatedly read the same file.

## Reader and writer changes

- Small uses [lzma-turbo](https://crates.io/crates/lzma-turbo/0.12.2) for raw LZMA decoding and [ppmd-turbo](https://crates.io/crates/ppmd-turbo/0.2.3) for PPMd coding. The bitstream settings stay fixed. Decoding checks the range coder end state and exact input and output lengths before the frame checksum. The previous PPMd encoder remains a test oracle.
- Under memory pressure, workers can use the space released when a finished frame drops its compressed buffer. Its decoded output stays charged until consumed. Selected reads can serialize a tiny PPMd tail to avoid a second simultaneous model.
- The inverse 16-bit delta filter saves only the low bytes and reconstructs samples in place. Temporary storage drops from a full frame to half a frame. Actual process peaks include buffers, dictionaries, runtime and filesystem overhead.
- V7 remains a separate research tool. The [repeat](../../QFOLD-V7.md#combined-build-repeat) measures patch recovery from a compressed base. It cannot be ranked alongside standalone archives without charging for that base.

## Second Windows machine

The [hosted Windows job](https://github.com/La2o/QuarkFold/actions/runs/49610900665/job/152779591758) used published **0.6.0** as the reference. The [full results](RESULTS.md#hosted-windows-full-extraction) cover the Silesia corpus and its separate office member. With automatic memory, Silesia improved from 3.311 to 2.816 seconds. 7z took 1.695 seconds. Office improved from 76.01 to 58.28 ms versus 118.68 ms for 7z. Each winner held at all three memory settings. The hosted 7z launcher can omit child memory, so its process peak is excluded from the table.

The [compact controls](hosted.csv) covered twelve [smaller collections](../compact-070/README.md#method) with four rounds each. Against 0.6.0, existing archives at automatic memory showed a median 17.3% time reduction and 75.1% lower median peak working set across inputs. At 64 MiB the reductions were 15.8% and 69.4%. Immediate restores at automatic settings fell 17.8% in time and 74.8% in peak memory. All twelve archive hashes matched the previous [hosted corpus](../selection-070/hosted.csv). These comparisons measure all changes since 0.6.0.

A [second Windows job](https://github.com/La2o/QuarkFold/actions/runs/49615637379/job/152796691851) repeated both controls after the desktop placement change. All 342 timed restores verified again. With automatic settings, [office](RESULTS.md#hosted-windows-repeat) took 62.22 ms versus 124.73 ms for 7z, and Silesia took 2.961 seconds versus 1.732 seconds. The [compact repeat](hosted-repeat.csv) showed 16.3% lower median time and 74.9% lower median peak memory than 0.6.0 for existing archives at automatic settings. All input hashes and compact archive hashes matched the first run. Full archive lengths can vary by a few bytes between machines because the input identity checks cover paths and contents while archives also carry metadata.

## Method

Windows x64, Ryzen 7 9800X3D, 64 GiB, 7-Zip 26.06 x64 standalone CLI. The [prior code](https://github.com/La2o/QuarkFold/commit/cdf88531989b063e944dc57d79d1dfc7c7690ee9) and candidate were built with the release profile. The local [fixed archive runner](../../scripts/v6_restore_compare.py) made a reference v6 archive with eight threads and a 256 MiB worker target. Both readers restored those same bytes. The control used solid 7z level 9 with eight threads for creation. The one-thread extraction series changed only the thread request for reading. Actual parallelism depends on the format and the number of independent streams.

Each method had a warmup for every case. Order rotated equally through all positions. Timing included CLI startup and writing to a new directory. Every restore required identical file paths and contents, checked outside the timed region. Peak is the median of Windows peak working sets measured per process. Worker targets are separate from total process memory. The 7z command stayed fixed across QFold memory settings. Small differences can be measurement noise.

The fixed-archive CSV creation columns repeat the single reference or 7z creation measurement for context. The [separate creation test](create.py) times both QFold writers and 7z with one requested thread, then immediately extracts each result. All timed and warmup QFold writes in that test must match by SHA-256. `--check-writer` enforces the same gate in the fixed archive series. The [earlier package instructions](../compact-070/README.md#twelve-additional-package-inputs) explain the TAR inputs.

Windows and Ubuntu 24.04 under WSL 2 also [exchanged](../compact-070/exchange.py) Small and Balanced Silesia archives, restored every file, selected only `mozilla`, and recovered the 96 MiB v7 permutation. Both builds produced identical SHA-256 digests for both archives, the compressed base and the 850,079-byte patch. These checks are excluded from the timing tables.

## Reproduction

Use PowerShell 7, Python 3.11 or later, the public corpora from the [benchmark guide](../../BENCHMARKS.md), and separate release binaries for each revision. Set the paths for your checkout.

```powershell
$work = "artifacts/reader-repeat"
$baseline = "path/to/prior/quarkfold.exe"
$now = "target/release/quarkfold.exe"
$seven = "artifacts/x64/7za.exe"
$src = "$work/locked"
$out = "$work/results"
$code = "benchmarks/full-070"
New-Item -Type Directory $out -Force | Out-Null
python -B benchmarks/compact-070/packages.py "$env:CARGO_HOME/registry/cache" $src
if ($LASTEXITCODE) { throw "Package preparation failed" }
$single=Get-ChildItem $src -Directory -Exclude bundle | Sort-Object Name | Select-Object -ExpandProperty FullName
if ($single.Count -ne 12) {throw 'Package coverage changed'}
function Invoke-Restores($label,$folders,$settings){
 Write-Output "$label $(Get-Date -Format o)"
 python -B scripts/v6_restore_compare.py $baseline $now @folders --seven $seven --work $work @settings > "$out/$label.csv"
 if($LASTEXITCODE){throw "$label failed"}
}
$main=@("artifacts/silesia","artifacts/canterbury","artifacts/next/data/calgary","artifacts/next/data/large","$src/bundle")
Invoke-Restores 'individual' $single @('--check-writer','--runs','12')
Invoke-Restores 'full' $main @('--check-writer','--runs','6')
Invoke-Restores 'one' $main @('--read-threads','1','--runs','6')
python -B "$code/create.py" $baseline $now $seven $work @single > "$out/create.csv"
if($LASTEXITCODE){throw 'creation failed'}
Invoke-Restores 'memory' @('artifacts/silesia') @('--memory','64','256','--runs','6')
Invoke-Restores 'selected' @("$src/bundle") @('--selection','--memory','0','64','--runs','6')
Invoke-Restores 'balanced' $main @('--check-writer','--preset','balanced','--runs','6')
python -B "$code/samples.py" $baseline $now $seven $work $src --packages > "$out/package-one.csv"
python -B "$code/samples.py" $baseline $now $seven $work artifacts/silesia > "$out/samples.csv"
python -B "$code/samples.py" $baseline $now $seven $work artifacts/silesia > "$out/samples-repeat.csv"
python -B "$code/samples.py" $baseline $now $seven $work $src --packages > "$out/package-one-repeat.csv"
```

For the hosted series, save the [Windows workflow](https://github.com/La2o/QuarkFold/actions/runs/49610900665) artifact `hosted-small` as `hosted-small.csv` and the `hosted-compact` CSV as `hosted.csv` alongside the local rows. Save the second job’s two CSVs as `hosted-small-repeat.csv` and `hosted-repeat.csv` respectively. Run `python -B benchmarks/full-070/report.py` for the checked-in tables or supply the results directory as its argument to process a repeat.

| Local executable | SHA-256 |
| --- | --- |
| Prior | `059804c7966a99367ba88b2808db84d410d05ac61b70ef42d91f8f1b43dc9eb2` |
| Candidate | `a3cda8c62294ce1dd0f2222247a74c9fdff868f9450555a27339fa00478908da` |
