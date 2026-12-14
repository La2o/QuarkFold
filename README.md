# QuarkFold

QuarkFold is a desktop archiver and command-line utility written in Rust. The desktop and CLI use the same engine. The layout follows the shared-engine approach of [Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager). The project has no external archiver dependency at runtime.

## Try it

Run `quarkfold-desktop` and select files or folders, then choose **Add**. Use Ctrl/Cmd or Shift for multiple selections. Dropping files into the window also opens the creation dialog. Choose the format and destination. Existing destinations won't be replaced.

Double-click an archive to browse its entries. **Test** reads the contents, checks declared sizes and verifies checksums where supported. **Extract all** asks for a new directory name. The up arrow returns to the file browser. **Benchmark** compares seven formats using the selected files and temporary storage. Compression and decompression run on a worker thread.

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

New archives use v2. This build reads both v1 and v2 archives, including early `.qf` files with a recognized signature. Older builds cannot open v2. Auto never selects this experimental format. Keep your original files. See the [format specification](QFOLD.md) and [benchmark results](BENCHMARKS.md).

## Formats

| Extension | Method | Operations |
|---|---|---|
| .qfold | QuarkFold v2 (experimental) | Create, list, test, extract |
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
- Windows binaries are local unsigned builds. Distribution packaging, signing, licensing decisions and third-party notices are outstanding.

## Development

The Cargo workspace contains `crates/engine`, `crates/cli` and `crates/app`. The app uses egui/eframe with native file dialogs. Keep codecs and file handling in the engine so every interface shares the same checks.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```
