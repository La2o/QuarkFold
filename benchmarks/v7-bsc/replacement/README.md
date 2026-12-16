# QLFC-3 range decoder for the v7 lab

This Windows x64 experiment replaces the range decoder inside libbsc's fast QLFC path. It builds on the [previous vector, probability and inverse BWT changes](../entropy/README.md). It combines exponent decoding and predictor updates, computes each mantissa using the decoded bit and leaves the encoder unchanged. The initial code uses the last two 16-bit words of the original three-word initialization because the first word shifts out of the 32-bit state.

Use only locally generated lab data with independent fingerprints. The native reader assumes valid input. It has no input length parameter and is unsuitable for opening arbitrary archives. This experiment does not change the stable reader or writer.

## Reproduce

From a Visual Studio 2022 x64 developer PowerShell with CMake, Git and Python 3.12, run the following from the project root. Skip the first command if the pinned Windows reference library and source checkout already exist.

```powershell
.\benchmarks\v7-bsc\build-bsc.ps1
python -B benchmarks/v7-bsc/replacement/build_range.py --name entropy-rebuilt
$native = (Resolve-Path artifacts/entropy-rebuilt/native).Path
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$native"
```

Choose a fresh artifact directory for a repeat build. The script targets the local CPU, uses MSVC AMD64 tuning and disables OpenMP and CUDA. It runs [the same cross-check](../entropy/check.py) against the pinned reference. All 84 generated samples produced identical compressed bytes and all 168 restores matched the originals. These checks establish compatibility on the tested samples only.

## Profiling one stream

Use `--variant counts` to instrument the rank and run histogram, `--variant avx2` to target AVX2 for QLFC or `--variant predict` to also move the probability update before the range update. The [rank and run comparison](../../v7-rank-run/README.md) measures the latter two without counters. These modes cannot be combined with two-stream builds.

## Optional two-stream builds

The [pair patch](pair.patch) shares the rank and run decoder between the single and paired paths. Use `--lanes paired` to alternate two streams on the calling thread, or `--lanes control` to initialize both and then decode each to completion. Both modes run additional generated tests with adjacent compressed and stored partitions. The default command still builds the original single-model decoder. See [measurements and reproduction steps](../../v7-interleave/README.md).

The patch modifies libbsc by Ilya Grebnov under Apache 2.0. Retain the [third-party notices and licenses](../BUILD.md#third-party-notices) with any distributed library.
