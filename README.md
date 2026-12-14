<p align="center">
  <img src="assets/quarkfold.png" width="100" height="100" alt="">
</p>
<h1 align="center">QuarkFold</h1>
<p align="center">
  <strong>Compare archives on your own files. Save the smallest or share a ZIP.</strong><br>
  A desktop archiver and command-line tool for Windows, macOS and Linux, built in Rust.
</p>
<p align="center">
  <a href="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml"><img src="https://github.com/La2o/QuarkFold/actions/workflows/ci.yml/badge.svg?branch=main" alt="Desktop and CLI build status"></a>
  <a href="https://github.com/La2o/QuarkFold/releases/latest"><img src="https://img.shields.io/github/v/release/La2o/QuarkFold?color=2367cf&amp;label=release" alt="Latest release"></a>
  <a href="#downloads"><img src="https://img.shields.io/github/downloads/La2o/QuarkFold/total?color=087e77&amp;label=downloads" alt="Release downloads"></a>
</p>
<p align="center">
  <a href="https://quarkfold.la2o.chatgpt.site/?via=github#downloads"><strong>Download</strong></a> &nbsp;·&nbsp;
  <a href="#downloads">Direct links</a> &nbsp;·&nbsp;
  <a href="#try-it">Quick start</a> &nbsp;·&nbsp;
  <a href="#password-protection">Passwords</a> &nbsp;·&nbsp;
  <a href="#formats">Formats</a> &nbsp;·&nbsp;
  <a href="#archive-benchmarks">Benchmarks</a> &nbsp;·&nbsp;
  <a href="#development">Build</a>
</p>
<p align="center">
  <img src="assets/compare-preview.png" width="920" alt="QuarkFold desktop comparing archive sizes and times, with choices to save the smallest result or a ZIP"><br>
  <sub>QuarkFold 0.1.1 preview · Brotli made the smallest archive here. Choosing ZIP adds 172.3 KiB.</sub>
</p>

## Downloads

