# QFold v6 archive format

## Indexed hybrid

QuarkFold 0.5.0 creates indexed v6 `.qfold` archives by default. Balanced combines [v5 file matching and indexing](QFOLD.md) with a rolling window of recent data. The Zarr chunk format is unchanged. [Earlier preview measurements](benchmarks/hybrid/README.md).

Select **Add → .qfold** in the desktop app. Enable password protection before choosing the destination. Open the archive, select files or folders, then choose **Extract selected**. New archives require a reader from 0.5.0 or later. Use ZIP for recipients with older versions. Version 0.2.0 reads unencrypted v5 and 0.2.1 adds encrypted v5.

These examples assume an input directory named `sample` and new output paths. Replace `sample/notes.txt` with a path from the listing.

```sh
cargo build --workspace --locked --release
cargo test --workspace --locked --release
python -B scripts/qfold_compat.py
target/release/quarkfold create sample.qfold sample
target/release/quarkfold test sample.qfold
target/release/quarkfold extract sample.qfold restored
target/release/quarkfold create compact.qfold sample --preset small --memory-mib 256
target/release/quarkfold create private.qfold sample --password
target/release/quarkfold list private.qfold --password
target/release/quarkfold extract private.qfold chosen --password --select sample/notes.txt
```

Passwords use the same age envelope and scrypt settings as encrypted v5. File contents, file names and the index are encrypted together. The CLI prompts privately. The password step alone uses about 128 MiB, independent of the archive size and worker budget.

For a selection, the reader seeks to the indexed ranges and walks backward through copy and dictionary references. It decodes the required sources first, verifies their checksums and writes only selected paths. A chain can span many frames. The development reader restores a selection in the order of its data, so copies of a file that fits in one frame no longer decode it again. Longer copies still do. With several threads it decodes up to four independent Small frames of the selection together. Unrelated data can remain unread, so run **Test** for a full integrity check. Legacy format switches are incompatible with hybrid creation.

The hybrid reuses the indexed directory and its SHA-256 digest, frame lengths, decoded CRC-32 checks and final size and checksum. These checks detect damage. They do not authenticate a sender.

### Choosing a preset

**Balanced** is the default. The reader writes slices of a verified frame straight to each destination and limits queued decoded data to about 24 MiB. History, compressed input, indexes, output buffering and codec memory are additional. The writer queues fewer large frames. [See the paired extraction and memory measurements](benchmarks/v6-tuning/TABLES.md).

**Small** favors archive size over speed. Choose **Small** in the desktop app or pass `--preset small` to the CLI. Passwords and selected extraction work in both presets.

Small keeps v5 file and section matching. In jobs below 1 GiB it first moves files of 64 KiB to 4 MiB next to earlier ones with similar content. It reads them once more for that and compares samples at positions that the content selects. A file joins the group that holds most of its samples, if at least a tenth, as long as the group stays within 4 MiB. Everything else keeps its order.

A file of at least 64 KiB, or a run of shorter files, stays in the current frame only if a quick Zstandard pass needs at least 1% less for it there. The limit is 5% if its numbers have another layout. Unrelated files can still use different codecs. Such shared frames hold at most an eighth of the job, between 1 and 4 MiB, so a small archive still opens on several cores. A run of shorter files can still fill a whole frame. Opening a single file or folder takes more work in return, since whole frames have to be decoded. Exact copies of a moved file follow it and take no space. Larger jobs keep their order and pack all files without a break. With `--memory-mib` below 96 they still use the sharing rule. Smaller jobs that are mostly large ZIP files are packed without a break too. Jobs with links keep their order. The maximum frame size is 4 MiB, reduced to 2 MiB when restricted to one encoding thread. The development writer also compares rolling-window patches for binary data. A patch wins only when its copy table, metadata and residual data together are smaller than the independent candidate. A selected file can therefore require earlier frames. Up to eight frames of history can occupy an additional 16 MiB on a single encoding thread or 32 MiB with larger frames. The writer bypasses restart-cache reuse for frames it marks as potential patch sources. [See the one-thread measurements](benchmarks/v6-serial/small/README.md).

