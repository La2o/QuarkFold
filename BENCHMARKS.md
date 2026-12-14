# Local creation benchmarks

Windows x64, Ryzen 7 9800X3D, 16 logical processors. Rust release builds used the balanced preset and up to eight workers. [7-Zip Extra 26.06 x64](https://www.7-zip.org/download.html) used its command-line defaults with the format specified. Times are median wall-clock seconds over three runs after a warm-up. They include process startup and local file I/O. The order alternates each round. The warm-up checks SHA-256 after extraction and uses 7-Zip to test ZIP and 7Z archives.

| 32 MiB input | Writer | Seconds | Output bytes |
|---|---|---:|---:|
| Logs | QuarkFold ZIP | 0.054 | 4,250,998 |
| Logs | 7-Zip ZIP | 0.317 | 3,816,111 |
| Mixed | QuarkFold ZIP | 0.081 | 18,903,457 |
| Mixed | 7-Zip ZIP | 0.401 | 18,685,836 |
| Logs | QuarkFold TAR.ZST | 0.035 | 4,214,264 |
| Logs | 7-Zip 7Z | 3.246 | 2,425,320 |
| Mixed | QuarkFold TAR.ZST | 0.059 | 18,887,881 |
| Mixed | 7-Zip 7Z | 2.263 | 17,988,325 |

The initial .NET prototype took 0.265 s and 0.154 s to write the two ZIPs in a separate run. It compressed entries serially. The Rust implementation also changed the compression library and concurrency, so language alone cannot explain the difference.

Each workload has eight 4 MiB files. The first uses synthetic event logs. The second replaces four files with seeded random bytes. QuarkFold ZIP was faster on both and wrote larger files. TAR.ZST and 7Z use different formats and represent different speed and size choices. These samples favor parallel entry compression. Large single files, directory trees with many small files, memory consumption, extraction performance, other operating systems and WinRAR need separate measurements.

Run with Python 3.10 or newer after building the release binaries. Supply your own 7za executable.

```sh
python scripts/compare.py target/release/quarkfold.exe /path/to/7za.exe --runs 3
```
