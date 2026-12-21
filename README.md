<h1 align="center">
  <img src="assets/quarkfold.png" width="64" alt=""><br>
  QuarkFold
</h1>

<p align="center">
  <strong>Try up to ten archive formats on your files. Keep the smallest result or save a ZIP without compressing twice.</strong>
</p>

<p align="center">
  <strong>A Rust archiver for Windows, macOS and Linux, now in preview on Android.</strong><br>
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
  <a href="#downloads"><strong>Download</strong></a> &nbsp;·&nbsp;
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

Select a folder and click **Add**. Choose **QFold Balanced** for everyday backups or **ZIP** for sharing. **Estimate** previews size and time. Save outside the source folder, then open the archive and click **Test**. For important backups, restore a copy and compare the files with the originals.

### Compare once, save your choice

Choose **Benchmark** to create and verify seven archives. Include 7Z, XZ and Bzip2 to compare ten. The green checks show which format wins each measurement.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/compare-dark.png">
    <img src="assets/compare-light.png" width="860" alt="QuarkFold comparing ten archive formats on Canterbury. TAR + XZ made the smallest archive, Snappy was quickest to create and QFold v6 was quickest to test.">
  </picture>
  <br>
  <sub>QuarkFold 0.10.0 development build · Canterbury corpus · Balanced preset · <a href="assets/compare-light.png">Light</a> / <a href="assets/compare-dark.png">Dark</a></sub>
</p>

In these two individual runs, **TAR + XZ** was smallest, **Snappy** created fastest and **QFold** verified fastest.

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

QuarkFold creates [13 formats](GUIDE.md#formats), including ZIP, 7Z, compressed TAR and QFold. It also opens CAB and a subset of RAR archives. [Zarr integration](zarr/README.md) is available separately.

**New QFold archives use v6.** The reader supports [v1 through v6](QFOLD.md#format-history-and-compatibility). V7 remains a research build.

**New in 0.13.0** · [Expand folders](docs/desktop/README.md) inside archives and on disk. Balanced finds more repeated data, and Small now tries both compression strategies on each block. The [915-file comparison](benchmarks/presets/small/README.md) shows the size, speed and memory tradeoffs. Balanced remains the default. Both write v6 archives.

[QuarkFold 0.13.0](docs/desktop/README.md#choose-a-compression-level) lets you select files and folders together and adjust compression levels for nine formats. It carries Windows download marks to extracted files and can skip links with a report. Read the [limits on links, permissions and backup metadata](GUIDE.md#links-and-permissions) before archiving a project. Use trusted inputs.

## Archive benchmarks

**QFold Balanced extracted a 915-file backup 12× as fast as 7-Zip Normal.** Its archive was 6.58% larger, 599.71 MB versus 562.67 MB. This was a [separate single-CPU restore comparison](benchmarks/presets/restore-1.csv) on RAM storage. Both archives restored byte for byte.

[![Fast, Balanced and Small on a 915-file backup. Checks show each preset’s best size, speed, savings rate and restore memory.](benchmarks/presets/mix.svg)](benchmarks/presets/RESULTS.md)

**Fast** beat 7-Zip Fast on both size and extraction in the preset sweep above. In a [newer Small comparison](benchmarks/presets/small/README.md), Small cut the backup from 604.85 to **565.80 MB**, below Balanced at 599.71 MB. Ultra still won on size and extraction on that backup. On Silesia, Small beat Ultra by 3.69% on size and took longer to extract.

These are development measurements under WSL 2. The chart compares each preset separately. Each setting had one creation and three timed full extractions after warmup. Timings vary, especially when other work is running. [See all times, memory and sizes](benchmarks/presets/RESULTS.md) · [Settings and limitations](benchmarks/presets/README.md) · [Other workloads](benchmarks/README.md) · [Historical format tables](benchmarks/hybrid/FORMATS.md)

## Development

[Engine coverage](https://app.codecov.io/gh/La2o/QuarkFold) is informational. [CodeQL scans](https://github.com/La2o/QuarkFold/actions/workflows/codeql.yml) and [fuzz tests](fuzz/README.md) check for defects. Maintainers can [rehearse desktop packaging](packaging/README.md) before a release.

[Build from source](GUIDE.md#development) · [Roadmap](ROADMAP.md) · [Contribute](CONTRIBUTING.md) · [Report a bug](https://github.com/La2o/QuarkFold/issues/new?template=bug.yml) · [Report security issues privately](https://github.com/La2o/QuarkFold/security/advisories/new)

## Licensing

QuarkFold is source-available. [Community terms](LICENSE.md) allow personal use, noncommercial research, testing, contributions and free noncommercial forks with credit. Business use, commercial distribution and hosted business services require [written permission](COMMERCIAL.md). Earlier releases keep their original terms.

The CAB reader uses ms-compress, including LGPL 2.1 components. See [CAB notices and licenses](CAB-NOTICES.txt) and [source and relinking instructions](RELINK.md).

Contributors keep their rights and get credit. Under the [contributor agreement](CLA.md), La2o may sell licenses containing their work and keep all licensing revenue. Contributions are unpaid. [Read how to contribute](CONTRIBUTING.md#before-your-first-pull-request).
