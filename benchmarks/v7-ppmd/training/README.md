# Optional PPMd profile for the v7 lab

This experiment uses LLVM profile-guided optimization (PGO) for the existing `ppmd-turbo` dependency. It leaves the encoder settings, archive format and normal release build unchanged. No benchmark files enter training.

From the repository root, use Python 3.11 or newer, a Rust toolchain with `llvm-tools-preview`, and the [native library build](../../v7-bsc/BUILD.md). The local Windows test used Python 3.12.10 and Rust 1.100.1 on x86-64 MSVC.

```sh
rustup component add llvm-tools-preview
cargo fetch --locked
python -B benchmarks/v7-ppmd/training/build.py --out first --lab
```

Omit `--lab` to test training and profile use without the native library. Pick a fresh `--out` name for every run. The script writes to `artifacts/ppmd-next/first/`, including a standalone Cargo project, training data, `app.profdata` and isolated build directories. It prints the lab executable path after checking the decoder symbol. Use that executable only with trusted, locally produced archives in the [extraction benchmark](../extract.py).

## How it works

1. Build inputs from desktop Rust sources and four deterministic generators seeded with 2701. The generators produce short tokens, markup, logs and sparse binary data. Each input is capped at 2 MiB.
2. Encode with an ordinary build. Decode once with instrumentation using model orders 5, 7, 8, 5 and 8 and budgets of 8, 8, 16, 8 and 16 MiB. Check completion, input consumption, output length and every decoded byte.
3. Merge the counters with the toolchain’s `llvm-profdata`. The wrapper applies `-Cprofile-use` only to `ppmd_turbo`. The script checks the dependency version and checksum against the workspace lock and matches the profiled decoder symbol to the compiled library using `llvm-nm`.

Compare the same archive bytes and worker counts against a separate ordinary build. A different checkout, compiler, flag set or CPU can change results. Regenerate the profile locally and report slower cases too.
