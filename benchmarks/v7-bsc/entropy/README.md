# Optional QLFC decoder for Windows x64

This v7 lab experiment applies [a small patch](qlfc.patch) to an isolated copy of [libbsc 3.4.1](../BUILD.md). The stable QFold engine and the normal libbsc checkout remain unchanged. The patch keeps the first 16 move-to-front entries in one vector register on the SSE4.1 path and expresses the range decoder update as conditional selection. The Ryzen test build also passes MSVC `/favor:AMD64` to `qlfc.cpp`. The same flags can behave differently on another CPU.

The native entropy decoder still assumes trusted input. Use archives generated locally by the lab and keep the existing independent fingerprint checks. An unchanged archive hash demonstrates compatibility for that sample only.

## Reproduce

From a Visual Studio 2022 x64 developer PowerShell with Python 3.12, Git and CMake, run these commands from the repository root. Skip the first step if the pinned source and its Windows library are already present.

```powershell
.\benchmarks\v7-bsc\build-bsc.ps1
python -B benchmarks/v7-bsc/entropy/build.py
python -B benchmarks/v7-bsc/entropy/check.py
$native = (Resolve-Path artifacts/compact-entropy/native).Path
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$native"
```

The build requires fresh `source` and `native` subdirectories under `artifacts/compact-entropy`. It uses the pinned upstream commit and disables CUDA and OpenMP. On the test PC, CMake selected AVX-512. Rebuild on the target CPU. The local library hash was `8d4db1c5e2f024ec5ed4cd7dbb2dfa038fc74ac4197685d52fda8e5cf2ad97e3`. Compiler and build details may change this value.

The [cross-check](check.py) links each static library into a temporary DLL, then tests generated data with 1 to 256 distinct symbols, long runs and repeated byte sequences. It exercises static, adaptive and fast QLFC with LZP disabled and requested. All 84 cases produced identical compressed bytes in both builds. Both readers restored every original byte in all 168 checks.

The patch modifies code by Ilya Grebnov distributed under the Apache License 2.0. See [upstream license and notices](../BUILD.md#third-party-notices). Retain the accompanying license and attribution files with any distributed library.
