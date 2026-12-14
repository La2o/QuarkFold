# <img src="assets/quarkfold.png" width="48" alt=""> QuarkFold

QuarkFold is a desktop archiver and command-line tool for Windows, macOS and Linux. No external archiver is required.

[Windows installer](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64-Setup.exe) · [Portable Windows ZIP](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Windows-x64.zip) · [Linux x64](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Linux-x64.tar.gz) · [macOS Apple silicon](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-macOS-arm64.tar.gz) · [Release notes and checksums](https://github.com/La2o/QuarkFold/releases/latest)

**Release 0.1.0** supports archive versions through v3. The [0.1.1 development build](https://github.com/La2o/QuarkFold/actions/workflows/ci.yml) adds [matching sections](#find-matching-sections), an updated layout and a background update checker.

## Install on Windows

Run the x64 installer from the latest release. These early builds are unsigned. Setup installs the desktop app and CLI under your account, adds a Start menu shortcut and leaves your default apps unchanged.

The optional File Explorer actions work on one selection at a time. On Windows 11, look under **Show more options**.

- Right-click a file or folder and choose **Create archive with QuarkFold…** to select a format, compare sizes or choose a destination.
- Right-click a supported archive and choose **Extract archive with QuarkFold…** to view its contents or select a new output folder. Open legacy .qf files from inside the app.

Creation shows the current item, folder, format, stage and byte count. ZIP can process several items in parallel. After all input bytes have been read, the writer still has to finish compression and check the source files.

Run setup again to change the menu option. Uninstall from Windows Settings → Apps → Installed apps. To build the installer locally on Windows x64, run `./packaging/windows/build.ps1` in PowerShell. It uses an existing NSIS compiler or downloads and checks a portable copy.

### Check for updates

The desktop preview checks GitHub for the latest stable release once at startup. If a newer version is available, **Check for updates** in the bottom-right corner changes to **Update to v…** with the version number. Click it to open the official release page. There are no popups or automatic downloads.

You can also click **Check for updates** to check again. Results and retries stay in the status bar. The request sends the app version and no filenames or archive data. The CLI runs offline.

## Compare once, save your choice

Select files and click **Add → Compare formats**. QuarkFold creates and tests seven archives using your files. Green checks identify the smallest archive and the fastest creation and test times.

- **Save the smallest** to keep the most space. The app warns you when the recipient needs QuarkFold for an experimental `.qfold` archive.
- **Save ZIP** for easier sharing. The button shows how much extra space ZIP takes. If ZIP is already smallest, you get one button.

Both choices save the copy from the comparison without recompressing. Keep the inputs unchanged during the run. The comparison needs temporary space for up to two archives. Closing the results discards them. For a quick recommendation from a sample, use [Auto](#quarkfold-auto).

[Build and run](#try-it) · [Full benchmark results](BENCHMARKS.md) · [Current limits](#current-limits)

## Archive benchmarks

### QuarkFold vs Zstandard

The 0.1.1 development build created smaller archives than `.tar.zst` for 44 of 45 individual files and tied on one. Without process startup, QFold had the lower median creation time on 14 of 28 small-file tests. Both writers use the Balanced preset. QFold itself uses Zstandard alongside its predictors and stored blocks.

| Input | QFold (bytes) | Zstd (bytes) | Smaller | QFold (ms) | Zstd (ms) | Faster |
|---|---:|---:|---|---:|---:|---|
| Silesia | 63,588,462 | 66,217,133 | ![Best](assets/best.svg) QFold by 4.0% | 105.94 | 113.85 | ![Best](assets/best.svg) QFold by 6.9% |
| Canterbury | 629,736 | 632,879 | ![Best](assets/best.svg) QFold by 0.5% | 13.91 | 16.22 | ![Best](assets/best.svg) QFold by 14.2% |
| Rust source | 35,251 | 38,006 | ![Best](assets/best.svg) QFold by 7.2% | 10.07 | 9.43 | Close |
| Extra checks | 67,799,174 | 67,805,631 | ![Best](assets/best.svg) QFold by <0.1% | 38.80 | 46.88 | ![Best](assets/best.svg) QFold by 17.2% |

A green badge marks the lower number. **Close** means the times differ by less than 1 ms. These are nine-run medians on Windows x64 with a Ryzen 7 9800X3D. [Individual files](BENCHMARKS.md#individual-files) · [Small-file timings](BENCHMARKS.md#small-files-without-process-startup) · [Reproduce](BENCHMARKS.md#public-data)

### Repeated and edited files

| Input | QFold default | Store duplicates once | Find matching sections | Zstandard |
|---|---:|---:|---:|---:|
| Eight shifted snapshots | 8.00 MB | 8.00 MB | ![Best](assets/best.svg) 1.61 MB | 3.22 MB |
| Four identical ZIPs | 12.59 MB | ![Best](assets/best.svg) 3.15 MB | ![Best](assets/best.svg) 3.15 MB | 12.59 MB |

These two synthetic examples favor reuse. Finding matching sections cost an extra 4.85 ms on the snapshots. On the public Large Corpus the extra scan took 10.38 ms and saved nothing. [All five new workloads, timings and raw data](BENCHMARKS.md#extended-benchmark)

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

Lower sizes and times are better. Space saved measures the reduction from the input. Uncompressed TAR is a reference. The RAR row uses WinRAR's console tool. QuarkFold reads RAR. This separate three-run comparison overlapped some development work. Results depend on the files, hardware and settings.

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

The default writer uses v2. This development build reads v1 through v4 archives, including early .qf files with a recognized signature. Auto never selects this experimental format. Keep your original files. See the [format specification](QFOLD.md) and [benchmark results](BENCHMARKS.md).

### Store duplicate files once

For folders containing repeated assets, select **Add → .qfold → Store duplicate files once**. The writer checks files of at least 64 KiB that share a size, then uses SHA-256 to identify copies regardless of filename. The extra reads can cost time on slower storage. Each copy extracts as an independent file. Editing one leaves the others unchanged.

```sh
quarkfold create projects.qfold folder-one folder-two --deduplicate
quarkfold test projects.qfold
```

The whole-file option uses v3 only if it stores a duplicate. Leave the box unchecked for v2 compatibility. **Compare formats** uses standard v2. Neither option re-encodes video or changes the original files.

### Find matching sections

For revisions of large files that differ in places, enable **Store duplicate files once → Find matching sections**. This option checks for shared sections even when insertions move the matching bytes to different offsets. Scanning takes extra reads and memory, so leave it off for unrelated files.

```sh
quarkfold create revisions.qfold project-1 project-2 --deep-deduplicate
quarkfold test revisions.qfold
```

A file containing partial references requires a **v4-capable reader**. Release 0.1.0 cannot open it. If no partial references are used, the writer falls back to v3 for whole-file copies or v2 otherwise. See [the extended benchmark](BENCHMARKS.md#extended-benchmark) for shifted snapshots, duplicate ZIPs and other inputs.

## Formats

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v2 / v3 / v4 (experimental) | Create, list, test, extract |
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
