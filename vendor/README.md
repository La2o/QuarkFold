# Third-party code kept here

## ppmd-turbo 0.2.3

The PPMd coder behind Small, by NZB Man and contributors, from [scryer-media/ppmd-turbo](https://github.com/scryer-media/ppmd-turbo). It keeps its [Apache-2.0 license](ppmd-turbo/LICENSE), [credits](ppmd-turbo/ATTRIBUTION.md) and [contributors](ppmd-turbo/CONTRIBUTORS.md). The sources are those of the crates.io package. The manifest is shorter.

QuarkFold changes three things in the model. Each place in the code has a comment that starts with `QuarkFold:`.

1. **Symbol search.** On x86-64 it compares eight entries at a time with SSE2. Other processors use the original loop.
2. **Frequency update.** One branch decides whether an entry moves up. Its fields are stored once.
3. **Prefetch.** The parent context is requested before the first division of a symbol.

The streams stay byte for byte the same in both directions. `ppmd_streams_match_an_independent_coder` in [dense.rs](../crates/engine/src/qf/dense.rs) checks this against ppmd-rust. [Measurements](../benchmarks/ppmd-search/README.md).

The product workspaces only depend on this folder, so their test runs skip the library's own tests. After any change here, also run:

```bash
cargo test --manifest-path vendor/ppmd-turbo/Cargo.toml --all-features
```

To go back to the published crate, set `ppmd-turbo = "0.2.3"` in `crates/engine/Cargo.toml`, delete this folder and refresh the lock files.