| Platform | [Release 0.1.0](https://github.com/La2o/QuarkFold/releases/tag/v0.1.0) | Getting started |
|---|---|---|
| **Windows** · x64 | [Installer](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/QuarkFold-Windows-x64-Setup.exe) · [Portable ZIP](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/QuarkFold-Windows-x64.zip) | Install for your account or unpack the ZIP and run `quarkfold-desktop.exe`. |
| **macOS** · Apple silicon | [Download for arm64](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/QuarkFold-macOS-arm64.tar.gz) | Extract and run `./quarkfold-desktop`. This build ships as an executable. |
| **Linux** · x64 | [Download for x64](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/QuarkFold-Linux-x64.tar.gz) | Extract and run `./quarkfold-desktop`. |

Every package includes the [CLI](#command-line). No external archiver is required. These early builds are unsigned. Use trusted archives and keep your original files.

[SHA-256 checksums](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/SHA256SUMS.txt) · [Third-party notices](https://github.com/La2o/QuarkFold/releases/download/v0.1.0/THIRD-PARTY-NOTICES.txt) · [All releases](https://github.com/La2o/QuarkFold/releases)

> [!NOTE]
> **0.1.1 preview** adds [solid 7Z](#solid-7z), [Split / Join](#split-and-join-files), a ten-format comparison, [password protection](#password-protection), [matching sections](#find-matching-sections), an updated interface and a quiet [update check](#check-for-updates). For these features, [build from source](#development) or open a [successful main build](https://github.com/La2o/QuarkFold/actions/workflows/ci.yml?query=branch%3Amain+is%3Asuccess) and download the artifact for your platform. GitHub may require sign-in.

## Try it

| What you want to do | In the desktop app |
|---|---|
| **Create an archive** | Select files or folders and click **Add**. Choose a format and a new destination. Use Ctrl/Cmd or Shift to select several items. |
| **Find the smallest option** | Choose **Add → Compare formats** or click **Benchmark**. Compare size, creation time and test time on your selection. |
| **Get a quick recommendation** | Choose **Add → QuarkFold Auto → Analyze files**. Review the suggested format before saving. |
| **Inspect and restore** | Double-click an archive or drop it into the window. **Test** checks contents and available checksums. **Extract all** writes to a new folder. |

The progress window shows the active file, stage, item count and bytes processed. After reading the last byte, QuarkFold still needs to finish writing and check the sources. Use **Drives** to browse disks and mounted folders. **Dark mode** and **Light mode** switch themes and save your preference.

### Compare once, save your choice

QuarkFold creates and tests ZIP, Zstandard, LZ4, Gzip, Brotli, Snappy and QFold v2. Green checks mark the smallest result and fastest times. The two save actions use the tested copies directly, so you avoid a second compression pass.

- **Save the smallest** when space matters. The blue button shows the winning extension, such as `.tar.br` above.
- **Save ZIP** for wider compatibility. The button shows the extra space it costs and disappears if ZIP already wins.

Keep the inputs unchanged during the run. Allow temporary space for up to two archives. Closing the results discards the temporary copies.

In **0.1.1 preview**, check **Include 7Z, XZ and Bzip2** to compare ten formats. This can take considerably longer. Set a part size in the results to see how many pieces the smallest archive and ZIP would need. Save your choice, then use **Split / Join** with the same limit.

### Solid 7Z

Choose **Add → .7z → Small size** in the preview. Files can share an LZMA2 history, which helps when they have similar contents. A group contains up to 32 MiB or 256 entries, whichever comes first. Larger files stream alone. Reading a single file can require decoding earlier files in its group. **Balanced** and **Fast** compress files individually. All three presets support passwords.

### Split and join files

In the preview, select one file, click **Split / Join**, choose a maximum part size in MiB and save to a new folder. Send the numbered parts and `SHA256SUMS` together. To restore, click **Split / Join → Choose parts folder** and save under a new name. The app verifies each part and the full file before publishing the result.

```sh
quarkfold bench photos --extended --preset small
quarkfold create backup.7z photos --preset small
quarkfold split backup.7z parts --size-mib 100
quarkfold join parts restored.7z
quarkfold test restored.7z
```

The parts are contiguous slices of an existing file. Encrypted archives stay encrypted. The original archive name and sizes are visible. QuarkFold requires its own manifest for joining and supports up to 9,999 parts and 256 GiB by default. Checksums can identify transfer damage. They cannot replace missing data or authenticate the sender.

### Install on Windows

Setup adds a Start menu shortcut and optional File Explorer actions. Your default apps stay unchanged. Right-click one file or folder, then choose **Create archive with QuarkFold…** or **Extract archive with QuarkFold…**. On Windows 11, look under **Show more options**.

Run setup again to change the menu option. To uninstall, use **Settings → Apps → Installed apps**.

### Check for updates

The 0.1.1 desktop preview checks GitHub once at startup. When a newer stable release exists, **Update to v…** appears in the status bar. The link opens the release page. Downloads and installation are manual. Click **Check for updates** to check again.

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

Small selections and data that barely compresses with Zstandard use ZIP, which can store individual files unchanged. For other inputs, Auto uses these rules.

- **Fast** favors LZ4 when its sample is within five percentage points of Zstandard.
- **Balanced** chooses Brotli when its sample is at least 12% smaller than Zstandard's.
- **Small** compares Zstandard, Brotli, Gzip, Bzip2 and XZ and picks the smallest sample.

Sampling skips archive headers and can miss unusual files. Choose an explicit extension if the recipient needs a particular format. Auto never selects experimental `.qfold`.

</details>

## Password protection

In the **0.1.1 preview**, select a supported format, check **Protect with password**, choose a destination and enter the password twice. When an archive needs a password to open, test or extract, the app prompts for it.

| Format | Protection | Can someone see the filenames without the password? |
|---|---|---|
| `.zip` | AES-256 for file contents | **Yes.** File and folder names remain visible. |
| `.7z` | AES-256 for contents and the archive header | No |
| `.qfold` | [Binary age encryption](https://age-encryption.org/v1) with scrypt around the entire QFold stream | No |

Encrypted `.qfold` archives require the **0.1.1 preview**, including those that use whole-file or partial references. Encryption keeps the inner v2, v3 or v4 format intact.

```sh
quarkfold create private.7z documents --password
quarkfold list private.7z --password
quarkfold test private.7z --password
quarkfold extract private.7z restored-private --password
```

`--password` opens a hidden interactive prompt. Keep the password out of command arguments. QuarkFold cannot recover a lost password. Password protection is unavailable with Auto, **Compare formats** and `bench`.

## Formats

QuarkFold writes 11 formats and can also read a subset of RAR 4 and 5 archives.

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v2 / v3 / v4 (experimental) | Create, list, test, extract |
| .zip | Deflate or Store, chosen per file | Create, list, test, extract |
| .7z | LZMA2, optional solid groups in preview | Create, list, test, extract |
| .tar.zst | Zstandard | Create, list, test, extract |
| .tar.lz4 | LZ4 | Create, list, test, extract |
| .tar.gz | Gzip | Create, list, test, extract |
| .tar.br | Brotli | Create, list, test, extract |
| .tar.bz2 | Bzip2 | Create, list, test, extract |
| .tar.xz | XZ | Create, list, test, extract |
| .tar.sz | Framed Snappy | Create, list, test, extract |
| .tar | Uncompressed | Create, list, test, extract |
| .rar | A subset of RAR 4 and 5 via [rar-reader](https://crates.io/crates/rar-reader) | List, test, extract |

Detection uses the extension. TAR archives also accept `.tgz`, `.txz` and `.tbz2`. Fast, Balanced and Small apply to QFold, ZIP, Zstandard, Gzip, Brotli, Bzip2, XZ and, in the preview, 7Z.

## Experimental QuarkFold archives

Choose **Add → .qfold** to try QFold. It compresses independent blocks in parallel. It can predict numbers in logs and CSV files, separate correlated binary fields before Zstandard compression or store bytes unchanged. Each block keeps the smallest representation tried.

| Archive version | When QuarkFold uses it | Reader |
|---|---|---|
| v1 | Early archives, including `.qf` files with a recognized header | 0.1.0 or preview |
| v2 | Default for new archives and **Compare formats** | 0.1.0 or preview |
| v3 | At least one whole-file reference, no partial references | 0.1.0 or preview |
| v4 | At least one reference to a matching section | 0.1.1 preview |

These reader versions apply to unencrypted archives. [Read the format specification and version history](QFOLD.md#format-history-and-compatibility).

### Store duplicate files once

Use this option for folders with identical assets. QFold checks same-size files of at least 64 KiB and uses SHA-256 to identify duplicates, even if the names differ. Each copy extracts as an independent file. Without a match, the archive stays at v2.

```sh
quarkfold create projects.qfold project-one project-two --deduplicate
```

### Find matching sections

In the **0.1.1 preview**, enable **Store duplicate files once → Find matching sections** for edited versions of large files. QFold can reuse bytes even when insertions have shifted them. The extra scan costs time and memory. If no partial matches are used, the writer falls back to v3 or v2.

```sh
quarkfold create revisions.qfold project-one project-two --deep-deduplicate
quarkfold test revisions.qfold
quarkfold extract revisions.qfold restored-revisions
```

## Archive benchmarks

[Full results](BENCHMARKS.md) · [Individual files](BENCHMARKS.md#individual-files) · [Small-file timings](BENCHMARKS.md#small-files-without-process-startup) · [Raw data](benchmarks/v0.1.1) · [Reproduce](BENCHMARKS.md#public-data)

### QuarkFold vs Zstandard

The development build made smaller archives than `.tar.zst` on **44 of 45 individual files** and tied on one. With process startup excluded, QFold had the lower median creation time on **14 of 28** small-file tests.

Each row below covers a whole folder. Both writers used Balanced. A green badge marks the lower value. **Close** means the times differed by less than 1 ms.

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,462 | 66,217,133 | ![Best](assets/best.svg) QFold by 4.0% | 105.94 | 113.85 | ![Best](assets/best.svg) QFold by 6.9% |
| Canterbury | 629,736 | 632,879 | ![Best](assets/best.svg) QFold by 0.5% | 13.91 | 16.22 | ![Best](assets/best.svg) QFold by 14.2% |
| Rust source | 35,251 | 38,006 | ![Best](assets/best.svg) QFold by 7.2% | 10.07 | 9.43 | Close |
| Extra checks | 67,799,174 | 67,805,631 | ![Best](assets/best.svg) QFold by <0.1% | 38.80 | 46.88 | ![Best](assets/best.svg) QFold by 17.2% |

These are nine-run median creation times after a warm-up on Windows x64 with a Ryzen 7 9800X3D. They include process startup and file I/O. QFold uses Zstandard alongside its own predictors and stored blocks.

### Repeated and edited files

| Input | QFold default | Store duplicates once | Find matching sections | Zstandard |
|---|---:|---:|---:|---:|
| Eight shifted snapshots | 8.00 MB | 8.00 MB | ![Best](assets/best.svg) 1.61 MB | 3.22 MB |
| Four identical ZIPs | 12.59 MB | ![Best](assets/best.svg) 3.15 MB | ![Best](assets/best.svg) 3.15 MB | 12.59 MB |

These synthetic inputs favor reuse. Finding matching sections took an extra 4.85 ms on the snapshots. On the public Large Corpus the extra scan took 10.38 ms and saved nothing. [See all five workloads and timings](BENCHMARKS.md#extended-benchmark).

### All formats on Silesia

Six tools compressed the same 211.94 MB folder. Among compressed formats, `.qfold` finished first for creation, testing and extraction. QuarkFold's 7Z writer saved another 14.38 MB and took 46.77 seconds to create the archive. On [Canterbury](BENCHMARKS.md#canterbury-results), standalone 7-Zip produced the smallest file.

| Format | App | Archive (MB) | Space saved | Create (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|
| QuarkFold v2 | QuarkFold | 63.59 | 70.0% | ![Best](assets/best.svg) 109.3 | ![Best](assets/best.svg) 77.4 |
| Zstandard | QuarkFold | 66.22 | 68.8% | 127.4 | 225.6 |
| Snappy | QuarkFold | 103.11 | 51.3% | 320.6 | 183.4 |
| LZ4 | QuarkFold | 101.81 | 52.0% | 333.7 | 138.3 |
| Zstandard | bsdtar | 66.50 | 68.6% | 651.3 | 217.3 |
| ZIP | QuarkFold | 68.90 | 67.5% | 1,823.4 | 378.0 |
| ZIP | HatchZip | 68.90 | 67.5% | 1,955.3 | 154.3 |
| Gzip | QuarkFold | 68.92 | 67.5% | 1,998.4 | 410.9 |
| RAR | WinRAR | 54.21 | 74.4% | 2,137.8 | 383.0 |
| Brotli | QuarkFold | 69.43 | 67.2% | 3,668.3 | 415.5 |
| ZIP | 7-Zip | 65.64 | 69.0% | 3,781.1 | 631.6 |
| ZIP | bsdtar | 68.20 | 67.8% | 4,307.0 | 281.1 |
| ZIP | Python zipfile | 68.22 | 67.8% | 5,501.4 | 618.5 |
| Bzip2 | QuarkFold | 55.38 | 73.9% | 7,982.2 | 3,034.5 |
| 7Z | 7-Zip | 49.60 | 76.6% | 13,583.8 | 716.9 |
| XZ | QuarkFold | 49.96 | 76.4% | 36,652.8 | 1,744.8 |
| 7Z | QuarkFold | ![Best](assets/best.svg) 49.21 | 76.8% | 46,774.3 | 1,454.2 |
| TAR (no compression) | QuarkFold | 211.95 | None | 86.2 | 84.6 |

Lower sizes and times are better. Space saved is the reduction from the input size. Uncompressed TAR is the reference. The RAR row uses WinRAR's console tool. These three-run measurements overlapped some development work. Results vary with inputs, settings and hardware.

[See test times, versions and all six tools on both corpora](BENCHMARKS.md#all-writable-formats).

## Current limits

- Desktop builds support Windows, macOS and Linux. Mobile builds and editing existing archives are unavailable. Join split files before opening them.
- Use new destinations for creation and full extraction. QuarkFold stages output beside the destination. Links and device entries are unsupported. Names must be portable UTF-8.
- Default limits are one million entries and 256 GiB of uncompressed data. Some parser allocations and CPU time remain unbounded. Use trusted input while these checks undergo testing.
- The round-trip target is file bytes and empty directories. Ownership, permissions, alternate streams and timestamps can change. TAR and some codecs lack content checksums. Verify critical backups independently.

## Development

Use stable Rust and a C compiler for the bundled Zstandard codec. Windows builds need Visual Studio's C++ build tools and the Windows SDK. The [CI workflow](.github/workflows/ci.yml) lists Linux build dependencies.

```sh
cargo build --release --workspace --locked
cargo run --release -p quarkfold-desktop
cargo run --release -p quarkfold -- formats
```

Binaries land in `target/release`. To build the Windows x64 installer, run `./packaging/windows/build.ps1` in PowerShell. It uses an existing NSIS compiler or downloads and checks a portable copy.

<details>
<summary>Workspace, performance notes and test commands</summary>

The [engine](crates/engine) handles codecs and file operations for the [CLI](crates/cli) and the [egui desktop app](crates/app). ZIP workers process up to 64 MiB of source files per batch. Files over 16 MiB stream sequentially. This limit excludes codec workspaces and output buffers. Streaming Zstandard can use multiple workers at 8 MiB or larger.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```

</details>
