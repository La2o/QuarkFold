# Parser and codec testing

## Deterministic mutations

The [engine tests](parsers.rs) randomly edit small, known-good examples in memory. They check archive member names shared across formats, v5/v6 QFold directory records, Zarr chunks, [v6 patch references](../crates/engine/src/qf/hybrid.rs) and [inverse delta and shuffle filters](../crates/engine/src/qf/decoder.rs). The filter test mutates bytes after the Zstandard stage, then re-encodes the decoded samples and records to check every byte, including partial tails. The patch test checks that the scheduler identifies exactly the source frames used during reconstruction. The directory test rebuilds the outer checksum after each edit so the parser reaches the modified record. No files are extracted.

```sh
cargo test --locked -p quarkfold-engine --lib parser_fuzz:: -- --nocapture --test-threads=1
```

The normal workspace test run includes 256 cases per target and fixed regression tests. [Daily CI](../.github/workflows/fuzz.yml) runs 100,000 per target with a fresh seed, one test thread, a three-minute test timeout and a 2 GiB virtual memory limit. The chunk output and directory size limits are 8 KiB. The directory allows at most eight entries. These are mutation tests without coverage feedback. They do not test every archive reader or external codec.

To replay a panic, set `QFOLD_FUZZ_SEED` to the decimal seed printed with the failure and `QFOLD_FUZZ_CASES` to `1`, then rerun the command above. Each case is independent. To add a regression, preserve the minimal synthetic example as an ordinary test in this file's [test module](parsers.rs).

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