Workers compare LZMA with PPMd for inputs of at least 4 KiB. Trying PPMd first on likely text, or LZMA with normalized addresses first on likely program code, can bound the other searches earlier. LZMA retains priority on ties. For frames of at least 1 MiB, a quick Zstandard pass measures how well each 64 KiB compresses. From 512 KiB on, a candidate stops if it would lose even with a rest of the frame that packs 20% better than similar parts did so far. Parts are similar if Zstandard needs at most twice as much for one as for the other and they hold about as much text. Any other part counts as half its Zstandard size. Depending on the data, the writer can also try reversible transforms before LZMA, numeric rows, packed four-symbol runs and Zstandard. Short samples can propose a byte grouping, which LZMA confirms on the same samples before a full pass. Short executable frames from 64 KiB up to 256 KiB can now use the same address transform as larger frames. For plain LZMA results at least 90% of the original size, Zstandard level 6 wins if it fits in the same space. Samples with uniformly high entropy and evenly spread bytes get a quick compression check first. If no part of such a frame compresses alone, only long repeats inside it can help, and Zstandard finds those without the slower searches. The writer stores raw bytes if no candidate saves space. It then compares the result with the frame that Balanced would write. The deeper searches of Balanced only run if its first result is at most 12.5% larger, or if Small's own result is plain Zstandard too. Automatic Small creation targets 256 MiB for workers.

For full v6 extraction and testing, the automatic queue target is 256 MiB in the development version and 128 MiB up to 0.15.1. The development reader budgets both frame buffers and reserves rolling history. When large model frames would stall at a low budget, it can use the space for absent history entries. Worker results may finish out of order. Each completed frame releases its model allowance while the data stays queued in archive order. It accounts for active PPMd models at 16 MiB each. For larger frames it budgets LZMA by dictionary size plus 64 KiB per worker. Smaller frames use a conservative model allowance. Raw frames reuse their input buffer. A mixed stream drains pending work as necessary before admitting a model. See the [first 0.6.0 restore measurements](benchmarks/v6-restore-060/README.md) and [follow-up measurements](benchmarks/v6-followup/README.md). The CLI accepts `--memory-mib 64` or `--memory-mib 128` to favor lower memory. These settings budget worker data only. Metadata, password derivation and process overhead can raise total memory above the target. [Compare restore time and peak working set](benchmarks/v6-roadmap/TABLES.md).

For uniform v6 frames of at least 256 KiB, a reused slot can keep its previous independent payload and CRC. This requires the same length and fill value and an exact check of every byte. It introduces no new frame type or cross-frame dependency.

### Restore budget

The CLI accepts `quarkfold create output.qfold input --preset small --restore-overhead 25`. The integer percentage ranges from 0 to 100 and defaults to 0. It only affects new v6 Small frames. Older v6 readers can decode the result. Checkpoints use a separate namespace for each nonzero budget.

For an ordinary Small payload of B bytes and an original frame of R bytes, the maximum new payload is `min(R, B + floor(B × percent / 100))`. This bounds individual payloads. Archive indexes and encryption have separate overhead. Frame boundaries and existing codec tags stay the same.

For a nonzero budget and an LZMA, transformed LZMA, Zstandard level 6 or PPMd winner, the encoder tries raw if it fits, then Zstandard level 19 with bounded tables. The writer keeps the level 6 result if level 19 is no smaller. If neither raw nor Zstandard fits and PPMd won, it tries the earlier candidate that PPMd displaced. Otherwise it keeps the ordinary Small result. This preference estimates decoder cost and adds creation work. [Measured time and size tradeoffs](benchmarks/single-restore/README.md).

### How it selects work

