<h1 align="center">
  <a href="benchmarks/efficiency/RESULTS.md"><img src="benchmarks/efficiency/efficiency.svg" width="100%" alt="QuarkFold · Space saved per second across Canterbury, Calgary, Large Corpus and Silesia. Open the full benchmark tables."></a>
</h1>

<p align="center">
  <a href="benchmarks/efficiency/RESULTS.md"><strong>All 15 results</strong></a> · <a href="benchmarks/efficiency/README.md">How we measured</a> · <a href="benchmarks/efficiency/trials.csv">Raw data</a>
</p>

<p align="center">
  <strong>A Rust archiver for Windows, macOS and Linux, now in preview on Android.</strong><br>
  QuarkFold and the <a href="QFOLD.md"><code>.qfold</code> format</a> were created by <strong><a href="https://github.com/La2o">La2o</a></strong>.
  <a href="AUTHORS.md">Credits</a> · <a href="CITATION.cff">Cite this project</a>
</p>

<p align="center">
  <a href="https://github.com/La2o/QuarkFold/releases/latest"><img src="https://img.shields.io/github/v/release/La2o/QuarkFold?style=flat&amp;labelColor=172744&amp;color=2069eb&amp;label=release&amp;displayAssetName=false" alt="Latest release"></a>
  <a href="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml"><img src="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml/badge.svg?branch=main" alt="Desktop and CLI build status"></a>
  <a href="https://github.com/La2o/QuarkFold/releases"><img src="https://img.shields.io/github/downloads/La2o/QuarkFold/total?style=flat&amp;labelColor=172744&amp;color=007f78&amp;label=all%20downloads&amp;displayAssetName=false" alt="All release asset downloads"></a>
  <a href="https://github.com/La2o/QuarkFold/releases/latest"><img src="https://img.shields.io/github/downloads/La2o/QuarkFold/latest/total?style=flat&amp;labelColor=172744&amp;color=6446ce&amp;label=latest%20release%20downloads&amp;displayAssetName=false" alt="Latest release asset downloads"></a>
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

## Compare your files

Select your files and choose **Benchmark**. QuarkFold creates and tests up to ten formats, then marks the smallest archive and the fastest times. Save the smallest result or a ZIP straight from the comparison. You can see exactly how much extra space ZIP needs before you choose.

