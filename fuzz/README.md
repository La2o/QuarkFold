# Parser mutation tests

The [engine tests](parsers.rs) randomly edit small, known-good examples in memory. They check archive member names shared across formats, v5/v6 QFold directory records, Zarr chunks, [v6 patch references](../crates/engine/src/qf/hybrid.rs) and [inverse delta and shuffle filters](../crates/engine/src/qf/decoder.rs). The filter test mutates bytes after the Zstandard stage, then re-encodes the decoded samples and records to check every byte, including partial tails. The patch test checks that the scheduler identifies exactly the source frames used during reconstruction. The directory test rebuilds the outer checksum after each edit so the parser reaches the modified record. No files are extracted.

```sh
cargo test --locked -p quarkfold-engine --lib parser_fuzz:: -- --nocapture --test-threads=1
```

The normal workspace test run includes 256 cases per target and fixed regression tests. [Daily CI](../.github/workflows/fuzz.yml) runs 100,000 per target with a fresh seed, one test thread, a three-minute test timeout and a 2 GiB virtual memory limit. The chunk output and directory size limits are 8 KiB. The directory allows at most eight entries. These are mutation tests without coverage feedback. They do not test every archive reader or external codec.

To replay a panic, set `QFOLD_FUZZ_SEED` to the decimal seed printed with the failure and `QFOLD_FUZZ_CASES` to `1`, then rerun the command above. Each case is independent. To add a regression, preserve the minimal synthetic example as an ordinary test in this file's [test module](parsers.rs).
