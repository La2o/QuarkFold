# QFold v7 research

**Keep v6 Balanced as the default.** In these tests a bounded index helped when identical data reappeared far apart, and an existing base file made a small incremental transfer possible. The release writer produced smaller standalone archives on all five public Silesia inputs and all five package updates. Revision 3 substantially shrank several updates when the receiver already had the base.

The [Rust example](crates/engine/examples/v7_research.rs) has two independent paths. Compact restores one file. The [indexed bundle](#indexed-bundles) handles folders, optional passwords and selected members. Both use `.q7lab` for testing. The desktop app and production CLI still write v6. Keep originals and use stable, non-sensitive copies with fresh destinations. Neither lab path preserves timestamps, permissions or recovery records. The formats can change.

Before allocating record buffers or starting workers, the reader checks that the file length is possible for its declared output. For Compact, a file with `N` output bytes has `F = ceil(N / 4194304)` frames and must occupy between `57 + 14F` and `57 + 13F + N` bytes. Each frame carries 13 header bytes and at least one payload byte. The 57 bytes cover the file header and trailer. These checks supplement frame lengths, checksums and the final end-of-file check. Native entropy decoding still requires fingerprints from a trusted local encoder.

## Indexed bundles

Build the example with `cargo build --locked --release -p quarkfold-engine --example v7_research --features v7-lab`. The commands below use the executable in `target/release/examples`. Use `.exe` on Windows. The `bundle` command stores the contents of one source folder. The `bundle-roots` command preserves the names of several folders as top-level directories in a single unencrypted archive. Place the archive outside every source directory.

```sh
v7_research bundle documents backup.q7lab
v7_research bundle-roots projects.q7lab project-a project-b
v7_research bundle-list backup.q7lab
v7_research unbundle backup.q7lab restored
v7_research unbundle backup.q7lab selected reports/june.txt
```

For a password, use `bundle-protected`, `bundle-list-protected` and `unbundle-protected`. Each reads one UTF-8 password line from piped standard input. Use a password manager or another trusted input source. Avoid command-line arguments and shell history. The existing age envelope covers member names, the index and the payloads.

[Bundles](crates/engine/examples/v7_research/bundle.rs) use the `Q7BND` signature and layout version 1. A directory at the end records relative UTF-8 paths, lengths, types and SHA-256 digests. Select an exact relative file or folder. The reader checks the index and the selected members, stages them privately and publishes the tree only on success. A selected restore skips other members. Use a full restore to check every file. Links and special files are rejected. Limits are 262,144 entries, 64 GiB of original content and a 64 MiB index.

Each file starts a new sequence of independent blocks up to 512 KiB. The writer processes up to four blocks at once and writes them in order. The index and name checks grow with the number and length of paths. The existing portable encoder competes with order-zero rANS. The smaller payload wins. This path never dispatches to native BSC. The single-file Compact benchmarks do not measure bundle performance.

## Planning a Compact archive

```sh
v7_research compact input.bin original.q7lab
v7_research plan original.q7lab planned.q7lab
v7_research unpack planned.q7lab restored.bin
```

[The planner](crates/engine/examples/v7_research/plan.rs) verifies an existing revision 8 archive before publishing its revision 9 replacement. It tries four-lane byte rANS and Zstandard alongside the original encoding for each 4 MiB frame. A trial must fit the old payload, reproduce the bytes and improve measured decode time by 5%, or use fewer bytes with no measured slowdown. Local timings mean choices can differ between runs. For files larger than 4 MiB and up to 32 MiB it may try a single Zstandard stream across frame boundaries. Accepting that alternative requires a size check and a 5% improvement in a staged serial restore. The default planner first rules out rANS streams that cannot fit. For dense frames it repeats the level 19 Zstandard search only if the level 3 trial is within 10% of the frame budget. Level 22 solid trials use a 22-bit hash table. These search choices are heuristics. `plan-deep` keeps the full previous search. The hard size cap is the input Compact archive. See [creation and memory results](benchmarks/v7-cost/README.md) and [benchmarks and limits](benchmarks/v7-architecture/README.md).

Revision 9 keeps the 57-byte file overhead. The first of five flag bytes selects SHA-256 (0) or BLAKE3 (1). The remaining four must be zero. The normal `plan` command writes BLAKE3. The `plan-sha` comparison uses SHA-256 and the initial size-only rule for the solid alternative. Both retain the outer CRC32. Ordinary `Q7LAB` records keep per-frame CRC32 and allow tag 23 for [rANS](crates/engine/examples/v7_research/ans.rs). The separate `Q7SOL` signature requires one bounded Zstandard stream with no trailing bytes. Earlier revisions keep their original digest requirements. Use only locally encoded archives with independent encoder fingerprints for any native BSC frames, including those retained in planned archives.

## Reading PPMd frames

The serial v7 Small reader streams tag 10 to a private file in chunks of up to 128 KiB. It can reuse a 16 MiB allocation across adjacent frames. Each frame starts a fresh order-8 model. Exact input consumption, declared output length, final coder state, frame CRC and archive integrity checks still apply before publishing output. The wire format and encoder are unchanged. Tag 19 retains its separate byte-pair expansion step. See the [paired extraction results](benchmarks/v7-ppmd/README.md).

## Compact and parallel extraction

The [OSDB comparison](benchmarks/v7-osdb/README.md) tests two symbol-list widths and a change to how decoder state is passed between functions. The [fixed-CPU follow-up](benchmarks/v7-osdb/PINNED.md) measures complete restores separately from just decoding the fast QLFC frames. The archive hashes stay fixed. These changes are optional Windows lab builds.

The [rank and run profile](benchmarks/v7-rank-run/README.md) counts binary decisions in the single-stream fast QLFC decoder. It separates the cost of changing the compiler target from changing the probability update. The counters are disabled in timed builds.

The [paired-stream comparison](benchmarks/v7-interleave/README.md) measures interleaving two fast QLFC streams on one CPU thread. It includes a two-model sequential control. Both builds require an optional Windows patch and remain outside the release reader.

The [QLFC comparison](benchmarks/v7-qlfc/README.md) replaces fast entropy decoding in two optional builds. One uses a dedicated native range decoder on Windows. The other enables a bounded Rust implementation with `--cfg qfold_qlfc` alongside `--cfg qfold_bsc`. It uses serial partition decoding unless already running in the parallel restore pool. Both builds still need trusted local fingerprints and native code. The writer and archive revision are unchanged.

The [Webster and OSDB follow-up](benchmarks/v7-compact-repeat/README.md) reuses the inverse-sort table's allocation for incoming compressed bytes between serial block sorts. The reader handles soft line breaks in longer spans, with SSE2 scanning on x86-64. A separate Windows build changes how the entropy decoder selects probabilities and reduces the number of marks used during inverse sorting. All variants read unchanged revision 8 archives.

The [serial extraction comparison](benchmarks/v7-compact-serial/README.md) uses fixed revision 8 archives. Adjacent block-sorted frames can share the output buffer and a temporary table of up to 4,194,305 rows. After inverse sorting, the reader can use the same storage for the input to LZP expansion. Changing codecs or finishing the file releases this workspace. Independent local fingerprints remain mandatory for native decoding. The [Windows entropy experiment](benchmarks/v7-bsc/entropy/README.md) is an optional build.

The [earlier reader measurements](benchmarks/readers-010/README.md) use the same revision 8 bytes. Rust now expands LZP matches with checked input and output lengths and can process independent partitions concurrently. The native entropy stage still requires trusted local encoder fingerprints. The prediction filter processes eight samples at a time and reuses its low-byte plane.

The [latest extraction comparison](benchmarks/decode-010/README.md) and [earlier memory study](benchmarks/v7-parallel/README.md) use readers of Compact revision 8. The [earlier measurements](benchmarks/v7-entropy/README.md) compare revisions 7 and 8. **These are research files with the .q7lab extension.** Production QFold v6 uses a separate format. This lab writes Compact revision 8 and continues to read earlier revisions with the corresponding codec support. Older lab readers reject revision 8 before writing output.

Revision 8 adds **tag 22 for a [baseline JPEG scan](crates/engine/examples/v7_research/jpeg.rs)**. A frame still using plain PPMd after earlier trials can replace it with a shorter or equal payload. The first JPEG signature in the frame must lead to a supported eight-bit, three-component, single interleaved baseline scan. It must be complete within the frame with at least 32 KiB of unstuffed scan data. The transform leaves out unsupported layouts, progressive scans, restart markers and unusual end padding.

The record begins with three little-endian u32 values giving the JPEG offset, compressed envelope length and amplitude stream length. The envelope stores everything outside the scan, including its Huffman tables and any surrounding file bytes, using Zstandard level 3. Amplitude bits follow in their original order. Each of 128 models indexed by component class and zigzag position has a symbol count byte followed by sorted symbol bytes paired with little-endian u16 frequencies. Nonempty models total 4,096. A little-endian u32 initial state and the rANS byte stream complete the payload. The decoder rebuilds the original Huffman codes, stuffing and end padding without reconstructing pixels. It checks stream termination, output size and CRC before accepting a frame.

The [previous comparison](benchmarks/v7-mixed/README.md) covers revisions 6 and 7. Revision 7 adds **tag 21 for [mixed content](crates/engine/examples/v7_research/mixed.rs)** in the optional native build. A frame that still needs plain PPMd after the previous trials can split into two streams. Each 4 KiB chunk goes to the binary stream if more than one eighth of its bytes fall outside 9 through 126. Remaining chunks go to the text stream. Each stream must contain at least 4 KiB. The encoder keeps the new record only when the entire payload fits the previous size.

Four little-endian u32 values store the packed text length, text CRC32, binary CRC32 and original frame length. A bitmap follows with one bit per chunk in least-significant-bit order. A set bit marks binary data and unused bits must be zero. The streams follow in text (BSC coder 1 or 2) and binary (Brotli) order. The reader requires a local encoder fingerprint of the entire record before passing the embedded text block to native code. It checks both stream lengths and CRCs, reconstructs the original order and verifies the complete frame. File and archive checks still apply.

The [previous measurements](benchmarks/v7-memory/README.md) cover revisions 5 and 6. Revision 6 retains the layout and byte count of the revision 5 header. Two new record types can replace earlier winners only within their original payload size, including all transform metadata.

- **Tag 19, [byte pairs](crates/engine/src/qf/v7_pairs.rs).** When a dense text frame still uses PPMd, try 127 pair definitions and an 8 MiB PPMd model. A five-byte prefix stores order and token count. The definitions can refer only to literals or earlier definitions. Each expanded entry is capped at 4,096 bytes. High bytes and the escape byte are escaped before training. Decoding checks the exact token count, model termination, output size and CRC.
- **Tag 20, [fixed-width records](crates/engine/src/qf/v7_lanes.rs).** When plain LZMA wins and the data suggests a repeating record size, try collecting each four-byte field into its own stream. For each field keep the shorter Zstandard representation, either complete words or four separate byte planes. A one-byte stride from 8 to 64, divisible by four, and a little-endian 16-bit mask describe the layout. An incomplete row is stored verbatim. The decoder bounds each stream to its exact field length and verifies the final tail length.

[Benchmark results and build instructions](benchmarks/v7-bsc/README.md) cover 23 one-frame cases and all 12 complete Silesia files. Revision 5 keeps revision 4's header length, 4 MiB boundaries, per-frame checks and final digest. Each candidate must fit the **actual revision 4 payload for that frame**, including its transform parameters. The original bytes remain available if none fits. The size bound applies to archive bytes. Native test builds also need separate local verification data.

With the regular `v7-lab` build, `compact` runs the complete Small encoder before trying a reversible spatial predictor on dense records. Tag 16 represents little-endian 16-bit samples. A sample of candidate strides identifies a likely row width. The encoder predicts each value from nearby samples, separates the signed residuals into byte planes and compresses them using Zstandard. The decoder reads the chosen stride and predictor from a three-byte prefix. An unpaired final byte passes through unchanged.

```sh
cargo build --release --locked -p quarkfold-engine --example v7_research --features v7-lab
target/release/examples/v7_research compact input.bin compact.q7lab
target/release/examples/v7_research unpack-parallel compact.q7lab output.bin
```

For development, `refine small.q7lab compact.q7lab` runs the same candidate selection on an existing revision 4 archive. It verifies every original frame and the final digest before publishing the new file. The optional native benchmark adds tag 17 for libbsc blocks and tag 18 for a block followed by a predicted wrap width. Where CRLF text has a dominant column width, the encoder predicts a line break from the next word, records prediction exceptions and preserves hard breaks. The decoder reconstructs the original bytes before checking CRC32. The native build requires independent local encoder fingerprints for both tags. Keep those builds isolated from incoming files.

`unpack` remains serial. Plain LZMA records stream into a private temporary file in chunks of at most 256 KiB. Failed verification discards the staged file. When a Brotli frame fits its window, the decoder takes ownership of the output buffer after confirming the end of the stream, then verifies its CRC. Smaller windows can wrap, so that path keeps a separate destination. For revisions 4 through 8, `unpack-parallel` uses up to eight worker threads plus the caller for ordered writes and SHA-256. The queue has 80 scheduling units. Raw and Zstandard frames use 8, plain LZMA uses 12, and BSC, wrapped BSC and mixed frames use 28. A final byte-pair frame of at most 1 MiB uses 8. Other frames use 20. When another LZMA job needs space, a successfully decoded LZMA frame waiting for its turn to write counts as 4 units. Its dictionary has already been released. The queue still holds at most eight frames. These weights cap concurrent LZMA decodes at six and inverse BWT tables at two per restore. The caller may hold one completed frame while dispatching another LZMA job or replacing a completed native job. It can also read one additional packed frame. These limits do not specify a fixed process memory ceiling.

For native BSC, wrapped BSC and mixed records, the decoder can share the same workers across independent entropy blocks, even within a single frame. It checks the partition lengths and local fingerprint before handing disjoint outputs to native decoders. A single-frame job creates a pool only when explicitly requested and the first record is eligible. Native BSC frames release their compressed buffers before allocating the inverse sort table. Wrapped blocks expand into their original allocation, using the difference between the predicted and original lengths to keep the output behind unread data. Parallel extraction can increase peak memory considerably.

The [parallel inverse BWT](crates/engine/examples/v7_research/bsc.rs) uses the existing auxiliary indexes on eligible blocks of at least 512 KiB with at least four workers. It divides the last column into contiguous slices, counts each symbol and computes starting ranks in slice order. Each row stores its byte in the low eight bits and the occurrence rank in the high 24. A four MiB frame fits within that rank range, including the sentinel. Each indexed walk reconstructs a disjoint run backwards and must end at the preceding boundary. With 15 or 16 runs, each task interleaves up to four independent lookups to overlap memory access. Smaller partitions use pairs to leave enough work for the other threads. Serial and other ineligible blocks use the original native inverse. The archive layout, local fingerprint requirement and checksums are unchanged.

The [Webster and Mozilla follow-up](benchmarks/v7-restore/README.md) compares both readers. Serial LZMA resets the decoder on each frame and reuses its allocation only for matching properties. Wrapped text now scans for line boundaries and copies complete runs. The writer can skip the LZP prediction pass when the resulting native block is no larger. These changes use the existing revision 5 tags.

## Standalone Small at a fixed payload limit

The optional revision 4 writer spends more creation time to find fast encodings that fit the equivalent v6 Small frame. The [single-file measurements](benchmarks/v7-small/README.md) include all 23 cases. Seven changed codec. Twelve still needed PPMd. V7 Small beat 7-Zip on restore time for 11 of 23, compared with 22 for the v6 option that permits extra space.

```sh
cargo build --release --locked -p quarkfold-engine --example v7_research --features v7-lab
target/release/examples/v7_research small input.bin small.q7lab
target/release/examples/v7_research unpack small.q7lab restored.bin
```

The [writer](crates/engine/examples/v7_research/dense.rs) stores one regular file in independent 4 MiB records, with a shorter final record if needed. Revision 4 has a separate signature, no dictionary and no base. Each frame carries a one-byte method, original size, packed size and CRC32, each integer a little-endian u32. The stream ends with the SHA-256 of the restored file and a CRC32 of everything preceding that checksum. The reader checks the sizes before allocation, rejects extra bytes and publishes only after verification.

The [codec](crates/engine/src/qf/v7_lab.rs) computes the ordinary Small choice on the same bytes. For dense model winners of at least 4 KiB, it prefers Zstandard 19 if the result fits. Otherwise it tries Brotli 11, normalizing relative addresses when the branch probe succeeds. Tag 14 represents Brotli and tag 15 adds the reversible address transform. If both trials are larger it keeps the original representation. This bounds the payload for matching frame boundaries. File metadata, cross-file deduplication and recovery features differ from a complete v6 archive. The stable app neither writes nor opens this lab format.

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

For incremental `pack` and `unpack`, **keep the exact uncompressed base**. The raw-base reader checks its SHA-256 before restoring a single byte and rejects a missing, extra or changed base. To work directly with a compressed base, see [automatic backup choice](#automatic-backup-choice) and the [scheduled reader's validation order](#scheduled-recovery-from-a-single-base-pass). The program stages output beside the destination, then publishes it only after validation. It refuses to replace an existing file. The hashes detect accidental damage. They cannot establish who created the archive. An archive can request up to 64 GiB of output, so check available disk space.

## What it tests

- **Distant matches.** FastCDC uses a 32 KiB minimum, 128 KiB target and 512 KiB maximum. Chunk boundaries can realign after an insertion. The writer indexes up to 131,072 distinct SHA-256 keys, base first, and keeps the first offset for each. Later chunks can still match retained entries after the index fills. Every match is checked by rereading and comparing all bytes. This trades random disk reads for a smaller memory footprint. A large base can fill the entire index.
- **Incremental backups.** Matches point directly to byte ranges in the raw base or in previously decoded output. A history range must end at or before the current output position. There are no recursive references. The final SHA-256 covers all reconstructed bytes in order. The two input files must stay stable during the operation.
- **16-bit numeric data.** A probe of up to 4 KiB checks for nearby little-endian values. The writer tries modulo-65,536 differences with separate low and high byte planes, preserves any odd tail, and compares the compressed result with normal Zstandard level 3 and raw bytes. The transform reverses by adding the differences in order.
- **Dictionary training.** For targets of at least 1 MiB, `train` samples 256 evenly spaced 2 KiB regions and trains a Zstandard dictionary of up to 16 KiB. Each literal can also try compression with that dictionary. The program writes two temporary candidates and keeps the trained one only when its complete file, including the dictionary, is smaller. Allow scratch space for both. Training can expose target samples inside the archive.

## Current writer and incremental revision 3

**The ordinary standalone pack and train commands use revision 2.** For normal creation and target training, the writer groups adjacent unmatched chunks into literal records up to 512 KiB. It flushes each group before a reference. The index keeps the individual chunk boundaries. A history reference can therefore point into an earlier grouped record. This gives Zstandard a larger context without changing the decoder. The `baseline` command disables grouping and reproduces the previous revision 2 encoding policy.

**Incremental creation uses revision 3.** The [patch module](crates/engine/examples/v7_research/patch.rs) tries a local dictionary for each changed chunk. Exact whole-chunk base and history matches keep their existing representation. For the remaining chunks, the encoder follows these steps.

1. Split the base chunks into smaller FastCDC regions with 1, 4 and 16 KiB minimum, target and maximum sizes. Save the first endpoint for up to 262,144 distinct cut hashes.
2. Look for matching endpoints in a changed target chunk. Their median displacement predicts where similar data may now be. A hash hit only chooses a dictionary. It never directly substitutes base bytes.
3. Read a bounded window around that prediction. Its length is the minimum of the target chunk length plus 32 KiB, 512 KiB and the base size. Skip a window whose prefix would identify a formatted Zstandard dictionary.
4. Try the target with those raw dictionary bytes at Zstandard level 3. Keep it only if the frame and its 12-byte range descriptor together beat the best literal. A stored dictionary trained on the current target can still win in `train` mode. Incremental mode keeps individual chunks separate to preserve exact-base matching and local alignment.

With a base, `baseline` produces the old revision 2 exact-reference encoding. Both paths rehash the base before publishing to detect changes after indexing. Use immutable snapshots for both inputs. The digest check cannot make live files into consistent snapshots.

### Reader and recovery review

The reader accepts revisions 1, 2 and 3. Only revision 3 permits tag 9. It requires a raw base verified by SHA-256, checks offset arithmetic and dictionary length before allocation, bounds decoded data per record, then checks the final SHA-256, CRC and end of stream before publishing. Tests cover invalid ranges, missing and altered bases, disallowed tags under older headers and a mismatched output digest even with a valid outer CRC.

**Decision.** Keep revision 3 out of production. A lost base makes the incremental file unusable. One corrupt record prevents whole-file recovery, and this prototype has no per-member index, repair records, password protection or authenticated manifest. A recovery workflow would need independently restorable full backups, redundant verified base storage and a tested way to locate each base by its digest. Readers would need format and resource-limit review on independent systems before a production version change.

## Revision 2 filter selection

The [filters](crates/engine/examples/v7_research/filters.rs) read up to 4 KiB of header data to select a candidate. The encoder measures the complete candidate payload after Zstandard level 3, including any parameter byte. It keeps the candidate only when it beats both raw storage and the best existing compressed form. A trained dictionary can still beat the selected payload. Each tag uses the same nine-byte record header.

- **x86 PE and ELF.** Identify 32-bit or 64-bit x86 by its machine identifier. Tag 6 uses the [v6 relative-address permutation](crates/engine/src/qf/branch.rs) within each chunk. The transform checks the remaining operand length, uses a bounded signed displacement interval and deterministically skips overlapping markers. The inverse works on arbitrary data. There is no extra parameter byte.
- **SQLite.** Recognize the database header and a valid 512–65,536 byte page size. Tag 7 stores the base-two page-size exponent (9–16) before the compressed bytes. Each byte after the first page span is replaced by its difference modulo 256 from the byte one page earlier in this chunk. Backward subtraction followed by forward addition preserves partial pages. Use a closed, stable snapshot of the database.
- **16-bit raster.** For other inputs, a sample of adjacent 16-bit little-endian values detects smooth changes. Tag 8 carries a leading alignment byte (0 or 1). Zigzag encoding maps signed modular differences to unsigned words. The bits from groups of eight values are stored in sixteen separate planes. A partial final group and any unaligned prefix are preserved verbatim. Chunk boundaries can be odd.

To disable these additions, use the `control` operation in place of `pack`. It emits a revision 1 stream. The new reader accepts both revisions and rejects new tags inside old streams. Tests verify reversal at boundary values and reject altered filter payloads even when the outer CRC is recomputed.

### Stream layout

All numbers use little-endian unsigned encoding. The eight-byte header `51 37 4c 41 42 0d 0a 02` identifies revision 2. Revision 1 ends in `01`. Incremental revision 3 ends in `03` and requires the base-present flag. Next come the decoded length (u64), a base-present flag (u8), the 32-byte base SHA-256 when present, and the dictionary length (u32) and bytes.

Each record contains a tag (u8), decoded length (u32), payload length (u32) and payload bytes. Tags 0–3 denote raw, Zstandard, transformed Zstandard and dictionary Zstandard. Tags 4–5 contain an eight-byte offset into the base and prior output, respectively. Revision 2 also permits filter tags 6–8 as described above. Revision 3 adds tag 9 with a base offset (u64), dictionary byte length (u32, 1 through 524,288) and the compressed frame. Only the last record can decode to fewer than 32 KiB. Records stop at the declared output length. A 32-byte output SHA-256 and CRC-32 over all preceding archive bytes follow. The reader rejects trailing bytes.

## New Windows x64 comparisons

### Public package updates

[All trials](crates/engine/examples/v7_research/versions.csv) · [Benchmark runner](crates/engine/examples/v7_research/compare.py)

Each pair uses two published source archives from the local Cargo cache. We removed only the outer gzip layer, preserving TAR headers, package paths and content. These five version pairs were separate from the earlier filters and Silesia tests. They represent source packages, a narrow workload. The CSV contains hashes of both inputs, per-process peak working sets, input bytes encoded by each dictionary or base reference and the combined retained size.

| Package and versions | V6 standalone | V7 before grouping | V7 grouped | V7 exact delta | V7 dictionary delta | Raw base + dictionary delta |
|---|---:|---:|---:|---:|---:|---:|
| libc 0.2.190 → 0.2.191 | ✅ 714,519 | 845,456 | 809,547 | 802,012 | ✅ 62,961 | 5,014,001 |
| quick-xml 0.41.0 → 0.42.0 | ✅ 222,624 | 262,323 | 241,747 | 262,355 | ✅ 226,453 | 1,649,813 |
| brotli 9.0.0 → 9.1.5 | ✅ 804,486 | 922,470 | 900,696 | 419,112 | ✅ 73,676 | 4,693,452 |
| windows-sys 0.60.2 → 0.61.2 | ✅ 2,415,069 | 2,756,271 | 2,700,870 | 2,313,974 | ✅ 217,228 | 18,665,612 |
| lzma-rust2 0.25.0 → 0.26.1 | ✅ 235,352 | 264,375 | 248,823 | 264,407 | ✅ 9,445 | 1,326,821 |

Values are bytes. Checks compare standalone archives with each other and incremental transfers with each other. Both deltas require the raw base, counted once in the final column for the new delta. The base and delta together exceed the standalone v6 archive for every pair. The incremental transfer alone was smaller than standalone v6 on four of five updates. The quick-xml delta cost 3,829 bytes more than v6. Training a separate target dictionary failed to reduce any grouped result after paying its storage cost.

| Update | V6 create / restore ms | V7 grouped create / restore ms | Exact delta create / restore ms | Dictionary delta create / restore ms |
|---|---:|---:|---:|---:|
| libc | 15.0 / 10.4 | 22.9 / 12.3 | 31.3 / 15.2 | 53.0 / 15.9 |
| quick-xml | 10.3 / 8.6 | 10.8 / 7.5 | 13.3 / 9.0 | 17.6 / 9.2 |
| brotli | 19.7 / 11.0 | 24.0 / 13.8 | 28.4 / 15.2 | 39.7 / 15.4 |
| windows-sys | 24.6 / 14.6 | 58.0 / 29.4 | 90.0 / 37.2 | 157.2 / 38.9 |
| lzma-rust2 | 11.5 / 10.0 | 16.0 / 9.4 | 16.8 / 10.3 | 23.0 / 10.7 |

### Repeating the previous inputs

[General results](crates/engine/examples/v7_research/combined.csv) · [Profile results](crates/engine/examples/v7_research/combined-profiles.csv)

| Input | V6 bytes | V7 grouped bytes | V7 trained bytes | V6 create / restore ms | V7 grouped create / restore ms |
|---|---:|---:|---:|---:|---:|
| far.bin | 52,429,393 | ✅ 44,085,778 | ✅ 44,085,778 | 35.7 / 29.6 | 106.5 / 43.8 |
| edited.bin | 8,388,678 | ✅ 8,388,625 | — | 14.8 / 13.4 | 24.7 / 13.0 |
| dickens | ✅ 3,521,873 | 3,829,982 | 3,829,982 | 21.1 / 11.4 | 56.1 / 20.9 |
| mozilla | ✅ 18,236,102 | 19,017,729 | 18,982,674 | 39.6 / 22.1 | 225.4 / 76.8 |
| x-ray | ✅ 3,780,665 | 3,791,857 | 3,791,857 | 10.7 / 10.4 | 84.2 / 39.1 |
| xml | ✅ 603,365 | 694,360 | 694,360 | 11.4 / 9.4 | 20.1 / 11.5 |
| osdb | ✅ 3,486,832 | 3,605,954 | 3,538,311 | 20.8 / 13.6 | 43.5 / 20.3 |
| events.sqlite | ✅ 171,367 | 219,971 | 219,971 | 10.7 / 8.3 | 13.5 / 8.0 |
| raster16.bin | ✅ 627,418 | 687,480 | 687,480 | 9.5 / 8.5 | 24.5 / 14.1 |
| quarkfold.exe | ✅ 2,856,503 | 2,875,917 | 2,875,917 | 15.3 / 10.8 | 53.5 / 17.7 |

Checks mark the smallest standalone size. The edited synthetic file also took **1,201 bytes** as an incremental transfer with a verified 8,388,608-byte base. Keeping both costs **8,389,809 bytes**. These synthetic edits preserve most of the original data. V7 lacks filenames and archive metadata, which matters in the 53-byte standalone margin on that input.

### Method

The reference is the Windows x64 0.5.0 CLI with default threading and v6 Balanced. V7 uses a single-threaded example. Each setting had one warmup followed by six measured trials per package pair and four per earlier input, with setting order rotated. Each of the 340 measured restores and 70 warmups passed a byte comparison. Times are medians including process startup, I/O, base checks where applicable and integrity checks. Other development tasks ran on this machine during testing, so treat time differences as indicative. These are local trials, pending independent replication.

Build the example above and run the following with Python 3.11 or newer. The versions directory must contain both original `name-version.crate` downloads for every pair in the table. Substitute paths for the release binary, Silesia inputs and package directory.

```powershell
$bench = 'crates/engine/examples/v7_research/compare.py'
$v6 = 'release/quarkfold.exe'
$v7 = 'target/release/examples/v7_research.exe'
python -B $bench $v6 $v7 --versions path/to/crate-cache > versions.csv
python -B $bench $v6 $v7 --profiles $v6 > combined-profiles.csv
python -B $bench $v6 $v7 silesia/dickens silesia/mozilla silesia/x-ray silesia/xml silesia/osdb > combined.csv
```

## Earlier Windows x64 filter comparison (revision 2)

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

Run from the checkout with Python 3.11 or later. Substitute the release CLI path, example path and local corpus paths. Without public files the two generated tests still run. The command uses the chosen example binary. Use a historical checkout to reproduce older writer behavior. The current example includes filters and grouped literals.

```sh
python -B crates/engine/examples/v7_research/compare.py release/quarkfold target/release/examples/v7_research silesia/dickens silesia/mozilla silesia/x-ray silesia/xml silesia/osdb > results.csv
```

## Binary updates across two builds

[Measured rows](benchmarks/v6-followup/binaries.csv) · [Runner](benchmarks/v6-followup/binaries.py)

The source-package comparison above uses real third-party projects. This additional check uses QuarkFold's own CLI and desktop binaries from the [0.4.0](https://github.com/La2o/QuarkFold/tree/a25b05b9f309709d88813345a05574853a345363) and [0.5.0](https://github.com/La2o/QuarkFold/tree/dcb5ca401192e377fccd5c633fa29ae70f8cd43f) build artifacts. The tests ran on Windows. The platform column identifies the target binary. The benchmark handled executables as data. The full and delta columns measure bytes for the newer binary. A delta only restores with the older binary. All 96 timed restores and 24 warmups matched every byte.

| Build | File | V6 full | V7 full | Exact delta | Dictionary delta | Base + new delta |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| windows | quarkfold.exe | 2,856,503 | 2,875,917 | 2,802,261 | 592,296 | 7,069,608 |
| windows | quarkfold-desktop.exe | 5,818,438 | 5,886,110 | 5,186,245 | 949,831 | 13,861,959 |
| ubuntu | quarkfold | 2,913,732 | 3,098,795 | 2,967,514 | 495,796 | 7,141,492 |
| ubuntu | quarkfold-desktop | 7,749,946 | 7,979,997 | 7,077,452 | 1,276,250 | 18,923,202 |
| macos | quarkfold | 2,570,444 | 2,752,911 | 2,367,059 | 510,880 | 6,060,992 |
| macos | quarkfold-desktop | 5,454,869 | 5,723,785 | 4,330,876 | 834,607 | 12,184,159 |

V6 produced the smaller standalone copy in every case. The dictionary delta transferred 79–84% fewer bytes than v6 when the exact older file was already present. Keeping the base just for this purpose cost more storage in all six cases. These inputs come from the same project and may share more structure than unrelated binary backups.

To repeat, place each build's three original CI ZIPs in its own folder and pass the two directories in chronological order. The script expects QuarkFold-windows-latest.zip, QuarkFold-ubuntu-latest.zip and QuarkFold-macos-latest.zip. File digests are recorded in the CSV.

```sh
python -B benchmarks/v6-followup/binaries.py release/quarkfold.exe target/release/examples/v7_research.exe artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-binaries.csv
```

## Retaining two versions

[Raw measurements](benchmarks/v6-followup/retained.csv) · [Test runner](benchmarks/v6-followup/versions.py)

A user keeping two versions can compress the original too. We tested this by storing the first version as v6 Balanced and keeping either a full second v6 archive or a v7 delta. The delta path first extracted the older version to a fresh directory and then applied the patch. Four measured rounds alternated order after a warmup. All 88 measured restores and 22 warmups verified the resulting bytes. The delta path also compared the restored base.

| Newer file | Two v6 copies (bytes) | V6 base + v7 delta (bytes) | Storage saved | Full ms | Via base ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| libc-0.2.191 | 1,427,071 | 775,513 | +45.7% | 8.66 | 22.66 |
| quick-xml-0.42.0 | 444,593 | 448,422 | -0.9% | 7.59 | 16.24 |
| brotli-9.1.5 | 1,543,972 | 813,162 | +47.3% | 8.68 | 21.85 |
| windows-sys-0.61.2 | 4,832,350 | 2,634,509 | +45.5% | 12.60 | 48.29 |
| lzma-rust2-0.26.1 | 466,618 | 240,711 | +48.4% | 7.39 | 15.31 |
| windows quarkfold.exe | 5,517,309 | 3,253,102 | +41.0% | 10.08 | 126.41 |
| windows quarkfold-desktop.exe | 11,580,000 | 6,711,393 | +42.0% | 12.68 | 169.26 |
| ubuntu quarkfold | 5,791,141 | 3,373,205 | +41.8% | 9.75 | 29.58 |
| ubuntu quarkfold-desktop | 15,498,762 | 9,025,066 | +41.8% | 14.50 | 52.60 |
| macos quarkfold | 5,059,155 | 2,999,591 | +40.7% | 9.21 | 26.33 |
| macos quarkfold-desktop | 10,845,645 | 6,225,383 | +42.6% | 11.62 | 40.50 |

Storage for both versions fell by 40.7–48.4% on 10 of 11 pairs. The quick-xml pair grew by 0.9%. Restoring the newest file through the base was slower in every case and needed additional temporary space. Timings measure the sum of two sequential processes for delta recovery and one for direct extraction, including I/O. This comparison uses a compressed base on disk. It does not include a catalog or a remote download.

Use the same Cargo cache and binary build folders as above. The v6 reader for the benchmark was the public 0.5.0 Windows CLI.

```sh
python -B benchmarks/v6-followup/versions.py release/quarkfold.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-retained.csv
```

## Automatic backup choice

[Measured storage](benchmarks/v7-retention/results.csv) · [Runner](benchmarks/v7-retention/run.py) · [Implementation](crates/engine/examples/v7_research/retain.rs)

Use `retain` when you intend to keep the first version. It writes a full v6 Balanced archive for the first file. For the second, it tries another v6 archive and a revision 3 patch against the extracted base. Only a strictly smaller patch wins. The comparison counts complete files including headers, checksums and the patch's base digest. Both choices keep the same first archive. Each patch depends directly on that archive, with no chains. Supply an unused output stem. The program adds the extension and reports the saved path.

```sh
target/release/examples/v7_research retain previous.bin first
target/release/examples/v7_research retain current.bin second first.qfold

# If the result was second.q7lab
target/release/examples/v7_research recover second.q7lab restored.bin first.qfold

# If the result was second.qfold
target/release/examples/v7_research recover second.qfold restored.bin
```

The lab restores the chosen candidate and compares every byte with the source before publishing. It rejects invalid supplied bases. Patch recovery also rejects absent or mismatched bases without publishing a partial file. Keep a redundant copy of the base and track which patch belongs to it. There is no catalog. Only unencrypted v6 archives containing one root file qualify as bases. Recovery writes the bytes to a new path you supply. Creating both candidates, extracting the base and validating the result take extra time and temporary space.

### Storage measured with automatic selection

The development v6 engine and the lab ran on Windows against the same 11 pairs as above. Each pair ran once to check sizes and byte-for-byte recovery. The runner also checked that exactly one new archive was saved and matched the cheaper candidate. The CSV lists five source packages followed by the CLI and desktop for Windows, Ubuntu and macOS, in that order.

| Pairs | Two full v6 archives | Base plus selected file | Saved | Patches | Full copies |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 package updates | 8,714,604 | 4,908,488 | 43.7% | 4 | 1 |
| 6 binary updates | 54,292,012 | 31,587,740 | 41.8% | 6 | 0 |
| Total bytes | 63,006,616 | 36,496,228 | 42.1% | 10 | 1 |

All 11 recovered files matched. The full copy avoided the 3,829-byte penalty on quick-xml. These totals include one copy of each compressed base and exclude redundancy, filesystem overhead and scratch space. They apply to retaining two related versions. For a single snapshot, use standalone v6.

```sh
python -B benchmarks/v7-retention/run.py target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-choice.csv
```

## Recovering two versions with a bounded cache

[Recovery rows](benchmarks/v7-recovery/results.csv) · [Runner](benchmarks/v7-recovery/run.py)

The bounded-cache reader at `e8d463a` accepts the same archives. See [scheduled recovery](#scheduled-recovery-from-a-single-base-pass) for the later optimization. For a patch, it decodes the original v6 file directly into a seekable buffer and computes SHA-256 during that pass. It checks the v6 trailer and the patch's base digest before using a single base reference. This avoids opening an extracted file by its archive name and rereading the whole base to hash it. At most 32 MiB of base content stays in memory. Larger bases use an automatically removed temporary file in the private scratch directory from the first write. The memory cap applies only to base contents. There is still a staged output file and the decoder needs its own working memory. Creating the pair still needs temporary space to compare the two candidates.

### Recovery measurements

The 0.6.0 lab wrote every archive, including a separate full v6 copy for comparison. Both readers opened the same selected file. The reference column measures the 0.6.0 `recover` command. The new column measures the updated `recover` command. The full column measures the new reader restoring a standalone v6 copy. All three conditions include one process start, disk I/O and final publication. Each input had one warmup per method followed by six measured rounds covering every ordering. Times and peak process working sets are medians. ✅ marks the quickest restore in each row. Base scratch counts logical raw bytes written beyond the staged output, excluding filesystem overhead. For 0.6.0 each patch required one full raw base on disk. The updated reader reports whether the spool actually reached disk. The runner compared every output with the source and checked that no extra files remained.

| Input | Reference ms | New ms | Time saved | Full ms | Reference MiB | New MiB | Reference scratch bytes | New scratch bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 21.65 | 17.51 | +19.1% | ✅ 10.59 | 11.3 | 13.1 | 4,951,040 | 0 |
| crate quick-xml-0.42.0.tar | 9.63 | 9.52 | +1.1% | ✅ 9.36 | 7.1 | 7.1 | 0 | 0 |
| crate brotli-9.1.5.tar | 20.78 | 16.19 | +22.1% | ✅ 10.27 | 10.8 | 12.5 | 4,619,776 | 0 |
| crate windows-sys-0.61.2.tar | 50.86 | 47.43 | +6.7% | ✅ 15.28 | 25.9 | 39.3 | 18,448,384 | 0 |
| crate lzma-rust2-0.26.1.tar | 14.14 | 10.49 | +25.8% | ✅ 9.45 | 7.1 | 7.6 | 1,317,376 | 0 |
| windows quarkfold.exe | 136.31 | 24.90 | +81.7% | ✅ 12.36 | 14.9 | 16.3 | 6,477,312 | 0 |
| windows quarkfold-desktop.exe | 182.70 | 40.28 | +78.0% | ✅ 15.01 | 24.0 | 28.3 | 12,912,128 | 0 |
| ubuntu quarkfold | 29.19 | 23.78 | +18.5% | ✅ 11.48 | 16.0 | 16.7 | 6,645,696 | 0 |
| ubuntu quarkfold-desktop | 58.13 | 51.07 | +12.1% | ✅ 16.70 | 32.4 | 40.5 | 17,646,952 | 0 |
| macos quarkfold | 28.50 | 21.00 | +26.3% | ✅ 10.61 | 13.8 | 14.6 | 5,550,112 | 0 |
| macos quarkfold-desktop | 42.74 | 34.53 | +19.2% | ✅ 13.20 | 22.1 | 27.4 | 11,349,552 | 0 |
| synthetic large-update.bin | 78.51 | 72.17 | +8.1% | ✅ 25.57 | 39.4 | 39.2 | 37,748,743 | 37,748,743 |

**Every real patch recovered faster in this Windows x64 run.** Across ten patch cases, the median of the per-pair time reductions was 20.6%. The two Windows executables saw the largest gains. Omitting both, the sum of eight restore medians fell from 266.00 to 222.02 ms, a 16.5% reduction. All programs ran on one Windows PC. Ubuntu and macOS in this table identify binary inputs. These measurements include filesystem effects and do not isolate their causes.

A single recovery of each real patch previously required writing 89,918,328 raw base bytes in total. All ten bases fit the new cache. The median of the ten working-set increases was 1.7 MiB. The largest increase was 13.4 MiB on windows-sys. Restoring the full v6 archive was still faster on all ten. The quick-xml control chose v6 in both builds. Its small timing difference may be noise.

The last row is a separate synthetic check. It moves the last 4 MiB of a deterministic input of 36 MiB plus 7 bytes to the start and inserts five bytes. This tests backward references when the base exceeds the cache limit. Both readers needed a raw base file. All 216 timed restores and 36 warmups matched byte for byte. The 11 real source pairs, selections and full archive sizes matched the earlier storage trial.

To reproduce, build the release example at tag `v0.6.0` and at commit `e8d463a` with `cargo build --locked --release -p quarkfold-engine --example v7_research`. Keep separate copies of the two executables. Use the Cargo cache and binary folders from the two-version trial.

```sh
python -B benchmarks/v7-recovery/run.py previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-recovery.csv
```

## Scheduled recovery from a single base pass

[Reader](crates/engine/examples/v7_research/stream.rs) · [Reproduction script](benchmarks/v7-recovery/run.py) · [Measured rows](benchmarks/v7-recovery/stream.csv)

The `c7d680d` lab reader plans which base spans each revision 3 patch needs. It validates record lengths, reference arithmetic, output bounds, the patch CRC and end of stream before decoding. Each record has a unique destination range in the staged output. Sorting by the last base byte needed lets a single forward v6 decode serve overlapping, repeated and backward requests. A rolling buffer keeps up to 512 KiB of history after compaction. Including batching space, its live length stays below 2 MiB. Up to three v6 workers run during recovery.

This saves the raw base file but changes when validation occurs. The staged output can receive data before the base digest has been verified. The reader checks all requested ranges against the indexed base length before writing, checks the v6 trailer and SHA-256 of the entire original, and checks the final length and digest of the reconstructed file before publication. When writes arrive out of order, it reads the remaining unhashed suffix of the staged output sequentially. Failures discard the private scratch directory and leave the requested destination untouched.

The schedule allows up to 16,384 spans, 8 MiB of stored payloads and 512 MiB of output. A larger patch, a history dependency, an embedded dictionary or an older revision goes through the seekable reader described above. No archive format change is required. The ordinary `unpack` command with a raw base still verifies that base before applying records.

### Comparing scheduled recovery with the bounded cache

✅ marks the fastest median in each row. All runs used one Windows x64 machine. The reference is the bounded-cache lab from commit `e8d463a`. It also created all the test archives. The candidate at `c7d680d` reads those same archives. Full v6 uses the candidate's normal standalone recovery path. This uses the same six run orders, warmup policy and measurements as the earlier trial. The 36 MiB test moves one block. A second synthetic case permutes 24 unique 4 MiB blocks of a 96 MiB base and inserts five bytes after each block.

| Input | Cache ms | Scheduled ms | Time saved | Full v6 ms | Cache MiB | Scheduled MiB | Cache scratch bytes | Scheduled scratch bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 17.31 | 15.42 | +10.9% | ✅ 9.69 | 13.1 | 10.7 | 0 | 0 |
| crate quick-xml-0.42.0.tar | 8.52 | ✅ 8.26 | +3.1% | 8.29 | 7.1 | 7.1 | 0 | 0 |
| crate brotli-9.1.5.tar | 15.37 | 13.61 | +11.5% | ✅ 9.63 | 12.5 | 10.3 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 44.63 | 41.48 | +7.1% | ✅ 13.88 | 39.3 | 16.8 | 0 | 0 |
| crate lzma-rust2-0.26.1.tar | 9.50 | 8.98 | +5.5% | ✅ 8.36 | 7.5 | 7.6 | 0 | 0 |
| windows quarkfold.exe | 23.71 | 20.23 | +14.7% | ✅ 11.22 | 16.3 | 13.5 | 0 | 0 |
| windows quarkfold-desktop.exe | 37.60 | 32.64 | +13.2% | ✅ 13.43 | 28.3 | 18.0 | 0 | 0 |
| ubuntu quarkfold | 23.17 | 19.82 | +14.5% | ✅ 10.91 | 16.7 | 12.9 | 0 | 0 |
| ubuntu quarkfold-desktop | 49.06 | 42.23 | +13.9% | ✅ 15.58 | 40.5 | 22.5 | 0 | 0 |
| macos quarkfold | 20.16 | 17.88 | +11.3% | ✅ 10.37 | 15.0 | 12.9 | 0 | 0 |
| macos quarkfold-desktop | 33.10 | 29.45 | +11.0% | ✅ 12.37 | 27.4 | 17.0 | 0 | 0 |
| synthetic large-update.bin | 69.76 | 59.08 | +15.3% | ✅ 24.68 | 39.2 | 30.9 | 37,748,743 | 0 |
| synthetic seek-update.bin | 165.31 | 197.52 | -19.5% | ✅ 44.69 | 53.1 | 43.8 | 100,663,296 | 0 |

All ten real patches took less time to recover with the schedule. The median per-pair reduction was 11.4%. Nine used less peak memory. The largest median peak working set among real patches fell from 40.5 to 22.5 MiB. The quick-xml control used a standalone v6 archive in every method, so its sub-millisecond differences should be treated as noise. Full v6 restored every patch target faster.

Both large cases avoided an extra raw base file. The 36 MiB case took 15.3% less time. **The 96 MiB case took 19.5% longer**, even though peak memory fell from 53.1 to 43.8 MiB. Scattered writes and an extra sequential read of staged output can offset the saved base I/O. This is a reason to keep testing before enabling incremental restore in the app. Repeated reads of the base are gone on the scheduled path, but substantial work remains to decode and hash the base, apply patch records and hash the target. All 234 timed restores and 39 warmups reproduced the original file bytes.

Build the example as above at both [e8d463a](https://github.com/La2o/QuarkFold/commit/e8d463a) and [c7d680d](https://github.com/La2o/QuarkFold/commit/c7d680d). Place each build in a separate location. Run the new script with the same Cargo cache and binary inputs as the earlier trials.

```sh
python -B benchmarks/v7-recovery/run.py --stream cache/v7_research.exe scheduled/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-stream.csv
```

### Overlapping base verification

The [next lab reader](https://github.com/La2o/QuarkFold/commit/ba98bc7) verifies the base on a separate thread while reconstructing the target. It circulates two 256 KiB buffers and waits for the complete SHA-256 result before publishing. The tests include empty and unused bases, a missing archive, a bad digest after all output was staged and overlapping ranges.

- **Compared with the [bounded cache](benchmarks/v7-recovery/pool-vs-cache.csv)**, all ten real patches recovered faster. The median of the ten per-pair time changes was −17.7%. The corresponding peak memory change was −16.1%. Nine used less memory.
- **Compared with the [single-threaded checksum](benchmarks/v7-recovery/pooled.csv)** on the same schedule, time fell another 6.8% at the median and peak memory grew 4.1%. These are separate comparisons with different baselines. Each used 234 timed restores and 39 warmups, all verified byte for byte.
- **Standalone v6 still restored every target faster** in the direct cache comparison. In this earlier run the 96 MiB permutation took 12.4% longer than the cache, although it avoided writing 96 MiB of base data. The [next comparison](#reading-nearby-references-in-target-order) revisits this case. Both methods still stage the output. The v7 reader remains separate from the app.

The table shows the direct cache comparison. ✅ marks the lowest median for time and for patch-reader peak memory. The quick-xml control used full v6 throughout and is excluded from the patch summaries. The last two synthetic cases are also excluded.

| Input | Cache ms | Two buffers ms | Full v6 ms | Cache MiB | Two buffers MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 16.92 | 14.01 | ✅ 9.82 | 13.06 | ✅ 11.22 |
| crate quick-xml-0.42.0.tar | 8.34 | 8.29 | ✅ 8.28 | ✅ 7.12 | 7.13 |
| crate brotli-9.1.5.tar | 15.49 | 12.74 | ✅ 9.52 | 12.45 | ✅ 10.81 |
| crate windows-sys-0.61.2.tar | 44.03 | 39.26 | ✅ 13.83 | 39.29 | ✅ 17.32 |
| crate lzma-rust2-0.26.1.tar | 9.71 | 8.82 | ✅ 8.40 | ✅ 7.55 | 8.21 |
| windows quarkfold.exe | 23.54 | 19.38 | ✅ 10.97 | 16.32 | ✅ 14.20 |
| windows quarkfold-desktop.exe | 37.12 | 30.19 | ✅ 13.48 | 28.32 | ✅ 18.59 |
| ubuntu quarkfold | 22.92 | 18.81 | ✅ 10.97 | 16.73 | ✅ 13.69 |
| ubuntu quarkfold-desktop | 49.25 | 39.90 | ✅ 15.82 | 40.51 | ✅ 23.03 |
| macos quarkfold | 19.85 | 16.62 | ✅ 10.30 | 14.67 | ✅ 13.19 |
| macos quarkfold-desktop | 33.42 | 27.21 | ✅ 12.47 | 27.40 | ✅ 17.53 |
| synthetic large-update.bin | 67.49 | 53.03 | ✅ 24.16 | 39.16 | ✅ 31.28 |
| synthetic seek-update.bin | 165.11 | 185.62 | ✅ 44.83 | 53.14 | ✅ 44.33 |

To repeat, run the preceding command with the `ba98bc7` example as the second executable. Use `e8d463a` first for the direct comparison or `c7d680d` first to isolate the worker. All three comparisons used identical input hashes and archive sizes.

### Reading nearby references in target order

[Implementation](crates/engine/examples/v7_research/stream.rs) · [Measured rows](benchmarks/v7-recovery/scatter.csv) · [Runner](benchmarks/v7-recovery/run.py)

The reader at `d0b59be` first computes how much base history it would need to produce every output chunk in file order. For each required range, it measures the distance back to the start of that range from the highest base offset needed so far. If the maximum fits in 2 MiB, the reader can write and hash the whole result in one forward pass. This avoids rereading the staged output for slightly displaced chunks. Including incoming bytes and space between compactions, the rolling window holds less than 3.5 MiB of live data.

For more distant references, the reader keeps its original schedule by base offset. A separate writer combines adjacent output chunks using two reusable 1 MiB buffers. It finishes before the final output verification pass. This path still rereads any suffix it could not hash in order. Both paths keep the same limits on records, encoded payloads and staged output. Tests exercise the exact history threshold and one byte beyond it, write errors, a bad final digest and cleanup.

The table compares the bounded cache (`e8d463a`), the two-buffer base checksum (`ba98bc7`), the new reader and standalone v6. The two-buffer reader created all test archives. On one Windows x64 PC, each method ran eight timed rounds after one warmup. The four methods occupied each position twice. Medians include process startup and disk I/O. ✅ marks the fastest time and the lowest peak working set among the three patch readers. The last column counts bytes the new reader reread from the staged output. The quick-xml control uses full v6 throughout.

| Input | Cache ms | Two buffers ms | New ms | Full v6 ms | Cache MiB | Two buffers MiB | New MiB | Reread bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 16.95 | 14.00 | 13.71 | ✅ 9.64 | 13.06 | 11.24 | ✅ 10.85 | 0 |
| crate quick-xml-0.42.0.tar | 8.16 | 8.16 | 8.25 | ✅ 8.14 | ✅ 7.11 | 7.13 | 7.12 | — |
| crate brotli-9.1.5.tar | 15.45 | 12.49 | 12.49 | ✅ 9.34 | 12.46 | ✅ 10.81 | 10.84 | 0 |
| crate windows-sys-0.61.2.tar | 43.61 | 38.03 | 32.48 | ✅ 14.00 | 39.29 | ✅ 17.33 | 19.33 | 10,956,439 |
| crate lzma-rust2-0.26.1.tar | 9.33 | 8.60 | 8.58 | ✅ 8.16 | ✅ 7.57 | 8.14 | 8.19 | 0 |
| windows quarkfold.exe | 23.00 | 19.07 | 19.02 | ✅ 10.95 | 16.32 | ✅ 14.18 | 14.76 | 0 |
| windows quarkfold-desktop.exe | 36.72 | 29.80 | 29.96 | ✅ 13.37 | 28.32 | ✅ 18.58 | 18.58 | 0 |
| ubuntu quarkfold | 22.73 | 18.40 | 18.46 | ✅ 10.79 | 16.75 | ✅ 13.41 | 13.64 | 0 |
| ubuntu quarkfold-desktop | 49.14 | 39.36 | 38.89 | ✅ 15.36 | 40.49 | ✅ 23.04 | 23.51 | 0 |
| macos quarkfold | 19.77 | 16.24 | 16.22 | ✅ 10.20 | 14.76 | ✅ 13.21 | 13.22 | 0 |
| macos quarkfold-desktop | 32.72 | 26.94 | 26.44 | ✅ 12.19 | 27.44 | ✅ 17.55 | 19.02 | 0 |
| synthetic large-update.bin | 68.96 | 52.47 | 47.14 | ✅ 24.00 | 39.14 | ✅ 31.09 | 33.10 | 33,552,694 |
| synthetic seek-update.bin | 169.66 | 179.66 | 130.57 | ✅ 43.22 | 53.12 | ✅ 44.35 | 46.35 | 92,247,429 |

**The 96 MiB permutation now recovers faster than both earlier patch readers.** The median fell from 179.66 ms with the two-buffer reader to 130.57 ms, a 27.3% reduction. The cache took 169.66 ms. The two write buffers cost about 2 MiB more peak memory than the previous schedule. The new reader still avoided a raw base file. The 36 MiB move took 47.14 ms, down from 52.47 ms with the two-buffer reader. Both synthetic cases still needed substantial output rereads.

Among the ten real patches, nine avoided output rereads entirely. The windows-sys patch still read 10,956,439 output bytes but recovered 14.6% sooner than with the two-buffer reader. Across all ten, the median per-pair time changed by only −0.24% and peak memory by +1.15% relative to the two-buffer reader. Small differences may be noise. Against the original cache, all ten recovered faster with a median time reduction of 19.0%. Median peak memory fell by 17.8% using the same per-pair calculation. Full v6 remained the quickest restore on every input. Both synthetic cases and quick-xml are excluded from these patch summaries.

All 416 timed restores and 52 warmups matched the expected file bytes, and no scratch files remained. Build the three example versions separately with the earlier release command. Supply the old cache binary with `--cache-reader` and the pooled binary first, followed by the new binary. The CSV labels these readers `cache`, `old` and `new`. The `full` rows are standalone v6 restores using the new executable. Only the new patch path reports the output reread count.

```sh
python -B benchmarks/v7-recovery/run.py --stream --cache-reader cache/v7_research.exe pooled/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-scatter.csv
```

### Repeat with the integrated build

The [repeat](benchmarks/v7-recovery/scatter-repeat.csv) used the [integrated release-mode build](https://github.com/La2o/QuarkFold/commit/d0b59be16d3f1c0d400c8f968931d3433084450f) and the same four-way command. All 416 timed restores and 52 warmups passed. All source hashes and archive lengths matched the first series.

| Input | Cache ms | Two buffers ms | New ms | Full v6 ms | Two buffers MiB | New MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 36 MiB move | 68.52 | 52.06 | 47.16 | ✅ 23.90 | ✅ 31.29 | 33.48 |
| 96 MiB permutation | 169.26 | 180.48 | 130.10 | ✅ 43.47 | ✅ 44.34 | 46.35 |

The permutation took 27.9% less time than the two-buffer reader, again costing about 2 MiB more peak memory. Among the ten real patches the median time reduction was 0.35% and peak memory increased 0.32% relative to that reader. Nine again avoided output rereads. Full v6 was fastest on every patch target in both series. See the [cross-platform check](benchmarks/selection-070/README.md#cross-platform-check) for the same permutation on Windows and Ubuntu.

### Deferring early output in a bounded queue

[Implementation](crates/engine/examples/v7_research/stream.rs) · [Test runner](benchmarks/v7-recovery/run.py) · [All timed restores](benchmarks/v7-recovery/deferred.csv)

The previous reader kept up to 2 MiB of base history to handle backward references. A small dictionary could still force scattered output writes if it was needed much later. The new reader orders requests by the end of each base range and keeps 512 KiB of history after compaction. Before recovery it simulates the destination order. If early results never occupy more than 512 KiB in total, it can hold them until their turn and hash the entire output as it writes. Otherwise it uses the existing scattered writer and verifies any remaining suffix in a sequential pass. The queue limit is separate from the frame buffers, checksum worker, rolling window and decoder memory.

The patch decoder reuses a Zstandard context and output buffer, passing the exact base slice for each call. Restoration uses up to two v6 decoder workers and applies ready records between 256 KiB checksum submissions. The same archive bytes go through every reader. A mismatched digest or checksum still prevents publication. Tests cover exactly 512 KiB queued and one additional byte, reused dictionaries with corrupted input, and failed staged writes.

We repeated the earlier four-way trial with [d0b59be](https://github.com/La2o/QuarkFold/commit/d0b59be) as the previous reader. The cache comparison still uses [e8d463a](https://github.com/La2o/QuarkFold/commit/e8d463a). Each file used the same baseline-created archives, eight balanced rounds per method and a discarded warmup. The table shows Windows x64 medians. ✅ marks the fastest of the four restore times and the lowest peak working set among the three patch readers. The last two columns show logical output bytes reread for verification. All methods used a standalone v6 archive for quick-xml.

| Input | Cache ms | Previous ms | New ms | Full v6 ms | Cache MiB | Previous MiB | New MiB | Previous reread | New reread |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| crate libc-0.2.191.tar | 16.25 | 13.19 | 11.23 | ✅ 9.40 | 13.05 | 10.81 | ✅ 10.34 | 0 | 0 |
| crate quick-xml-0.42.0.tar | ✅ 8.07 | 8.08 | 8.09 | 8.16 | 7.12 | 7.10 | ✅ 6.95 | — | — |
| crate brotli-9.1.5.tar | 14.73 | 12.23 | 11.07 | ✅ 9.16 | 12.45 | ✅ 10.80 | 11.01 | 0 | 0 |
| crate windows-sys-0.61.2.tar | 42.00 | 31.52 | 21.86 | ✅ 13.13 | 39.29 | 19.28 | ✅ 14.42 | 10,956,439 | 0 |
| crate lzma-rust2-0.26.1.tar | 9.28 | 8.46 | ✅ 7.93 | 7.98 | ✅ 7.57 | 8.17 | 8.26 | 0 | 0 |
| windows quarkfold.exe | 22.65 | 18.70 | 15.33 | ✅ 10.75 | 16.33 | 14.80 | ✅ 12.64 | 0 | 0 |
| windows quarkfold-desktop.exe | 36.08 | 29.15 | 22.22 | ✅ 13.08 | 28.29 | 18.53 | ✅ 15.90 | 0 | 0 |
| ubuntu quarkfold | 22.13 | 17.86 | 14.49 | ✅ 10.53 | 16.74 | 13.48 | ✅ 12.30 | 0 | 0 |
| ubuntu quarkfold-desktop | 46.90 | 37.68 | 26.94 | ✅ 14.80 | 40.51 | 23.48 | ✅ 19.80 | 0 | 0 |
| macos quarkfold | 19.11 | 15.99 | 13.31 | ✅ 9.86 | 14.78 | 13.18 | ✅ 11.86 | 0 | 0 |
| macos quarkfold-desktop | 32.01 | 25.49 | 19.78 | ✅ 11.81 | 27.41 | 18.82 | ✅ 15.64 | 0 | 0 |
| synthetic large-update.bin | 65.62 | 46.02 | 42.83 | ✅ 22.54 | 39.15 | 33.08 | ✅ 31.01 | 33,552,694 | 33,552,694 |
| synthetic seek-update.bin | 162.37 | 128.98 | 121.11 | ✅ 43.27 | 53.13 | 46.33 | ✅ 42.74 | 92,247,429 | 92,247,429 |

The new reader never reread staged output on any of the ten real patch pairs. The largest change was windows-sys. The old schedule reread 10,956,439 output bytes. Deferring one early record avoided that read. Median time fell from 31.52 to 21.86 ms, and median peak memory fell from 19.28 to 14.42 MiB.

- **Compared with the previous reader**, all ten real patches recovered faster. The median per-pair time reduction was 18.5%. Peak memory fell on eight pairs, with a median reduction of 12.1% across all ten. Brotli used 0.21 MiB more and lzma-rust2 used 0.09 MiB more.
- **Compared with the cache**, the median time reduction was 33.4% and the median peak memory reduction was 24.6%.
- **Standalone v6 was faster on nine patches.** The remaining lzma-rust2 difference of 0.05 ms was too small to call a clear win. The quick-xml control and synthetic cases are excluded from the ten-pair summaries.
- **The 96 MiB permutation** fell from 128.98 to 121.11 ms and from 46.33 to 42.74 MiB of peak memory. It still needed a sequential verification read of 92,247,429 output bytes. The 36 MiB case also retained its previous output reread. Neither wrote an extra raw base file.

All 416 timed restores and 52 warmups matched their inputs byte for byte. Every source hash, base size, full archive size and selected archive size also matched the preceding trial. The candidate was built during the 0.7.0 development cycle with the PPMd dependency update before the separate LZMA decoder change. These bases use Balanced. The trial measures the combined reader changes on one Windows PC. It does not isolate the effect of each optimization.

Use the same input cache and binary folders as before. The CSV labels the `e8d463a` reader `cache`, the `d0b59be` reader `old`, the updated reader `new` and the standalone v6 restore using the updated executable `full`.

```sh
python -B benchmarks/v7-recovery/run.py --stream --cache-reader cache/v7_research.exe previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-deferred.csv
```

### Combined build repeat

The [combined development build](https://github.com/La2o/QuarkFold/commit/c90e5ea83e001f0f70c57c9744cf377195396aa9) repeated the trial with the final v6 codecs and delta filter. The [234 timed restores](benchmarks/v7-recovery/deferred-repeat.csv) used every ordering of the prior reader, new reader and full v6 once after warmup. All restored bytes matched. Source hashes and retained sizes matched the four-way trial above.

All ten real patches recovered faster again. Median per-pair time fell **17.8%** and median peak working set fell **11.1%** against the prior reader. Eight used less memory. Full v6 still restored nine faster. The 96 MiB permutation took 120.42 ms and 42.74 MiB, down from 128.78 ms and 46.33 MiB. To repeat this series, omit the cache reader argument and its path from the command above.

### Hashing completed output ranges

[Reader](crates/engine/examples/v7_research/stream.rs) · [Tables and raw trials](benchmarks/v7-prefix/RESULTS.md) · [Runner](benchmarks/v7-recovery/run.py)

The new lab reader reduced logical output reads **4.53% on the 96 MiB permutation** and **22.47% on the added 64 MiB grouped moves**. On the grouped moves it also reduced median recovery time by 7.12%. The 36 MiB move still needed the same reread. A single gap that closes only at the very end leaves no later writes to hash directly.

| Repeat | Patch bytes | Prior reread bytes | New reread bytes | Prior ms | New ms | Full v6 ms | Prior MiB | New MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 36 MiB move | 6,344 | 33,552,694 | 33,552,694 | 43.99 | 44.82 | ✅ 24.14 | 31.07 | 31.08 |
| 96 MiB permutation | 850,079 | 92,247,429 | 88,064,207 | 129.66 | 128.58 | ✅ 49.02 | 42.81 | 42.82 |
| 64 MiB grouped moves | 816,007 | 65,035,263 | 50,424,436 | 73.88 | 68.62 | ✅ 34.21 | 31.88 | 31.95 |

Each patch still requires its compressed base. Across both series, 486 timed restores and 81 warmups matched all input bytes. The ten real patches already avoided output rereads. Their median per-pair change in time on repeat was a 0.28% increase. Standalone v6 remained faster than the new patch reader on nine real patches and all three synthetic cases. The 96 MiB timing ranges overlap, so the reliable improvement there is fewer bytes reread. Peak working sets are in MiB. The two versions differ by less than 0.1 MiB on each synthetic case. File cache hits can make a logical reread cheaper than a physical disk read.

A wide permutation can exceed the 512 KiB queue. The previous scatter path hashed a contiguous prefix during recovery and reread the entire remaining suffix at the end. The new scatter writer resumes hashing every time a write closes a gap. The revision 3 bytes and the archive selection rule are unchanged.

The parser assigns disjoint output ranges that cover every byte exactly once. After any scheduled write, the smallest destination among the remaining spans is the first unwritten byte. A reverse pass records that boundary for each span, using the output length for the last one. Coalescing adjacent writes retains the last boundary. If a write begins at the next byte needed for SHA-256, the writer hashes its buffer and reads any previously written range up to that boundary. Otherwise the completed prefix cannot advance. Only the writer accesses the staging file while it works. Each byte enters the target hash in order exactly once.

Storage stays bounded. Each of at most 16,384 spans gains one 64-bit boundary. The two existing 1 MiB write buffers double as read buffers. There is no second output or raw base file. The reader still checks the patch CRC, all base data, the output length and both SHA-256 digests before publication. The new regression test covers two separate gaps with consecutive writes, including a gap larger than a single buffer.

Windows x64, Ryzen 7 9800X3D, Rust 1.100.1. Both builds used the same development engine library and release flags. The prior example came from `c1bb92a`. The updated example used Cargo’s captured Rust compiler arguments and identical linked dependencies in a separate output folder. Reproduce by building the example twice with the same engine, changing only the lab reader. The runner creates archives with the prior executable, verifies every restored byte and checks for leftover files. It discards one warmup per method and runs all six method orders once per pair. The first series overlapped other builds. The repeat adds a deterministic 64 MiB control moving the last 2 MiB to the front of each 8 MiB group.

```sh
python -B benchmarks/v7-recovery/run.py --stream --record-rereads --grouped previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-prefix.csv
python -B benchmarks/v7-prefix/report.py
```

Omit `--grouped` to rerun the first input list. The report script reads the committed CSV files and verifies their common source hashes and archive lengths against the previous combined build before regenerating the tables.

### Reading a short moved tail ahead

[Reader](crates/engine/examples/v7_research/stream.rs) · [Both tables and all trials](benchmarks/v7-rotation/RESULTS.md) · [Runner](benchmarks/v7-recovery/run.py)

In the final run each of ten real patches had a lower median recovery time than the prior lab reader. The median per-pair reduction was **13.2%**. The tradeoff was a **1.09 MiB** median per-pair increase in peak working set. Full v6 remained faster on nine of ten real patches and all three synthetic inputs. Quick-xml used the full archive fallback and is excluded from the patch counts.

The 36 MiB move improved from **44.67 to 35.43 ms** with peak working set rising from 27.07 to 31.15 MiB. Two harder controls were slightly slower. The 96 MiB permutation went from 125.40 to 126.23 ms and the 64 MiB grouped moves from 67.43 to 68.16 ms.

The **36 MiB move** kept its 6,344-byte patch and eliminated **33,552,694 logical output bytes reread**. The reader instead fetched 4,210,688 base payload bytes and 255 header bytes ahead of the normal pass. The 96 MiB and 64 MiB permutations still read 88,064,207 and 50,424,436 staged bytes respectively. All ten real patches already avoided rereads. These logical counts do not measure physical disk traffic.

The fast path applies to targets of at least 8 MiB that need scattered writes and whose spans in base order form two sorted output runs in reverse order. The leading output run can occupy at most a quarter of the target. Its required base range must fit both 8 MiB and a quarter of the target. The reader checks up to 256 frame headers for raw payloads covering that range. If the probe fails, recovery uses the original scatter schedule. On success, the reader starts with the prefetched bytes and rotates the schedule to write and hash everything in order. The normal pass still decodes and checks the entire base, comparing the prefetched bytes against the decoded stream. A mismatch aborts recovery. Patch CRC, both SHA-256 checks and publication rules are unchanged.

For ordered patches of at least 2 MiB, the writer now overlaps hashing and writing the target with decoding and verifying the base. Two 512 KiB buffers bound the additional queue. Smaller ordered jobs stay synchronous. Scatter jobs retain two 1 MiB buffers. Neither path needs a raw base file.

On Windows x64 with a Ryzen 7 9800X3D and Rust 1.100.1, both example builds used the engine and release dependencies from `423ab49`. The first trial used two 1 MiB buffers on the ordered path. The final trial halved their capacity. Each compared the prior reader, candidate and full v6 on identical inputs from the previous grouped run. All **504 timed restores and 84 warmups** passed byte comparison and cleanup checks. These warm-cache runs use a fresh process per restore and all six method orders per input. Each patch still needs the original compressed base. Archive selection and format bytes are unchanged.

Build the prior and final examples with the same engine. Use the cache and release folders from the earlier recovery trials. The second command validates the checked-in trials and regenerates the tables.

```sh
python -B benchmarks/v7-recovery/run.py --stream --record-rereads --grouped previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-rotation.csv
python -B benchmarks/v7-rotation/report.py
```

### Overlapping output writes and SHA-256

[Reader](crates/engine/examples/v7_research/stream.rs) · [Tables and raw measurements](benchmarks/v7-ordered-next/RESULTS.md) · [Byte comparison](benchmarks/v7-ordered-next/check_bytes.py)

The previous output worker alternated writes with hashing and rereading completed ranges. The new worker sends each contiguous output range to an independent SHA-256 thread in destination order. A decoder, writer and checksum worker share three 512 KiB buffers. The writer uses two extra 256 KiB buffers only when it has to reread staged data. That limits output buffer capacity to 1.5 MiB for ordered writes and 2 MiB for scattered writes. Small ordered outputs under 2 MiB stay synchronous. This does not change the base checksum worker, staged publication rules or patch format.

Before starting, the reader scans the schedule backwards to find the earliest base byte that each remaining group of references can still need. Where a reference fits entirely within the current piece and no earlier data is needed, it reads the dictionary directly from the decoded slice. It saves a suffix when a future dictionary crosses that boundary and compacts it only after enough input has arrived to amortize the copy. Overlaps, repeated references and short rotations retain the same bounds and validation.

The benchmark compares warm-cache recovery with the lab at `8711362` on Windows x64 with a Ryzen 7 9800X3D. Both builds used the same engine and release dependencies. The initial trial changed the output pipeline alone. The final run also used the dictionary change. Each pass used one warmup of each method and all six possible method orders per input. The timing includes process startup and output I/O. Peak memory is the process working set. Quick-xml falls back to a full v6 archive and is excluded from patch counts.

In the final run **nine of ten real patches** recovered faster than the previous v7 reader. The median change across pairs was **6.44% less time** and **0.05 MiB more peak memory**. The macOS CLI target took 1.34% longer on this Windows PC. The largest peak increase was 1.48 MiB for the Windows desktop target. Standalone v6 still restored nine real targets and all three synthetic controls faster.

| Synthetic move | Prior v7 | New v7 | Prior peak | New peak |
| --- | ---: | ---: | ---: | ---: |
| 36 MiB rotation | 35.98 ms | ✅ 30.25 ms | 31.09 MiB | ✅ 30.53 MiB |
| 96 MiB permutation | 124.97 ms | ✅ 118.75 ms | 36.80 MiB | ✅ 36.34 MiB |
| 64 MiB grouped moves | 68.97 ms | ✅ 61.94 ms | ✅ 27.94 MiB | 28.75 MiB |

Both runs passed all 504 timed restores and 84 warmups, including byte and cleanup checks. A separate writer comparison regenerated the base, full update and selected archive for all 14 pairs with each build. All 42 corresponding files matched byte for byte.

To reproduce, build the old and new examples with the same engine and use the release inputs from the preceding trial. The first command measures recovery, the second checks both writers, and the third validates the committed CSVs and regenerates both tables.

```sh
python -B benchmarks/v7-recovery/run.py --stream --record-rereads --grouped previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4 > local-ordered.csv
python -B benchmarks/v7-ordered-next/check_bytes.py previous/v7_research.exe target/release/examples/v7_research.exe path/to/crate-cache artifacts/release-a25b05b artifacts/release-dcb5ca4
python -B benchmarks/v7-ordered-next/report.py
```