| [Compare formats](#compare-once-save-your-choice) | [Pick a file to restore](#indexed-qfold) | [Resume a large backup](docs/desktop/README.md#restart-a-large-backup) |
| --- | --- | --- |
| Try **Small** for archive size or **Balanced** for a quicker turnaround. | Open an indexed QFold archive and select the entries you need. | Keep checkpoints for an unprotected v6 job, then reuse verified work after an interruption. |

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/compare-dark.png">
    <img src="assets/compare-light.png" width="860" alt="QuarkFold comparing ten archive formats on Canterbury. TAR + XZ made the smallest archive, Snappy was quickest to create and QFold v6 was quickest to test.">
  </picture>
  <br>
  <sub>QuarkFold 0.6.0 · Canterbury corpus · Balanced preset · <a href="assets/compare-light.png">Light</a> / <a href="assets/compare-dark.png">Dark</a></sub>
</p>

In these runs, **TAR + XZ** made the smallest file, **Snappy** created an archive fastest and **QFold v6** tested fastest. The screenshots show two individual runs. For repeated trials and full extraction times, see the [benchmarks](#archive-benchmarks).

<details>
<summary><strong>Try it in a terminal</strong> · Compare, create, test and extract</summary>

Use a folder called `photos` or substitute a folder of your own. The last command extracts to a new directory.

```sh
quarkfold bench photos
quarkfold create photos.qfold photos
quarkfold test photos.qfold
quarkfold extract photos.qfold restored
```

[More commands](#command-line) · [Automatic format selection](#quarkfold-auto) · [Password protection](#password-protection)

</details>

**Explore** &nbsp; [13 writable formats](#formats) · [Zarr plugin](zarr/README.md) · [Format proof](QFOLD-PROOF.md) · [Roadmap](ROADMAP.md) · [License](#licensing) · [Build from source](#development)

> [!IMPORTANT]
> **QuarkFold 0.9.0** · New QFold archives, edited copies and comparisons automatically use the latest stable format, **v6**. Earlier archives remain readable. Opening a file leaves it unchanged. Recipients need QuarkFold 0.5.0 or later for v6. Use ZIP for older software. The [v7 lab](QFOLD-V7.md) stays separate from the app.

[V7 research on full Silesia files](benchmarks/v7-small/SILESIA.md) · The fast lab mode restored all 12 files faster than 7-Zip but used 40.7% more space than v6 Small. The size-limited mode was slightly smaller than v6 Small and led 7-Zip on restore time for four files. Both lab modes store only file contents.

## What’s new in 0.9.0

- **One stable writer** for new QFold archives. [Old files and retired CLI flags](#indexed-qfold) explain the transition.
- **Faster restores by request** with [a per-frame size allowance](benchmarks/single-restore/README.md). Standard Small stays size-first. The [reader](benchmarks/compact-081/README.md) also releases unneeded PPMd memory during compact restores.
- **Android preview** adds cancellation, checks available storage and detects more failed writes. [Android guide](android/README.md).

## What’s new in 0.8.0

- **Space saved per second.** Sort the desktop benchmark by **Most saved/s**, copy the figures into a spreadsheet, or run `quarkfold bench`. Reducing 100 MiB to 40 MiB in two seconds saves 30 MiB/s. A negative value means the archive grew.
- **Android preview.** [Choose files through the system picker](android/README.md), create QFold v6, ZIP or 7z archives and browse, test or extract them. Allow room for temporary copies.
- **Linux AppImage.** [Run the desktop app or add `--cli`](packaging/linux/README.md) from one file. The Linux tarball is still available.
- **Compatibility.** The archive format is unchanged. See the [roadmap](ROADMAP.md#080-release) for remaining work.

## What’s new in 0.7.0

QuarkFold 0.7.0 keeps v6 Balanced as the default. See the [roadmap](ROADMAP.md#070-release) for the full list of changes. Its Small reader can use fewer compression models at once. [Local and hosted Windows results](benchmarks/compact-070/README.md) show where that saves memory and where it costs time.

The desktop app remembers window size and position where the desktop permits it. On Windows, closing while minimized preserves the previous normal position. A maximized window reopens maximized.

**CLI restore budget** · For files you expect to restore often, try `quarkfold create backup.qfold input --preset small --restore-overhead 25`. On [23 single-frame inputs](benchmarks/single-restore/README.md), this option beat 7-Zip on extraction time for 22 inputs and on both time and size for eight. It took longer to create and used 9.2% more space overall than regular Small. The [Calgary reader tests](benchmarks/compact-081/README.md) cover existing archives.

The [full extraction comparison](benchmarks/full-070/README.md) tested the **0.7.0 development build** against solid 7z level 9. On the local Windows PC, Small restored Silesia in **1.031 s** versus **1.093 s** for 7-Zip, with a **5.3% smaller** archive. Small also made smaller archives on the other four full collections, where 7-Zip extracted faster. On the [hosted Windows runner](benchmarks/full-070/README.md#second-windows-machine), 7-Zip won Silesia and Small won the office file. [See the time, size and memory tables](benchmarks/full-070/RESULTS.md).

The [selected-file tests](benchmarks/selection-070/README.md) measured extraction of one selected file at a time. On Silesia the new Small reader cut extraction time by **42.3%** at the median across the twelve members, at the cost of more working memory. The archive was smaller than both 7z layouts. QuarkFold restored 11 files faster than solid 7z and 5 faster than non-solid 7z. [Compare all timings and memory use](benchmarks/selection-070/RESULTS.md).

In an earlier comparison on [12 additional packages](benchmarks/compact-070/README.md#twelve-additional-package-inputs), **Small** made smaller archives than solid 7z level 9 on 11, while **7-Zip** extracted 11 faster. **Balanced** restored all 12 faster than 7-Zip and used 33% more total archive space. [See every result](benchmarks/compact-070/RESULTS.md#locked-dependency-archives).

[Adaptive splitting](benchmarks/v6-split/README.md#individual-boundary-follow-up) and [v7 recovery](QFOLD-V7.md#combined-build-repeat) remain separate from the app.

## Desktop features

[Queue and progress controls](docs/desktop/README.md#run-several-jobs) · [Estimate, analyze or compare?](docs/desktop/README.md#estimate-analyze-or-compare) · [Windows integration](packaging/windows/README.md)

- **In-app updates** · Click the green [update notice](#check-for-updates) in an installed Windows x64 copy to download, verify and install the next release.

- **Estimate before creating** · Select a format and choose **Estimate**. QuarkFold scans the selection and compresses up to 2 MiB of distributed samples in memory. It shows approximate size, savings or growth, and processing time. Results can fall outside the sample range. Queue wait, destination writes and encryption are excluded. Deduplication, many tiny files, CPU parallelism and uneven file contents can change the result.
- **Background and queue** · Send archive creation to the background and use **Add** for more archives. Open **Jobs** to see current speed, phase ETA, elapsed time and progress. **Pause** stops the active job at its next processing boundary. **Hold next jobs** lets it finish before pausing the queue. **Retry** rereads the original paths with the original settings and refuses to replace an existing archive. Protected jobs ask again for a password. The queue and history last for this session.
- **Test archive** · A successful manual test opens a confirmation with the archive name, entry count, checked bytes and elapsed time. Press **Enter** or click **OK** to dismiss it.
- **Restart interrupted creation** · For unprotected v6 archives, choose **Keep checkpoints…** and a private folder outside the inputs. Repeat creation with the same folder and settings after interruption. QuarkFold rereads the sources and checks every reused frame against their current bytes. The desktop app creates a `QuarkFold-checkpoints` subfolder. The CLI uses the directory given to `--resume` directly. **Checkpoints contain unencrypted data and remain on disk after success.** Delete the dedicated checkpoint folder when finished. Windows and Linux can automatically reclaim interrupted writes on supported filesystems. A forced exit may leave temporary files on other systems or when named staging is required.
- **Edit archive** · Add, rename or remove entries in a ZIP, 7z or QFold archive. Save to a new name in the same format. The original stays intact. Rebuilding needs space for an unpacked temporary copy and the new archive. Format-specific metadata may change. For protected archives, use the CLI with `--password` on a trusted machine. Temporary files are plaintext and the new archive uses the supplied password.

```sh
quarkfold create backup.qfold photos --preset small --resume ./my-checkpoints
quarkfold edit backup.qfold updated.qfold --rename photos vacation --add notes.txt
quarkfold test updated.qfold
```

**Development results** · In the [local Small comparisons](benchmarks/v6-followup/README.md#small-extraction-by-worker-budget), Silesia extraction took 1.14 s at the default memory target, down from 1.58 s in 0.5.0. Peak working set rose from 95 to 115 MiB. With a 256 MiB target, it took 0.92 s vs 1.08 s for 7-Zip. 7-Zip was faster in the other 11 local cases and [all three hosted checks](benchmarks/v6-followup/README.md#hosted-windows-check).

On 45 individual files, Balanced made [40 smaller archives](benchmarks/v6-followup/EXTENDED.md#separate-files) than the built-in TAR+Zstandard Balanced setting and was faster to create on 15. The [two-version backup trial](QFOLD-V7.md#retaining-two-versions) saved storage on 10 of 11 updates and needed longer to restore every one.

V6 remains the default. See the [development roadmap](ROADMAP.md), [writer results](benchmarks/v6-development/README.md), [restore results](benchmarks/v6-restore-060/README.md), [updated performance comparisons](benchmarks/v6-followup/README.md) and [separate v7 research](QFOLD-V7.md).

<details>
<summary>Earlier releases from 0.2 to 0.4</summary>

> **New in 0.4.0** · Track time remaining and compression ratio, choose [Max CPU](#desktop-changes-in-040), and try [format-specific presets](#recommended-creation-settings). QFold v5 adds [adaptive and thorough matching](#qfold-matching-options).

> **New in 0.3.0** · Create LZMA and Lzip TAR archives, open Microsoft Cabinet files, and browse app packages and comics. See [supported formats](#formats), the separate [Zarr plugin](zarr/README.md) and the [new license](#licensing).
>
> **New in 0.2.2** · Select files and folders together in Windows Explorer and open one Create archive dialog. An optional [Windows 11 menu preview](#install-on-windows) is available separately.
>
> **New in 0.2.1** · Create and Compare start with indexed QFold v5. Password protection now covers v5 filenames, contents and the index. Both sides need 0.2.1 or later for encrypted v5. The window title shows the installed version.
>
> **New in 0.2.0** · [Indexed QFold v5](#indexed-qfold), [recovery records](#recovery-records), [solid 7Z](#solid-7z), [Split / Join](#split-and-join-files), ten-format comparisons, [password protection](#password-protection), [matching sections](#find-matching-sections) and a quiet [update check](#check-for-updates).

</details>

## Try it

| What you want to do | In the desktop app |
|---|---|
| **Create an archive** | Select files or folders and click **Add**. Choose a format and a new destination. Use Ctrl/Cmd or Shift to select several items. |
| **Find the smallest option** | Choose **Add → Compare formats** or click **Benchmark**. Compare size, creation time and test time on your selection. |
| **Get a quick recommendation** | Choose **Add → QuarkFold Auto → Analyze files**. Review the suggested format before saving. |
| **Inspect and restore** | Double-click an archive or drop it into the window. **Test** checks contents and available checksums. **Extract all** writes to a new folder. |

The progress window shows the active file, stage, item count and bytes processed. After reading the last byte, QuarkFold still needs to finish writing and check the sources. Use **Drives** to browse disks and mounted folders.

### Desktop changes in 0.4.0

- **Time left in phase** uses recent throughput. Scanning, matching, compression and verification can run at different speeds. The estimate resets when the phase changes and pauses if progress stalls. A second bar tracks the current file for serial transfers of 16 MiB or more. Streaming TAR readers count archive bytes read.
- **Compression ratio** shows the archive bytes written as a percentage of input processed. A final ratio of 16% means 84% saved. Buffered output can make the live number temporarily lower. Very small archives can exceed 100%.
- **Appearance** follows the system until you choose Light or Dark. Click the toolbar theme button to switch, or right-click it and choose **Follow system**. QuarkFold remembers existing preferences.
- **Max CPU** in Add or Compare formats requests all available CPU threads, up to 64, for the current session. The default requests up to eight. Pair with **Fast** for less compression work. The CLI equivalent is `quarkfold create backup.qfold photos --max-threads --preset fast`. Extra threads can cost memory and power. QFold uses up to 16 encoding workers (four for Small) and respects its memory target. Zstandard parallelizes large inputs. ZIP parallelizes eligible files, with one stream per large entry. Other writers cannot use the extra threads.

### Recommended creation settings

Choosing a format resets its preset and shows the encoder setting. Click **Reset** after an override to restore the recommendation. The CLI uses the same defaults for explicit outputs. Run `quarkfold formats` to inspect them or use `--preset fast|balanced|small` to override. **Compare formats** has its own preset and starts on Balanced for every tunable writer.

| Format | Initial setting | Tradeoff |
|---|---|---|
| QFold v6 | Balanced, adaptive matching | Reuses recent blocks and shared file sections. |
| ZIP | Balanced, Deflate 6 | Samples files from 64 KiB and stores them if the sample does not shrink. From 64 MiB, can use level 1 or 4 if eight probes together are within 1% of level 6. Final sizes can differ by more. |
| 7Z | Small size, solid LZMA2 6 | Files can share compression history. Choose Balanced for independent access. |
| TAR + Zstandard | Balanced, level 3 | Can use several threads for large inputs. |
| TAR + Gzip or Brotli | Balanced, Deflate 6 or Brotli quality 5 | Avoids the much slower high settings. |
| TAR + Bzip2 | Balanced, 600 kB blocks | Uses less block memory than the 900 kB setting. |
| TAR + XZ, LZMA or Lzip | Balanced, preset 5 | Smaller dictionary than preset 7. |
| TAR, TAR + LZ4 or Snappy | Fixed | Plain TAR groups files. LZ4 and Snappy favor speed. |

### Compare once, save your choice

QuarkFold creates and tests ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and indexed QFold v6. Green checks mark the smallest result and fastest times. The two save actions use the tested copies directly, so you avoid a second compression pass.

The development build shows **Create MiB/s** and **Test MiB/s** beside the elapsed times. Both use the original size. **Saved MiB/s** counts only the space saved per second of creation. For example, creating a 40 MiB archive from 100 MiB in two seconds processes 50 MiB/s and saves 30 MiB/s. **Copy results** includes all three rates.

- **Save the smallest** when space matters. The blue button shows the smallest archive’s extension.
- **Save ZIP** for wider compatibility. The button shows the extra space it costs and disappears if ZIP already wins.

Keep the inputs unchanged during the run. Allow temporary space for up to two archives. Closing the results discards the temporary copies.

Check **Include 7Z, XZ and Bzip2** to compare ten formats. QFold uses the current stable writer automatically. The extra trials can take considerably longer. Set a part size in the results to see how many pieces the smallest archive and ZIP would need. Save your choice, then use **File tools → Split / Join** with the same limit.

<details>
<summary>See the comparison dialog on synthetic project snapshots</summary>

This historical screenshot shows a previous version of the controls. The four ZIP files deliberately share most of one asset, which favors cross-file matching. The [new comparison](BENCHMARKS.md#project-versions) includes standalone XZ and 7-Zip settings outside this dialog.

![QuarkFold’s comparison dialog on synthetic snapshots](assets/compare-preview.png)

</details>

### Solid 7Z

Choose **Add → .7z → Small size**. Files can share an LZMA2 history, which helps when they have similar contents. A group contains up to 32 MiB or 256 entries, whichever comes first. Larger files stream alone. Reading a single file can require decoding earlier files in its group. **Balanced** and **Fast** compress files individually. All three presets support passwords.

### Split and join files

Select one file, click **File tools → Split / Join**, choose a maximum part size in MiB and save to a new folder. Send the numbered parts and `SHA256SUMS` together. To restore, click **File tools → Split / Join → Choose parts folder** and save under a new name. The app verifies each part and the full file before publishing the result.

```sh
quarkfold bench photos --extended --preset small
quarkfold create backup.7z photos --preset small
quarkfold split backup.7z parts --size-mib 100
quarkfold join parts restored.7z
quarkfold test restored.7z
```

The parts are contiguous slices of an existing file. Encrypted archives stay encrypted. The original archive name and sizes are visible. QuarkFold requires its own manifest for joining and supports up to 9,999 parts and 256 GiB by default. Checksums can identify transfer damage. They cannot replace missing data or authenticate the sender.

### Install on Windows

Setup adds a Start menu shortcut and optional File Explorer actions. Your default apps stay unchanged. Right-click one or more files and folders and choose **QuarkFold → Create archive**. For **Extract archive**, select one supported archive. On Windows 11, use **Show more options** or Shift + right-click. For selections too long for a Windows command line, select the items inside QuarkFold and use **Add**.

After installation, right-click an archive and choose **Open with → Choose another app → QuarkFold** to browse it. Choose **Always** if you want double-click to use QuarkFold for that extension. Windows matches the final suffix, so `.tar.gz` shares its menu with `.gz`. Standalone compressed streams are unsupported.

**Optional Windows 11 x64 preview** · The [Explorer MSIX](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Explorer-x64.msix) adds the same actions to the modern menu, sometimes under **App extensions**. It includes its own desktop executable and must be updated or removed separately. This unsigned package is for testing. Verify the download against the release checksums and only install it if you trust the source. From an administrator PowerShell window in the download directory, run `Add-AppxPackage -Path .\QuarkFold-Explorer-x64.msix -AllowUnsigned`. To remove the preview, run `Get-AppxPackage -Name La2o.QuarkFold.ExplorerPreview | Remove-AppxPackage`.

Run setup again to change the menu option. To uninstall, use **Settings → Apps → Installed apps**.

### Check for updates

QuarkFold checks GitHub once at startup without a popup. **Check for updates** in the bottom-right corner repeats the check. When a newer stable release exists, the button changes to **Update to v…**. Downloads start only when you click.

On Windows x64, run Setup once to upgrade from 0.5.0 or earlier. From 0.6.0 onward, the standard per-user installation downloads the next installer directly from GitHub and verifies its size, SHA-256 and [QuarkFold signature](packaging/windows/UPDATES.md). You can cancel the download. Setup waits for this window's jobs and dialogs to finish, updates the existing installation, preserves the classic menu preference and reopens the app. Close other QuarkFold windows and CLI jobs first.

Portable copies, Linux, macOS, the Windows 11 menu preview and releases without the required update metadata use the GitHub release page for manual updates.

The request includes the app version. Filenames and archive contents stay on your device. The CLI works offline.

## Command line

```sh
quarkfold create backup.zip photos notes.txt
quarkfold create backup.tar.zst photos --preset fast --threads 4
quarkfold list backup.zip
quarkfold test backup.zip
quarkfold extract backup.zip restored
quarkfold bench photos
quarkfold formats
```

### QuarkFold Auto

Auto samples up to 256 KiB and chooses one format for the selection. Give it a base name and it appends the chosen extension.

```sh
quarkfold create --auto backup photos notes.txt --preset balanced
```

<details>
<summary>How the three presets choose a format</summary>

Small selections use ZIP, which can store individual files unchanged. Fast and Balanced also fall back to ZIP when Zstandard saves at most 1% on the sample.

- **Fast** favors LZ4 when its sample is within five percentage points of Zstandard.
- **Balanced** tries Gzip and Brotli, choosing the smaller of the two if it saves at least 12% over Zstandard on the sample.
- **Small** compares Zstandard, Brotli, Gzip, Bzip2 and XZ and picks the smallest sample. It uses ZIP if none saves more than 1%.

Sampling skips archive headers and can miss unusual files. Choose an explicit extension if the recipient needs a particular format. Auto never selects `.qfold`.

</details>

## Password protection

Select a supported format, check **Protect with password**, choose a destination and enter the password twice. When an archive needs a password to open, test or extract, the app prompts for it.

| Format | Protection | Can someone see the filenames without the password? |
|---|---|---|
| `.zip` | AES-256 for file contents | **Yes.** File and folder names remain visible. |
| `.7z` | AES-256 for contents and the archive header | No |
| `.qfold` | [Binary age encryption](https://age-encryption.org/v1) with scrypt around the entire QFold stream | No |

Encrypted v6 requires **0.5.0 or later**. Encrypted v5 requires **0.2.1 or later**. You can browse and extract selected files after entering the password. The app prompts again for each operation.

```sh
quarkfold create private.qfold documents --password
quarkfold extract private.qfold selected --select documents/notes.txt --password
quarkfold create private.7z documents --password
quarkfold list private.7z --password
quarkfold test private.7z --password
quarkfold extract private.7z restored-private --password
```

`--password` opens a hidden interactive prompt. Keep the password out of command arguments. QuarkFold cannot recover a lost password. Password protection is unavailable with Auto, **Compare formats** and `bench`.

## Formats

QuarkFold 0.9.0 writes 13 formats. CAB files, software packages and comic archives can be opened, tested and extracted.

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v1 through v6 | Create v6, list, test and extract supported versions |
| .zip | Deflate or Store, chosen per file | Create, list, test, extract |
| .7z | LZMA2, optional solid groups | Create, list, test, extract |
| .tar.zst | Zstandard | Create, list, test, extract |
| .tar.lz4 | LZ4 | Create, list, test, extract |
| .tar.gz | Gzip | Create, list, test, extract |
| .tar.br | Brotli | Create, list, test, extract |
| .tar.bz2 | Bzip2 | Create, list, test, extract |
| .tar.xz | XZ | Create, list, test, extract |
| .tar.lzma | LZMA | Create, list, test, extract |
| .tar.lz | Lzip | Create, list, test, extract |
| .tar.sz | Framed Snappy | Create, list, test, extract |
| .tar | Uncompressed | Create, list, test, extract |
| .rar | A subset of RAR 4 and 5 via [rar-reader](https://crates.io/crates/rar-reader) | List, test, extract |
| .cab | Single-volume Microsoft Cabinet with ASCII or UTF-8 names, via [ms-cabinet](https://crates.io/crates/ms-cabinet) | List, test, extract |
| .jar, .war, .ear, .apk, .aab, .epub, .whl, .nupkg, .vsix, .xpi, .kmz, .cbz | ZIP contents | List, test, extract |
| .cbr, .cb7, .cbt | RAR, 7Z and TAR comics respectively | List, test, extract |

Detection uses the extension. TAR shortcuts include `.tgz`, `.txz`, `.tbz2`, `.tbz`, `.tzst`, `.tar.zstd`, `.tlz4` and `.tlz` (LZMA). Fast, Balanced and Small apply to QFold, ZIP, Zstandard, Gzip, Brotli, Bzip2, XZ, LZMA, Lzip and 7Z.

Package support covers the files inside each container, subject to its reader's limits. QuarkFold does not install apps, validate package signatures or unlock protected books.

## Zarr for scientific data

The [Python plugin](zarr/README.md) compresses Zarr chunks independently. Read one tile of a satellite image without unpacking the rest. It supports Zarr storage formats 2 and 3 through Zarr-Python 3. Each reader needs the plugin installed.

In a source build, [convert an existing local array](zarr/README.md#convert-an-existing-local-array) with `python -m quarkfold_zarr convert input.zarr output.zarr`. The converter checks the metadata and compares each restored chunk with its source before publishing a new store.

On one [8 MiB Sentinel-2B crop](zarr/SENTINEL.md) used in development, QFold Fast made the smallest lossless uint16 chunks. Zstd 1 was fastest to write and read. Blosc Zstd 3 with bitshuffle produced the smallest lossless output when we converted the same pixels to float32. The [raw results](zarr/results/) include memory measurements and a separate lossy BitRound experiment.

## QuarkFold archives

[Why QFold v5 can recover the original bytes](QFOLD-PROOF.md) explains the matching assumption, proves the block transforms are reversible and derives the exact archive size formula.

QuarkFold 0.9.0 defaults to [QFold v6 Balanced](QFOLD-V6.md). Keep a separate backup of important files. Choose **Add → .qfold** to use QFold. It compresses independent blocks in parallel. It can predict numbers in logs and CSV files, separate correlated binary fields before Zstandard compression or store bytes unchanged. Each block keeps the smallest representation tried.

| Archive version | Format history and current support | Reader |
|---|---|---|
| v1 | Early archives, including `.qf` files with a recognized header | 0.1.0 or later |
| v2 | Legacy mode without matching references | 0.1.0 or later |
| v3 | At least one whole-file reference, no partial references | 0.1.0 or later |
| v4 | At least one reference to a matching section | 0.2.0 |
| v5 | Read existing indexed archives | 0.2.0 or later |
| v6 | New archives, edited copies and **Compare formats** | 0.5.0 or later |

These reader versions apply to unencrypted archives. [Read the format specification and version history](QFOLD.md#format-history-and-compatibility).

### Indexed QFold

Choose **Add → .qfold**. The writer matches small duplicates as it reads them, checks larger files for shared sections and stores a compressed directory. This helps when several versions of a project share data. On unrelated files, the extra scan and index may cost more than they save.

Open a v5 or v6 archive, select entries and click **Extract selected**. Selecting a folder includes its descendants. Press Escape outside the search field to clear the selection and use **Extract all**. Listing checks the directory. Selected extraction checks the blocks it needs. Use **Test** for a full integrity check.

```sh
quarkfold create backup.qfold projects
quarkfold list backup.qfold
quarkfold extract backup.qfold restored --select projects/notes.txt --select projects/photos
quarkfold test backup.qfold
quarkfold bench projects --extended
```

### QFold matching options

**Adaptive** checks samples before scanning files for shared sections. This can miss isolated repeats. **Thorough** scans every eligible file for repeats. Use Thorough for edited backups when matching is more important than creation speed.

```sh
quarkfold create backup.qfold projects --thorough --memory-mib 128
quarkfold bench projects --thorough
quarkfold extract backup.qfold restored --memory-mib 128
```

**Worker memory** is a session setting in the creation dialog. The CLI accepts a QFold target of 64–65,536 MiB. It reduces worker counts and matching table sizes. Directory metadata, codec allocations and other buffers can raise total RAM above the target. Compare results can be sorted by size, creation time or test time. **Copy results** copies tab-separated measurements without paths.

[QFold v6](QFOLD-V6.md#indexed-hybrid) adds a rolling window for recent data and a **Small** preset that tries LZMA and PPMd. Small can take substantially longer to create and restore. The new reader also opens indexed `.q6lab` previews. [View earlier comparisons](benchmarks/hybrid/README.md).

### Recovery records

Select a healthy archive and choose **File tools → Recovery → Create recovery records**. Keep the separate `.qfr` file private and on a different device. To repair, choose **Repair a copy** and supply the damaged file, matching records and a new output path.

```sh
quarkfold recovery backup.qfold backup.qfold.qfr
quarkfold repair damaged.qfold backup.qfold.qfr repaired.qfold
quarkfold test repaired.qfold
```

Recovery can reconstruct one unknown 1 MiB chunk in each aligned 64 MiB region. The development build can also restore additional chunks in that region when their stored SHA-256 digests match all-zero content of the original length. Two unknown chunks in one region still exceed the parity limit. Large archives need about 1.57% extra storage. Records can reveal stored bytes, particularly in a short final region. They cannot authenticate an untrusted source. Keep independent backups.

### Find matching sections

QFold v6 automatically looks for identical files and shared sections. To scan all eligible files, select **Thorough** in the desktop app or use the CLI.

```sh
quarkfold create revisions.qfold project-one project-two --thorough
quarkfold test revisions.qfold
quarkfold extract revisions.qfold restored-revisions
```

Scripts that used `--v5`, `--indexed` or `--legacy` should remove those switches. Replace `--deduplicate` with ordinary creation and `--deep-deduplicate` with `--thorough`. The app rejects retired flags to avoid silently writing a different format than requested.

## Archive benchmarks

[Space saved per second](benchmarks/efficiency/RESULTS.md) compares 13 QuarkFold writers, 7-Zip and RAR on four public datasets. On this Windows PC, QFold v6 Balanced led the combined rate at **995.25 MiB saved/s**, followed by TAR + Zstd at **821.93**. The built-in 7z writer made the smallest combined archives, 53,144,285 bytes versus QFold’s 67,525,979. These runs used the 0.7.0 CLI. The two synthetic controls are reported separately. See the [test method](benchmarks/efficiency/README.md) for the formula and timing ranges.

[Four additional workloads on 0.8.0](benchmarks/workloads-080/RESULTS.md) show how the input changes the result. QFold led on space saved per second for SQLite source and 1,021 small files. TAR + Zstd led on NYC taxi Parquet. All 15 methods made the already-zipped source larger. The [manifest and methodology](benchmarks/workloads-080/README.md) keep these runs separate from the chart above.

[Browse results by workload](benchmarks/README.md) · [Reproduce the comparisons](BENCHMARKS.md#reproduce)

> [!NOTE]
> **In 0.7.0 benchmarks** QFold Small made smaller archives than solid 7z level 9 on five local collections. It extracted Silesia faster on the local PC, while 7-Zip won the other four and the hosted Silesia test. [Read the full comparison](benchmarks/full-070/README.md) · [See all timings and memory use](benchmarks/full-070/RESULTS.md)

[Published release trials](#published-030) · [Windows, Linux and macOS](benchmarks/3b886d9/RESULTS.md) · [V5 and v6 comparisons](benchmarks/hybrid/README.md)

### V6 roadmap and held-out tests

[Roadmap](ROADMAP.md) · [Restore speed and memory](benchmarks/v6-roadmap/TABLES.md) · [Method and raw data](benchmarks/v6-roadmap/README.md)

On four additional files, Small produced the smallest archives for the Python release notes and SQLite C source. 7-Zip won on the Python DLL, and RAR won on the pip wheel. The new 256 MiB reader reduced Small restore times on the four tuning corpora at the cost of higher peak memory. 7-Zip still extracted all four tuning corpora faster.

### QFold v6 Small and Balanced

[All measurements and memory usage](benchmarks/v6-tuning/TABLES.md) · [Method, settings and raw data](benchmarks/v6-tuning/README.md)

**Small** produced the smallest archive on all four public corpora in this comparison. It combines LZMA and PPMd with QFold's indexing and reversible transforms. It also took longer to extract than both alternatives on all four inputs. These tests used the updated [v6 hybrid build](QFOLD-V6.md#indexed-hybrid), solid 7-Zip 7z at level 9 and solid RAR at level 5.

| Original input | v6 Small bytes | 7-Zip bytes | RAR bytes |
|---|---:|---:|---:|
| Canterbury | ✅ 416,848 | 483,668 | 503,739 |
| Calgary | ✅ 758,125 | 853,151 | 924,612 |
| Large Corpus | ✅ 2,327,179 | 2,556,415 | 2,788,156 |
| Silesia | ✅ 46,085,463 | 48,688,206 | 53,119,113 |

**Balanced** took 14–18% less time and used 5–32% less peak memory to extract Silesia, enwik9 and two large Windows libraries than the earlier v6 build. Creation took 8.6% longer on Silesia. Smaller inputs had mixed results. The two presets target different needs. The 0.4.0 release creates v5 archives.

### Earlier QFold v6 Balanced compared with v5 and other formats

[Seven settings on two datasets](benchmarks/hybrid/FORMATS.md) · [V5 and v6 on larger files](benchmarks/hybrid/README.md) · [Memory, ranges and raw results](benchmarks/hybrid/TABLES.md)

**Silesia · 211,938,580 bytes.** V6 created the archive fastest. V5 restored it fastest. 7-Zip produced the smallest archive. On Canterbury, TAR + LZ4 created fastest and v6 extracted fastest.

✅ marks the smallest archive and fastest times among these seven settings. Each number is the median of three runs on Windows. All extracted bytes matched. The ZIP and TAR rows use QuarkFold 0.4.0 Balanced. This comparison used the earlier [v6 hybrid build](QFOLD-V6.md#indexed-hybrid).

| Method | Archive bytes | Create ms | Extract ms |
|---|---:|---:|---:|
| QFold v5 | 63,591,101 | 128.38 | ✅ 80.66 |
| QFold v6 | 62,961,387 | ✅ 108.62 | 85.94 |
| TAR + Zstandard | 66,217,133 | 140.94 | 202.49 |
| TAR + LZ4 | 101,809,576 | 337.32 | 139.64 |
| ZIP | 68,896,184 | 1,822.60 | 334.13 |
| 7-Zip 7z -mx5 | ✅ 49,597,377 | 15,331.01 | 804.36 |
| RAR -m3 | 54,211,743 | 2,178.24 | 392.90 |

### Development builds

[Full comparison](benchmarks/3b886d9/RESULTS.md) · [Paired measurements and v6 lab](benchmarks/3b886d9/PAIRED.md) · [All writers and raw CSVs](benchmarks/3b886d9/README.md)

On Silesia, the new v5 matcher reduced median creation time from **307 to 130 ms** on Windows at the same archive size. The same test on enwik9 went from **420 to 432 ms**. The five-pass comparison used the release and development binaries on identical inputs. Small timing differences can be noise.

[Program defaults and Max CPU](benchmarks/43321a8/README.md) · [All settings and measurements](benchmarks/43321a8/TABLES.md)

On Calgary, QuarkFold created a ZIP in 19.98 ms versus 98.01 ms with 7-Zip defaults, using 1,076,450 versus 1,029,221 bytes. For 7Z, QuarkFold made a slightly smaller archive (852,877 versus 855,772 bytes) but took 616.22 ms versus 278.64 ms. Compare each format on its own.

### Published 0.3.0

[All configurations and raw CSVs](benchmarks/v0.3.0/README.md) · [How to reproduce](BENCHMARKS.md#reproduce) · [Individual files](benchmarks/v0.3.0/README.md#individual-files) · [Synthetic tests](BENCHMARKS.md#project-versions)

**QuarkFold 0.3.0 on Windows x64.** Checks compare the three rows shown for each input. The table compares the two built-in Balanced writers with GNU tar piped to XZ Extreme. These are different speed and size choices. The full tables include faster XZ levels, standalone Zstandard, 7-Zip, RAR and other writers.

| Input | Setting | Archive bytes | Create (ms) | Extract (ms) |
|---|---|---:|---:|---:|
| [Calgary](benchmarks/v0.3.0/README.md#calgary) | QFold v5 | 1,045,720 | ✅ 14.21 | ✅ 11.58 |
|  | tar.zst | 1,052,632 | 17.42 | 13.24 |
|  | tar + XZ -9e | ✅ 851,820 | 647.08 | 25.93 |
| [Canterbury](benchmarks/v0.3.0/README.md#canterbury) | QFold v5 | 630,019 | ✅ 13.87 | ✅ 9.95 |
|  | tar.zst | 632,879 | 14.88 | 11.57 |
|  | tar + XZ -9e | ✅ 486,088 | 853.60 | 22.96 |
| [Large Corpus](benchmarks/v0.3.0/README.md#large-corpus) | QFold v5 | 3,111,675 | ✅ 31.10 | ✅ 12.53 |
|  | tar.zst | 3,221,116 | 33.66 | 16.89 |
|  | tar + XZ -9e | ✅ 2,555,756 | 2,946.62 | 60.27 |
| [Silesia](benchmarks/v0.3.0/README.md#silesia) | QFold v5 | 63,591,101 | 306.56 | ✅ 86.59 |
|  | tar.zst | 66,217,133 | ✅ 130.27 | 207.71 |
|  | tar + XZ -9e | ✅ 48,447,820 | 56,884.14 | 1,050.35 |
| [enwik9](benchmarks/v0.3.0/README.md#enwik9) | QFold v5 | 314,934,246 | ✅ 511.42 | ✅ 383.44 |
|  | tar.zst | 312,103,265 | 551.29 | 956.59 |
|  | tar + XZ -9e | ✅ 214,153,760 | 126,055.44 | 2,887.53 |

**Smallest archives.** Across [all tested settings](BENCHMARKS.md#smallest-archives), standalone 7-Zip at `-mx=9` made the smallest Canterbury archive (483,668 bytes). GNU tar with XZ Extreme made the smallest archives on the other four datasets. The settings tested vary by dataset.

**Built-in Balanced writers.** QFold v5 extracted faster than `.tar.zst` on all five inputs here. It made smaller archives on four, with enwik9 the exception. On Silesia, `.tar.zst` took 130 ms to create the archive versus 307 ms for QFold. On enwik9, `.tar.zst` creation varied from 474 to 990 ms, so the median alone can hide substantial variation.

![Silesia results for three settings each of QFold v5, built-in tar.zst, GNU tar with Zstandard and GNU tar with XZ](benchmarks/v0.3.0/silesia.svg)

[All Silesia results as text](benchmarks/v0.3.0/README.md#silesia) · [Settings, peak memory and verification](BENCHMARKS.md#how-we-measured)

Each result is the median of three runs on a Ryzen 7 9800X3D. Timings include process startup and disk I/O. We compared every extracted file with its source byte for byte. QFold uses Zstandard alongside its predictors, indexing and matching. Canterbury and Silesia informed tuning. Calgary was added after this release. Try your own files before choosing a format.

## Current limits

- Desktop builds support Windows, macOS and Linux. Mobile builds and editing existing archives are unavailable. Join split files before opening them.
- Use new destinations for creation and full extraction. QuarkFold stages output beside the destination. Links and device entries are unsupported. Names must be portable UTF-8.
- Default limits are one million entries and 256 GiB of uncompressed data. Some parser allocations and CPU time remain unbounded. Use trusted input while these checks undergo testing.
- The round-trip target is file bytes and empty directories. Ownership, permissions, alternate streams and timestamps can change. TAR and some codecs lack content checksums. Verify critical backups independently.

## Help improve QuarkFold

[Start with the contribution guide](CONTRIBUTING.md) for small tasks, build instructions and how to submit a pull request. You can also help without writing Rust.

- [Report a bug](https://github.com/La2o/QuarkFold/issues/new?template=bug.yml) with a small example or [request a format](https://github.com/La2o/QuarkFold/issues/new?template=feature.yml).
- [Share a benchmark](https://github.com/La2o/QuarkFold/issues/new?template=benchmark.yml) with your inputs, settings, timings and byte comparison.
- [Ask a question or discuss an idea](https://github.com/La2o/QuarkFold/discussions). Please [report security issues privately](https://github.com/La2o/QuarkFold/security/advisories/new).

## Licensing

QuarkFold is source-available. [Community terms](LICENSE.md) allow personal use, noncommercial research, testing, contributions and free noncommercial forks with credit. Business use, commercial distribution and hosted business services require [written permission](COMMERCIAL.md). Earlier releases keep their original terms.

The CAB reader uses ms-compress, including LGPL 2.1 components. See [CAB notices and licenses](CAB-NOTICES.txt) and [source and relinking instructions](RELINK.md).

Contributors keep their rights and get credit. Under the [contributor agreement](CLA.md), La2o may sell licenses containing their work and keep all licensing revenue. Contributions are unpaid. [Read how to contribute](CONTRIBUTING.md#before-your-first-pull-request).

## Development

Use stable Rust and a C compiler for the bundled Zstandard codec. Windows builds need Visual Studio's C++ build tools and the Windows SDK. The [CI workflow](.github/workflows/ci.yml) lists Linux build dependencies.

```sh
cargo build --release --workspace --locked
cargo run --release -p quarkfold-desktop
cargo run --release -p quarkfold -- formats
```

Binaries land in `target/release`. To build the Windows x64 installer, run `./packaging/windows/build.ps1` in PowerShell. It uses an existing NSIS compiler or downloads and checks a portable copy.

Development installers are unsigned by default. For a signed Windows build, pass the thumbprint of a trusted code-signing certificate from the current user's Personal store to [the packager](packaging/windows/build.ps1).

```powershell
./packaging/windows/build.ps1 -SigningThumbprint $thumbprint
```

This option uses [Windows SDK SignTool](https://learn.microsoft.com/en-us/windows/desktop/seccrypto/signtool) with SHA-256 and a timestamp service. It signs and checks both executables, the Explorer DLL and the final setup EXE. A signing or verification error stops the build. The separate Explorer preview MSIX retains its existing identity and packaging path. The [Windows updater](packaging/windows/UPDATES.md) uses its own detached release signature.

<details>
<summary>Workspace, performance notes and test commands</summary>

The [engine](crates/engine) handles codecs and file operations for the [CLI](crates/cli) and the [egui desktop app](crates/app). ZIP workers process up to 64 MiB of source files per batch. Files over 16 MiB stream sequentially. This limit excludes codec workspaces and output buffers. Streaming Zstandard can use multiple workers at 8 MiB or larger.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```

</details>