- Start with v5 whole-file and common-section detection. For groups of distinct, similarly matched files with very diverse sampled bytes, the rolling window can replace the full second scan. This shortcut only applies to files of 2 to 12 MiB with at least 16 MiB total and all files shortlisted. Thorough mode retains the full v5 scan.
- Balanced uses 3 MiB frames from 96 MiB of input and 4 MiB frames from 256 MiB. Smaller Balanced jobs and Fast use the v5 frame planner. Workers compress independently. A block can refer to any of the preceding eight frames, up to 32 MiB of history. The encoder samples four areas for byte diversity. Eligible frames use FastCDC with 4, 16 and 64 KiB minimum, target and maximum chunk sizes. Anchor hits are extended both ways by byte comparison. A reference must cover at least 4 KiB. A patch must cover at least 1/16 of its frame with references.
- Patches store only unmatched data plus copy instructions. The largest match identifies a potential dictionary. For compressible residuals, try the last 64 KiB of that source only if an 8 KiB probe predicts over 10% improvement. Keep the shared result only if it is smaller.
- For diverse blocks without enough matches, a fast compression pass checks for local repeats before choosing storage. Numeric rows can skip the general compression pass when prediction saves enough space. Four aligned slices test whether a 16-bit delta or a fixed-width shuffle is worth applying before ordinary compression. A separate probe looks for dense four-symbol runs. Text and binary probes adjust Zstandard match settings. These choices can miss better encodings.
- Workers decode independent frames in parallel. Ordered reconstruction applies the references before checking each decoded checksum. Only marked frames remain available as sources. The working set also includes worker buffers, pending tasks, indexes and compression contexts. Total process memory can exceed the requested worker memory target.

### Indexed stream layout

The v6 header is `51 46 41 52 0d 0a 1a 06`. The reader also accepts the indexed preview header `51 36 4c 41 42 0d 0a 02` in earlier `.q6lab` files. The single-stream example below uses a different layout and needs its own decoder. V6 uses v5 frame headers and retains the `QF5IDX` directory trailer. The top bit of the kind byte marks a possible history source. The remaining bits give an ordinary v5 representation, a patch (5), compressed numeric rows (6), a four-symbol run (7), normalized relative addresses (8), or the Small encodings (9–13). Compressed rows carry a little-endian 32-bit intermediate byte count followed by Zstandard data.

A four-symbol run starts with four alphabet bytes, then the prefix length and decoded run length as little-endian 32-bit integers. Each packed byte holds four alphabet indices, low bits first. The run length must be a positive multiple of four. If a prefix or suffix exists, a single Zstandard frame stores those bytes concatenated in that order.

Kind 8 stores Zstandard-compressed bytes with a reversible transform. Scan left to right for byte E8 or E9 with four following bytes. Interpret those four bytes as a signed little-endian displacement. For values from −2²⁷ through 2²⁷−1, add the zero-based frame position of the first displacement byte modulo 2²⁸ and map the result back into that same signed interval. For other values, leave the word unchanged. In both cases advance past the marker and all four following bytes to prevent overlapping operands. Decoding subtracts the position instead. The interval stays closed, so both scans take identical steps even on arbitrary non-code data. Verify the CRC on the original bytes.

Kinds 9–13 have no rolling dependencies. Kind 9 is a headerless LZMA stream with known output length, no end marker, properties byte 93 and dictionary size equal to the decoded frame length with a minimum of 4096 bytes. Kind 10 uses PPMd7, order 8, a 16 MiB model and the declared frame length instead of an end marker. Kinds 11, 12 and 13 use kind 9 after the relative address transform, v5 16-bit delta transform or v5 shuffle respectively. Kind 13 starts with a one-byte stride in the range 2–64 preceding the LZMA data. Reject unused compressed bytes and check the original bytes against the frame CRC.

A patch begins with a little-endian 16-bit copy count. Each copy gives a one-byte frame distance followed by three little-endian 32-bit fields for output offset, source offset and length. Copies must be ordered, in bounds and disjoint. The remaining gaps determine the exact literal length. A one-byte mode before the literals selects raw (0), plain Zstandard (1) or a Zstandard dictionary at distance mode minus one. The decoder rejects unavailable history and inconsistent lengths.

The 0.10.0 development reader can reconstruct a queued patch in parallel once all its sources have passed their checksums. The copy table and optional dictionary determine which earlier frames it needs. Output remains ordered. This scheduling change leaves the v6 layout unchanged. [Read the comparison](benchmarks/restore-010/README.md).

### Edits that copy compressed blocks

The development writer adds, removes and renames entries of a v6 archive without unpacking it. The layout does not change, so 0.5.0 and later can read the result.

