# QuarkFold v1 through v6 file format

[La2o](https://github.com/La2o) created the `.qfold` archive format for QuarkFold. The [first implementation and specification](https://github.com/La2o/QuarkFold/commit/6bd4e9db4d72d38fbea486559c82016157cc931c) date to 14 December 2026. See the [project history and credits](AUTHORS.md).

The `.qfold` extension identifies a QuarkFold archive. Versions 1–4 carry one TAR stream. Versions 5 and [6](QFOLD-V6.md#indexed-stream-layout) use a compact indexed payload. All fixed-width integers are little-endian and unsigned. The decoder rejects unknown versions. Future revisions may use a different version number.

See the [QFold v5 correctness proof and size bounds](QFOLD-PROOF.md) for the assumptions behind lossless restoration, a worked example and reproducible checks.

## Format history and compatibility

**Compatibility policy.** Keep v6 as the stable writer across application updates. Changes to compression heuristics must produce archives that existing v6 readers can restore. Keep the [v1–v6 examples](crates/engine/tests/fixtures/qfold) readable, and run the [compatibility checks](scripts/qfold_compat.py) with older readers before releases. Opening an older archive never upgrades it in place. Editing creates a separate v6 archive.

New record types that break v6 decoding require a separately documented format and explicit migration plan. V7 trials use separate lab files. They cannot be written from the desktop or the normal CLI.

The version inside a `.qfold` file is separate from the app version. QuarkFold 0.1.0 reads v1 through v3. QuarkFold 0.2.0 reads v1 through v5. QuarkFold 0.5.0 reads v1 through v6. Opening an existing archive leaves it unchanged.

| Format | What changed | 0.15.1 app support |
|---|---|---|
| [v1](https://github.com/La2o/QuarkFold/tree/6bd4e9d) | Up to 256 KiB per block. Numeric prediction for structured rows, Zstandard or raw bytes, with checksums. | Read only |
| [v2](https://github.com/La2o/QuarkFold/tree/f6b5d24) | Up to 2 MiB per block, parallel compression and reversible binary filters. | Read only |
| [v3](#optional-v3-duplicate-records) | Store identical whole files once and restore each copy independently. | Read only |
| [v4](#optional-v4-partial-references) | Reuse unchanged sections even when edits move them within a file. | Read only |
| [v5](#indexed-v5) | Compact payload, direct block access, automatic matching | Read only |
| [v6](QFOLD-V6.md#indexed-stream-layout) | Rolling history and extra frame encodings | Read and write |

For example, a synthetic 27,208,616-byte folder produced archives of 21,778,809 bytes (v1), 17,706,228 (v2), 9,213,364 (v3) and 5,130,163 (v4). The preview extracted all four and matched the file paths and SHA-256 hashes. This input deliberately combines repeated ZIPs, partially edited files and structured rows. Unrelated files may see no improvement.

For this illustration, the `revisions` folder contained the `duplicate_zips`, `shifted` and `telemetry` directories from the [extended script](scripts/extended_benchmark.py), with timestamps fixed at Unix time 1577836800. The four Windows writers were `6bd4e9d`, `3f21ef4`, `4dd8c20` with `--deduplicate` and `333f67f` with `--deep-deduplicate`, respectively. Each used Balanced with an eight-worker limit. The [broader measurements](BENCHMARKS.md) separate these workloads.

## Password protection

QuarkFold 0.2.1 adds password protection to v5. A protected v2, v3, v4, v5 or v6 `.qfold` file is a binary [age v1](https://age-encryption.org/v1) envelope. Its plaintext is a complete, ordinary QFold stream. The envelope begins with `age-encryption.org/v1` followed by a newline. The QFold signature described below appears inside the encrypted data. This keeps the archive version, names, metadata, duplicate records and file contents together under authenticated encryption. The outer filename and approximate archive size remain visible.

The writer uses one scrypt recipient with a work factor of 17 (N = 131,072, r = 8, p = 1). It streams compressed blocks directly to the [age encoder](https://docs.rs/age/0.13.0/age/struct.Encryptor.html). The reader accepts a binary scrypt envelope with at most a 4 KiB header including the nonce and caps the work factor at 17. It checks the authenticated stream through the final chunk before committing an extraction. A missing or incorrect password, damaged stream or failed checksum leaves the requested destination unpublished.

For v5 and v6, the reader seeks within the [age payload](https://age-encryption.org/v1) and authenticates the chunks it reads, including the encrypted directory and final chunk. Use **Test** to check the entire payload. Version 0.2.0 supports unencrypted v5 and encrypted v2–v4. The 0.1.0 reader cannot open encrypted files directly, even when their inner format is v2 or v3. Unencrypted files are unchanged. Keep the password separately. There is no recovery key.

## Indexed v5

V5 uses signature `51 46 41 52 0d 0a 1a 05`, the v2 block layout and end marker, then a Zstandard-compressed directory and a fixed 56-byte trailer. The trailer is the compressed and raw directory lengths (two u64), SHA-256 of the compressed directory (32 bytes) and `51 46 35 49 44 58 0d 0a`. Each directory length is limited to 128 MiB. The directory holds the sole copy of file metadata.

The directory starts with an entry count (u32). Each record is a kind byte, logical size (u64), Unix timestamp in seconds (signed i64), auxiliary value (u64), UTF-8 name length (u16) and the name bytes. Offsets follow from cumulative physical lengths. The payload concatenates these records' data without TAR headers or alignment.

| Kind | Auxiliary value | Physical payload |
|---|---|---|
| 0 | Zero | Original bytes |
| 1 | Zero | Directory, zero logical and physical bytes |
| 2 | Index of an earlier ordinary file of equal positive size | None |
| 3 | Encoded length of the recipe | V4 partial recipe including logical size |

The directory ends with the block count (u32, at most 1,048,576) and one triple per block (raw length, compressed length, CRC-32, all u32). Start at byte 8 and advance by 13 plus each compressed length. The total raw length must equal the sum of the physical payload lengths. A full test compares block headers with this table and checks all CRCs including the stream footer. Listing validates the directory without reading every payload block. Selected extraction checks only the blocks needed for the selected entries and their referenced ranges. Each reference must resolve directly to an earlier regular file. The index is unencrypted and its checksum does not authenticate the sender.

The adaptive v5 writer screens files at least 64 KiB long with three 8 KiB windows near each end and the middle. It hashes a 512-byte context selected by the lowest mixed 8-byte word in each window. For constant contexts it also mixes in file size. A shared sketch only qualifies files for the full v4 matching pass. All references still require full SHA-256 verification of a file or section. Matching confined to unsampled regions can be missed, which costs space. The writer scans all eligible files if the sketch table would exceed its budget or the user selects Thorough. This changes encoder decisions only. A bounded batch of smaller files is read once and matched by size and SHA-256 before emission. A v5 archive stays v5 even without duplicates.

## Framing for v1 through v4

| Part | Layout |
|---|---|
| Signature | Eight bytes, hex `51 46 41 52 0d 0a 1a 02`. The last byte is the version, `01` for v1, `02` for v2, `03` for v3 or `04` for v4. |
| Block | Kind (u8), original size (u32), encoded size (u32), CRC-32 (u32), encoded payload |
| End | `ff`, total original byte count (u64), CRC-32 (u32), end of file |

A v2, v3 or v4 block expands to 1–2,097,152 bytes. Its stored size must be positive and at most its original size. The reader also accepts v1 (last signature byte `01`), which allows only kinds 0–2 and at most 262,144 original bytes per block. The legacy writer emits v2 unless duplicate references are enabled and at least one is needed.

| Kind | Payload |
|---|---|
| 0 | Original bytes |
| 1 | Numeric row records described below |
| 2 | Zstandard frame |
| 3 | Zstandard frame of split 16-bit differences |
| 4 | One stride byte, then a Zstandard frame of transposed data |

Blocks are independent. For kinds 2–4 the Zstandard output length must equal the original block length. A decoder must check each reconstructed length and CRC before returning the block. The final CRC covers the concatenated original bytes, including TAR padding. Both CRCs use the IEEE CRC-32 implemented by `crc32fast`. They detect accidental changes and do not authenticate the sender.

## Optional v3 duplicate records

The v3 writer groups regular files of 65,536 bytes or more by length. Only groups containing at least two entries may require a SHA-256 pass. For files of 1 MiB or more, the development writer compares a CRC of the first and last 4 KiB to reject candidates. It never accepts a duplicate from a sample alone. At most four workers hash the candidates, and their results are processed in archive order. For equal lengths and digests, the first file is stored normally. Each subsequent copy uses its own name and modification time, TAR type `Q` (hex `51`), no link name, and exactly eight payload bytes.

The payload is a little-endian u64 giving the zero-based logical TAR entry index of an earlier regular file. Directories and duplicate records occupy indices. TAR path extension headers consumed as metadata do not. A reference cannot point to a directory, another reference, an undersized file, itself or a later entry. TAR links remain unsupported. Plain TAR and v1/v2 archives reject duplicate records.

The block and stream CRCs cover the physical TAR bytes including the records. The referenced file's original size counts in full toward the logical size and extraction limits for every copy. Test and list validate the index against already decoded originals. Extraction copies bytes from the earlier file in the private staging directory into a new file. It never creates a hard link or symlink.

This design follows the whole-file approach studied by [Meyer and Bolosky in ACM Transactions on Storage](https://doi.org/10.1145/2078861.2078864). An alternative for partially matching files is [FastCDC by Xia et al. in IEEE Transactions on Parallel and Distributed Systems](https://doi.org/10.1109/TPDS.2020.2984632). The v3 writer only recognizes identical whole files.

## Optional v4 partial references

Version 4 permits the same records as v3 plus a custom TAR entry of type `R` (hex `52`) with no link name. Its TAR size measures its encoded payload, which must be shorter than the logical file. First read a u64 giving the logical length, at least 65,536 bytes. Then read operations until the logical length is reached.

| Tag | Data | Meaning |
|---|---|---|
| 0 | Positive u32 length N and N literal bytes | Copy literal data into the output. |
| 1 | u32 length N, u64 entry index and u64 offset | Copy N bytes from the indicated offset in an earlier ordinary file. N must be at least 16,384. |

The same indexing and target rules apply as for v3. Neither kind of reference can target a reference. Require at least one copy operation, at most one million operations, no out-of-bounds ranges and no trailing payload bytes. Listing and testing validate these constraints without expanding referenced files. Extraction streams from the earlier staged files. Logical sizes count in full against limits.

The development writer uses the 2020 FastCDC algorithm with a 16 KiB minimum, 64 KiB target and 256 KiB maximum. Files under 64 KiB are skipped.

The writer checks for whole copies and matching sections in a single planning pass. For repeated file sizes it computes the whole-file SHA-256 while reading the sections. In batches of 32, up to four workers buffer files up to 8 MiB and stream files up to 64 MiB, keeping the fingerprints for the ordered planning pass. Larger files stream in that ordered pass. An explicit memory target limits reader count and index and recipe capacities. The plan is committed in archive order. If a later whole-file copy needs an earlier provisional recipe as its source, that earlier entry is stored as a regular file instead. Files represented entirely by copies do not need a second content read during output.

A SHA-256 digest and length identify each section. Only ordinary entries populate the index, including files already needed as whole-file sources. Adjacent literals and contiguous copies from one origin are coalesced. The index is capped at 1,048,576 distinct sections and the writer budgets one million operations per archive. The writer requires an estimated saving of over 8 KiB before block compression. Changed compression boundaries can still outweigh that saving.

## Zstandard frames

The development encoder omits redundant frame content sizes from Zstandard payloads. The QFold block header still provides the exact output size, and the reader validates the decoded length and checksum. This applies to ordinary and transformed frames. See the [Zstandard frame specification](https://www.rfc-editor.org/rfc/rfc8878.html#section-3.1.1).

## Reading blocks

For archives at least 1 MiB on disk, the reader can decode up to eight blocks in parallel. It keeps at most one more block in flight than the number of workers, reuses buffers and delivers checked blocks in their original order. It combines the verified CRCs using each block's original length, then checks the total length, stream CRC and end of file. Smaller archives and single-threaded jobs decode sequentially.

## Binary transforms

**Kind 3** interprets each pair of original bytes as a little-endian u16. Subtract the preceding sample modulo 2^16, starting with zero. Interpret the result as a signed 16-bit value and zigzag encode it. Store all low bytes in order, then all high bytes, then the original trailing byte if the length is odd. To decode, pair the two planes, undo zigzag and accumulate the differences modulo 2^16. Append the trailing byte unchanged.

**Kind 4** uses a stride from 2 through 64, no larger than the original block length. For each column index `i` from 0 to stride minus one, concatenate original bytes at offsets `i`, `i + stride` and so on until the block ends. To decode, fill the output at those offsets in the same order. The last record can be incomplete. The stride byte counts towards the stored length.

## Writer choices

For a single regular file of at most 768 KiB with a name of at most 100 UTF-8 bytes, the writer can build the GNU TAR header, content, padding and two end records directly in one buffer. When at least two threads are available, it can prepare the output file while compressing inputs of 4 KiB or more. The same block selection, levels and checksums apply to both paths.

For selections up to 768 KiB the writer adds 4 KiB for TAR metadata and rounds up to a multiple of 64 KiB. This usually keeps a small input in a single block so matches can span the whole file. Extra headers spill into subsequent blocks. For larger inputs Fast and Balanced target eight blocks, rounding up to multiples of 64 KiB and clamping the block size to 256 KiB–2 MiB. Small keeps the same 4 KiB allowance and 64 KiB rounding up to the existing 2 MiB limit. The larger blocks allow longer matches across files at the cost of fewer parallel jobs on medium inputs. The archive format is unchanged.

The writer keeps buffers for at most two blocks per worker and emits blocks in input order. A finished block that has to wait for an earlier one keeps only its compressed bytes, unless the first blocks use another level than the rest. They count toward the same limit. Fast uses Zstandard level 1. Small uses level 12 with up to four workers. Fast and Balanced allow up to 16 workers. Balanced selects the search effort based on the original file sizes before TAR framing.

| Balanced input size | Zstandard search |
|---|---|
| Up to 32 KiB | Level 11, a deeper search on a bounded amount of data |
| Over 32 KiB through 192 KiB | Level 5 |
| Over 192 KiB through 768 KiB | Level 4 with a minimum match setting of 6 |
| Over 768 KiB | Level 3 by default. With at least four workers, use level 5 for the first batch and level 3 for the second when the entire selection fits in one or two batches. For three or four batches use level 4 throughout. |

The writer can reuse a compression context for extra blocks when the amount of TAR metadata exceeds its estimate. None of these settings change the v2 layout or require a reader update.

## Row encoding

Read records until the end of the block payload. Each starts with one byte.

- Zero introduces a literal record. Read its nonzero length (u32), then copy that many bytes.
- A value from 1 through 32 gives the number of numeric columns, N. Read the row count (u16, 4–8192), then N+1 literal fragments. Each fragment has a u16 length followed by the bytes. The combined fragment length is at most 4096. Read N numeric columns as described below.

Reconstruct each row in order, interleaving the first fragment, first number, second fragment, second number, and so on, ending with the last fragment. Fragments include original separators, signs, line endings and any non-ASCII bytes. The encoder only groups consecutive lines with matching fragments and reproducible padding. It preserves incomplete lines, oversized integers and other unmatched bytes as literals.

### Numeric columns

Each column starts with three u8 fields giving the minimum decimal width (0–18), prediction mode (0–2) and bit width (0–64). Modes 1 and 2 then include a base and step (two u64 fields). The bitstream contains one value per row in order. Take low bits first, consuming the least significant bit of each byte first. Skip zero padding to the next byte at the end of each column. A zero-bit field means all values are zero.

For zero-based row index `i` and packed value `v`, use arithmetic modulo 2^64.

| Mode | Reconstructed value |
|---|---|
| 0 | `v` |
| 1 | `base + step * i + unzigzag(v)` |
| 2 | `left[i] + base + step * i + unzigzag(v)` |

Here `unzigzag(v) = (v >> 1) XOR (0 - (v AND 1))`. Mode 2 requires a preceding column and uses its reconstructed numeric value for the same row. The maximum value is 999999999999999999. Render in decimal with leading zeros up to the minimum width. The encoder derives base and step from the first two values or the first two differences from the left column. It compares actual encoded byte counts, including the 16 bytes of prediction parameters.

## Example

For rows containing `start=800 end=843`, `start=512 end=555` and `start=908 end=951`, the second number is always the first plus 43. With enough similar rows the second column uses mode 2, base 43, step 0 and no residual bits. Rows with changing differences can use a nonzero step or packed residuals. An input consisting of only these three lines stays below the four-row threshold.

## Related work and limits

QuarkFold's row encoder is implemented in [Rust](crates/engine/src/qf/rows.rs). Template extraction, correlations between fields and numeric compression have earlier examples in [LogReducer](https://www.usenix.org/conference/fast21/presentation/wei) and [numeric token parsing for logs](https://arxiv.org/abs/2408.05760). This project makes no claim of research priority. Row prediction helps some structured data and adds CPU cost. Repeated text, noisy data and short records can work better with standard codecs. See [benchmarks](BENCHMARKS.md).
