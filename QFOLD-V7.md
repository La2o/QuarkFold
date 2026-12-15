# QFold v7 research

**Keep v6 Balanced as the default.** In these tests a bounded index helped when identical data reappeared far apart, and an existing base file made a small incremental transfer possible. The release writer produced smaller archives and ran faster on all five public inputs.

This [Rust example](crates/engine/examples/v7_research.rs) reads one regular file and restores its bytes. Its test extension is `.q7lab`. The desktop app and production CLI do not use this format. Keep originals. The example has no encryption, file names, timestamps, directory tree, recovery records or selective extraction. Use stable, non-sensitive input copies and a separate empty output path. The format can change.

## Try it

Use a repository checkout with Rust and Cargo. Replace the sample paths with two versions of a file. On Windows the executable has a `.exe` suffix.

```sh
cargo test --locked --release -p quarkfold-engine --example v7_research
cargo build --locked --release -p quarkfold-engine --example v7_research

target/release/examples/v7_research pack current.bin full.q7lab
target/release/examples/v7_research unpack full.q7lab restored.bin

target/release/examples/v7_research train current.bin trial.q7lab
target/release/examples/v7_research unpack trial.q7lab trained-restore.bin

target/release/examples/v7_research pack current.bin changes.q7lab previous.bin
target/release/examples/v7_research unpack changes.q7lab next.bin previous.bin
```

For an incremental backup, **keep the exact uncompressed base**. The reader checks its SHA-256 before restoring a single byte and rejects a missing, extra or changed base. The program stages output beside the destination, then publishes it only after validation. It refuses to replace an existing file. The hashes detect accidental damage. They cannot establish who created the archive. An archive can request up to 64 GiB of output, so check available disk space.

## What it tests

- **Distant matches.** FastCDC uses a 32 KiB minimum, 128 KiB target and 512 KiB maximum. Chunk boundaries can realign after an insertion. The writer indexes up to 131,072 distinct SHA-256 keys, base first, and keeps the first offset for each. Later chunks can still match retained entries after the index fills. Every match is checked by rereading and comparing all bytes. This trades random disk reads for a smaller memory footprint. A large base can fill the entire index.
- **Incremental backups.** Matches point directly to byte ranges in the raw base or in previously decoded output. A history range must end at or before the current output position. There are no recursive references. The final SHA-256 covers all reconstructed bytes in order. The two input files must stay stable during the operation.
- **16-bit numeric data.** A probe of up to 4 KiB checks for nearby little-endian values. The writer tries modulo-65,536 differences with separate low and high byte planes, preserves any odd tail, and compares the compressed result with normal Zstandard level 3 and raw bytes. The transform reverses by adding the differences in order.
- **Dictionary training.** For targets of at least 1 MiB, `train` samples 256 evenly spaced 2 KiB regions and trains a Zstandard dictionary of up to 16 KiB. Each literal can also try compression with that dictionary. The program writes two temporary candidates and keeps the trained one only when its complete file, including the dictionary, is smaller. Allow scratch space for both. Training can expose target samples inside the archive.

## Revision 2 filter selection

The [filters](crates/engine/examples/v7_research/filters.rs) read up to 4 KiB of header data to select a candidate. The encoder measures the complete candidate payload after Zstandard level 3, including any parameter byte. It keeps the candidate only when it beats both raw storage and the best existing compressed form. A trained dictionary can still beat the selected payload. Each tag uses the same nine-byte record header.

- **x86 PE and ELF.** Identify 32-bit or 64-bit x86 by its machine identifier. Tag 6 uses the [v6 relative-address permutation](crates/engine/src/qf/branch.rs) within each chunk. The transform checks the remaining operand length, uses a bounded signed displacement interval and deterministically skips overlapping markers. The inverse works on arbitrary data. There is no extra parameter byte.
- **SQLite.** Recognize the database header and a valid 512–65,536 byte page size. Tag 7 stores the base-two page-size exponent (9–16) before the compressed bytes. Each byte after the first page span is replaced by its difference modulo 256 from the byte one page earlier in this chunk. Backward subtraction followed by forward addition preserves partial pages. Use a closed, stable snapshot of the database.
- **16-bit raster.** For other inputs, a sample of adjacent 16-bit little-endian values detects smooth changes. Tag 8 carries a leading alignment byte (0 or 1). Zigzag encoding maps signed modular differences to unsigned words. The bits from groups of eight values are stored in sixteen separate planes. A partial final group and any unaligned prefix are preserved verbatim. Chunk boundaries can be odd.

To disable these additions, use the `control` operation in place of `pack`. It emits a revision 1 stream. The new reader accepts both revisions and rejects new tags inside old streams. Tests verify reversal at boundary values and reject altered filter payloads even when the outer CRC is recomputed.

### Stream layout

All numbers use little-endian unsigned encoding. The eight-byte header `51 37 4c 41 42 0d 0a 02` identifies revision 2. Revision 1 ends in `01`. Next come the decoded length (u64), a base-present flag (u8), the 32-byte base SHA-256 when present, and the dictionary length (u32) and bytes.

Each record contains a tag (u8), decoded length (u32), payload length (u32) and payload bytes. Tags 0–3 denote raw, Zstandard, transformed Zstandard and dictionary Zstandard. Tags 4–5 contain an eight-byte offset into the base and prior output, respectively. Revision 2 also permits filter tags 6–8 as described above. Only the last record can decode to fewer than 32 KiB. Records stop at the declared output length. A 32-byte output SHA-256 and CRC-32 over all preceding archive bytes follow. The reader rejects trailing bytes.

