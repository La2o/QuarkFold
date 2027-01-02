# QuarkFold benchmarks

[**0.14.0 benchmarks** · Mixed backup, Silesia and Canterbury](benchmarks/presets/0140/README.md)

## Earlier experiments and 0.3.0 benchmarks

**Development builds** · [Small and 7-Zip on 14 real folders](benchmarks/v6-serial/small/README.md) · [Single-thread v6 and 7-Zip restores](benchmarks/v6-serial/README.md) · [Stable v6 competition and regressions](benchmarks/v6-competition/README.md) · [V6 mixed-folder creation, extraction and memory](benchmarks/v6-real/README.md) · [Five public corpora and external apps](benchmarks/3b886d9/RESULTS.md) · [Paired v5 and v6 lab trials on Windows, Linux and macOS](benchmarks/3b886d9/PAIRED.md). [Program defaults and Max CPU](benchmarks/43321a8/README.md) use a later build. The tables below cover the published 0.3.0 binary.

[Commit names in older reports](benchmarks/COMMITS.md) · [Full tables and raw runs](benchmarks/v0.3.0/README.md) · [Run the tests](#reproduce) · [Synthetic project snapshots](#project-versions) · [Zarr experiments](zarr/SENTINEL.md)

## What the comparison measures

We measure the cost of creating, testing and restoring complete archives on Windows. An archive includes its container, index and checksums. QFold v5 uses Zstandard, reversible transforms, a numeric row encoder, block storage and matching across files. The difference between `.qfold` and `.tar.zst` therefore includes file layout, metadata, parallelism and matching. These numbers cannot establish that one underlying compression algorithm is universally better.

The earlier front-page comparison used four generated ZIP files that shared most of one binary asset. That example favors reuse and can overstate the savings for unrelated files. The public corpus results come first here. The [earlier report](https://github.com/La2o/QuarkFold/blob/v0.3.0/BENCHMARKS.md) preserves the old v2 timings, development comparisons and synthetic example for reference.

## Public data

| Input | Source | Why include it |
|---|---|---|
| [Calgary](benchmarks/v0.3.0/README.md#calgary) | [18 files](https://corpus.canterbury.ac.nz/resources/calgary.tar.gz) | Additional mixed corpus selected after the 0.3.0 release. |
| [Canterbury](benchmarks/v0.3.0/README.md#canterbury) | [11 files](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) | Short inputs where process startup and format overhead matter. Used in tuning. |
| [Large Corpus](benchmarks/v0.3.0/README.md#large-corpus) | [3 files](https://corpus.canterbury.ac.nz/resources/large.tar.gz) | DNA and two text files. Used in earlier development tests. |
| [Silesia](benchmarks/v0.3.0/README.md#silesia) | [12 files at 3f3fa2c](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) | A larger mix including binaries, text, images and databases. Used in tuning. |
| [enwik9](benchmarks/v0.3.0/README.md#enwik9) | [Wikipedia XML](https://mattmahoney.net/dc/textdata.html) | A single billion-byte file. No cross-file reuse. |

**Coverage.** The five public sets each have three QFold v5 presets, three built-in TAR + Zstandard presets, three GNU tar + Zstandard levels and three GNU tar + XZ levels. Calgary, Canterbury and Silesia also have all 13 QuarkFold writers on Balanced and external app comparisons. Canterbury adds Fast and Small sweeps of the other adjustable writers. Its LZ4 rows are a control since that writer ignores the preset. Only compare settings actually tested on the same input.

### Smallest archives

Every row below is the smallest median byte count among the settings tested on that dataset. The [complete tables](benchmarks/v0.3.0/README.md) summarize 1,122 measured trials across public, supplementary and synthetic inputs, with three runs per configuration. All 1,122 extracted file sets matched the originals byte for byte.

| Input | Settings tested | Smallest archive | Bytes | Create (ms) | Extract (ms) |
|---|---:|---|---:|---:|---:|
| [Calgary](benchmarks/v0.3.0/README.md#calgary) | 34 | GNU tar + xz -9e | 851,820 | 647.08 | 25.93 |
| [Canterbury](benchmarks/v0.3.0/README.md#canterbury) | 54 | 7-Zip 7z -mx9 | 483,668 | 231.12 | 26.90 |
| [Large Corpus](benchmarks/v0.3.0/README.md#large-corpus) | 14 | GNU tar + xz -9e | 2,555,756 | 2,946.62 | 60.27 |
| [Silesia](benchmarks/v0.3.0/README.md#silesia) | 36 | GNU tar + xz -9e | 48,447,820 | 56,884.14 | 1,050.35 |
| [enwik9](benchmarks/v0.3.0/README.md#enwik9) | 12 | GNU tar + xz -9e | 214,153,760 | 126,055.44 | 2,887.53 |

### Where the results change

- **Canterbury.** With both built-in writers on Balanced, QFold v5 saved 2,860 bytes over `.tar.zst`. Switching both to Small reversed the result. The `.tar.zst` archive was 5,412 bytes smaller. Standalone XZ level 6 also saved 512 bytes over XZ Extreme.
- **Silesia.** Among the compression settings tested, built-in Fast `.tar.zst` had the lowest median creation time at 81.81 ms. Balanced QFold v5 created a 63.59 MB archive in 306.56 ms and extracted it in 86.59 ms. Compared with Balanced `.tar.zst`, it used less memory during creation (85.2 vs 139.0 MiB) and more during extraction (39.6 vs 7.6 MiB).
- **enwik9.** Balanced `.tar.zst` used 2,830,981 fewer bytes than Balanced QFold v5. Median extraction took 956.59 ms and 383.44 ms respectively. Creation times for Balanced `.tar.zst` ranged from 474 to 990 ms. The [individual runs](benchmarks/v0.3.0/enwik.csv) show the variability across passes.

## How we measured

- **Host.** Windows 11 Pro x64 build 26300, Ryzen 7 9800X3D (8 cores, 16 logical processors), 64 GiB RAM, NVMe storage, CPython 3.12.10. One workstation with normal OS activity. No claim of statistical significance or portability to other hardware.
- **Executable.** The [published 0.3.0 Windows x64 ZIP](https://github.com/La2o/QuarkFold/releases/tag/v0.3.0) contained `quarkfold.exe` with SHA-256 `6eea6cb426f04f57ab7128cc13ee6eed2cfb6972b93ad95b9378dc638d69cf5b`. The [in-process test](#small-files-without-process-startup) uses a locally built engine at the same tag.
- **Order.** One configuration at a time. Three measured passes per input within each group. We seed a shuffle with the dataset and group names, then rotate the start by one third of the list (at least one position). Each run gets an empty output location. Medians include the first pass. A separate Canterbury smoke test exercised the tools before measurement. Inputs were read for hashing first. Treat this as a warm-cache comparison. There was no forced cache flush or write-through.
- **Timing.** Wall time includes process startup, input and output, and both processes in a pipeline. Extraction writes actual files to disk. Testing runs before extraction and may warm the archive cache. GNU tar and codec piping on Windows incurs extra overhead. Compare the two built-in writers to see the same executable on both sides. Small timing differences can be noise. The three individual values and execution positions are in the CSVs.
- **Correctness.** After timing, every extraction is compared by relative file path and by reading both files in 1 MiB chunks until EOF. HatchZip omits the top-level folder, so its expected paths are relative to that folder. The script checks input identities before and after each group. Each digest covers the sorted relative names with forward slashes, a zero byte after each name and the binary SHA-256 of that file. Timestamps, permissions and empty directories are outside this check. Header differences can affect sizes.
- **Test coverage.** QuarkFold, 7-Zip, RAR and HatchZip use their test commands. Python runs `-m zipfile -t`. XZ and Zstandard test their compressed streams. bsdtar reads the archive to the null device. The commands check different things, so there is no ranking by test time.
- **Memory.** Windows reports peak working set for each process, including runtime and shared pages. GNU tar pipeline rows sum two separate peaks that may occur at different times. This is an upper bound on combined process working sets. Memory excludes the Python driver, filesystem cache outside the processes and any untracked descendants. See each CSV for peak KiB in each phase. The table converts to MiB. Non-Windows reruns leave peak columns empty.

### Programs and presets

| Tool | Command settings |
|---|---|
| QuarkFold 0.3.0 | `create`, `test`, `extract` with `--threads 8`. Default `.qfold` writes v5. Legacy dedup and deep rows use `--deduplicate` and `--deep-deduplicate` respectively on Balanced. |
| GNU tar 1.35 + [Zstandard 1.5.7](https://github.com/facebook/zstd/releases/tag/v1.5.7) | `tar -cf - INPUT \| zstd -LEVEL -T8 -c`, levels 1, 3, 9. |
| GNU tar 1.35 + XZ Utils 5.8.4 | `tar -cf - INPUT \| xz -LEVEL -T8 -c`, levels 1 and 6. Also `xz -9 -e --threads=24 -c` as suggested by a reader. No progress meter. |
| [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) | `7za` with `-mmt=8`, 7z at `-mx=1,5,9` and ZIP at `-mx=5`. |
| [WinRAR 7.23 x64](https://www.rarlab.com/download.htm) | Console RAR with `-cfg- -mt8` and `-m1`, `-m3`, `-m5`. |
| HatchZip 0.1.14 | ZIP, defaults, quiet with source and archive retained. |
| Windows bsdtar 3.8.9 | libarchive default ZIP and `--zstd`. |
| Python 3.12.10 | Standard-library `python -I -m zipfile` defaults. |

Thread requests set limits. Actual utilization varies. Some codecs use a single worker. The 24-thread XZ command is a separate extreme setting on a 16-logical-processor host. Inputs and block sizes also limit parallelism. GNU tar and XZ came from Git for Windows. All runs use unencrypted archives.

In [QuarkFold's writers](crates/engine/src/pack.rs), Fast / Balanced / Small select base levels 1 / 3 / 12 for Zstandard and QFold, 1 / 6 / 9 for ZIP, Gzip and Bzip2, 1 / 5 / 7 for XZ, LZMA and Lzip, and 2 / 5 / 10 for Brotli. [7Z](crates/engine/src/pack/seven.rs) uses 1 / 6 / 6 and enables solid groups on Small. TAR stores the input. LZ4 and Snappy use fixed settings. Level numbers and preset names do not imply equal CPU or memory budgets.

## Individual files

[All files](benchmarks/v0.3.0/README.md#individual-files) · [Raw CSV](benchmarks/v0.3.0/individual.csv)

The individual tests run the two built-in Balanced writers on every file in Canterbury, Silesia, the 17 Rust sources from [4a71586](https://github.com/La2o/QuarkFold/tree/4a71586) and five local test artifacts. The latter include two archives, a TAR, an EXE and a PNG. Their measurements are included for continuity. They are not redistributed, so they stay out of the public corpus comparison. The Rust sources and artifacts also have separate folder results at three presets.

### Small files without process startup

The [Rust example](crates/engine/examples/small_files.rs) uses a warmup and 31 measured creates for each of the 11 Canterbury files and 17 Rust files, reversing order each pass. Both writers use Balanced. It tests, extracts and byte-checks the warmup, then checks output size on every timed create. These engine timings exclude process startup and include file I/O. See [medians and quartiles in microseconds](benchmarks/v0.3.0/small-files.csv).

## Project versions

[All snapshot settings](benchmarks/v0.3.0/README.md#project-versions) · [Synthetic inputs and results](benchmarks/v0.3.0/README.md#synthetic-inputs) · [Raw CSV](benchmarks/v0.3.0/synthetic.csv)

The [generator](scripts/project_versions.py) deliberately writes four synthetic ZIPs with stored entries. Each contains a copy of the same 9 MiB binary with a different 192 KiB patch, plus a log and notes. The copies contain long identical byte ranges. Section matching and compressors with sufficient history can exploit this. The ZIPs have no DEFLATE compression. Real compressed backups can behave very differently.

The 0.3.0 runs archived the containing folder, which adds a directory entry compared with selecting the four files individually. Here are the smallest four settings and two baselines for the same 38,934,150 input bytes.

| Setting | Bytes | Create (ms) | Extract (ms) |
|---|---:|---:|---:|
| 7-Zip 7z -mx9 | 10,249,305 | 1,441.54 | 42.16 |
| GNU tar + xz -9e | 10,255,120 | 3,920.53 | 71.97 |
| 7-Zip 7z -mx5 | 10,259,270 | 1,229.84 | 41.71 |
| QFold v5 small | 11,234,335 | 55.01 | 27.47 |
| QFold v5 balanced | 11,249,003 | 48.46 | 27.76 |
| QF CLI tar.zst balanced | 37,891,329 | 26.07 | 21.99 |

The other synthetic tests cover [shifted blocks, identical ZIPs, telemetry and noise](scripts/extended_benchmark.py), [sensor readings, event logs, repeated text and pseudorandom bytes](scripts/qf_benchmark.py), 320 equal-sized files and twelve binaries sharing a 128 KiB prefix. They illustrate particular input structures. None contributes to an aggregate score.

### Read operations in deep mode

The [Windows counter test](scripts/read_operations.py) runs three more passes on each of four synthetic inputs. Each pass rotates v5, legacy whole-file matching and legacy deep matching. Every archive is tested and extracted, then the files are compared byte for byte. [Raw counters](benchmarks/v0.3.0/read-operations.csv) cover all logical reads issued by the creation process. They cannot measure physical disk activity or antivirus work.

| Fixture | v5 reads | Legacy dedup reads | Legacy deep reads |
|---|---:|---:|---:|
| Shifted snapshots | 39 | 96 | 152 |
| Duplicate ZIPs | 22 | 90 | 34 |
| Random folder | 33 | 65 | 65 |
| equal-size | 1,152 | 1,152 | 1,152 |

## Reproduce

Use a full clone, 64-bit Python 3.12 and the [release CLI](https://github.com/La2o/QuarkFold/releases/tag/v0.3.0). The benchmark scripts live on `main`. Keep the published CLI fixed when comparing against these tables. Run from the checkout root and place the downloads in the following layout.

| Local path | What to put there |
|---|---|
| `artifacts/cantrbry.tar.gz` | [Canterbury](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) |
| `artifacts/calgary.tar.gz` | [Calgary](https://corpus.canterbury.ac.nz/resources/calgary.tar.gz) |
| `artifacts/extended/large.tar.gz` | [Large Corpus](https://corpus.canterbury.ac.nz/resources/large.tar.gz) |
| `artifacts/silesia.zip` | [Silesia repository ZIP](https://github.com/MiloszKrajewski/SilesiaCorpus/archive/3f3fa2cdbbb3795c903b74e774acb309e1360337.zip) |
| `artifacts/enwik9` | Extract the single file from [enwik9.zip](https://mattmahoney.net/dc/enwik9.zip). |

Run [prepare_corpora.py](scripts/prepare_corpora.py) once in a clean data directory. It checks the Canterbury and Silesia downloads and recreates the historical Rust set from Git. If GitHub regenerates its ZIP, unpack the 12 ZIPs in the pinned tree into a flat `silesia` folder and check the input digest against [public.csv](benchmarks/v0.3.0/public.csv). Calgary and Large Corpus are checked and extracted into temporary folders by the runner. The optional `artifacts/extra-checks` directory is only for the additional local files.

The following PowerShell 7.4+ example runs the groups serially. Adjust the paths for the installed tools. Put `7za`, `rar`, `hatchzip` and `zstd` on PATH or supply `--7za`, `--rar`, `--hatchzip` and `--zstd` explicitly. Keep any launcher settings that affect compression at defaults. Run just `public` for the first three corpora with the QuarkFold, GNU tar, XZ and Zstandard executables.

```powershell
$cli = 'artifacts/quarkfold.exe'
$tools = @('--tar', 'C:\Program Files\Git\usr\bin\tar.exe',
           '--xz', 'C:\Program Files\Git\ucrt64\bin\xz.exe',
           '--bsdtar', 'C:\Windows\System32\tar.exe')
python scripts/prepare_corpora.py artifacts
if ($LASTEXITCODE) { throw 'Check input files' }
$out = New-Item -ItemType Directory -Path artifacts/results
foreach ($group in 'public','apps','enwik','levels','individual','synthetic') {
    python scripts/archive_trials.py $group $cli @tools --enwik9 artifacts/enwik9 > "$out/$group.csv"
    if ($LASTEXITCODE) { throw "Failed group $group" }
}
python scripts/archive_report.py $out
python scripts/archive_chart.py $out
python scripts/read_operations.py $cli > "$out/read-operations.csv"
cargo build --locked --release -p quarkfold-engine --example small_files
$files = (Get-ChildItem artifacts/canterbury,artifacts/rust-source -File).FullName
& target/release/examples/small_files.exe @files > "$out/small-files.csv"
```

[archive_trials.py](scripts/archive_trials.py) prints progress to standard error. The [report generator](scripts/archive_report.py) rejects incomplete passes, mismatched inputs and unverified rows. [archive_chart.py](scripts/archive_chart.py) draws the README chart from the twelve common Silesia settings. To share a run, include the CSVs, OS, versions, CPU, RAM, storage, settings and any failed checks in a [benchmark report](https://github.com/La2o/QuarkFold/issues/new?template=benchmark.yml). Review file names before sharing. Run `python scripts/test_archive_trials.py` to check the committed report and chart against the published data.