- A block whose content stays the same is copied in its compressed form. If fewer blocks now lie between a patch and its sources, only the distances in the patch change.
- A block that loses bytes is decoded, cut and compressed again. So is a patch if one of its sources changed. It keeps its content and its own block, so later patches can still refer to it.
- If a removed file has exact copies, the first remaining copy takes over its content and its place in the directory.
- A file that shares sections with a removed file receives those sections. If it no longer refers to any other file, it becomes an ordinary file, and other files that shared the same sections refer to it.
- Entry numbers in partial references are updated. This changes a few bytes of the blocks that hold them, which are compressed again.
- Added files follow in new blocks after the original ones, and their entries come last in the directory. They can share content with each other as in a new archive.
- An added file that equals a file in the archive is stored as a copy of it. A copy can refer only to an ordinary file. If the archived file consists of partial references instead, the added one gets the same references, and only the sections that the archived file holds itself are stored again.
- The archive holds no checksums of whole files, so the writer decodes files of the same size and compares every byte. It decodes at most twice the size of the added files, or 64 MiB if that is more, and counts the blocks that patches refer to. An equal file that does not fit into this limit is not found and is stored in full. This can happen if many files have the same size.

The new archive contains no data of a removed file, except where a remaining file has the same bytes. New blocks and blocks that are compressed again use the Small models if the original has any, and otherwise the preset of the edit. The whole new archive is verified before it is saved, and the original stays as it is. An edit in place gives the original another name.

A password-protected v6 archive is read through its decrypted view, and no unpacked file is written to temporary storage. The new archive gets a new file key. Its history marks are kept as they are, because the writer cannot go back in an encrypted file to set them. A password for an unencrypted archive gives a protected copy.

A new file that only resembles one in the archive is stored in full. Many small additions leave many short blocks. Choose a preset to compress everything again. That needs the full rebuild, which unpacks the archive to temporary storage. Archives before v6 need it too, as do those with more than 1,000,000 operations in partial references or close to the limit of 1,048,576 blocks.

## Writer changes in 0.6.0 development

Small tries structured encodings early. Their sizes bound the LZMA and PPMd trials. Each trial can stop once its emitted output exceeds the best allowed size, since the encoder can only append bytes. Equal sizes retain the existing codec preference. The stored frame types and reader requirements are unchanged.

An optional local checkpoint directory lets the writer reuse compressed work after an interruption. Each lookup uses a source frame SHA-256 and compression level. A hit must decode independently, pass the current frame CRC and match every current input byte. The writer recomputes missing and damaged frames, raw frames and frames that depend on history. It rebuilds the index and archive on each attempt. A checkpoint is never required for extraction. Keep the directory private and outside source trees, and remove it when done. Password-protected creation excludes checkpoints.

## Original single-stream lab

This opt-in Rust example evaluates codec ideas for a future archive format. **Use the current QuarkFold release for backups.** The lab encodes a single byte stream with its own `Q6LAB` signature. The desktop app, ordinary CLI, Zarr plugin and published `.qfold` readers do not use this framing. Expect it to change or disappear. A lab stream has no file index, random access, encryption or recovery records.

## Run a controlled trial

