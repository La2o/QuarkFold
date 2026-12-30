<h1 align="center">
  <img src="assets/quarkfold.png" width="64" alt=""><br>
  QuarkFold
</h1>

<p align="center">
  A Rust archiver for Windows, macOS and Linux, with an Android preview.<br>
  <a href="#downloads"><strong>Download QuarkFold</strong></a> · <a href="https://quarkfold.la2o.chatgpt.site/#benchmarks">Compare results</a>
</p>

<h2 align="center">QFold Balanced wins on speed against 7-Zip Normal</h2>

<p align="center">
  <strong>QFold created and extracted archives faster in all four tests.</strong><br>
  On our 934-file backup with eight threads, QFold delivered <strong>14.4× the creation speed</strong> and <strong>7.0× the extraction speed</strong>.
</p>

[![QFold Balanced vs 7-Zip Normal on the eight-thread backup. QFold took 4.56 seconds to create and 0.51 seconds to extract, used 90.9% less peak memory during creation and made a 3.15% larger archive.](benchmarks/presets/0140/highlight.svg)](benchmarks/presets/0140/RESULTS.md)

<p align="center">
  <sub>Mixed backup at one and eight threads · Silesia and Canterbury at one thread · 7-Zip type sorting enabled<br>
  7-Zip Normal made smaller archives in all four tests. <a href="#archive-benchmarks">See where QFold Small won on size</a> · <a href="benchmarks/presets/0140/README.md">How we tested</a></sub>
</p>

<p align="center">
  QuarkFold and the <a href="QFOLD.md"><code>.qfold</code> format</a> were created by <strong><a href="https://github.com/La2o">La2o</a></strong>.
  <a href="AUTHORS.md">Credits</a> · <a href="CITATION.cff">Cite this project</a>
</p>

<p align="center">
  <a href="https://github.com/La2o/QuarkFold/releases/latest"><img src="https://img.shields.io/github/v/release/La2o/QuarkFold?style=flat&amp;labelColor=172744&amp;color=2069eb&amp;label=release&amp;displayAssetName=false" alt="Latest release"></a>
  <a href="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml"><img src="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml/badge.svg?branch=main" alt="Desktop and CLI build status"></a>
  <a href="https://app.codecov.io/gh/La2o/QuarkFold"><img src="https://codecov.io/gh/La2o/QuarkFold/branch/main/graph/badge.svg" alt="Rust engine test coverage"></a>
  <a href="crates/app/locales/README.md"><img src="https://img.shields.io/badge/desktop%20languages-5%20preview-4768bf?style=flat&amp;labelColor=172744" alt="5 desktop languages in preview"></a>
  <a href="https://github.com/La2o/QuarkFold/releases"><img src="https://img.shields.io/github/downloads/La2o/QuarkFold/total?style=flat&amp;labelColor=172744&amp;color=007f78&amp;label=all%20downloads&amp;displayAssetName=false" alt="All release asset downloads"></a>
  <a href="https://github.com/La2o/QuarkFold/releases/latest"><img src="https://img.shields.io/github/downloads/La2o/QuarkFold/latest/total?style=flat&amp;labelColor=172744&amp;color=6446ce&amp;label=latest%20release%20downloads&amp;displayAssetName=false" alt="Latest release asset downloads"></a>
  <a href="https://ko-fi.com/ygsnaffy"><img src="https://img.shields.io/badge/Support_on_Ko--fi-ff5e5b?style=flat&amp;logo=kofi&amp;logoColor=white" alt="Support QuarkFold on Ko-fi"></a>
</p>

<p align="center">
  <a href="#try-it">Quick start</a> &nbsp;·&nbsp;
  <a href="docs/desktop/README.md">Desktop guide</a> &nbsp;·&nbsp;
  <a href="#formats">Formats</a> &nbsp;·&nbsp;
  <a href="#command-line">CLI</a> &nbsp;·&nbsp;
  <a href="#archive-benchmarks">Benchmarks</a> &nbsp;·&nbsp;
  <a href="CONTRIBUTING.md">Contribute</a> &nbsp;·&nbsp;
  <a href="https://github.com/La2o/QuarkFold/discussions">Discuss</a>
</p>

## Downloads

