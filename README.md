# <img src="assets/quarkfold.png" width="48" alt=""> QuarkFold

QuarkFold is a desktop archiver and command-line tool for Windows, macOS and Linux. No external archiver is required.

## Install on Windows

Open the [latest successful main build](https://github.com/La2o/QuarkFold/actions/workflows/ci.yml?query=branch%3Amain+is%3Asuccess), download **QuarkFold-Windows-x64-Setup**, unzip it and run the setup executable. GitHub may require sign-in for build artifacts. This early build is unsigned. Setup installs the desktop app and CLI under your account, adds a Start menu shortcut and leaves your default apps unchanged.

The optional File Explorer actions work on one selection at a time. On Windows 11, look under **Show more options**.

- Right-click a file or folder and choose **Create archive with QuarkFold…** to select a format, compare sizes or choose a destination.
- Right-click a supported archive and choose **Extract archive with QuarkFold…** to view its contents or select a new output folder. Open legacy .qf files from inside the app.

Creation shows the current item, folder, format, stage and byte count. ZIP can process several items in parallel. After all input bytes have been read, the writer still has to finish compression and check the source files.

Run setup again to change the menu option. Uninstall from Windows Settings → Apps → Installed apps. To build the installer locally on Windows x64, run `./packaging/windows/build.ps1` in PowerShell. It uses an existing NSIS compiler or downloads and checks a portable copy.

## Compare once, save your choice

Select files and click **Add → Compare formats**. QuarkFold creates and tests seven archives using your files. Green checks identify the smallest archive and the fastest creation and test times.

- **Save the smallest** to keep the most space. The app warns you when the recipient needs QuarkFold for an experimental `.qfold` archive.
- **Save ZIP** for easier sharing. The button shows how much extra space ZIP takes. If ZIP is already smallest, you get one button.

Both choices save the copy from the comparison without recompressing. Keep the inputs unchanged during the run. The comparison needs temporary space for up to two archives. Closing the results discards them. For a quick recommendation from a sample, use [Auto](#quarkfold-auto).

[Build and run](#try-it) · [Full benchmark results](BENCHMARKS.md) · [Current limits](#current-limits)

## Archive benchmarks

### QuarkFold vs Zstandard

Each row covers one folder. We compared `.qfold` and `.tar.zst` using the same app and Balanced preset. QFold uses Zstandard internally alongside its own predictors. A green badge marks a win. Time gaps under 1 ms are labeled **Close**.

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,768 | 66,217,133 | ![Best](assets/best.svg) QFold by 4.0% | 138.43 | 155.68 | ![Best](assets/best.svg) QFold by 11.1% |
| Canterbury | 629,760 | 632,879 | ![Best](assets/best.svg) QFold by 0.5% | 14.81 | 16.86 | ![Best](assets/best.svg) QFold by 12.2% |
| Rust source | 35,254 | 38,006 | ![Best](assets/best.svg) QFold by 7.2% | 10.93 | 10.47 | Close |
| Extra checks | 67,799,186 | 67,805,631 | ![Best](assets/best.svg) QFold by <0.1% | 44.96 | 54.92 | ![Best](assets/best.svg) QFold by 18.1% |

On individual files, QFold made smaller archives in 44 of 45 cases. All 49 QFold outputs matched the previous build byte for byte. Small files still favor Zstandard for speed. With process startup removed, QFold was faster on 10 of 28 Canterbury and Rust files.

[Individual files](BENCHMARKS.md#individual-files) · [Small-file timings](BENCHMARKS.md#small-files-without-process-startup) · [How to reproduce](BENCHMARKS.md#public-data)

### All formats on Silesia

Six tools compressed the same 211.94 MB folder. Among compressed formats, `.qfold` finished first for creation and extraction. QuarkFold's 7Z writer saved another 14.38 MB but took almost 49 seconds to create the archive. On [Canterbury](BENCHMARKS.md#canterbury-results), standalone 7-Zip produced the smallest file.

| Format | App | Archive (MB) | Space saved | Create (ms) | Extract (ms) |
|---|---|---:|---:|---:|---:|
| QuarkFold v2 | QuarkFold | 63.59 | 70.0% | ![Best](assets/best.svg) 109.3 | ![Best](assets/best.svg) 81.5 |
| Zstandard | QuarkFold | 66.22 | 68.8% | 123.3 | 221.4 |
| Snappy | QuarkFold | 103.11 | 51.3% | 306.2 | 184.6 |
| LZ4 | QuarkFold | 101.81 | 52.0% | 336.0 | 141.2 |
| Zstandard | bsdtar | 66.50 | 68.6% | 647.2 | 219.2 |
| ZIP | QuarkFold | 68.90 | 67.5% | 1,806.3 | 374.9 |
| ZIP | HatchZip | 68.90 | 67.5% | 1,935.1 | 148.5 |
| Gzip | QuarkFold | 68.92 | 67.5% | 2,077.0 | 419.6 |
| RAR | WinRAR | 54.21 | 74.4% | 2,217.5 | 386.5 |
| Brotli | QuarkFold | 69.43 | 67.2% | 3,659.3 | 423.7 |
| ZIP | 7-Zip | 65.64 | 69.0% | 3,894.3 | 640.0 |
| ZIP | bsdtar | 68.20 | 67.8% | 4,292.3 | 282.4 |
| ZIP | Python zipfile | 68.22 | 67.8% | 5,545.5 | 603.3 |
| Bzip2 | QuarkFold | 55.38 | 73.9% | 7,993.8 | 3,434.5 |
| 7Z | 7-Zip | 49.60 | 76.6% | 14,545.7 | 728.2 |
| XZ | QuarkFold | 49.96 | 76.4% | 41,478.5 | 1,774.4 |
| 7Z | QuarkFold | ![Best](assets/best.svg) 49.21 | 76.8% | 48,906.3 | 1,478.8 |
| TAR (no compression) | QuarkFold | 211.95 | None | 86.4 | 90.8 |

Lower sizes and times are better. Space saved measures the reduction from the input size. Uncompressed TAR is a reference and earns no badges. The RAR row uses WinRAR's console tool. QuarkFold reads RAR.

These are local Windows x64 measurements on a Ryzen 7 9800X3D. The first table uses nine runs after a warm-up, the second uses three runs. Both include startup and disk I/O. Some development work overlapped the Silesia comparison. Results depend on the files, hardware and settings.

[Full results with test times, versions and raw data](BENCHMARKS.md#all-writable-formats)

## Try it

Run `quarkfold-desktop` and select files or folders, then choose **Add**. Use Ctrl/Cmd or Shift for multiple selections. Dropping files into the window also opens the creation dialog. Choose the format and destination. Existing destinations won't be replaced.

Use **Dark mode** or **Light mode** in the toolbar to switch themes. QuarkFold remembers the setting. Under **Drives**, click a drive letter to browse its root. Refresh updates the drive list. On macOS and Linux, this section shows the file system root and folders in common mount locations.

Double-click an archive to browse its entries. **Test** reads the contents, checks declared sizes and verifies checksums where supported. **Extract all** asks for a new directory name. The up arrow returns to the file browser. **Benchmark** opens the same comparison as **Add → Compare formats**. Compression and decompression run on a worker thread.

```sh
cargo build --release --workspace --locked
cargo run --release -p quarkfold-desktop
cargo run --release -p quarkfold -- formats
```

Use stable Rust with a C compiler for the bundled Zstandard codec. Windows builds use Visual Studio's C++ build tools and Windows SDK. See the [CI workflow](.github/workflows/ci.yml) for Linux dependencies. Binaries are in `target/release`.

```sh
quarkfold create backup.zip photos notes.txt
quarkfold create backup.tar.zst photos --preset fast --threads 4
quarkfold list backup.zip
quarkfold test backup.zip
quarkfold extract backup.zip restored
quarkfold bench photos
```

## QuarkFold Auto

Choose **Add → Archive format → QuarkFold Auto → Analyze files** to preview a recommendation. You can switch to a manual format before saving. On the command line, give Auto a base name. It prints the decision and appends the chosen extension.

```sh
quarkfold create --auto backup photos notes.txt --preset balanced
```

Auto samples up to 256 KiB across the inputs and chooses one format for the whole archive. It uses ZIP for small selections and data that barely compresses with Zstandard. ZIP can store individual files unchanged.

- **Fast** favors LZ4 when its sample is within five percentage points of Zstandard.
- **Balanced** chooses Brotli when its sample is at least 12% smaller than Zstandard's.
- **Small** compares Zstandard, Brotli, Gzip, Bzip2 and XZ and picks the smallest sample.

Sampling skips archive headers and may miss unusual files. Use an explicit extension when the receiving system requires a particular format.

## Experimental QuarkFold archives

Choose **.qfold** in the format menu to try QuarkFold's experimental compression. The encoder processes independent blocks in parallel. It samples each block to look for predictable numeric rows, correlated 16-bit samples or fixed-width binary records. For logs and CSV files, it can store repeated text once and predict numbers from earlier rows or the field to the left. For binary data, it can separate differences or record fields into byte streams before Zstandard compression. Each block keeps the smallest representation tried, including plain Zstandard and the original bytes.

```sh
quarkfold create readings.qfold sensors.csv
quarkfold test readings.qfold
quarkfold extract readings.qfold restored
```

The default writer uses v2. This build reads v1, v2 and v3 archives, including early .qf files with a recognized signature. Auto never selects this experimental format. Keep your original files. See the [format specification](QFOLD.md) and [benchmark results](BENCHMARKS.md).

### Store duplicate files once

For folders containing repeated assets, select **Add → .qfold → Store duplicate files once**. The writer checks files of at least 64 KiB that share a size, then uses SHA-256 to identify copies regardless of filename. The extra reads can cost time on slower storage. Each copy extracts as an independent file. Editing one leaves the others unchanged.

```sh
quarkfold create projects.qfold folder-one folder-two --deduplicate
quarkfold test projects.qfold
```

The writer uses v3 only when it stores a reference. A recipient needs a v3-capable build for those archives. Leave the box unchecked for v2 compatibility. **Compare formats** and the published comparison tables use standard v2. Deduplication does not re-encode video or modify original files.

## Formats

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v2 / v3 (experimental) | Create, list, test, extract |
| .zip | Deflate or Store, chosen per file | Create, list, test, extract |
| .7z | LZMA2 | Create, list, test, extract |
| .tar.zst | Zstandard | Create, list, test, extract |
| .tar.lz4 | LZ4 | Create, list, test, extract |
| .tar.gz | Gzip | Create, list, test, extract |
| .tar.br | Brotli | Create, list, test, extract |
| .tar.bz2 | Bzip2 | Create, list, test, extract |
| .tar.xz | XZ | Create, list, test, extract |
| .tar.sz | Framed Snappy | Create, list, test, extract |
| .tar | Uncompressed | Create, list, test, extract |
| .rar | A subset of RAR 4 and 5 via [rar-reader](https://crates.io/crates/rar-reader) | List, test, extract |

Detection uses the extension. Gzip, XZ and Bzip2 wrapped TARs also accept .tgz, .txz and .tbz2. Fast, balanced and small settings apply to QuarkFold, ZIP, Zstandard, Gzip, Brotli, Bzip2 and XZ. ZIP workers process up to 64 MiB of source files in a batch. Files over 16 MiB stream sequentially. That cap excludes codec workspaces and output buffers. Streaming Zstandard can use multiple workers at 8 MiB or larger. See [measurements](BENCHMARKS.md).

## Current limits

- Early prototype. CI builds and tests on Windows, macOS and Linux. No mobile builds yet.
- New archives and full extraction only. Passwords, split volumes, editing an existing archive, links and device entries are unsupported. Names must be UTF-8 and portable across common desktop file systems.
- Files and directories are staged beside the requested output. The default limits are one million entries and 256 GiB of uncompressed data. They don't cap all parser allocations or CPU time. Use trusted input while the parsers and resource limits undergo further testing.
- File bytes and empty directories are the round-trip target. Ownership, permissions, alternate streams and all timestamps are not guaranteed. TAR and some codecs lack content checksums. Verify critical backups independently.
- Windows binaries are unsigned. Signing, licensing decisions and third-party notices are outstanding.

## Development

The Cargo workspace contains `crates/engine`, `crates/cli` and `crates/app`. The app uses egui/eframe with native file dialogs. Keep codecs and file handling in the engine so every interface shares the same checks.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```
