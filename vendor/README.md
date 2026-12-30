# Code kept outside the engine

The engine forbids unsafe code. Third-party code and code of our own that needs some of it has a crate here.

## rar-reader 0.1.0

Reads RAR archives, by Josh Lambert, from [centrevilletech/rar-reader](https://github.com/centrevilletech/rar-reader). It keeps its [BSD-2-Clause license](rar-reader/LICENSE) and [notices](rar-reader/NOTICE). The sources are those of the crates.io package. The manifest is shorter.

QuarkFold replaces the RAR 5 decoder and the BLAKE2sp code and adds reading on several threads and RAR 5 passwords. [All changes](rar-reader/README.md#changes-in-quarkfold).

After any change here, also run:

```bash
cargo test --release --manifest-path vendor/rar-reader/Cargo.toml --all-features
```

The published crate cannot take its place any more, because the engine uses the new functions.

## ppmd-turbo 0.2.3

The PPMd coder behind Small, by NZB Man and contributors, from [scryer-media/ppmd-turbo](https://github.com/scryer-media/ppmd-turbo). It keeps its [Apache-2.0 license](ppmd-turbo/LICENSE), [credits](ppmd-turbo/ATTRIBUTION.md) and [contributors](ppmd-turbo/CONTRIBUTORS.md). The sources are those of the crates.io package. The manifest is shorter.

QuarkFold changes three things in the model. Each place in the code has a comment that starts with `QuarkFold:`.

1. **Symbol search.** On x86-64 it compares eight entries at a time with SSE2. Other processors use the original loop.
2. **Frequency update.** One branch decides whether an entry moves up. Its fields are stored once.
3. **Prefetch.** The parent context is requested before the first division of a symbol.

The streams stay byte for byte the same in both directions. `ppmd_streams_match_an_independent_coder` in [dense.rs](../crates/engine/src/qf/dense.rs) checks this against ppmd-rust. The [mutation tests](../fuzz/README.md) also compare damaged streams. [Measurements](../benchmarks/ppmd-search/README.md).

The product workspaces only depend on this folder, so their test runs skip the library's own tests. [CI](../.github/workflows/ci.yml) runs them on Linux in a debug build, which checks each access to the model's memory. After any change here, also run:

```bash
cargo test --manifest-path vendor/ppmd-turbo/Cargo.toml --all-features --locked
```

To go back to the published crate, set `ppmd-turbo = "0.2.3"` in `crates/engine/Cargo.toml`, delete this folder, remove its test step from [CI](../.github/workflows/ci.yml) and refresh the lock files.

## ms-cabinet 0.1.5

The CAB reader, by the windows-uup contributors, from [CaddyGlow/ms-cabinet](https://github.com/CaddyGlow/ms-cabinet), under its [MIT license](ms-cabinet/LICENSE). Only the library is kept, and it [decodes each folder once](ms-cabinet/README.md) in place of once for every file in it. [cabinet.rs](../crates/engine/tests/cabinet.rs) checks this, and the engine tests are the tests of the fork.

## qf-deflate 0.1.0

The Deflate encoder behind ZIP and Gzip, and a decoder that only tests use so far. It was written for QuarkFold. [ATTRIBUTION.md](qf-deflate/ATTRIBUTION.md) names the projects whose ideas it uses, with the notice of libdeflate. Its [README](qf-deflate/README.md) describes the interface and the two places with unsafe code.

After any change here, also run:

```bash
cargo test --manifest-path vendor/qf-deflate/Cargo.toml --release
```