## Windows x64 filter comparison

[All 48 measured runs](crates/engine/examples/v7_research/profiles.csv) · [Input generator and verification](crates/engine/examples/v7_research/compare.py)

The generated SQLite database has 50,000 rows of station events, 4 KiB pages and SQLite 3.49.1. The generated raster has 1,024 × 1,024 unsigned 16-bit values with a smooth gradient and deterministic noise. The executable comes from the [public Windows x64 portable 0.5.0 ZIP](https://github.com/La2o/QuarkFold/releases/download/v0.5.0/QuarkFold-Windows-x64.zip). These deliberately targeted checks measure whether a filter helps its intended input class. They do not predict gains across that class.

| Input | V6 Balanced bytes | V7 control bytes | V7 revision 2 bytes | Reduction vs control | V7 create / restore (ms) |
|---|---:|---:|---:|---:|---:|
| SQLite events | ✅ 171,367 | 235,495 | 223,012 | 5.3% | 16.6 / 10.4 |
| Raster | ✅ 627,418 | 1,315,480 | 701,624 | 46.7% | 32.9 / 19.1 |
| QuarkFold CLI | ✅ 2,856,503 | 2,992,015 | 2,923,501 | 2.3% | 68.8 / 21.6 |

V6 still gave the smallest archive and quickest creation on every input here. Each filter reduced size versus the single-threaded v7 control at additional CPU cost. Training made no further size improvement. Counts in the CSV show the number of raw bytes represented by each filter tag. One warmup per setting and four measured rounds with rotated order gave 60 byte-verified restores. Times are process medians with I/O, on one development machine.

```sh
python -B crates/engine/examples/v7_research/compare.py --profiles release/quarkfold.exe target/release/examples/v7_research.exe release/quarkfold.exe > profiles.csv
```

## Earlier Windows x64 comparison (revision 1)

[Raw results](crates/engine/examples/v7_research/results.csv) · [Reproduction script](crates/engine/examples/v7_research/compare.py)

The first two inputs are synthetic. The other five are individual Silesia files. These are targeted checks on one development PC. V6 is the released QuarkFold 0.5.0 Balanced writer with default threading and includes file metadata. V7 is a single-threaded stream prototype. The CSV also includes v6 with one thread. The script rotates four settings over four measured rounds after one warmup per setting and compares every restored byte with the input. All 112 measured restores and 28 warmups passed. Times are medians of whole processes, including startup, disk access and integrity checks. Other build work can affect timings.

| Input | V6 bytes | V7 pack bytes | V7 train bytes | V6 create / restore (ms) | V7 pack / restore (ms) |
|---|---:|---:|---:|---:|---:|
| Distant repeat | 52,429,393 | ✅ 44,087,452 | ✅ 44,087,452 | ✅ 39.8 / 35.2 | 130.4 / 53.8 |
| Edited input, standalone | ✅ 8,388,678 | 8,389,012 | — | ✅ 14.3 / 12.7 | 29.2 / 14.2 |
| dickens | ✅ 3,521,873 | 4,047,035 | 3,948,251 | ✅ 23.7 / 13.1 | 70.6 / 27.9 |
| mozilla | ✅ 18,236,102 | 19,300,294 | 19,238,898 | ✅ 53.1 / 27.3 | 255.6 / 102.2 |
| x-ray | ✅ 3,780,665 | 5,480,155 | 5,480,155 | ✅ 13.6 / 13.1 | 69.9 / 27.4 |
| xml | ✅ 603,365 | 743,636 | 743,636 | ✅ 15.8 / 10.8 | 26.7 / 14.9 |
| osdb | ✅ 3,486,832 | 3,794,690 | 3,549,127 | ✅ 21.8 / 12.4 | 51.8 / 25.2 |

Checks mark the smallest standalone size and the faster create and restore pair per row. On the distant repeat, an 8 MiB sequence reappears after a 34 MiB pseudorandom gap and six inserted bytes. V7 reduced size by about 15.9%. Median peak working set during restore dropped from 57,144 to 4,984 KiB. The smaller chunks also cost compression opportunities on ordinary files. Training helped three public files at additional CPU and memory cost. For example, osdb creation rose from 51.8 to 147.8 ms.

**Incremental result.** The edited target is 8,388,397 bytes. When the reader already had the exact 8,388,608-byte base, the change file took 44,474 bytes to transfer. Retaining both files costs **8,433,082 bytes**. This exceeds the standalone v6 archive. Incremental creation and restore took 35.1 and 17.8 ms, including base reads. The generated revision deliberately retains most source bytes.

Run from the checkout with Python 3.11 or later. Substitute the release CLI path, example path and local corpus paths. Without public files the two generated tests still run. The command uses the chosen example binary. A new build will include the revision 2 filters, so the earlier results may differ.

```sh
python -B crates/engine/examples/v7_research/compare.py release/quarkfold target/release/examples/v7_research silesia/dickens silesia/mozilla silesia/x-ray silesia/xml silesia/osdb > results.csv
```

The next comparison should group unmatched literals into larger v6-style frames, retain the index only for workloads likely to benefit, and measure on previously unseen versions of real datasets before considering a format change.
