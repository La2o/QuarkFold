# Parser and codec testing

## Deterministic mutations

The [engine tests](parsers.rs) randomly edit small, known-good examples. They check archive member names shared across formats, v5/v6 QFold directory records, Zarr chunks, [v6 patches](../crates/engine/src/qf/hybrid.rs), [inverse delta and shuffle filters](../crates/engine/src/qf/decoder.rs), [v6 recipes](../crates/engine/src/pack/carry/tests/parser_fuzz.rs) and [LZMA and PPMd blocks](../crates/engine/src/qf/dense/tests/parser_fuzz.rs). The filter test mutates bytes after the Zstandard stage, then re-encodes the decoded samples and records to check every byte, including partial tails. The patch test starts from raw, compressed and dictionary literals. It checks that the scheduler identifies exactly the source frames used during reconstruction, that raw literals give the same result when they are read into the output first, and that a patch redirected to moved sources restores the same bytes. The directory tests rebuild the outer checksum after each edit so the parser reaches the modified record. One seed holds files and copies, the other also a folder and a recipe.

The block tests change the payloads of all five dense kinds, from content of 1 to 4 KiB, and sometimes the declared length. A new decoder and one that has already restored a block must give the same verdict and the same bytes, including those before an error. Both must then restore an undamaged block. One extra byte after a good stream must be refused. The final checks of a block refuse nearly every changed stream. PPMd streams are therefore also decoded without these checks, with models of 2 KiB to 512 KiB that run full, and compared with ppmd-rust where both give the full length. Use a debug build: only there the [vendored model](../vendor/README.md) checks each access to its memory.

The [archive tests](../crates/engine/src/pack/carry/tests/parser_fuzz/archives.rs) change one structure of a whole v6 archive: a block's tag, mark, sizes or checksum, a patch, the footer, a directory record or a recipe. They then update the checksums around it, so that the change reaches the parser. The starting archives hold all 14 kinds of blocks, patches at distances 1 and 8, a folder, a copy and a recipe. A second, simple reader in the test says what every case holds. Verification with one and eight threads, extraction, the selection of each entry, an edit that removes a file and one that adds a file must all give this answer. A refused run must leave no file. One case in 256 has a password. From 200 cases on, at least one in eight must be valid, or for a wrong footer give a valid edit. For changed payloads other than patches and stored bytes, the second reader uses the decoder under test, so these cases only compare the paths around it. Fixed tests cover the smallest copy of a patch, blocks that are shorter than they say, copies of copies, copies as recipe sources and the limit of 1,000,000 recipe operations. An edit accepts a wrong footer, a missing mark in archives without a password, and damage in blocks that go away with the removed file. A fixed test lists these differences.

The other campaigns stay in memory, except for the recipe test. It writes a small archive for each case to a temporary folder, extracts it and removes entries from it. An edit must succeed exactly when the original can be extracted, and must leave the restored bytes of the recipes unchanged.

```sh
cargo test --locked -p quarkfold-engine --lib parser_fuzz:: -- --nocapture --test-threads=1
```

The normal workspace test run includes 256 cases per target, but 64 for recipes and PPMd blocks and 8 for each structure of an archive, and fixed regression tests. [Daily CI](../.github/workflows/fuzz.yml) runs 100,000 per target, but 1,000 for recipes and for each kind of dense block, and 250 for each structure of an archive, with a fresh seed, one test thread, a 15-minute test timeout and a 2 GiB virtual memory limit. The chunk output and directory size limits are 8 KiB. The directory allows at most eight entries. The entries of the directory with a recipe can hold 256 KiB, because only files of 64 KiB and more can be recipes. These are mutation tests without coverage feedback. They do not test every archive reader or external codec.

To replay a panic, set `QFOLD_FUZZ_SEED` to the decimal seed printed with the failure and `QFOLD_FUZZ_CASES` to `1`, then rerun the command above. The recipe test takes its count from `QFOLD_RECIPE_CASES` instead, the block tests from `QFOLD_DENSE_CASES` and the archive tests from `QFOLD_ARCHIVE_CASES`. The failure names the right variable. All accept 1 to 100,000. Each case is independent. To add a regression, preserve the minimal synthetic example as an ordinary test in this file's [test module](parsers.rs).

## Archive readers and cleanup

The [reader tests](../crates/engine/tests/reader_fuzz.rs) use two synthetic files totaling 1,036 bytes in a temporary directory. They flip one bit in a stored ZIP, CAB or RAR 4 payload. For TAR, gzip and Zstandard, they truncate the second member, change its header or damage the final marker before encoding the stream. These checks exercise the public verification and extraction paths. They leave codec parameters intact and cap each mutated input at 8 KiB.

Every failure must leave the destination absent and its parent empty. Across all writable formats plus CAB and RAR, the tests also enforce a byte limit one byte below the required size for listing, verifying and extracting. A clean retry at the exact limit must restore both files byte for byte.

```sh
cargo test --locked -p quarkfold-engine --test reader_fuzz -- --nocapture --test-threads=1
```

The default is eight mutations per reader. Daily CI runs 128 per reader with a separate three-minute timeout and 2 GiB virtual memory limit. To replay a failed mutation, set `QFOLD_FUZZ_SEED` to its reported seed and `QFOLD_READER_CASES` to `1` (accepted range 1–256). These are deterministic regression checks. They do not cover arbitrary compressed bitstreams or every archive variant.

## Coverage-guided checks

The [Linux workflow](../.github/workflows/coverage-fuzz.yml) runs two libFuzzer targets under AddressSanitizer. Pull requests touching the codecs, this harness or its workflow and manual runs get 20 seconds per target. Scheduled runs get five minutes per target. Each execution has a five-second timeout per input and a 1 GiB RSS limit.

| Target | Input cap | Checks |
| --- | ---: | --- |
| `rows` | 8 KiB | Decode arbitrary metadata and payloads with an output limit of 8 KiB. Check decoded lengths and round-trip any text the row encoder accepts. |
| `filters` | 32 KiB | Compare grouped inverse deltas with a scalar calculation. Check reversibility of delta and byte shuffling, including partial records. |

The [harness](src/lib.rs) compiles the production Rust modules directly in a separate Cargo workspace. It provides the row parser's two small parent helpers for reading fixed fields and returning errors. It does not open archives, run external codecs or enable the native v7 decoder. The deterministic tests above still run separately. Coverage guidance steers mutations toward new code paths and does not imply complete coverage.

Run from the repository root on Linux with a C++ toolchain and rustup.

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
cargo +nightly fetch --locked --manifest-path fuzz/Cargo.toml
python3 fuzz/seeds.py
cargo +nightly fuzz run rows -- -max_len=8192 -max_total_time=20 -timeout=5 -rss_limit_mb=1024
cargo +nightly fuzz run filters -- -max_len=32768 -max_total_time=20 -timeout=5 -rss_limit_mb=1024
```

[Seed generation](seeds.py) writes synthetic inputs under `fuzz/corpus/`. For rows, the first two bytes select the decoded length in little-endian order modulo 8,193. The remaining bytes are the record stream. Each input is also tried as plain encoder input. For filters, the first byte selects the stride and is included in the data.

On failure CI retains generated reproducers for seven days. Replay a downloaded input with `cargo +nightly fuzz run rows path/to/reproducer`, replacing `rows` with the failing target. Reduce it to a small regression test in the affected engine module. Keep generated corpora and crash files out of Git.
