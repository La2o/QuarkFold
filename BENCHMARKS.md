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

## Experimental .qfold v2 versus .tar.zst

These Windows x64 measurements used the same Ryzen 7 9800X3D, Rust release profile and CLI for both formats. The Zstandard baseline uses streaming libzstd 1.6.0 with checksums. QuarkFold v2 uses the same library for ordinary and transformed binary blocks. It also has its own row encoder and raw storage. The comparison measures archive creation. It does not establish a lead over every Zstandard configuration or measure extraction speed.

### Public data

The [Silesia corpus](https://github.com/MiloszKrajewski/SilesiaCorpus/tree/3f3fa2cdbbb3795c903b74e774acb309e1360337) was used for tuning. The [Canterbury corpus](https://corpus.canterbury.ac.nz/descriptions/) was tested after tuning. Each row below covers one archive containing the whole directory. MB uses decimal units.

| Corpus | Writer | Archive bytes | Median creation time |
|---|---|---:|---:|
| Silesia, 211.94 MB | [QuarkFold v1](https://github.com/La2o/QuarkFold/commit/6bd4e9d) | 69,682,063 | 786.42 ms |
| Silesia | QuarkFold v2 | 63,588,768 | 130.03 ms |
| Silesia | TAR.ZST | 66,217,133 | 138.94 ms |
| Canterbury, 2.81 MB | QuarkFold v2 | 629,760 | 14.85 ms |
| Canterbury | TAR.ZST | 632,879 | 16.85 ms |

On Silesia v2 took 6.4% less time and used 4.0% fewer bytes than TAR.ZST. For [individual Silesia files](benchmarks/silesia.csv), v2 was smaller on 12 of 12 and faster on 10 of 12. The slowdowns were on nci and samba. The largest size reductions were on x-ray and mr. On [individual Canterbury files](benchmarks/canterbury.csv), v2 was smaller on 3 of 11 and faster on 6 of 11. Startup takes up much of the time for those small files. Sub-millisecond leads can reverse across runs. In a [single-worker run](benchmarks/silesia-single.csv) on all of Silesia, v2 took 620.49 ms and TAR.ZST took 661.62 ms.

The CLI script rotates method order, performs one warm-up followed by seven measured runs (five for single-worker), and includes process startup and file I/O. On warm-up the new reader tests and extracts each archive, including v1, then the script compares SHA-256 for every original file. Archive sizes are from the final run and can vary with TAR metadata. Both formats use the balanced preset with up to eight workers unless specified. Streaming Zstandard uses level 3 and starts multiple workers at 8 MiB. [QuarkFold](QFOLD.md) can use more workers on small inputs and select levels 3–5. Both whole Silesia runs used level 3. V1 processes blocks serially.

To reproduce, unpack the 12 individual ZIPs from the linked Silesia revision into a directory named `silesia` containing just the 12 files. Unpack [cantrbry.tar.gz](https://corpus.canterbury.ac.nz/resources/cantrbry.tar.gz) into `canterbury`. Use the extracted files only as input data. The scripts also accept other directories. Optionally add `--previous PATH` for an older CLI.

```sh
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/silesia --runs 7
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/canterbury --runs 7
python scripts/corpus_benchmark.py target/release/quarkfold.exe artifacts/silesia --threads 1 --combined-only
```

### Compression in memory

Both writers received the same 211,948,544-byte Silesia TAR in 128 KiB chunks. This test includes encoder initialization, worker setup, compression, checksum calculation and finalization. The input and output buffers were allocated before timing. Each method ran one verified warm-up and seven timed passes in alternating order. The table gives median throughput in decimal MB/s. Fast uses Zstandard level 1 and Balanced uses level 3 on this input.

| Workers | Preset | v2 MB/s | Zstandard MB/s | v2 bytes | Zstandard bytes |
|---:|---|---:|---:|---:|---:|
| 1 | Fast | 452.3 | 488.2 | 68,940,794 | 73,221,740 |
| 1 | Balanced | 314.5 | 305.9 | 63,588,768 | 66,497,469 |
| 8 | Fast | 2,839.4 | 3,188.0 | 68,940,794 | 73,306,178 |
| 8 | Balanced | 2,062.8 | 1,985.1 | 63,588,768 | 66,217,133 |

The Balanced lead was small. Streaming Zstandard was faster in Fast mode at both worker counts. To repeat in PowerShell, choose a TAR destination that does not exist yet.

```powershell
target/release/quarkfold.exe create artifacts/input.tar artifacts/silesia
$env:QF_BENCH_INPUT = (Resolve-Path artifacts/input.tar).Path
cargo test --release --locked -p quarkfold-engine --lib compare_in_memory -- --ignored --nocapture
```

### Synthetic inputs

The script alternates order and checks extracted bytes on warm-up. Times are medians of five CLI runs with the balanced preset.

| Input | Input bytes | .qfold bytes | .tar.zst bytes | .qfold time | .tar.zst time |
|---|---:|---:|---:|---:|---:|
| Correlated sensor CSV | 9,027,777 | 1,296,038 | 3,563,923 | 27.6 ms | 46.4 ms |
| Event log | 7,987,465 | 332,586 | 1,013,234 | 18.8 ms | 20.7 ms |
| Repeated text | 8,400,000 | 1,247 | 890 | 11.6 ms | 12.3 ms |
| Seeded random bytes | 8,388,608 | 8,389,278 | 8,389,340 | 15.9 ms | 15.6 ms |

The row encoder won all eight blocks in each structured workload. The synthetic sensor columns deliberately have a predictable relationship. The log contains a counter and changing numeric fields. The repeated text used eight independent Zstandard frames, losing compression across block boundaries. Neither format shrank the random input.

```sh
python scripts/qf_benchmark.py target/release/quarkfold.exe
```