From the repository root, use Rust and Python 3.12. [Prepare the corpus folders](BENCHMARKS.md#reproduce) or substitute paths to local regular files and directories. Run the following commands in PowerShell.

```powershell
cargo test --locked --release -p quarkfold-engine --example v6_lab
cargo build --locked --release -p quarkfold-engine --example v6_lab
$lab = 'target/release/examples/v6_lab.exe'
python scripts/v6_lab.py $lab artifacts/canterbury artifacts/silesia --runs 3 --threads 8 --memory-mib 256 --work artifacts > artifacts/v6.csv
```

On Linux and macOS the example executable is `target/release/examples/v6_lab`. Use distinct input names. Provide enough free space for the source TAR, the lab stream and the restored TAR. The input TAR must fit within 16 GiB and use paths representable by USTAR. Use only regular files and directories.

The [driver](scripts/v6_lab.py) sorts the inputs and stages one USTAR per dataset. It includes the root name and fixes permissions, owners and timestamps. Both encoders see the same bytes, with the same level, thread settings, framing and integrity checks. The control uses independent 1 MiB Zstandard level 3 blocks and stores blocks that would expand. The adaptive run uses the strategies below. These are **lab-to-lab** results. A direct comparison with indexed v5, a complete archiver or a standalone Zstandard stream would conflate these codec changes with layout and I/O differences.

The driver checks one warmup and alternates measured order. Each timed operation includes launching a fresh process, reading and writing files, framing and checksums. Creating the TAR, hashing it and comparing the restored TAR byte for byte are outside the timers. CSV rows include the TAR's SHA-256, method order, elapsed times, packed bytes, winning block counts and, on 64-bit Windows, peak process working sets. Inspect all samples before comparing medians. Adaptive encoding does extra work and can be slower or produce a larger stream.

## What changes in adaptive mode

1. **Block boundaries.** Streaming FastCDC chooses content-dependent cuts with a 128 KiB minimum, a 512 KiB target and a 1 MiB maximum. The last block may be shorter. Insertions can disrupt one cut and allow subsequent matching regions to align again.
2. **Repeat matching.** A sliding window indexes prior decoded blocks by their position. A CRC match only selects a candidate. The encoder compares every byte before emitting a backward distance. The decoder resolves references in order, sharing the previous block's storage.
3. **Shared history.** Each group can use the final 64 KiB of the preceding group's last decoded block as a raw Zstandard dictionary. A tail beginning with Zstandard's formatted dictionary magic is skipped. No external dictionary is needed.
4. **Representation choice.** The encoder first tries Zstandard level 3 and raw storage. For blocks of at least 512 bytes that still occupy at least 1% of their input, it screens possible filters on the first 16 KiB. It tries the best sample improvement on the whole block and retains it only when it beats the current result. The probe can miss structure later in the block.
5. **Parallel decoding.** Workers decompress literal blocks in a group against a shared immutable dictionary. The decoder then resolves references, validates lengths and checksums, and writes blocks in order. This permits references within a group without concurrent dependency traversal.

The [filters](crates/engine/examples/v6_lab/filters.rs) operate on bytes. There is no file-type promise. Page differencing subtracts the byte 4,096 positions earlier modulo 256 and reverses by adding it back. The branch filter recognizes x86-style E8/E9 byte patterns and adds the block-relative position after the four-byte operand modulo 2³². Both directions skip the operand. Coincidental patterns are reversible too. The 16-bit filter differences neighboring little-endian words modulo 2¹⁶. The 32-bit filter XORs neighboring bit patterns, preserving floating-point payloads exactly. Both distribute bytes into lanes and preserve unaligned prefixes and trailing partial words. The decoder uses the stored transform identifier and alignment.

## Limits and stream layout

The CLI accepts `control`, `adaptive` or `decode`, followed by an input file, new destination, thread count and memory target in MiB. Set 1–8 threads and 64–1024 MiB. For example, pass these arguments with a disposable copy of a file.

```powershell
& $lab adaptive artifacts/sample.bin artifacts/sample.q6lab 8 256
& $lab decode artifacts/sample.q6lab artifacts/restored.bin 4 256
```

The memory target governs the algorithm's working set. It reserves a quarter for history and selects at most eight blocks per group with a 16 MiB allowance per lane and 16 MiB of shared headroom. The pool uses the smaller of the requested threads and group width. Allocator, library, runtime and OS costs can vary. Measure actual peak RAM separately. The decoder requires a target at least as large as the frame's stored target, even when the encoder used a smaller thread count.

All integers are little-endian. The header contains the eight bytes `51 36 4c 41 42 0d 0a 01`, a 64-bit original byte count and a 32-bit memory target. Each group starts with a one-byte block count. Each block contains a one-byte kind, three 32-bit fields for decoded length, stored length and decoded CRC-32, then the payload. Kind 0 stores bytes, 1 uses ordinary Zstandard, 2 uses the shared dictionary, and 3 holds a 32-bit backward distance in blocks. Kinds 4–11 use Zstandard after page, branch, delta16 with two alignments or XOR32 with four alignments. A zero count ends the groups. The final CRC-32 covers the preceding stream bytes, including that zero. Checksums detect accidental corruption and do not authenticate data. Keep the lab limited to controlled inputs. The implementation validates its temporary output before publishing a decoded file to a new destination.