| Platform | Get the latest build | All releases | Launch |
| --- | --- | --- | --- |
| Windows · x64 | [**Installer**](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64-Setup.exe) | ![Windows · x64 installer downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-Windows-x64-Setup.exe?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | Install for your account with Explorer menu actions. |
| Windows · x64 | [Portable ZIP](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64.zip) | ![Windows · x64 portable downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-Windows-x64.zip?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | Unzip and run `quarkfold-desktop.exe`. |
| macOS · Apple silicon | [macOS arm64](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-macOS-arm64.tar.gz) | ![macOS · Apple silicon downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-macOS-arm64.tar.gz?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | Unpack and run `./quarkfold-desktop`. |
| Linux · x64 | [Linux x64](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Linux-x64.tar.gz) | ![Linux · x64 downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-Linux-x64.tar.gz?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | Unpack and run `./quarkfold-desktop`. |
| Linux · x64 | [**AppImage**](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-x86_64.AppImage) | ![AppImage downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-x86_64.AppImage?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | [Make executable and run](packaging/linux/README.md). Ubuntu 24.04 baseline. |
| Android · preview | [**APK**](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Android-preview.apk) | ![APK downloads](https://img.shields.io/github/downloads/La2o/QuarkFold/QuarkFold-Android-preview.apk?style=flat&labelColor=172744&color=246add&label=downloads&displayAssetName=false) | [Android 8+](android/README.md), ARM64 and x86-64. Separate preview build. |

<sub>GitHub counts downloads of each file across releases. The totals above also include checksums, signatures and other assets. Repeat downloads count.</sub>

Every desktop package includes the desktop app and the [CLI](#command-line). No external archiver is required. Windows in-app updates use a QuarkFold signature. The installer has no Authenticode signature. Use trusted archives and keep your original files.

[Download page](https://quarkfold.la2o.chatgpt.site/?via=github#downloads) · [SHA-256 checksums](https://github.com/La2o/QuarkFold/releases/latest/download/SHA256SUMS.txt) · [Third-party notices](https://github.com/La2o/QuarkFold/releases/latest/download/THIRD-PARTY-NOTICES.txt) · [All releases](https://github.com/La2o/QuarkFold/releases)

## Try it

Select a folder and click **Add**. Choose **QFold Balanced** for everyday backups or **ZIP** for sharing. **Compare presets** shows size, time and memory estimates from one sample. Save outside the source folder, then open the archive and click **Test**. For important backups, restore a copy and compare the files with the originals.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/desktop/presets-dark.png">
    <img src="docs/desktop/presets-light.png" width="860" alt="Fast, Balanced and Small estimates on the same set of Canterbury files.">
  </picture>
  <br>
  <sub>QuarkFold 0.14.0 desktop preview · Estimated ranges on Canterbury · <a href="docs/desktop/presets-light.png">Light</a> / <a href="docs/desktop/presets-dark.png">Dark</a></sub>
</p>

### Compare once, save your choice

Compare formats on your own files and keep the smallest archive or save a ZIP without compressing twice. Choose **Benchmark** to create and verify seven archives. Include 7Z, XZ and Bzip2 to compare ten. The green checks show which format wins each measurement.

[View a ten-format comparison](assets/compare-dark.png) · [Light theme](assets/compare-light.png) · Earlier 0.10.0 interface

- **Create MiB/s** and **Test MiB/s** divide the original size by the seconds spent creating or verifying. Test skips restoring files to disk. The adjacent columns show elapsed milliseconds.
- **Saved MiB/s** divides the space saved by creation time. Compressing 100 MiB to 40 MiB in two seconds processes 50 MiB/s and saves 30 MiB/s.

[Desktop guide](docs/desktop/README.md) · [Resume a backup](docs/desktop/README.md#restart-a-large-backup) · [Compare settings](GUIDE.md#compare-once-save-your-choice)

### Install on Windows

On Windows 11, Setup from 0.11.1 onward installs the modern right-click menu and requests administrator approval when needed. Classic Explorer commands remain optional. Use **Open with** to choose QuarkFold for an extension. See [Windows 11 preview and removal](GUIDE.md#install-on-windows) and [in-app updates](GUIDE.md#check-for-updates).

## Command line

```sh
quarkfold create photos.qfold photos
quarkfold test photos.qfold
quarkfold extract photos.qfold restored
quarkfold bench photos
```

[CLI examples](GUIDE.md#command-line) · [Passwords](GUIDE.md#password-protection) · [Selective extraction](GUIDE.md#indexed-qfold) · [Recovery records](GUIDE.md#recovery-records)

## Formats

QuarkFold creates [13 formats](GUIDE.md#formats), including ZIP, 7Z, compressed TAR and QFold. It also opens CAB and most RAR archives, including RAR 5 archives with a password. [Zarr integration](zarr/README.md) is available separately.

**New QFold archives use v6.** The reader supports [v1 through v6](QFOLD.md#format-history-and-compatibility). V7 remains a research build.

**New in 0.16.0**

- [Add, rename and delete files](GUIDE.md#change-files-inside-an-archive) in an open `.qfold`, ZIP or 7Z archive, with Undo.
- [Extract here](GUIDE.md#extract-here) with one click, [several archives at once](GUIDE.md#extract-several-archives), or only the files you select.
- [Update a backup](GUIDE.md#update-a-backup-in-the-app) with what changed, and [add repair data](GUIDE.md#add-repair-data-to-an-archive) in case parts of it go bad.
- [Preview pictures and text](GUIDE.md#preview-pictures-and-text) without extracting them.
- ZIP archives were no larger than those of 7-Zip 26 at the matching level on [15 test sets](ROADMAP.md#0160--smaller-zip-and-gz).

**Also available** · [Open documents from the folder browser](docs/desktop/README.md#open-a-local-document), [pick files across folders](docs/desktop/README.md), find large files and identical copies, compare presets and save a job for next time. Track progress in a compact window and check the result against the estimate. Compare two archive listings and review the destination before restoring.

QuarkFold carries Windows download marks to extracted files and can skip links with a report. Check the [limits on links, permissions and backup metadata](GUIDE.md#links-and-permissions) before archiving a project.

## Archive benchmarks

**QFold Small beat 7-Zip Ultra on size** by 4.46% on Silesia and 13.64% on Canterbury. Ultra was faster to create and extract both. The [interactive chart](https://quarkfold.la2o.chatgpt.site/#benchmarks) lets you compare Fast, Balanced and Small.

For everyday backups, **Balanced** is the default. Here is how it performed on the same 934 files with one and eight threads.

[![0.14.0 Balanced vs 7-Zip Normal on the mixed backup, with separate comparisons for one and eight threads.](benchmarks/presets/0140/mix.svg)](benchmarks/presets/0140/RESULTS.md)

Compared with 0.13.0, the new Balanced preset saved **21.07 MB**, but eight-thread creation rose from **0.71 s to 4.58 s**. Existing archives restored in 0.43 s versus 0.45 s. [Restores immediately after creation were slower.](benchmarks/presets/0140/README.md#comparison-with-0130)

Across all four formats on that eight-thread test, **TAR + Zstd** created fastest and saved the most space per second, **QFold** extracted fastest and **7-Zip** made the smallest archive. **ZIP** used the least peak memory.

[Full results](benchmarks/presets/0140/RESULTS.md) · [Methods and limitations](benchmarks/presets/0140/README.md) · [Raw timings](benchmarks/presets/0140/runs.csv) · [Earlier benchmarks](benchmarks/README.md)

## Development

[Balanced on 751 distinct files](benchmarks/balanced-18/README.md) · [All timings and memory results](benchmarks/balanced-18/RESULTS.md) · [Arabic desktop preview](docs/desktop/rtl-dark.png)

**QFold Balanced created and extracted archives faster than type-sorted 7-Zip Normal in all 11 development comparisons.** On the 350-file backup with eight CPUs, QFold created the archive at **132 MiB/s** and extracted at **1,766 MiB/s**. That was 8.6× and 11.6× the speed of 7-Zip respectively. The new writer saved 1,331,298 bytes over the prior build and reduced the size gap from 9.48% to 8.51%.

These Linux RAM tests covered ten datasets without duplicate files. Only the CSV set came out smaller than type-sorted 7-Zip. See the [isolated repeats](benchmarks/balanced-18/README.md#isolated-repeats) for the tradeoffs against the previous build. The [earlier 934-file backup](benchmarks/balanced-16/README.md) included overlapping files and ZIP archives.

[Engine coverage](https://app.codecov.io/gh/La2o/QuarkFold) is informational. [CodeQL scans](https://github.com/La2o/QuarkFold/actions/workflows/codeql.yml) and [fuzz tests](fuzz/README.md) check for defects. Maintainers can [rehearse desktop packaging](packaging/README.md) before a release.

[Build from source](GUIDE.md#development) · [Roadmap](ROADMAP.md) · [Contribute](CONTRIBUTING.md) · [Report a bug](https://github.com/La2o/QuarkFold/issues/new?template=bug.yml) · [Report security issues privately](https://github.com/La2o/QuarkFold/security/advisories/new)

## Licensing

QuarkFold is source-available. [Community terms](LICENSE.md) allow personal use, noncommercial research, testing, contributions and free noncommercial forks with credit. Business use, commercial distribution and hosted business services require [written permission](COMMERCIAL.md). Earlier releases keep their original terms.

The CAB reader uses ms-compress, including LGPL 2.1 components. See [CAB notices and licenses](CAB-NOTICES.txt) and [source and relinking instructions](RELINK.md).

Contributors keep their rights and get credit. Under the [contributor agreement](CLA.md), La2o may sell licenses containing their work and keep all licensing revenue. Contributions are unpaid. [Read how to contribute](CONTRIBUTING.md#before-your-first-pull-request).
