# How we tested Balanced

[Results](README.md) · [Full tables](RESULTS.md) · [Input counts](inventory.csv) · [Release results](../presets/0140/README.md)

## Data selection

We tested 751 distinct files across ten datasets. Before timing, we hashed the entire contents of every file with SHA-256 and kept a digest only once across all ten sets. The [audit](audit.py) rejects repeated content even when filenames differ. We intentionally run the same mixed input under two CPU limits. Every program receives the same directory tree for a given test.

- We took the [public corpora](../../BENCHMARKS.md#public-data) first, in Canterbury, Calgary, Silesia order. Canterbury has all 11 files. Calgary has 17 of 18 after removing one file shared with Canterbury. Silesia has all 12. One Silesia file contains a ZIP header signature.
- We selected the remaining files from a local backup used in earlier testing. We kept nonempty regular files with eligible extensions, skipped exact repeats, and excluded private files containing the ZIP local header signature. This avoids counting a loose file and the same file inside a ZIP in these private samples. Different files can still share chunks or similar text.
- We sorted each category by SHA-256 and took whole files that fit within 16 MiB for each of five samples. These cover source and markup, PDFs, JPEG and PNG images, DLL and EXE files, and CSV tables. The mixed set then took up to 16 MiB per category from those still available, including an additional category of text, arrays, Parquet and video. The backup used remaining files with a larger cap by category. These are constrained samples from one collection. They are neither independent customer backups nor a prediction for every computer.
- The [inventory](inventory.csv) lists only aggregate counts. No private files, names, content hashes or paths are included. The procedure and public sets are reproducible. Private results describe this sample only.

## Versions and execution

- Ubuntu 24.04 under WSL 2, AMD Ryzen 7 9800X3D, x86-64, Rust 1.100.1 and Python 3.12.3. Inputs, archives and restored trees were on Linux tmpfs. Real SSD, network and Windows security scanning costs can differ.
- QuarkFold [candidate `282a419`](https://github.com/La2o/QuarkFold/commit/282a419e4e95949059e6404ad688b6983ff5c91f) and [prior `f19dd20`](https://github.com/La2o/QuarkFold/commit/f19dd20f9e347895f4c214f94da446da3faafa7b) are development builds of the Rust CLI. Both use v6 Balanced. Their package version is still 0.14.0. The previous build is a control and is excluded from winner marks.
- 7-Zip 26.06 used solid LZMA2 at level 5, both in name order and with type sorting. Linux RAR 7.30 used solid mode at level 3. ZIP is 7-Zip Deflate level 5. These commands run the vendors’ Linux CLIs. TAR.Snappy uses QuarkFold.
- Other references use GNU tar 1.35 in name order with Zstandard 1.5.5 level 3, LZ4 1.9.4 level 1, gzip 1.12 level 6, bzip2 1.0.8 level 6, Brotli 1.1.0 level 5 and XZ 5.4.5 level 6. Separate size references include sorted 7-Zip PPMd at level 5, sorted LZMA2 Ultra at level 9, solid RAR Best at level 5 and XZ 9e. The [runner](run_unique.py) records the exact flags. Different formats carry different metadata.
- We limited CPU affinity and requested matching thread counts where supported. Some tools use fewer threads. Eight one-CPU suites ran concurrently on distinct CPUs 0, 2, 4, 6, 8, 10, 12 and 14. These suites shared cache, memory bandwidth and other host activity. The eight-CPU suites ran one at a time on those same CPUs. Use the one- and eight-CPU comparisons within each suite. Their ratio also reflects differing load.
- Each method ran once to warm up, then twice in timed rounds in opposite order. Starting positions rotate across cases. The [isolated repeats](recheck) ran one dataset at a time on CPU 2 or all eight selected CPUs with a new warmup and six timed runs per method. These extra trials stay separate from the main results.
- Wall time includes process launch, GNU time and filesystem operations. Creation writes a finished archive. Extraction immediately writes all files to a fresh destination. Outside each timer, we checked relative paths, types, lengths and every output byte, including warmups. The check does not cover permissions or timestamps. Each QFold build had to produce identical archive hashes across its runs in a case.
- Rates divide original MiB by median elapsed seconds. Saved MiB/s is the median of bytes removed divided by creation time for each run, converted to MiB/s. Peak MiB is the median of individual process peaks. A TAR pipeline can use more memory in total than the single highest process peak measured by GNU time. The [CSV](summary.csv) also includes the largest measured peak. Two timed runs give a quick comparison. Small leads may reverse on another run.

## Reproduce

Use Python 3.11 or later on Linux with GNU time and the listed tools on your path. Use trusted ordinary files. Build each commit with `cargo build --release --locked -p quarkfold` and keep the executables at separate paths. Choose an available CPU from `taskset -pc $$`. Use a fresh result filename each time.

```sh
cd benchmarks/unique-v6
python3 audit.py /dev/shm/sets/*
python3 run_unique.py --help
taskset -c 2 python3 run_unique.py --cpus 1 --rounds 2 \
  --source /dev/shm/sets/mixed --work /dev/shm \
  --before /path/to/previous/quarkfold --after /path/to/candidate/quarkfold \
  --output mixed-local.csv
python3 summary.py mixed-local.csv
python3 summary.py local/*.csv | diff - summary.csv
python3 summary.py recheck/*.csv | diff - repeats.csv
python3 details.py
python3 explorer.py summary.csv results.html --repeats repeats.csv
python3 test_summary.py
python3 test_measure.py
```

For the one-CPU suites use offsets 0, 2, 4, 6, 8, 10, 12 and 14 for source, tables, documents, photos, binaries, Canterbury, Calgary and mixed respectively. For the eight-CPU suites use offsets 2, 3 and 6 for backup, mixed and Silesia. Backup and Silesia use `--methods qfold-old qfold 7z-type rar zstd lz4 zip snappy`. Use `--rounds 6 --methods qfold-old qfold snappy` with offsets 0 through 7 for the one-CPU repeats. With eight CPUs use the same three methods and six rounds with offset 0 for mixed, backup and Silesia.

[Generated tables](RESULTS.md) · [Raw measurements](local) · [Summary code](summary.py) · [Compatibility checks](../../scripts/qfold_compat.py)
